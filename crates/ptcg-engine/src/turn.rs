//! 番の進行。番の最初に山札を引き、番の中の行動を選び、番を終えて相手の番へ進む。
//!
//! 番の中の行動（たねポケモンを出す、エネルギーをつける、にげる）は `actions` が持つ。
//! 進化、ワザは、それぞれの Issue で `actions` に足す。
//! 番の終わりの効果とポケモンチェック（M2）は持たない。

mod actions;

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::decision::{
    AbortReason, Choice, DecisionKind, InternalError, NewActiveReason, Outcome, PendingDecision,
    Picks,
};
use crate::ids::PlayerId;
use crate::stack::{Frame, Progress};
use crate::state::GameState;
use crate::victory::judge;
use crate::zones::{Location, Zone};

/// 今の番の情報。準備が終わってから対戦の終わりまで、状態が持つ。両者に公開する。
///
/// 手番のプレイヤーは、番の数と先攻から決まるので持たない（食い違う状態を作れないようにする）。
/// この番にしたことは番ごとの情報なので、次の番へ進むときに消える。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnInfo {
    number: NonZeroU32,
    first: PlayerId,
    used: UsedThisTurn,
}

/// この番に使った、1 つの番に 1 回だけの行動。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
struct UsedThisTurn {
    attach_energy: bool,
    retreat: bool,
}

/// 1 つの番に 1 回だけできる行動（上級ガイド p.7〜11）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OncePerTurn {
    /// 手札のエネルギーをポケモンにつける。
    AttachEnergy,
    /// にげる。
    Retreat,
}

impl TurnInfo {
    /// 対戦の最初の番（先攻の最初の番）。
    pub(crate) fn first_turn(first: PlayerId) -> Self {
        Self {
            number: NonZeroU32::MIN,
            first,
            used: UsedThisTurn::default(),
        }
    }

    /// 何番目の番か。先攻の最初の番が 1 で、番ごとに 1 つ増える。
    #[must_use]
    pub fn number(self) -> u32 {
        self.number.get()
    }

    /// この番を行うプレイヤー。
    #[must_use]
    pub fn player(self) -> PlayerId {
        if self.number.get() % 2 == 1 {
            self.first
        } else {
            self.first.opponent()
        }
    }

    /// 先攻のプレイヤー。
    #[must_use]
    pub fn first_player(self) -> PlayerId {
        self.first
    }

    /// 先攻の最初の番か。この番はワザを使えない（制限は #19 で扱う）。
    #[must_use]
    pub fn is_first_players_first_turn(self) -> bool {
        self.number == NonZeroU32::MIN
    }

    /// この番に `action` をもう使ったか。
    #[must_use]
    pub fn has_used(self, action: OncePerTurn) -> bool {
        match action {
            OncePerTurn::AttachEnergy => self.used.attach_energy,
            OncePerTurn::Retreat => self.used.retreat,
        }
    }

    /// この番に `action` を使ったことを記録する。
    fn mark_used(&mut self, action: OncePerTurn) {
        let flag = match action {
            OncePerTurn::AttachEnergy => &mut self.used.attach_energy,
            OncePerTurn::Retreat => &mut self.used.retreat,
        };
        *flag = true;
    }

    /// 次の番。この番にしたことは引き継がない。番の数があふれるなら `None`。
    fn next(self) -> Option<Self> {
        Some(Self {
            number: self.number.checked_add(1)?,
            first: self.first,
            used: UsedThisTurn::default(),
        })
    }
}

/// 番の進行の 1 段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TurnFrame {
    /// 番の最初に、山札を 1 枚引く。引けなければ負け。
    Draw,
    /// 番の中の行動を選ぶ。行動のあとは、番を終えるまでこのフレームをもう一度積む。
    Main,
    /// にげるために、バトルポケモンのエネルギーを 1 つずつ選んでトラッシュする。
    RetreatEnergy {
        /// にげるプレイヤー。
        player: PlayerId,
        /// 選んだ数。最小と最大は、にげるためのエネルギーの数。
        picks: Picks,
    },
    /// ベンチのポケモンを選び、新しいバトルポケモンにする。
    NewActive {
        /// 選ぶプレイヤー。
        player: PlayerId,
        /// 出す理由。
        reason: NewActiveReason,
    },
    /// 番を終え、相手の番へ進む。
    End,
}

impl TurnFrame {
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match *self {
            TurnFrame::Main => {
                let turn = state.turn()?;
                PendingDecision::new(
                    turn.player(),
                    DecisionKind::MainAction,
                    actions::main_actions(state, turn),
                    Picks::ONE,
                )
            }
            TurnFrame::RetreatEnergy { player, picks } => {
                let choices = picks.choices(actions::retreat_energy_choices(state, player))?;
                let cost = picks.max();
                PendingDecision::new(player, DecisionKind::RetreatEnergy { cost }, choices, picks)
            }
            TurnFrame::NewActive { player, reason } => PendingDecision::new(
                player,
                DecisionKind::NewActive { reason },
                actions::new_active_choices(state, player),
                Picks::ONE,
            ),
            TurnFrame::Draw | TurnFrame::End => None,
        }
    }

    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        let turn = state.turn().ok_or(InternalError::NotInTurn)?;
        match self {
            TurnFrame::Draw => {
                let player = turn.player();
                // 山札切れは番の最初に引くときだけ判定する（上級ガイド p.13、docs/design-effects.md 7.3）。
                let cannot_draw = state.zones(player).deck().is_empty().then_some(player);
                if let Some(outcome) = judge(state, cannot_draw) {
                    return Ok(Progress::Finished(outcome));
                }
                state.move_deck_top(player, Location::new(player, Zone::Hand))?;
                state.push_frame(Frame::Turn(TurnFrame::Main));
            }
            // 選び終えて判断が自動で終わった。エネルギーが足りずに終わったのなら、
            // にげられるかの判定と食い違っている。
            TurnFrame::RetreatEnergy { picks, .. } => {
                if picks.picked() < picks.min() {
                    return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
                }
            }
            // 番を終える行動はいつも選べ、ベンチにポケモンがいるときだけ新しいバトルポケモンを
            // 選ばせるので、判断を出せないのはルールの処理の不具合。
            TurnFrame::Main | TurnFrame::NewActive { .. } => {
                return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
            }
            // 番の終わりの効果とポケモンチェック（M2）は、次の番へ進める前にここへ入れる。
            TurnFrame::End => {
                state.set_turn(turn.next().ok_or(InternalError::TurnOverflow)?);
                state.push_frame(Frame::Turn(TurnFrame::Draw));
            }
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        match self {
            TurnFrame::Main => actions::answer_main(state, choice),
            TurnFrame::RetreatEnergy { player, picks } => {
                actions::answer_retreat_energy(state, player, picks, choice)
            }
            TurnFrame::NewActive { player, reason } => {
                actions::answer_new_active(state, player, reason, choice)
            }
            TurnFrame::Draw | TurnFrame::End => Err(InternalError::UnexpectedChoice(choice)),
        }
    }
}

impl GameState {
    /// 準備を終え、先攻 `first` の最初の番を始める。
    pub(crate) fn start_first_turn(&mut self, first: PlayerId) {
        self.set_turn(TurnInfo::first_turn(first));
        self.push_frame(Frame::Turn(TurnFrame::Draw));
    }

    /// 今の番に `action` を使ったことを記録する。
    fn mark_used(&mut self, action: OncePerTurn) -> Result<(), InternalError> {
        let mut turn = self.turn().ok_or(InternalError::NotInTurn)?;
        turn.mark_used(action);
        self.set_turn(turn);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
