//! 番の進行。番の最初に山札を引き、番の中の行動を選び、番を終えて相手の番へ進む。
//!
//! 番の中の行動は、今は番を終えることだけ。たねポケモンを出す、エネルギーをつける、にげる、
//! 進化、ワザは、それぞれの Issue で [`main_actions`] と [`TurnFrame::answer`] に足す。
//! 番の終わりの効果とポケモンチェック（M2）は持たない。

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::decision::{
    AbortReason, Choice, DecisionKind, InternalError, Outcome, PendingDecision, Picks,
};
use crate::ids::PlayerId;
use crate::stack::{Frame, Progress};
use crate::state::GameState;
use crate::victory::judge;
use crate::zones::{Location, Zone};

/// 今の番の情報。準備が終わってから対戦の終わりまで、状態が持つ。
///
/// 手番のプレイヤーは、番の数と先攻から決まるので持たない（食い違う状態を作れないようにする）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnInfo {
    number: NonZeroU32,
    first: PlayerId,
}

impl TurnInfo {
    /// 対戦の最初の番（先攻の最初の番）。
    pub(crate) fn first_turn(first: PlayerId) -> Self {
        Self {
            number: NonZeroU32::MIN,
            first,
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

    /// 次の番。
    fn next(self) -> Self {
        Self {
            // 上限による打ち切り（docs/design-runtime.md 3.2）よりはるかに先なので、あふれは起きない。
            number: self.number.saturating_add(1),
            ..self
        }
    }
}

/// 番の進行の 1 段。並びは、番の中で起きる順。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TurnFrame {
    /// 番の最初に、山札を 1 枚引く。引けなければ負け。
    Draw,
    /// 番の中の行動を選ぶ。行動のあとは、番を終えるまでこのフレームをもう一度積む。
    Main,
    /// 番を終え、相手の番へ進む。
    End,
}

impl TurnFrame {
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match self {
            TurnFrame::Main => {
                let player = state.turn()?.player();
                PendingDecision::new(
                    player,
                    DecisionKind::MainAction,
                    main_actions(state, player),
                    Picks::ONE,
                )
            }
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
            // 番を終える行動はいつも選べるので、判断を出せないのはルールの処理の不具合。
            TurnFrame::Main => {
                return Ok(Progress::Finished(Outcome::Aborted(AbortReason::NoChoices)));
            }
            // 番の終わりの効果とポケモンチェック（M2）は、次の番へ進める前にここへ入れる。
            TurnFrame::End => {
                state.set_turn(turn.next());
                state.push_frame(Frame::Turn(TurnFrame::Draw));
            }
        }
        Ok(Progress::Running)
    }

    pub(crate) fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        let unexpected = InternalError::UnexpectedChoice(choice);
        match self {
            TurnFrame::Main => match choice {
                Choice::EndTurn => state.push_frame(Frame::Turn(TurnFrame::End)),
                Choice::GoFirst
                | Choice::GoSecond
                | Choice::Count(_)
                | Choice::Card(_)
                | Choice::PrizeSlot(_)
                | Choice::PlayBasic { .. }
                | Choice::Evolve { .. }
                | Choice::Attach { .. }
                | Choice::Retreat
                | Choice::Attack { .. }
                | Choice::Done => return Err(unexpected),
            },
            TurnFrame::Draw | TurnFrame::End => return Err(unexpected),
        }
        Ok(())
    }
}

/// 番の中で `player` が選べる行動。番を終えることは、いつでも選べる。
fn main_actions(_state: &GameState, _player: PlayerId) -> Vec<Choice> {
    vec![Choice::EndTurn]
}

impl GameState {
    /// 準備を終え、先攻 `first` の最初の番を始める。
    pub(crate) fn start_first_turn(&mut self, first: PlayerId) {
        self.set_turn(TurnInfo::first_turn(first));
        self.push_frame(Frame::Turn(TurnFrame::Draw));
    }
}

#[cfg(test)]
mod tests;
