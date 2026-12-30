//! 番の終わりとポケモンチェック（上級ガイド p.14、62、docs/design-effects.md 7.1）。
//!
//! 番を終えると、番の終わりの効果を行い、期限が「この番」までの効果を消してから、
//! ポケモンチェックを行う。ポケモンチェックで働く効果は、次の番を行うプレイヤーが、特殊状態の
//! 確認の前と後のどちらで行うかと、その順番を選ぶ。特殊状態は、どく、やけど、ねむり、マヒの順に、
//! 番を行ったプレイヤー、相手の順で確かめる。最後にきぜつを確かめる。

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::attachment;
use crate::catalog::CounterCondition;
use crate::condition::SpecialCondition;
use crate::decision::{Choice, DecisionKind, InternalError, PendingDecision, Picks};
use crate::derived::PokemonDerived;
use crate::event::Event;
use crate::ids::{CardIdx, PlayerId};
use crate::knockout::{self, KnockOutFrame};
use crate::rng::CoinFace;
use crate::stack::{Frame, Progress};
use crate::state::GameState;
use crate::trigger::{self, TriggerEvent, TriggerFrame, TriggerTiming};
use crate::turn::{TurnFrame, TurnInfo};

/// 番の終わりとポケモンチェックのフレーム。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CheckupFrame {
    stage: CheckupStage,
    /// ポケモンチェックで働く効果のうち、まだ行っていないもの。
    remaining: Option<TriggerFrame>,
    /// 特殊状態のコインの結果を待っているプレイヤー。先に確かめるプレイヤーと、やけどのダメカンは
    /// 済んでいる。
    #[serde(default)]
    flipping: Option<PlayerId>,
    /// `flipping` のプレイヤーのねむりで、もう投げたコイン。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    landed: Vec<CoinFace>,
}

/// 番の終わりとポケモンチェックの段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum CheckupStage {
    /// 番の終わりの効果。順番は番を行っているプレイヤーが決める。ポケモンチェックには含まない（p.62）。
    EndOfTurnEffects,
    /// 「自分の番の終わりにトラッシュする」エネルギーのトラッシュ。ほかの効果との順番は公式の資料に無く、
    /// C++ 版と同じく、番の終わりの効果のあとに、まとめて行う。
    DiscardEnergy,
    /// 番の終わりの効果を終えたあと。期限が「この番」までの効果を消し、ポケモンチェックで働く効果を照合する。
    Start,
    /// 特殊状態の確認の前に行う効果。
    EffectsBefore,
    /// 特殊状態の確認。
    Conditions(ConditionStep),
    /// 特殊状態の確認のあとに行う効果。
    EffectsAfter,
    /// きぜつの確認。
    KnockOut,
}

/// 特殊状態を確かめる順（p.14）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum ConditionStep {
    Poison,
    Burn,
    Sleep,
    Paralysis,
}

impl ConditionStep {
    fn next(self) -> Option<Self> {
        match self {
            ConditionStep::Poison => Some(ConditionStep::Burn),
            ConditionStep::Burn => Some(ConditionStep::Sleep),
            ConditionStep::Sleep => Some(ConditionStep::Paralysis),
            ConditionStep::Paralysis => None,
        }
    }
}

impl CheckupFrame {
    /// 番の終わりの効果から始める。
    pub(crate) fn new() -> Self {
        Self {
            stage: CheckupStage::EndOfTurnEffects,
            remaining: None,
            flipping: None,
            landed: Vec::new(),
        }
    }

    /// 特殊状態の確認の前に行う効果を選ぶ判断。行う効果が残っていれば、1 つだけでも出す。
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        let remaining = self.remaining.as_ref()?;
        if self.stage != CheckupStage::EffectsBefore {
            return None;
        }
        let orderer = TriggerTiming::Checkup.orderer(state.turn()?);
        let choices = remaining
            .sources()
            .into_iter()
            .map(Choice::Card)
            .chain(std::iter::once(Choice::Done))
            .collect();
        PendingDecision::new(orderer, DecisionKind::CheckupBefore, choices, Picks::ONE)
    }

    pub(crate) fn run(mut self, state: &mut GameState) -> Result<Progress, InternalError> {
        let turn = state.turn().ok_or(InternalError::NotInTurn)?;
        loop {
            match self.stage {
                CheckupStage::EndOfTurnEffects => {
                    self.stage = CheckupStage::DiscardEnergy;
                    if let Some(frame) = trigger::take_matches(state, TriggerTiming::EndOfTurn) {
                        // 番の終わりの効果できぜつしたら、ポケモンチェックの前に処理する（p.12）。
                        state.push_frame(Frame::Checkup(self));
                        // バトル場に出したポケモンの特性は、まだ番の中なので使える（公式 Q&A のテツノブジンex）。
                        state.push_frame(Frame::Turn(TurnFrame::DeclaredAbilities));
                        state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
                        state.push_frame(Frame::Trigger(frame));
                        return Ok(Progress::Running);
                    }
                }
                CheckupStage::DiscardEnergy => {
                    self.stage = CheckupStage::Start;
                    if attachment::discard_at_end_of_turn(state, turn.player())? {
                        state.push_frame(Frame::Checkup(self));
                        state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
                        return Ok(Progress::Running);
                    }
                }
                // もう 1 回番を行うなら、間のポケモンチェックは無い（公式 Q&A のチャーレムV「ヨガループ」）。
                CheckupStage::Start if turn.has_extra_turn() => return Ok(Progress::Running),
                CheckupStage::Start => {
                    // 期限が「この番」までの効果は、番の終わりで消え、ポケモンチェックでは働かない
                    // （上級ガイド p.51、62）。
                    state.end_effects(turn.number_nonzero());
                    // ここから先で解決する効果は、ポケモンチェックの中で働く効果を使う。
                    let mut checkup = turn;
                    checkup.begin_checkup();
                    state.set_turn(checkup);
                    self.remaining = trigger::take_matches(state, TriggerTiming::Checkup);
                    self.stage = CheckupStage::EffectsBefore;
                    if self.remaining.is_some() {
                        state.push_frame(Frame::Checkup(self));
                        return Ok(Progress::Running);
                    }
                }
                // 残りがあれば判断を出すので、ここに来るのは残りが無いとき。
                CheckupStage::EffectsBefore => {
                    self.stage = CheckupStage::Conditions(ConditionStep::Poison);
                }
                CheckupStage::Conditions(step) => {
                    self.flipping =
                        check_conditions(state, turn, step, self.flipping, &mut self.landed)?;
                    if self.flipping.is_some() {
                        state.push_frame(Frame::Checkup(self));
                        return Ok(Progress::Flipping);
                    }
                    self.stage = match step.next() {
                        Some(next) => CheckupStage::Conditions(next),
                        None => CheckupStage::EffectsAfter,
                    };
                }
                CheckupStage::EffectsAfter => {
                    self.stage = CheckupStage::KnockOut;
                    let remaining = self.remaining.take();
                    if let Some(rest) = trigger::add_checkup_events(state, remaining) {
                        state.push_frame(Frame::Checkup(self));
                        state.push_frame(Frame::Trigger(rest));
                        return Ok(Progress::Running);
                    }
                }
                // ポケモンチェックの中でのせたダメカンによるきぜつは、最後にまとめて確かめる（p.12）。
                CheckupStage::KnockOut => {
                    knockout::check(state)?;
                    return Ok(Progress::Running);
                }
            }
        }
    }

    pub(crate) fn answer(
        mut self,
        state: &mut GameState,
        choice: Choice,
    ) -> Result<(), InternalError> {
        let unexpected = InternalError::UnexpectedChoice(choice);
        if self.stage != CheckupStage::EffectsBefore {
            return Err(unexpected);
        }
        match choice {
            Choice::Card(card) => {
                let remaining = self.remaining.take().ok_or(unexpected)?;
                let (effect, rest) = remaining.take(state, card)?;
                self.remaining = rest;
                state.push_frame(Frame::Checkup(self));
                state.push_frame(Frame::Effect(effect));
            }
            Choice::Done => {
                self.stage = CheckupStage::Conditions(ConditionStep::Poison);
                state.push_frame(Frame::Checkup(self));
            }
            Choice::GoFirst
            | Choice::GoSecond
            | Choice::Count(_)
            | Choice::PrizeSlot(_)
            | Choice::PlayBasic { .. }
            | Choice::Evolve { .. }
            | Choice::Attach { .. }
            | Choice::AttachTool { .. }
            | Choice::Play { .. }
            | Choice::PlayTogether { .. }
            | Choice::PlayTurned { .. }
            | Choice::Retreat
            | Choice::Attack { .. }
            | Choice::AttackOf { .. }
            | Choice::BenchAttack { .. }
            | Choice::UseAbility { .. }
            | Choice::UseStadium
            | Choice::DiscardFossil { .. }
            | Choice::EndTurn
            | Choice::Yes
            | Choice::No
            | Choice::Option(_)
            | Choice::Number(_)
            | Choice::UseInDiscard { .. }
            | Choice::OtherNumber
            | Choice::HandSign(_) => return Err(unexpected),
        }
        Ok(())
    }

    /// 残りの効果の、出どころのカード。両者が見ている。
    pub(crate) fn sources(&self) -> Vec<CardIdx> {
        let remaining = self.remaining.as_ref();
        remaining.map(TriggerFrame::sources).unwrap_or_default()
    }

    /// 盤面と食い違っていないか。残りの効果があれば、その出どころがアリーナにある。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        state.turn().is_some()
            && (self.landed.is_empty() || self.flipping.is_some())
            && self
                .remaining
                .as_ref()
                .is_none_or(|remaining| remaining.is_consistent(state))
    }
}

/// 両者のバトルポケモンの特殊状態のうち `step` のものを確かめる。コインは番を行ったプレイヤーの
/// ポケモンから投げる（ガイドに記述なし、docs/design-effects.md 7.1）。
///
/// コインの結果を待つなら、そのプレイヤーを返す。続きは、それを `resumed` に渡して呼ぶ。`landed` は、ねむりで
/// もう投げたコイン。
fn check_conditions(
    state: &mut GameState,
    turn: TurnInfo,
    step: ConditionStep,
    resumed: Option<PlayerId>,
    landed: &mut Vec<CoinFace>,
) -> Result<Option<PlayerId>, InternalError> {
    let first = turn.player();
    for player in [first, first.opponent()] {
        if player == first && resumed == Some(first.opponent()) {
            continue;
        }
        let Some(active) = state.zones(player).active() else {
            continue;
        };
        let card = active.card();
        let conditions = *active.conditions();
        match step {
            ConditionStep::Poison => {
                if conditions.has(SpecialCondition::Poisoned) {
                    place_counters(state, card, CounterCondition::Poisoned)?;
                }
            }
            // ダメカンをのせてから、コインを投げる（あそびかた「特殊状態」）。
            ConditionStep::Burn => {
                if conditions.has(SpecialCondition::Burned) {
                    if resumed != Some(player) {
                        place_counters(state, card, CounterCondition::Burned)?;
                    }
                    if !flip_to_recover(state, card, SpecialCondition::Burned) {
                        return Ok(Some(player));
                    }
                }
            }
            ConditionStep::Sleep => {
                if conditions.has(SpecialCondition::Asleep) {
                    let values = state.derived().pokemon(card);
                    let by_effect = values.and_then(PokemonDerived::sleep_coins);
                    let coins = by_effect.or(conditions.sleep_coins()).unwrap_or(1);
                    if !flip_to_wake(state, card, coins, landed) {
                        return Ok(Some(player));
                    }
                }
            }
            // マヒとして持ち主の番を 1 回すごしたら回復する。持ち主の番にマヒになったなら、
            // その番のあとでは回復しない（あそびかた「特殊状態」）。
            ConditionStep::Paralysis => {
                let spent = conditions
                    .paralyzed_since()
                    .is_some_and(|since| owner_spent_turn(turn, player, since));
                if spent {
                    state.recover_condition(card, SpecialCondition::Paralyzed);
                }
            }
        }
    }
    Ok(None)
}

/// 終えた番 `turn` が `player` の番で、マヒを受けた番 `since` より後か。
fn owner_spent_turn(turn: TurnInfo, player: PlayerId, since: NonZeroU32) -> bool {
    turn.player() == player && turn.number_nonzero() > since
}

/// `card` のバトルポケモンに、`condition` でのせるダメカンをのせる。
fn place_counters(
    state: &mut GameState,
    card: CardIdx,
    condition: CounterCondition,
) -> Result<(), InternalError> {
    let inflicted = state
        .find_pokemon(card)
        .and_then(|at| state.zones(at.player).active())
        .and_then(|active| active.conditions().inflicted_counters(condition));
    let Some(values) = state.derived().pokemon(card) else {
        return Ok(());
    };
    let counters = values.condition_counters(condition, inflicted);
    state.put_damage_counters(card, counters, None)?;
    Ok(())
}

/// 持ち主がコインを投げ、オモテなら `condition` から回復する。コインの結果を待つなら `false`。
fn flip_to_recover(state: &mut GameState, card: CardIdx, condition: SpecialCondition) -> bool {
    let Some(face) = flip(state, card, condition) else {
        return false;
    };
    if face == CoinFace::Heads {
        recover_by_coin(state, card, condition);
    }
    true
}

/// 持ち主がコインを `coins` 回投げ、すべてオモテならねむりから回復する。途中でウラが出ても、残りを投げる。
/// 投げたコインは `landed` に足す。コインの結果を待つなら `false`。
fn flip_to_wake(
    state: &mut GameState,
    card: CardIdx,
    coins: u8,
    landed: &mut Vec<CoinFace>,
) -> bool {
    while landed.len() < usize::from(coins) {
        let Some(face) = flip(state, card, SpecialCondition::Asleep) else {
            return false;
        };
        landed.push(face);
    }
    if landed.drain(..).all(|face| face == CoinFace::Heads) {
        recover_by_coin(state, card, SpecialCondition::Asleep);
    } else if let Some(pokemon) = state.pokemon_id(card) {
        state.push_trigger_event(TriggerEvent::StayedAsleep { pokemon });
    }
    true
}

/// コインのオモテで `condition` から回復する。オモテでも回復しない効果を受けていれば、そのまま。
fn recover_by_coin(state: &mut GameState, card: CardIdx, condition: SpecialCondition) {
    let keeps = (state.derived().pokemon(card))
        .is_some_and(|values| values.keeps_condition_on_heads(condition));
    if !keeps {
        state.recover_condition(card, condition);
    }
}

/// `condition` の回復を確かめるコインを 1 回投げる。結果を待つなら `None`。
fn flip(state: &mut GameState, card: CardIdx, condition: SpecialCondition) -> Option<CoinFace> {
    let face = state.flip_coin_of(card)?;
    if let Some(pokemon) = state.pokemon_ref(card) {
        state.emit(Event::ConditionCoinFlipped {
            pokemon,
            condition,
            face,
        });
    }
    Some(face)
}

#[cfg(test)]
mod tests;
