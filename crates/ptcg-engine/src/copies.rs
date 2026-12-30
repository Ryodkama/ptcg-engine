//! 同じカードのうちの、どの 1 枚かを決めて答えること。
//!
//! 判断の選択肢は、同じカードを 1 つにまとめる（docs/design-decisions.md 5 章）。探索と学習にはそれがよいが、
//! 人が操作する画面では、手に取ったその 1 枚を動かしたい。まとめる前の 1 枚 1 枚をここで求める。

use serde::Serialize;

use crate::card::CardInstance;
use crate::decision::{Choice, ChoiceError, DecisionKind, EffectPrompt, PendingDecision};
use crate::ids::{CardIdx, PlayerId};
use crate::play::PlayFrame;
use crate::setup::SetupFrame;
use crate::stack::Frame;
use crate::state::GameState;
use crate::turn::TurnFrame;
use crate::zones::FieldPokemon;

/// 1 つの選択肢と、それにまとめた 1 枚 1 枚。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChoiceCopies {
    choice: Choice,
    copies: Vec<Choice>,
}

impl ChoiceCopies {
    /// [`PendingDecision::choices`] にある選択肢。
    #[must_use]
    pub fn choice(&self) -> Choice {
        self.choice
    }

    /// 同じカードの 1 枚 1 枚を使う答え。[`ChoiceCopies::choice`] も含み、まとめていなければそれだけになる。
    ///
    /// [`CardIdx`] の順に並べる。領域の中の並びは、選ぶプレイヤーにも分からないことがあるため。
    #[must_use]
    pub fn copies(&self) -> &[Choice] {
        &self.copies
    }
}

impl GameState {
    /// `me` が答える今の判断の選択肢ごとに、同じカードの 1 枚 1 枚を並べる。並びは
    /// [`PendingDecision::choices`] と同じ。`me` が答える判断を待っていなければ空。
    ///
    /// [`GameState::apply_copy`] は、ここにある答えをどれも受け付ける。
    #[must_use]
    pub fn choice_copies(&self, me: PlayerId) -> Vec<ChoiceCopies> {
        let Some(decision) = self.pending_decision() else {
            return Vec::new();
        };
        if decision.player() != me {
            return Vec::new();
        }
        self.copies_of(&decision)
    }

    fn copies_of(&self, decision: &PendingDecision) -> Vec<ChoiceCopies> {
        let mut merged = self
            .waiting_frame()
            .map(|frame| merged_cards(frame, self))
            .unwrap_or_default();
        // 選ぶカードは、選ぶプレイヤーがみな知っている。食い違っても、見えないカードは出さない。
        merged.retain(|&card| self.is_known(card, decision.player()));
        merged.sort_unstable();
        let id = |card| self.card(card).map(CardInstance::id);
        let copies = |choice: Choice| {
            let Some(card) = mergeable_card(choice).filter(|card| merged.contains(card)) else {
                return vec![choice];
            };
            let same = merged.iter().filter(|&&other| id(other) == id(card));
            same.map(|&other| with_card(choice, other)).collect()
        };
        let choices = decision.choices().iter();
        choices
            .map(|&choice| ChoiceCopies {
                choice,
                copies: copies(choice),
            })
            .collect()
    }

    /// [`GameState::apply`] と同じく判断に答える。まとめた選択肢の代わりに、同じカードの別の 1 枚を使う答えも
    /// 受け付ける。
    ///
    /// # Errors
    ///
    /// [`GameState::apply`] と同じ。[`GameState::choice_copies`] に無い答えは
    /// [`ChoiceError::NotOffered`]。
    ///
    /// # Panics
    ///
    /// [`GameState::apply`] と同じ。
    pub fn apply_copy(&mut self, choice: Choice) -> Result<(), ChoiceError> {
        self.apply_if(choice, |state, decision| {
            decision.offers(choice)
                || state
                    .copies_of(decision)
                    .iter()
                    .any(|copies| copies.copies.contains(&choice))
        })
    }

    /// `earlier` から進めたこの状態で、`me` に新しく分かることがありうるか。次のどれかなら `true`。
    ///
    /// - どのカードがどこにあるか、山札の何枚目にあるかについて、知っていることが変わった
    /// - 乱数（コイン、山札を切る、無作為に選ぶ）を使った
    /// - 山札かサイドか相手の手札が動いた。中身を推理できていても、どの位置にあったかは新しく分かる
    /// - 対戦準備で、判断の種類が変わった。相手に出せるたねポケモンが無いと判断を飛ばすので、相手の手札が分かる
    /// - ジャンケンで、相手が先に選んだ手に答えた。勝ち負けから、その手が分かる
    ///
    /// 写した状態で先を試した結果を、確定する前に見せてよいかを決めるのに使う。
    #[must_use]
    pub fn reveals_since(&self, earlier: &GameState, me: PlayerId) -> bool {
        let moved = |player| {
            let (now, before) = (self.zones(player), earlier.zones(player));
            now.deck() != before.deck()
                || now.prizes() != before.prizes()
                || (player != me && now.hand() != before.hand())
        };
        let knowledge = |card: &CardInstance| {
            let (known, placed) = (card.is_known_by(me), card.is_placed_by(me));
            (known, placed, card.group_of(me))
        };
        let kind = |state: &GameState| state.pending_decision().map(|d| d.kind());
        let signs_shown = earlier.pending_decision().is_some_and(|decision| {
            decision.player() == me
                && kind(self) != Some(decision.kind())
                && matches!(
                    decision.kind(),
                    DecisionKind::EffectChoice {
                        prompt: EffectPrompt::RockPaperScissors { .. },
                        ..
                    }
                )
        });
        let mut cards = self.cards().iter().zip(earlier.cards());
        signs_shown
            || !self.same_rng(earlier)
            || PlayerId::ALL.into_iter().any(moved)
            || (self.turn().is_none() && kind(self) != kind(earlier))
            || cards.any(|(now, before)| knowledge(now) != knowledge(before))
    }
}

/// `frame` の判断が、同じカードをまとめる前のカード。まとめない判断では空。
fn merged_cards(frame: &Frame, state: &GameState) -> Vec<CardIdx> {
    let hand = |player| state.zones(player).hand().to_vec();
    match frame {
        Frame::Setup(SetupFrame::Active { player } | SetupFrame::Bench { player, .. }) => {
            hand(*player)
        }
        // つけるエネルギー自身では払えない。
        Frame::Play(PlayFrame::PayCost { player, source, .. }) => {
            let mut cards = hand(*player);
            cards.retain(|card| card != source);
            cards
        }
        Frame::Turn(TurnFrame::Main) => state.turn().map_or_else(Vec::new, |t| hand(t.player())),
        Frame::Turn(TurnFrame::RetreatEnergy { .. }) => state
            .turn()
            .and_then(|turn| state.zones(turn.player()).active())
            .map(FieldPokemon::energies)
            .unwrap_or_default()
            .to_vec(),
        Frame::Effect(effect) => effect.merged_cards(state),
        Frame::Attack(attack) => attack.resolver().merged_cards(state),
        Frame::Setup(_)
        | Frame::Turn(_)
        | Frame::Play(_)
        | Frame::KnockOut(_)
        | Frame::Trigger(_)
        | Frame::Checkup(_) => Vec::new(),
        #[cfg(test)]
        Frame::Test(_) => Vec::new(),
    }
}

/// `choice` のうち、同じカードをまとめる対象になるカード。
fn mergeable_card(choice: Choice) -> Option<CardIdx> {
    match choice {
        Choice::Card(card)
        | Choice::PlayBasic { card }
        | Choice::Evolve { card, .. }
        | Choice::Attach { energy: card, .. }
        | Choice::Play { card }
        | Choice::PlayTogether { card }
        | Choice::PlayTurned { card }
        | Choice::AttachTool { tool: card, .. }
        // 場のポケモンは手札に無いので、まとめる対象にならない。
        | Choice::UseAbility { pokemon: card, .. } => Some(card),
        Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::UseInDiscard { .. }
        | Choice::PrizeSlot(_)
        | Choice::Retreat
        | Choice::Attack { .. }
        | Choice::AttackOf { .. }
        | Choice::BenchAttack { .. }
        | Choice::UseStadium
        | Choice::DiscardFossil { .. }
        | Choice::EndTurn
        | Choice::Yes
        | Choice::No
        | Choice::Option(_)
        | Choice::Number(_)
        | Choice::OtherNumber
        | Choice::HandSign(_)
        | Choice::Done => None,
    }
}

/// [`mergeable_card`] のカードを `card` に替えた答え。
fn with_card(choice: Choice, card: CardIdx) -> Choice {
    match choice {
        Choice::Card(_) => Choice::Card(card),
        Choice::PlayBasic { .. } => Choice::PlayBasic { card },
        Choice::Evolve { target, .. } => Choice::Evolve { card, target },
        Choice::Attach { to, .. } => Choice::Attach { energy: card, to },
        Choice::Play { .. } => Choice::Play { card },
        Choice::PlayTogether { .. } => Choice::PlayTogether { card },
        Choice::PlayTurned { .. } => Choice::PlayTurned { card },
        Choice::AttachTool { to, .. } => Choice::AttachTool { tool: card, to },
        Choice::UseAbility { ability, .. } => Choice::UseAbility {
            pokemon: card,
            ability,
        },
        Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::UseInDiscard { .. }
        | Choice::PrizeSlot(_)
        | Choice::Retreat
        | Choice::Attack { .. }
        | Choice::AttackOf { .. }
        | Choice::BenchAttack { .. }
        | Choice::UseStadium
        | Choice::DiscardFossil { .. }
        | Choice::EndTurn
        | Choice::Yes
        | Choice::No
        | Choice::Option(_)
        | Choice::Number(_)
        | Choice::OtherNumber
        | Choice::HandSign(_)
        | Choice::Done => choice,
    }
}

#[cfg(test)]
mod tests;
