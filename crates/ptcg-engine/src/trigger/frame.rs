//! 照合して働くことになった効果を、1 つずつ行うフレーム。

use serde::{Deserialize, Serialize};

use crate::decision::{Choice, DecisionKind, InternalError, PendingDecision, Picks};
use crate::effect::{Effect, EffectFrame};
use crate::ids::CardIdx;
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
        let sources = self.sources();
        let orderer = super::orderer(state, self.timing)?;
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
        let (effect, rest) = self.take(state, card)?;
        if let Some(rest) = rest {
            state.push_frame(Frame::Trigger(rest));
        }
        state.push_frame(Frame::Effect(effect));
        Ok(())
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
            .about(next.event);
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
