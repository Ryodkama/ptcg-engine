//! きぜつの処理（上級ガイド p.12「D きぜつ」、docs/design-effects.md 5 章、7.2）。
//!
//! 残り HP がなくなったポケモンについて、きぜつしたときの効果を行い、付いているカードごと
//! トラッシュし、サイドをとり、勝敗を判定し、空いたバトル場に次のバトルポケモンを出させるところまでを
//! 持つ。確かめる時点は呼ぶ側が決める（ワザの最後、効果を解決したあと、場のポケモンが変わる行動のあと）。
//!
//! 置き換える効果のうち、きぜつしてトラッシュするとき、とられるサイドの枚数、ワザのダメージで
//! きぜつするときの 3 つの差し込み口もここに置く。

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::applied::Phase;
use crate::attachment;
use crate::card::CardInstance;
use crate::config::RuleSet;
use crate::damage::DamageCounters;
use crate::decision::{
    AbortReason, Choice, DecisionKind, InternalError, Outcome, PendingDecision, Picks,
};
use crate::derived::{Derived, PokemonDerived};
use crate::event::Event;
use crate::history::KnockOutRecord;
use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::stack::{Frame, Progress};
use crate::state::{GameState, ZoneError};
use crate::trigger::{self, TriggerEvent, TriggerTiming};
use crate::turn::TurnFrame;
use crate::victory::conclude;
use crate::zones::{FieldPokemon, Location, Zone};

/// きぜつの処理の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum KnockOutFrame {
    /// 3. 2. の効果のあと、きぜつしたポケモンを同時にトラッシュし、とられるサイドの枚数を決める。
    Trash {
        /// きぜつしたポケモン。
        knocked_out: Vec<KnockedOut>,
        /// ここまでにトラッシュしたポケモンのぶん、プレイヤー 0 と 1 がとるサイドの枚数。
        owed: Owed,
    },
    /// 4. `player` が、相手のきぜつしたポケモンのぶんのサイドを 1 枚ずつ位置で選び、手札に加える。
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
    /// 勝敗を判定し、決まらなければ 5. 空のバトル場に次のバトルポケモンを出させる。
    Judge,
    /// 残り HP がなくなったポケモンがいれば、きぜつの処理を始める（上級ガイド p.12 の 1.）。
    /// ワザやポケモンチェックのほかで、効果を解決したあとに積む。
    Check,
}

/// ワザのダメージを受けてきぜつしたことの記録。ダメージを受けた時点で決まる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackKnockOut {
    /// ワザを使ったプレイヤー。
    pub(crate) user: PlayerId,
    /// バトル場で受けたか。
    pub(crate) in_active: bool,
    /// ワザを使ったポケモンの効果で、多くとるサイドの枚数。
    pub(crate) more_prizes: u8,
}

/// きぜつしたポケモン 1 匹。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct KnockedOut {
    pokemon: PokemonId,
    /// 相手がとるサイドの枚数。きぜつしたときに決まるので、きぜつしたときの効果でどうぐやエネルギーが
    /// 動いても変わらない。
    prizes: u8,
    /// トラッシュせず、手札にもどすか。`prizes` と同じく、きぜつしたときに決まる。
    to_hand: bool,
}

/// 残り HP がなくなったポケモンがいれば、きぜつの処理を始める（上級ガイド p.12 の 1.〜2.）。
/// ワザのダメージによるきぜつは [`check_after_attack`] で始める。
pub(crate) fn check(state: &mut GameState) -> Result<(), InternalError> {
    begin(state, &[], None)
}

/// ワザの最後のきぜつの確認。`damaged` は、このワザのダメージをのせて残り HP がなくなった
/// ポケモンで、ワザのダメージを受けてきぜつしたとする。
pub(crate) fn check_after_attack(
    state: &mut GameState,
    damaged: &[(PokemonId, AttackKnockOut)],
) -> Result<(), InternalError> {
    begin(state, damaged, None)
}

/// きぜつしたポケモンを見つけ、きぜつしたときの効果とトラッシュの段を積む。
/// `owed` は、続けてきぜつしたときの、それまでにとることになったサイドの枚数。
fn begin(
    state: &mut GameState,
    damaged: &[(PokemonId, AttackKnockOut)],
    owed: Option<Owed>,
) -> Result<(), InternalError> {
    let turn = state.turn().ok_or(InternalError::NotInTurn)?;
    // 継続効果の出どころが変わりうる区切りなので、特性どうしの無効化もここで見る。
    state.report_mutual_negation();
    // 付いている先につけられないエネルギーは、場の状態として、きぜつと同じ時点で確かめる。
    attachment::discard_unattachable_energy(state)?;
    recover_immune(state);
    let order = next_turn_order(state)?;
    let batch = knocked_out_now(state, order)?;
    if batch.is_empty() {
        return finish(state, owed);
    }
    // 同時のきぜつは、どれも同じ場の様子で決める。
    let derived = Arc::clone(state.derived());
    // きぜつは同時なので、きぜつの出来事をすべて出してから、効果とトラッシュへの移動を行う。
    let mut knocked_out = Vec::with_capacity(batch.len());
    for (owner, card) in batch {
        let location = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
        let pokemon = state.pokemon_id(card).ok_or(ZoneError::NotInPlay(card))?;
        if let Some(pokemon) = state.pokemon_ref(card) {
            state.emit(Event::KnockedOut { pokemon, location });
        }
        let attack = damaged
            .iter()
            .find_map(|&(damaged, attack)| (damaged == pokemon).then_some(attack));
        // ポケモンチェックはどちらの番にも含まないので、「前の番にきぜつしていた」に数えない（#142）。
        if turn.phase() == Phase::Turn {
            let types = derived.pokemon(card).map(|p| p.types().to_vec());
            let history = state.history_mut();
            history.record_knock_out(Some(turn), owner);
            history.record_knocked_out_pokemon(KnockOutRecord {
                turn: turn.number_nonzero(),
                owner,
                card,
                types: types.unwrap_or_default(),
                attack,
            });
        }
        state.push_trigger_event(TriggerEvent::KnockedOut {
            pokemon,
            owner,
            attack,
        });
        let id = state
            .card(card)
            .map(CardInstance::id)
            .ok_or(ZoneError::UnknownCard(card))?;
        let printed = state
            .catalog()
            .pokemon(id)
            .ok_or(InternalError::NoPokemonStats(id))?
            .prizes
            .0;
        let values = derived.pokemon(card);
        let prizes = values.map_or(printed, |p| p.prizes_taken(printed, attack, owner));
        let once = values.map(|p| p.prizes_taken_once(attack, owner));
        let prizes = change_once(state, owner, once.unwrap_or_default(), prizes);
        knocked_out.push(KnockedOut {
            pokemon,
            prizes,
            to_hand: values.is_some_and(|p| p.knocked_out_to_hand(attack, owner)),
        });
    }
    state.push_frame(Frame::KnockOut(KnockOutFrame::Trash {
        knocked_out,
        owed: owed.unwrap_or_default(),
    }));
    // 2. きぜつしたときの効果は、トラッシュの直前に行う。順番は番を行っているプレイヤーが
    // 決める（上級ガイド p.12、52）。
    trigger::queue(state, TriggerTiming::OnKnockOut);
    Ok(())
}

/// 「受けている特殊状態は、すべて回復する」効果を受けているバトルポケモンの、その特殊状態を回復する。
fn recover_immune(state: &mut GameState) {
    let mut recovered = Vec::new();
    for player in PlayerId::ALL {
        let Some(active) = state.zones(player).active() else {
            continue;
        };
        if active.conditions().is_empty() {
            continue;
        }
        let Some(derived) = state.derived().pokemon(active.card()) else {
            continue;
        };
        let conditions = active.conditions().iter();
        let recovers = conditions.filter(|&condition| derived.recovers_from(condition));
        recovered.extend(recovers.map(|condition| (active.card(), condition)));
    }
    for (card, condition) in recovered {
        state.recover_condition(card, condition);
    }
}

/// サイドをとる段と勝敗の判定の段を積む。`owed` が `None` ならきぜつしたポケモンはいない。
fn finish(state: &mut GameState, owed: Option<Owed>) -> Result<(), InternalError> {
    let Some(owed) = owed else {
        // 効果でバトルポケモンが場を離れたときも、勝敗を判定し、空いたバトル場を埋める。
        if PlayerId::ALL
            .into_iter()
            .any(|player| state.zones(player).active().is_none())
        {
            state.push_frames(std::iter::once(Frame::KnockOut(KnockOutFrame::Judge)));
        }
        return Ok(());
    };
    let mut frames = Vec::with_capacity(3);
    for player in prize_order(state)? {
        let remaining = u8::try_from(state.zones(player).prizes().len()).unwrap_or(u8::MAX);
        // サイドの残りより多くはとれない。
        let count = owed.get(player).min(remaining);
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

/// 空のバトル場に、ベンチから次のバトルポケモンを出させる。両者とも空なら、次の番を行うプレイヤーから
/// 出す（上級ガイド p.12 の 4.）。ベンチも空のプレイヤーは出さず、勝敗の判定に任せる。
pub(crate) fn fill_empty_active(state: &mut GameState) -> Result<(), InternalError> {
    let order = next_turn_order(state)?;
    // 続けてきぜつしたときは、まだ選んでいない側の判断が残っているので、重ねて積まない。
    let pending = |player: PlayerId| {
        state.has_frame(|frame| *frame == Frame::Turn(TurnFrame::KnockedOutNewActive { player }))
    };
    let frames: Vec<Frame> = order
        .into_iter()
        .filter(|&player| {
            let zones = state.zones(player);
            zones.active().is_none() && !zones.bench().is_empty() && !pending(player)
        })
        .map(|player| Frame::Turn(TurnFrame::KnockedOutNewActive { player }))
        .collect();
    state.push_frames(frames.into_iter());
    Ok(())
}

/// 残り HP がなくなった場のポケモンがいるか。
pub(crate) fn any_knocked_out(state: &GameState) -> Result<bool, InternalError> {
    let order = next_turn_order(state)?;
    Ok(!knocked_out_now(state, order)?.is_empty())
}

/// 3. きぜつしたポケモンを同時にトラッシュし、相手がとるサイドの枚数を `owed` に足す。
///
/// とられる枚数と置き換える効果は、きぜつしたときに決めてある。2. の効果で場を離れたポケモンは、
/// トラッシュせず、サイドもとられない（ガイドに記述なし）。
fn trash(
    state: &mut GameState,
    knocked_out: &[KnockedOut],
    owed: &mut Owed,
) -> Result<(), InternalError> {
    let mut moves = Vec::with_capacity(knocked_out.len());
    for ko in knocked_out {
        let Some(card) = field_card(state, ko.pokemon) else {
            continue;
        };
        // 持ち主は保存した値ではなくカードから引く。
        let owner = state
            .card(card)
            .ok_or(ZoneError::UnknownCard(card))?
            .owner();
        owed.add(owner.opponent(), ko.prizes);
        moves.push((owner, card, ko.to_hand));
    }
    for (owner, card, to_hand) in moves {
        let from = state.find_pokemon(card).ok_or(ZoneError::NotInPlay(card))?;
        if to_hand {
            // ポケモン以外のカードはトラッシュし、ポケモンのカードを手札にもどす。
            let (energies, tools) = state
                .zones(from.player)
                .find_pokemon(card)
                .map(|(_, pokemon)| (pokemon.energies().to_vec(), pokemon.tools().to_vec()))
                .unwrap_or_default();
            for energy in energies {
                state.discard_energy(energy)?;
            }
            for tool in tools {
                state.discard_tool(card, tool)?;
            }
            state.move_card(card, from, Location::new(owner, Zone::Hand))?;
        } else {
            state.move_card(card, from, Location::new(owner, Zone::Discard))?;
        }
    }
    Ok(())
}

/// `owner` のポケモンのきぜつに、対戦中に 1 回だけ働く `effects`（効果を持つカードと、増減する枚数）を使い、
/// とられるサイドの枚数 `prizes` を変える。もう 0 枚でも、働いたことになる（公式 Q&A のメガゲンガーex
/// 「かげかくし」とレガシーエネルギー）。
fn change_once(
    state: &mut GameState,
    owner: PlayerId,
    effects: Vec<(CardIdx, i8)>,
    mut prizes: u8,
) -> u8 {
    for (card, amount) in effects {
        let Some(id) = state.card(card).map(CardInstance::id) else {
            continue;
        };
        let name = state.catalog().name_id(id);
        let used = state.history().once_per_game(owner).iter();
        if used
            .copied()
            .any(|used| state.catalog().name_id(used) == name)
        {
            continue;
        }
        state.history_mut().record_once_per_game(owner, id);
        prizes = prizes.saturating_add_signed(amount);
    }
    prizes
}

/// ワザのダメージで場のポケモン `target`（いちばん上のカード）にのせるダメカンの数。
/// 「きぜつせず、残り HP が 10 で残る」効果を受けていれば、残り HP が 10 になるところまでに減らす
/// （docs/design-effects.md 5 章）。`derived` は、ダメカンをのせる前の派生値。
///
/// 同じ効果が 2 つ以上働いても結果は同じなので、順番は決めない。
pub(crate) fn attack_damage_counters(
    state: &GameState,
    derived: &Derived,
    target: CardIdx,
    counters: DamageCounters,
) -> Result<DamageCounters, InternalError> {
    let user = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let location = state
        .find_pokemon(target)
        .ok_or(ZoneError::NotInPlay(target))?;
    let current = state
        .zones(location.player)
        .find_pokemon(target)
        .ok_or(ZoneError::NotInPlay(target))?
        .1
        .damage_counters();
    let Some(pokemon) = derived.pokemon(target) else {
        return Ok(counters);
    };
    let Some(max_hp) = pokemon.max_hp() else {
        return Ok(counters);
    };
    let full_hp = current == DamageCounters::default();
    if !current.saturating_add(counters).knocks_out(max_hp)
        || !pokemon.survives_attack(user, location.player, full_hp)
    {
        return Ok(counters);
    }
    // 残り HP が 10 になる数。最大 HP が 10 以下なら、のせない。
    let limit = DamageCounters(max_hp.0 / 10).0.saturating_sub(1);
    Ok(DamageCounters(
        limit.saturating_sub(current.0).min(counters.0),
    ))
}

/// 番号が `pokemon` の場のポケモンの、いちばん上のカード。
fn field_card(state: &GameState, pokemon: PokemonId) -> Option<CardIdx> {
    PlayerId::ALL.into_iter().find_map(|player| {
        state
            .zones(player)
            .field()
            .find(|on_field| on_field.id() == pokemon)
            .map(FieldPokemon::card)
    })
}

/// プレイヤーごとの、とることになったサイドの枚数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Owed {
    p0: u8,
    p1: u8,
}

impl Owed {
    fn get(self, player: PlayerId) -> u8 {
        match player {
            PlayerId::P0 => self.p0,
            PlayerId::P1 => self.p1,
        }
    }

    fn add(&mut self, player: PlayerId, count: u8) {
        let owed = match player {
            PlayerId::P0 => &mut self.p0,
            PlayerId::P1 => &mut self.p1,
        };
        *owed = owed.saturating_add(count);
    }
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

/// 同時にきぜつしたときに、サイドをとるプレイヤーの順。
///
/// 公式では、次の番を行うプレイヤー、相手の順にとる（docs/design-decisions.md 11.2 の 4.）。
/// 互換モードでは、C++ 版と同じく、どちらの番でも後攻、先攻の順にとる（docs/design.md 7 章
/// 「同時のきぜつのサイド」）。
fn prize_order(state: &GameState) -> Result<[PlayerId; 2], InternalError> {
    match state.config().rules {
        RuleSet::Official => next_turn_order(state),
        RuleSet::CabtCompatible => {
            let second = state
                .turn()
                .ok_or(InternalError::NotInTurn)?
                .first_player()
                .opponent();
            Ok([second, second.opponent()])
        }
    }
}

/// 残り HP がなくなったか、効果できぜつさせられた場のポケモンの、持ち主といちばん上のカード。
/// `order` のプレイヤーの順に、バトル場、ベンチの順で並べる。
fn knocked_out_now(
    state: &GameState,
    order: [PlayerId; 2],
) -> Result<Vec<(PlayerId, CardIdx)>, InternalError> {
    let mut knocked_out = Vec::new();
    let derived = state.derived();
    // 最大 HP は継続効果を反映した値で比べる。効果で 0 になれば、ダメカンが無くてもきぜつする。
    for player in order {
        for pokemon in state.zones(player).field() {
            let card = pokemon.card();
            if pokemon.is_knocked_out_by_effect() {
                knocked_out.push((player, card));
                continue;
            }
            let Some(max_hp) = derived.pokemon(card).and_then(PokemonDerived::max_hp) else {
                // 定義が無ければ最大 HP が分からない。ダメカンが無ければきぜつしていないとみなし、
                // ワザの定義を持たない場面（進化だけのテストなど）でも確かめられるようにする。
                if pokemon.damage_counters() == DamageCounters::default() {
                    continue;
                }
                let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
                return Err(InternalError::NoPokemonStats(id));
            };
            if pokemon.damage_counters().knocks_out(max_hp) {
                knocked_out.push((player, card));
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
            KnockOutFrame::Trash { .. } | KnockOutFrame::Judge | KnockOutFrame::Check => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self {
            KnockOutFrame::Trash {
                knocked_out,
                mut owed,
            } => {
                trash(state, &knocked_out, &mut owed)?;
                // 最大 HP を増やす特性の持ち主がトラッシュされたり、2. の効果でダメカンがのったりして、
                // ほかのポケモンの残り HP がなくなることがある。それもきぜつの処理をし、サイドと勝敗は
                // まとめて扱う（ガイドに記述なし）。
                begin(state, &[], Some(owed))?;
            }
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
                fill_empty_active(state)?;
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
            // 2. の効果で場を離れたポケモンは一覧に残るので、場にいるかは見ない。
            KnockOutFrame::Trash {
                ref knocked_out, ..
            } => {
                !knocked_out.is_empty()
                    && knocked_out.iter().enumerate().all(|(i, ko)| {
                        knocked_out
                            .get(..i)
                            .is_some_and(|before| before.iter().all(|b| b.pokemon != ko.pokemon))
                    })
            }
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
