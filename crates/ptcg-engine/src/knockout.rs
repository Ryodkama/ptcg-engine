//! きぜつの処理（上級ガイド p.12「D きぜつ」、docs/design-effects.md 7.2）。
//!
//! 残り HP がなくなったポケモンを付いているカードごとトラッシュし、サイドをとり、勝敗を判定し、
//! 空いたバトル場に次のバトルポケモンを出させるところまでを持つ。確かめる時点は呼ぶ側が決める
//! （ワザの最後と、最大 HP が下がりうる進化のあと）。きぜつしたときに働く効果、とられる枚数を変える効果、きぜつを置き換える効果は
//! M2（#24）で足す。

use serde::{Deserialize, Serialize};

use crate::applied::Phase;
use crate::damage::DamageCounters;
use crate::decision::{
    AbortReason, Choice, DecisionKind, InternalError, Outcome, PendingDecision, Picks,
};
use crate::derived::{PokemonDerived, compute_derived};
use crate::event::Event;
use crate::ids::{CardIdx, PlayerId};
use crate::stack::{Frame, Progress};
use crate::state::{GameState, ZoneError};
use crate::turn::TurnFrame;
use crate::victory::conclude;
use crate::zones::{Location, Zone};

/// きぜつの処理の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum KnockOutFrame {
    /// 3. `player` が、相手のきぜつしたポケモンのぶんのサイドを 1 枚ずつ位置で選び、手札に加える。
    ///
    /// きぜつしたポケモンはもうトラッシュにあり、盤面から導けないので、とる枚数を持つ。
    TakePrizes {
        /// とるプレイヤー。
        player: PlayerId,
        /// とる枚数。サイドの残りより多くはしない。
        count: u8,
        /// これまでにとった枚数。
        taken: u8,
    },
    /// 4. 勝敗を判定し、決まらなければ 5. 空のバトル場に次のバトルポケモンを出させる。
    Judge,
    /// 残り HP がなくなったポケモンがいれば、きぜつの処理を始める（上級ガイド p.12 の 1.）。
    /// ワザやポケモンチェックのほかで、効果を解決したあとに積む。
    Check,
}

/// 残り HP がなくなったポケモンがいれば、きぜつの処理を始める（上級ガイド p.12 の 1.〜2.）。
///
/// きぜつしたポケモンを同時にトラッシュし、サイドをとる段と勝敗の判定の段を積む。
pub(crate) fn check(state: &mut GameState) -> Result<(), InternalError> {
    let order = next_turn_order(state)?;
    let mut knocked_out = Vec::new();
    // 最大 HP を増やす特性の持ち主がトラッシュされると、ほかのポケモンの残り HP がなくなることがある。
    // それも続けてトラッシュし、サイドと勝敗はまとめて扱う（ガイドに記述なし）。
    loop {
        let batch = knocked_out_now(state, order)?;
        if batch.is_empty() {
            break;
        }
        trash(state, &batch)?;
        knocked_out.extend(batch);
    }
    if knocked_out.is_empty() {
        // 効果でバトルポケモンが場を離れたときも、勝敗を判定し、空いたバトル場を埋める。
        if PlayerId::ALL
            .into_iter()
            .any(|player| state.zones(player).active().is_none())
        {
            state.push_frames(std::iter::once(Frame::KnockOut(KnockOutFrame::Judge)));
        }
        return Ok(());
    }
    let turn = state.turn();
    for &(owner, _, _) in &knocked_out {
        state.history_mut().record_knock_out(turn, owner);
    }
    // 同時にきぜつしたときは、次の番を行うプレイヤー、相手の順にとる
    // （docs/design-decisions.md 11.2 の 4.）。
    let mut frames = Vec::with_capacity(3);
    for player in order {
        let owed = knocked_out
            .iter()
            .filter(|&&(owner, _, _)| owner == player.opponent())
            .fold(0_u8, |sum, &(_, _, prizes)| sum.saturating_add(prizes));
        let remaining = u8::try_from(state.zones(player).prizes().len()).unwrap_or(u8::MAX);
        // サイドの残りより多くはとれない。
        let count = owed.min(remaining);
        if count > 0 {
            frames.push(Frame::KnockOut(KnockOutFrame::TakePrizes {
                player,
                count,
                taken: 0,
            }));
        }
    }
    frames.push(Frame::KnockOut(KnockOutFrame::Judge));
    state.push_frames(frames.into_iter());
    Ok(())
}

/// 残り HP がなくなった場のポケモンがいるか。
pub(crate) fn any_knocked_out(state: &GameState) -> Result<bool, InternalError> {
    let order = next_turn_order(state)?;
    Ok(!knocked_out_now(state, order)?.is_empty())
}

/// きぜつしたポケモンを同時にトラッシュする。
fn trash(
    state: &mut GameState,
    knocked_out: &[(PlayerId, CardIdx, u8)],
) -> Result<(), InternalError> {
    // きぜつは同時なので、きぜつの出来事をすべて出してから、トラッシュへの移動を出す。
    for &(_, card, _) in knocked_out {
        let location = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
        if let Some(pokemon) = state.pokemon_ref(card) {
            state.emit(Event::KnockedOut { pokemon, location });
        }
    }
    // きぜつしたときに働く効果（#83）が無いので、動かす順は結果に影響しない。
    for &(owner, card, _) in knocked_out {
        let from = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
        state.move_card(card, from, Location::new(owner, Zone::Discard))?;
    }
    Ok(())
}

/// 次の番を行うプレイヤー、その相手の順。きぜつの処理は番の中か、番を終えたあとの
/// ポケモンチェック（M2）で行うので、どちらも次の番は今の手番の相手。
fn next_turn_order(state: &GameState) -> Result<[PlayerId; 2], InternalError> {
    let next = state
        .turn()
        .ok_or(InternalError::NotInTurn)?
        .player()
        .opponent();
    Ok([next, next.opponent()])
}

/// 残り HP がなくなった場のポケモンの持ち主、いちばん上のカード、とられるサイドの枚数。
/// `order` のプレイヤーの順に、バトル場、ベンチの順で並べる。
fn knocked_out_now(
    state: &GameState,
    order: [PlayerId; 2],
) -> Result<Vec<(PlayerId, CardIdx, u8)>, InternalError> {
    let mut knocked_out = Vec::new();
    // 最大 HP は継続効果を反映した値で比べる。効果で 0 になれば、ダメカンが無くてもきぜつする。
    let derived = compute_derived(state, Phase::Turn);
    for player in order {
        for pokemon in state.zones(player).field() {
            let card = pokemon.card();
            let Some(max_hp) = derived.pokemon(card).and_then(PokemonDerived::max_hp) else {
                // 定義が無ければ最大 HP が分からない。ダメカンが無ければきぜつしていないとみなし、
                // ワザの定義を持たない場面（進化だけのテストなど）でも確かめられるようにする。
                if pokemon.damage_counters() == DamageCounters::default() {
                    continue;
                }
                let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
                return Err(InternalError::NoPokemonStats(id));
            };
            let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
            let stats = state
                .catalog()
                .pokemon(id)
                .ok_or(InternalError::NoPokemonStats(id))?;
            if pokemon.damage_counters().knocks_out(max_hp) {
                knocked_out.push((player, card, stats.prizes.0));
            }
        }
    }
    Ok(knocked_out)
}

impl KnockOutFrame {
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match *self {
            KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
            } => {
                let picks = Picks::exactly(count).with_picked(taken)?;
                let choices = picks.choices(prize_slots(state, player))?;
                PendingDecision::new(player, DecisionKind::TakePrize { count }, choices, picks)
            }
            KnockOutFrame::Judge | KnockOutFrame::Check => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self {
            KnockOutFrame::TakePrizes { count, taken, .. } => {
                // 選び終えて判断が自動で終わった。サイドが尽きて終わったのなら、とる枚数を
                // サイドの残りまでにしたことと食い違っている。
                if taken != count {
                    return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
                }
            }
            KnockOutFrame::Judge => {
                // 勝敗は、サイドをとったあと、次のバトルポケモンを出す前に判定する
                // （docs/design-effects.md 7.2、7.3）。
                if let Some(progress) = conclude(state, None)? {
                    return Ok(progress);
                }
                // 上級ガイド p.12 の 4.：両者のバトルポケモンが同時にきぜつしたときは、
                // 次の番を行うプレイヤーから出す。ベンチが空なら勝敗が決まっているので、ここには来ない。
                let order = next_turn_order(state)?;
                // 続けてきぜつしたときは、まだ選んでいない側の判断が残っているので、重ねて積まない。
                let pending = |player: PlayerId| {
                    state.has_frame(|frame| {
                        *frame == Frame::Turn(TurnFrame::KnockedOutNewActive { player })
                    })
                };
                let frames: Vec<Frame> = order
                    .into_iter()
                    .filter(|&player| state.zones(player).active().is_none() && !pending(player))
                    .map(|player| Frame::Turn(TurnFrame::KnockedOutNewActive { player }))
                    .collect();
                state.push_frames(frames.into_iter());
            }
            KnockOutFrame::Check => check(state)?,
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        let KnockOutFrame::TakePrizes {
            player,
            count,
            taken,
        } = self
        else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        let Choice::PrizeSlot(slot) = choice else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        let card = *state
            .zones(player)
            .prizes()
            .get(usize::from(slot))
            .ok_or(InternalError::UnexpectedChoice(choice))?;
        // 手札に入るので持ち主が知る。知識は move_card が更新する。
        state.move_card(
            card,
            Location::new(player, Zone::Prizes),
            Location::new(player, Zone::Hand),
        )?;
        // 判断はとった枚数が count に届く前にだけ出すので、あふれない。
        state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
            player,
            count,
            taken: taken.saturating_add(1),
        }));
        Ok(())
    }

    /// 盤面と食い違っていないか。とった枚数がとる枚数を超えず、残りをとれるだけのサイドがある。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        match *self {
            KnockOutFrame::TakePrizes {
                player,
                count,
                taken,
            } => taken <= count && usize::from(count - taken) <= state.zones(player).prizes().len(),
            KnockOutFrame::Judge | KnockOutFrame::Check => true,
        }
    }
}

/// サイドの位置。裏向きなのでカードではなく位置で選び、位置はまとめない
/// （docs/design-decisions.md 2.2、5 章）。
fn prize_slots(state: &GameState, player: PlayerId) -> Vec<Choice> {
    (0..state.zones(player).prizes().len())
        .filter_map(|i| u8::try_from(i).ok())
        .map(Choice::PrizeSlot)
        .collect()
}

#[cfg(test)]
mod tests;
