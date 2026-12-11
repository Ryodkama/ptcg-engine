//! 処理のスタック。対戦の「処理の途中」を、関数の呼び出しではなく状態の中のデータとして持つ。
//!
//! 判断待ちのどの時点でも状態を複製・保存できるように、フレームはクロージャや参照を持たない
//! `enum` にする。`match` で振り分けるので、処理の書き漏れはコンパイルエラーになる。
//! 担当するのは `step`、`apply`、`apply_many` の仕組みまでで、ルールの処理（準備、番の進行、
//! ワザなど）は持たない。

use std::mem;

use serde::{Deserialize, Serialize};

use crate::decision::{AbortReason, Choice, ChoiceError, Outcome, PendingDecision, StepResult};
use crate::state::GameState;

/// 処理のスタックの 1 段。上の段から順に処理する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Frame {
    /// 仕組みを確かめるためのフレーム。ルールのフレーム（#15 以降）ができるまでは、これだけ。
    #[cfg(test)]
    Test(tests::TestFrame),
}

impl Frame {
    /// このフレームを処理し、次の進み具合を返す。判断を待つときは、自分を [`Waiting`] に入れて返す。
    #[cfg_attr(
        not(test),
        expect(
            unused_variables,
            reason = "ルールのフレーム（#15 以降）ができるまでは、フレームが無い"
        )
    )]
    fn run(self, state: &mut GameState) -> Progress {
        match self {
            #[cfg(test)]
            Frame::Test(frame) => frame.run(state),
        }
    }

    /// このフレームが出した判断に、検証済みの `choice` で答える。
    #[cfg_attr(
        not(test),
        expect(
            unused_variables,
            reason = "ルールのフレーム（#15 以降）ができるまでは、フレームが無い"
        )
    )]
    fn answer(self, state: &mut GameState, choice: Choice) {
        match self {
            #[cfg(test)]
            Frame::Test(frame) => frame.answer(state, choice),
        }
    }
}

/// 判断待ちと、答えを受け取るフレーム。2 つを組にして、食い違いを作れないようにする。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    decision: PendingDecision,
    frame: Frame,
}

impl Waiting {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "判断を出すルールのフレーム（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn new(decision: PendingDecision, frame: Frame) -> Self {
        Self { decision, frame }
    }
}

/// 対戦の進み具合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Progress {
    /// スタックのフレームを処理できる。
    Running,
    /// 判断を待っている。
    Waiting(Waiting),
    /// 対戦が終わった。
    Finished(Outcome),
}

/// 処理のスタックと、対戦の進み具合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stack {
    frames: Vec<Frame>,
    progress: Progress,
}

impl Default for Stack {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            progress: Progress::Running,
        }
    }
}

impl GameState {
    /// 判断待ちか、対戦の終わりまで進める。
    ///
    /// 判断待ちのときに呼んでも、状態を変えずに同じ判断を返す。
    pub fn step(&mut self) -> StepResult {
        loop {
            match &self.stack().progress {
                Progress::Waiting(waiting) => {
                    return StepResult::Decision(waiting.decision.clone());
                }
                Progress::Finished(outcome) => return StepResult::Finished(*outcome),
                Progress::Running => {}
            }
            let progress = match self.stack_mut().frames.pop() {
                Some(frame) => frame.run(self),
                None => Progress::Finished(Outcome::Aborted(AbortReason::NoFrame)),
            };
            self.stack_mut().progress = progress;
        }
    }

    /// `step` が返した判断に答える。続きは次の `step` で進める。
    ///
    /// # Errors
    ///
    /// - 判断待ちではない：[`ChoiceError::NotWaiting`]
    /// - `choice` が判断の選択肢に無い：[`ChoiceError::NotOffered`]
    ///
    /// どちらのときも、状態は変えない。
    pub fn apply(&mut self, choice: Choice) -> Result<(), ChoiceError> {
        // 取り出してから確かめ、拒むときは元に戻す。
        match mem::replace(&mut self.stack_mut().progress, Progress::Running) {
            Progress::Waiting(waiting) if waiting.decision.offers(choice) => {
                waiting.frame.answer(self, choice);
                Ok(())
            }
            other @ (Progress::Waiting(_) | Progress::Running | Progress::Finished(_)) => {
                let error = match other {
                    Progress::Waiting(_) => ChoiceError::NotOffered(choice),
                    Progress::Running | Progress::Finished(_) => ChoiceError::NotWaiting,
                };
                self.stack_mut().progress = other;
                Err(error)
            }
        }
    }

    /// 先頭から順に、`step` で来た判断に 1 つずつ答える。
    ///
    /// # Errors
    ///
    /// 何番目の選択で失敗したかと、その理由を返す。途中で判断待ちでなくなったら
    /// （偶然の分岐や対戦の終わりに来たら）、残りの最初の選択を [`ChoiceError::NotWaiting`] とする。
    /// 失敗したときは、それまでの選択も取り消し、状態は変えない。
    pub fn apply_many(&mut self, choices: &[Choice]) -> Result<(), (usize, ChoiceError)> {
        // 途中で失敗したら全部を取り消すため、複製の上で進めて、通ったら入れ替える。
        let mut next = self.clone();
        for (i, &choice) in choices.iter().enumerate() {
            match next.step() {
                StepResult::Decision(_) => next.apply(choice).map_err(|error| (i, error))?,
                StepResult::Chance(_) | StepResult::Finished(_) => {
                    return Err((i, ChoiceError::NotWaiting));
                }
            }
        }
        *self = next;
        Ok(())
    }

    /// スタックの上にフレームを積む。次の `step` で、最後に積んだものから処理する。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "フレームを積むルール（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn push_frame(&mut self, frame: Frame) {
        self.stack_mut().frames.push(frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decision::{DecisionKind, Picks};
    use crate::ids::{CardId, CardIdx, PlayerId};
    use crate::zones::{Location, Zone};

    /// 仕組みを確かめるためだけのフレーム。ルールとは関係しない。
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub(crate) enum TestFrame {
        /// 手札のカードを 1 つずつ選んでベンチに出す。
        PickToBench { player: PlayerId, picks: Picks },
        /// 対戦を終える。
        Finish(Outcome),
    }

    impl TestFrame {
        pub(super) fn run(self, state: &mut GameState) -> Progress {
            match self {
                TestFrame::PickToBench { player, picks } => {
                    let hand = state.zones(player).hand();
                    let remaining = hand.iter().map(|&card| Choice::Card(card)).collect();
                    let Some(choices) = picks.choices(remaining) else {
                        return Progress::Running;
                    };
                    let decision =
                        PendingDecision::new(player, DecisionKind::SetupBench, choices, picks)
                            .unwrap();
                    Progress::Waiting(Waiting::new(decision, Frame::Test(self)))
                }
                TestFrame::Finish(outcome) => Progress::Finished(outcome),
            }
        }

        pub(super) fn answer(self, state: &mut GameState, choice: Choice) {
            let TestFrame::PickToBench { player, picks } = self else {
                panic!("判断を出さないフレームに答えた");
            };
            if choice == Choice::Done {
                return;
            }
            let Choice::Card(card) = choice else {
                panic!("出していない選択 {choice:?}");
            };
            state
                .move_card(
                    card,
                    Location::new(player, Zone::Hand),
                    Location::new(player, Zone::Bench),
                )
                .unwrap();
            state.push_frame(Frame::Test(TestFrame::PickToBench {
                player,
                picks: picks.after_pick(),
            }));
        }
    }

    /// プレイヤー 0 の手札に 3 枚、山札に 2 枚あり、手札からベンチに `min..=max` 枚出したあと、
    /// プレイヤー 0 の勝ちで終わる状態。
    fn waiting_state(min: u8, max: u8) -> GameState {
        let deck: Vec<CardId> = (1..=5).map(CardId).collect();
        let mut state = GameState::new([deck.clone(), deck]).unwrap();
        for _ in 0..3 {
            state
                .move_deck_top(PlayerId::P0, Location::new(PlayerId::P0, Zone::Hand))
                .unwrap();
        }
        state.push_frame(Frame::Test(TestFrame::Finish(Outcome::Win(PlayerId::P0))));
        state.push_frame(Frame::Test(TestFrame::PickToBench {
            player: PlayerId::P0,
            picks: Picks::new(min, max).unwrap(),
        }));
        state
    }

    fn hand(state: &GameState) -> Vec<CardIdx> {
        state.zones(PlayerId::P0).hand().to_vec()
    }

    fn bench(state: &GameState) -> Vec<CardIdx> {
        state.zones(PlayerId::P0).bench().to_vec()
    }

    fn decision(state: &mut GameState) -> PendingDecision {
        match state.step() {
            StepResult::Decision(decision) => decision,
            other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
                panic!("判断待ちではない：{other:?}")
            }
        }
    }

    #[test]
    fn game_state_can_be_shared_across_threads() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<GameState>();
    }

    #[test]
    fn empty_stack_aborts_the_game() {
        let mut state = GameState::new([Vec::new(), Vec::new()]).unwrap();
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::NoFrame))
        );
    }

    #[test]
    fn decision_offers_remaining_cards_and_done() {
        let mut state = waiting_state(0, 2);
        let [a, b, c] = hand(&state)[..] else {
            panic!("手札が 3 枚ではない");
        };
        let first = decision(&mut state);
        assert_eq!(first.player(), PlayerId::P0);
        assert_eq!(first.kind(), DecisionKind::SetupBench);
        assert_eq!(first.picks().picked(), 0);
        assert_eq!(
            first.choices(),
            [
                Choice::Card(a),
                Choice::Card(b),
                Choice::Card(c),
                Choice::Done
            ]
        );

        state.apply(Choice::Card(b)).unwrap();
        let second = decision(&mut state);
        assert_eq!(second.picks().picked(), 1);
        assert_eq!(
            second.choices(),
            [Choice::Card(a), Choice::Card(c), Choice::Done]
        );
    }

    #[test]
    fn decision_with_a_single_choice_is_still_returned() {
        let mut state = waiting_state(1, 1);
        state
            .move_card(
                hand(&state)[0],
                Location::new(PlayerId::P0, Zone::Hand),
                Location::new(PlayerId::P0, Zone::Discard),
            )
            .unwrap();
        state
            .move_card(
                hand(&state)[0],
                Location::new(PlayerId::P0, Zone::Hand),
                Location::new(PlayerId::P0, Zone::Discard),
            )
            .unwrap();
        let only = hand(&state)[0];
        assert_eq!(decision(&mut state).choices(), [Choice::Card(only)]);
    }

    #[test]
    fn step_while_waiting_returns_the_same_decision() {
        let mut state = waiting_state(0, 2);
        let first = decision(&mut state);
        let snapshot = state.clone();
        assert_eq!(decision(&mut state), first);
        assert_eq!(state, snapshot);
    }

    #[test]
    fn cloned_decision_states_advance_independently() {
        let mut original = waiting_state(0, 2);
        let first = decision(&mut original);
        // 探索のように、判断待ちの状態を複製して、それぞれに別の選択を与える。
        let mut other = original.clone();
        let picked = hand(&original)[0];

        original.apply(Choice::Card(picked)).unwrap();
        other.apply(Choice::Done).unwrap();

        assert_eq!(bench(&original), [picked]);
        assert_eq!(bench(&other), []);
        assert_eq!(decision(&mut original).picks().picked(), 1);
        assert_eq!(
            other.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
        // 複製した側を進めても、元の判断の選択肢は変わらない。
        assert!(first.choices().contains(&Choice::Card(picked)));
    }

    #[test]
    fn choice_not_offered_is_rejected_without_change() {
        let mut state = waiting_state(1, 2);
        decision(&mut state);
        let snapshot = state.clone();
        let in_deck = state.zones(PlayerId::P0).deck()[0];

        assert_eq!(
            state.apply(Choice::Card(in_deck)),
            Err(ChoiceError::NotOffered(Choice::Card(in_deck)))
        );
        // min が 1 なので、まだ Done は選べない。
        assert_eq!(
            state.apply(Choice::Done),
            Err(ChoiceError::NotOffered(Choice::Done))
        );
        assert_eq!(
            state.apply(Choice::EndTurn),
            Err(ChoiceError::NotOffered(Choice::EndTurn))
        );
        assert_eq!(state, snapshot);

        // 拒まれたあとも、正しい選択は受け付ける。
        let card = hand(&state)[0];
        state.apply(Choice::Card(card)).unwrap();
        assert_eq!(bench(&state), [card]);
    }

    #[test]
    fn apply_before_step_is_not_waiting() {
        let mut state = waiting_state(0, 2);
        let snapshot = state.clone();
        let card = hand(&state)[0];
        assert_eq!(
            state.apply(Choice::Card(card)),
            Err(ChoiceError::NotWaiting)
        );
        assert_eq!(state, snapshot);
    }

    #[test]
    fn apply_after_finish_is_not_waiting() {
        let mut state = waiting_state(0, 2);
        decision(&mut state);
        state.apply(Choice::Done).unwrap();
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
        let snapshot = state.clone();
        assert_eq!(state.apply(Choice::Done), Err(ChoiceError::NotWaiting));
        assert_eq!(state, snapshot);
    }

    #[test]
    fn picking_ends_automatically_at_max() {
        let mut state = waiting_state(0, 2);
        let [a, b, _] = hand(&state)[..] else {
            panic!("手札が 3 枚ではない");
        };
        decision(&mut state);
        state.apply(Choice::Card(a)).unwrap();
        decision(&mut state);
        state.apply(Choice::Card(b)).unwrap();
        // 2 つ選んだので、Done を選ばなくても次へ進む。
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
        assert_eq!(bench(&state), [a, b]);
    }

    #[test]
    fn apply_many_applies_every_choice() {
        let mut state = waiting_state(0, 3);
        let [a, b, _] = hand(&state)[..] else {
            panic!("手札が 3 枚ではない");
        };
        state
            .apply_many(&[Choice::Card(a), Choice::Card(b), Choice::Done])
            .unwrap();
        assert_eq!(bench(&state), [a, b]);
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
    }

    #[test]
    fn apply_many_rolls_back_everything_on_failure() {
        let mut state = waiting_state(0, 3);
        let a = hand(&state)[0];
        let in_deck = state.zones(PlayerId::P0).deck()[0];
        let snapshot = state.clone();
        assert_eq!(
            state.apply_many(&[Choice::Card(a), Choice::Card(in_deck)]),
            Err((1, ChoiceError::NotOffered(Choice::Card(in_deck))))
        );
        // 1 つ目は正しい選択だったが、それも取り消す。
        assert_eq!(state, snapshot);
    }

    #[test]
    fn apply_many_rejects_choices_after_the_game_ends() {
        let mut state = waiting_state(0, 3);
        let snapshot = state.clone();
        assert_eq!(
            state.apply_many(&[Choice::Done, Choice::Done]),
            Err((1, ChoiceError::NotWaiting))
        );
        assert_eq!(state, snapshot);
    }

    #[test]
    fn waiting_state_survives_serde_round_trip() {
        let mut state = waiting_state(0, 2);
        decision(&mut state);
        let json = serde_json::to_string(&state).unwrap();
        let mut restored: GameState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, state);

        let card = hand(&state)[0];
        state.apply(Choice::Card(card)).unwrap();
        restored.apply(Choice::Card(card)).unwrap();
        assert_eq!(decision(&mut restored), decision(&mut state));
        assert_eq!(restored, state);
    }
}
