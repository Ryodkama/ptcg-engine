//! 照合して働くことになった効果を、1 つずつ行うフレーム。

use serde::{Deserialize, Serialize};

use crate::applied::Origin;
use crate::catalog::{CardKind, TrainerKind};
use crate::config::RuleSet;
use crate::decision::{Choice, DecisionKind, InternalError, PendingDecision, Picks};
use crate::effect::{Advance, Effect, EffectFrame};
use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::stack::{Frame, Progress};
use crate::state::GameState;

use super::declared::{attached_choices, use_declared};
use super::{Pending, TriggerTiming};

/// 同じ時期に働く効果を、順番を決める人が選んだ順に 1 つずつ行うフレーム。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TriggerFrame {
    timing: TriggerTiming,
    /// まだ行っていない効果。空にはしない。
    pending: Vec<Pending>,
}

impl TriggerFrame {
    /// まだ行っていない効果。
    pub(crate) fn effects(&self) -> impl Iterator<Item = &Effect> {
        self.pending.iter().map(|pending| &pending.effect)
    }

    pub(super) fn new(timing: TriggerTiming, pending: Vec<Pending>) -> Self {
        Self { timing, pending }
    }

    /// `more` を、残りの最後に足す。
    pub(super) fn with_more(mut self, more: Vec<Pending>) -> Self {
        self.pending.extend(more);
        self
    }

    /// 残りから次に行うものを選ぶ判断。出どころのカードで選び、同じカードからの効果は
    /// 1 つの選択肢にまとめて定義の順に行う（ガイドに記述なし）。選べるものが 1 つなら `None`。
    ///
    /// エネルギーをつけたあとなら、それで使える特性も並べる（公式 Q&A のポポッコ「ソーラーしんか」とジェットエネルギー）。
    /// 効果をすべて行ったあとの特性は、番の中の行動として選ぶ。
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        let mut sources = self.sources();
        sources.retain(|&card| !has_left_as_stadium(state, card));
        let orderer =
            (self.sole_holders_owner(state)).or_else(|| super::orderer(state, self.timing))?;
        let abilities = if self.timing == TriggerTiming::OnAttachEnergy && !sources.is_empty() {
            attached_choices(state, orderer)
        } else {
            Vec::new()
        };
        if sources.len() + abilities.len() < 2 {
            return None;
        }
        let kind = DecisionKind::TriggerOrder {
            timing: self.timing,
        };
        let choices = sources.into_iter().map(Choice::Card);
        let choices = choices.chain(abilities).collect();
        PendingDecision::new(orderer, kind, choices, Picks::ONE)
    }

    /// 番の終わりの効果が、どれも片方のプレイヤーのポケモンのものなら、そのプレイヤーが順番を決める（公式 Q&A の
    /// ヨワシ「ちりぢり」とジャイアントボム、おはなのかんむり、オボンのみ）。
    fn sole_holders_owner(&self, state: &GameState) -> Option<PlayerId> {
        if self.timing != TriggerTiming::EndOfTurn || state.config().rules != RuleSet::Official {
            return None;
        }
        let owner = |pending: &Pending| holders_owner(state, pending.holder?);
        let mut owners = self.pending.iter().map(owner);
        let first = owners.next()??;
        owners.all(|owner| owner == Some(first)).then_some(first)
    }

    /// 番の終わりに働くどうぐ `card` が、つけているポケモンごと場を離れたか。離れていれば、もう
    /// 「ポケモンについているこのカード」ではないので、働くことになっていた効果も行わない。
    fn has_left_with_holder(&self, state: &GameState, card: CardIdx) -> bool {
        let mut pending = self.pending.iter();
        self.timing == TriggerTiming::EndOfTurn
            && state.config().rules == RuleSet::Official
            && (pending.find(|pending| pending.origin == Origin::Tool(card)))
                .and_then(|pending| pending.holder)
                .is_some_and(|holder| holders_owner(state, holder).is_none())
    }

    /// 選ぶものが 1 つだけなので、それを行う。
    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        if let Some(card) = self.sources().first().copied() {
            self.start(state, card)?;
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        if let Choice::UseAbility { pokemon, ability } = choice {
            state.push_frame(Frame::Trigger(self));
            return use_declared(state, pokemon, ability);
        }
        let Choice::Card(card) = choice else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        self.start(state, card)
    }

    /// 出どころが `card` の最初の効果を始める。残りがあれば、その効果のあとにもどってくる。
    fn start(self, state: &mut GameState, card: CardIdx) -> Result<(), InternalError> {
        let gone = has_left_as_stadium(state, card) || self.has_left_with_holder(state, card);
        let (effect, rest) = self.take(state, card)?;
        if let Some(rest) = rest {
            state.push_frame(Frame::Trigger(rest));
        }
        if !gone {
            state.push_frame(Frame::Effect(effect));
        }
        Ok(())
    }

    /// 残りの効果を、並びの順にすべて行う。スタックには積まない。選択やコインで止まれば `false`。
    pub(super) fn finish(self, state: &mut GameState) -> Result<bool, InternalError> {
        let mut remaining = Some(self);
        while let Some(frame) = remaining {
            let Some(card) = frame.sources().first().copied() else {
                break;
            };
            let (mut effect, rest) = frame.take(state, card)?;
            if effect.decision(state).is_some() || !matches!(effect.advance(state)?, Advance::Done)
            {
                return Ok(false);
            }
            remaining = rest;
        }
        Ok(true)
    }

    /// 出どころが `card` の最初の効果を取り出し、それを行うフレームと、残りがあれば残りを返す。
    /// 積むのは呼ぶ側。
    pub(crate) fn take(
        mut self,
        state: &GameState,
        card: CardIdx,
    ) -> Result<(EffectFrame, Option<Self>), InternalError> {
        let index = self
            .pending
            .iter()
            .position(|pending| pending.origin.card() == card)
            .ok_or(InternalError::UnexpectedChoice(Choice::Card(card)))?;
        let mut next = self.pending.remove(index);
        if next
            .attached_to
            .is_some_and(|card| state.pokemon_id(card).is_none())
        {
            if next.holder == next.event.pokemon {
                next.holder = None;
            }
            next.event.pokemon = None;
        }
        let effect = EffectFrame::new(state, next.effect, next.origin)?
            .listened_by(next.holder)
            .about(next.event)
            .decided_by(next.decider);
        let effect = match next.user {
            Some(user) => effect.used_by(user),
            None => effect,
        };
        Ok((effect, (!self.pending.is_empty()).then_some(self)))
    }

    /// 出どころのカード。重ねずに、残りの並びの順。
    pub(crate) fn sources(&self) -> Vec<CardIdx> {
        let mut sources = Vec::new();
        for pending in &self.pending {
            let card = pending.origin.card();
            if !sources.contains(&card) {
                sources.push(card);
            }
        }
        sources
    }

    /// 盤面と食い違っていないか。残りがあり、どの出どころのカードもアリーナにある。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        !self.pending.is_empty()
            && self
                .pending
                .iter()
                .all(|pending| state.card(pending.origin.card()).is_some())
    }
}

/// 場のポケモン `holder` の持ち主。場にいなければ `None`。
fn holders_owner(state: &GameState, holder: PokemonId) -> Option<PlayerId> {
    let mut players = PlayerId::ALL.into_iter();
    players.find(|&player| state.zones(player).field().any(|on| on.id() == holder))
}

/// 出来事に合わせて働くスタジアム `card` が、もう場に無いか。無ければ、働くことになっていた効果も行わない
/// （公式の記述なし。C++ 版と同じ）。
fn has_left_as_stadium(state: &GameState, card: CardIdx) -> bool {
    let catalog = state.catalog();
    state.card(card).is_some_and(|instance| {
        let kind = catalog.kind(instance.id()).and_then(CardKind::trainer);
        let mut players = PlayerId::ALL.into_iter();
        kind == Some(TrainerKind::Stadium)
            && !catalog.trainer_triggers(instance.id()).is_empty()
            && !players.any(|player| state.zones(player).stadium() == Some(card))
    })
}
