//! 処理のスタック。対戦の「処理の途中」を、関数の呼び出しではなく状態の中のデータとして持つ。
//!
//! 判断待ちのどの時点でも状態を複製・保存できるように、フレームはクロージャや参照を持たない
//! `enum` にする。`match` で振り分けるので、処理の書き漏れはコンパイルエラーになる。
//! 担当するのは `step`、`apply`、`apply_many` の仕組みまでで、ルールの処理（準備、番の進行、
//! ワザなど）は持たない。

use std::mem;

use serde::{Deserialize, Serialize};

use crate::attack::AttackFrame;
use crate::card::CardInstance;
use crate::checkup::CheckupFrame;
use crate::config::{ChanceMode, GameConfig};
use crate::decision::{
    AbortReason, ChanceNode, ChanceOutcome, Choice, ChoiceError, InternalError, Outcome,
    PendingDecision, StepResult,
};
use crate::effect::EffectFrame;
use crate::event::Event;
use crate::ids::{CardIdx, PlayerId};
use crate::knockout::KnockOutFrame;
use crate::play::PlayFrame;
use crate::rng::CoinFace;
use crate::setup::SetupFrame;
use crate::state::GameState;
use crate::trigger::TriggerFrame;
use crate::turn::TurnFrame;

/// 1 回の `step` で、判断を挟まずに処理できるフレームの数。判断を挟まないトリガーの連鎖など、
/// 終わらない処理を打ち切る（docs/design-runtime.md 3.2）。無作為な対戦では多くて十数回なので、
/// 通常の対戦では届かない。
const MAX_RUNS_WITHOUT_DECISION: u32 = 100_000;

/// 処理のスタックの 1 段。上の段から順に処理する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Frame {
    /// 対戦の準備。
    Setup(SetupFrame),
    /// 番の進行。
    Turn(TurnFrame),
    /// ワザの手順。
    Attack(AttackFrame),
    /// きぜつの処理。
    KnockOut(KnockOutFrame),
    /// 効果の解決。
    Effect(EffectFrame),
    /// トレーナーズと特性を使う。
    Play(PlayFrame),
    /// 同時に働く効果を 1 つずつ行う。
    Trigger(TriggerFrame),
    /// 番の終わりとポケモンチェック。
    Checkup(CheckupFrame),
    /// 仕組みを確かめるためのフレーム。ルールとは関係しない。
    #[cfg(test)]
    Test(tests::TestFrame),
}

impl Frame {
    /// 今の盤面でこのフレームが出す判断。判断を出さないフレームや、判断が自動で終わるときは `None`。
    ///
    /// 判断は保存せず、ここで盤面から作る。`step` が作ったものは、状態が変わるまで
    /// [`GameState::offered`] が覚え、`apply` の検証と観測で使う。
    fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match self {
            Frame::Setup(frame) => frame.decision(state),
            Frame::Turn(frame) => frame.decision(state),
            Frame::Attack(frame) => frame.decision(state),
            Frame::KnockOut(frame) => frame.decision(state),
            Frame::Effect(frame) => frame.decision(state),
            Frame::Play(frame) => frame.decision(state),
            Frame::Trigger(frame) => frame.decision(state),
            Frame::Checkup(frame) => frame.decision(state),
            #[cfg(test)]
            Frame::Test(frame) => frame.decision(state),
        }
    }

    /// 判断を出さないときに、このフレームを処理して次の進み具合を返す。
    fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self {
            Frame::Setup(frame) => frame.run(state),
            Frame::Turn(frame) => frame.run(state),
            Frame::Attack(frame) => frame.run(state),
            Frame::KnockOut(frame) => frame.run(state),
            Frame::Effect(frame) => frame.run(state),
            Frame::Play(frame) => frame.run(state),
            Frame::Trigger(frame) => frame.run(state),
            Frame::Checkup(frame) => frame.run(state),
            #[cfg(test)]
            Frame::Test(frame) => frame.run(state),
        }
    }

    /// このフレームが出した判断に、検証済みの `choice` で答える。
    fn answer(self, state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
        match self {
            Frame::Setup(frame) => frame.answer(state, choice),
            Frame::Turn(frame) => frame.answer(state, choice),
            Frame::Attack(frame) => frame.answer(state, choice),
            Frame::KnockOut(frame) => frame.answer(state, choice),
            Frame::Effect(frame) => frame.answer(state, choice),
            Frame::Play(frame) => frame.answer(state, choice),
            Frame::Trigger(frame) => frame.answer(state, choice),
            Frame::Checkup(frame) => frame.answer(state, choice),
            #[cfg(test)]
            Frame::Test(frame) => frame.answer(state, choice),
        }
    }
}

/// 対戦の進み具合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Progress {
    /// スタックのフレームを処理できる。
    Running,
    /// このフレームの判断を待っている。
    Waiting(Frame),
    /// 対戦が終わった。
    Finished(Outcome),
    /// コインの結果が外から与えられるのを待っている。投げる所で止めたフレームは、スタックのいちばん上に
    /// ある。
    Flipping,
}

/// 処理のスタックと、対戦の進み具合。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stack {
    frames: Vec<Frame>,
    progress: Progress,
    /// 対戦の長さの上限を決める設定。保存した状態から再開しても同じ上限で止まるように、状態に持つ。
    config: GameConfig,
    /// 答えた判断の数。
    answered: u32,
    /// 始めたタイブレークの数。最初からやり直しても残す。
    tiebreaks: u16,
    /// 外から与えられて、まだ使っていないコインの結果。
    #[serde(default)]
    coin: Option<CoinFace>,
    /// 投げる前に、このプレイヤーがコインの結果を選ぶ。`step` の中ですぐに判断にするので、保存には残らない。
    #[serde(skip)]
    choosing_coin: Option<PlayerId>,
    /// 見えないカードを仮定で埋めて作った、探索用の状態か。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    rebuilt: bool,
}

impl Default for Stack {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            progress: Progress::Running,
            config: GameConfig::default(),
            answered: 0,
            tiebreaks: 0,
            coin: None,
            choosing_coin: None,
            rebuilt: false,
        }
    }
}

impl Stack {
    pub(crate) fn tiebreaks(&self) -> u16 {
        self.tiebreaks
    }

    pub(crate) fn is_rebuilt(&self) -> bool {
        self.rebuilt
    }

    pub(crate) fn set_rebuilt(&mut self, rebuilt: bool) {
        self.rebuilt = rebuilt;
    }

    /// 番の中の行動の判断を待っているスタック。
    pub(crate) fn waiting_for_main_action(tiebreaks: u16, config: GameConfig) -> Self {
        Self {
            progress: Progress::Waiting(Frame::Turn(TurnFrame::Main)),
            config,
            tiebreaks,
            ..Self::default()
        }
    }

    /// 番の中の行動の判断を待っていて、ほかの処理の途中でないか。
    pub(crate) fn is_waiting_for_main_action(&self) -> bool {
        self.frames.is_empty()
            && matches!(
                self.progress,
                Progress::Waiting(Frame::Turn(TurnFrame::Main))
            )
    }

    /// サイドをとり終えたのに判断を待っているなら、先へ進める。
    pub(crate) fn resume_taken_prizes(&mut self) {
        let settled = |frame: &Frame| matches!(frame, Frame::KnockOut(f) if f.has_taken_all());
        if matches!(&self.progress, Progress::Waiting(frame) if settled(frame))
            && let Progress::Waiting(frame) =
                std::mem::replace(&mut self.progress, Progress::Running)
        {
            self.frames.push(frame);
        }
    }

    pub(crate) fn is_finished(&self) -> bool {
        matches!(self.progress, Progress::Finished(_))
    }

    /// 答えた判断の数を 0 にもどす。
    pub(crate) fn forget_answered(&mut self) {
        self.answered = 0;
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn add_answered(&mut self, answered: u32) {
        self.answered = self.answered.saturating_add(answered);
    }

    /// 処理の途中のフレームをすべて捨てる。
    pub(crate) fn clear_frames(&mut self) {
        self.frames.clear();
    }

    pub(crate) fn count_tiebreak(&mut self) {
        self.tiebreaks = self.tiebreaks.saturating_add(1);
    }
}

impl GameState {
    /// 判断待ちか、対戦の終わりまで進める。[`ChanceMode::External`] では、コインを投げる所でも止まる。
    ///
    /// 判断待ちとコインの結果待ちのときに呼んでも、状態を変えずに同じものを返す。
    ///
    /// 答えた判断の数が設定の上限に達していれば、次の判断を返す代わりに
    /// [`AbortReason::DecisionLimit`] で対戦を打ち切る。判断を挟まずに処理が続き、決まった回数を
    /// 超えそうなときは、[`AbortReason::SpinLimit`] で打ち切る。
    ///
    /// # Panics
    ///
    /// デバッグビルドでだけ、進めたあとの状態が不変条件を破っていれば panic する
    /// （[`GameState::check_invariants`]、docs/design-decisions.md 2.12）。ルールの処理の不具合。
    pub fn step(&mut self) -> StepResult {
        #[cfg(debug_assertions)]
        let before = self.baseline();
        let result = self.step_unchecked();
        #[cfg(debug_assertions)]
        self.assert_invariants(&before);
        result
    }

    fn step_unchecked(&mut self) -> StepResult {
        let mut runs: u32 = 0;
        loop {
            match &self.stack().progress {
                Progress::Waiting(_) => {
                    if let Some(decision) = self.waiting_decision() {
                        return self.offer(decision);
                    }
                    // 判断待ちに入るときと復元のときに確かめているので、ルールの処理の不具合。
                    let outcome = Outcome::Aborted(AbortReason::NoChoices);
                    self.set_progress(Progress::Finished(outcome));
                    return StepResult::Finished(outcome);
                }
                Progress::Finished(outcome) => return StepResult::Finished(*outcome),
                Progress::Running => {}
                Progress::Flipping if let Some(player) = self.stack().choosing_coin => {
                    self.stack_mut().choosing_coin = None;
                    self.push_frame(Frame::Turn(TurnFrame::ChooseCoin { player }));
                    self.stack_mut().progress = Progress::Running;
                }
                Progress::Flipping => match self.config().chance {
                    ChanceMode::External => return StepResult::Chance(ChanceNode::coin()),
                    // 待っている間に設定が変わったので、中の乱数で投げて続ける。
                    ChanceMode::Internal => self.stack_mut().progress = Progress::Running,
                },
            }
            let Some(frame) = self.stack_mut().frames.pop() else {
                self.set_progress(Progress::Finished(Outcome::Aborted(AbortReason::NoFrame)));
                continue;
            };
            if let Some(decision) = frame.decision(self) {
                self.stack_mut().progress = Progress::Waiting(frame);
                return self.offer(decision);
            }
            if runs >= MAX_RUNS_WITHOUT_DECISION {
                // 打ち切ったときの状態を調べられるように、フレームはもどしておく。
                self.push_frame(frame);
                self.set_progress(Progress::Finished(Outcome::Aborted(AbortReason::SpinLimit)));
                continue;
            }
            runs += 1;
            let progress = frame.run(self).unwrap_or_else(abort_internal);
            self.set_progress(progress);
        }
    }

    /// 進み具合を変える。対戦が終わるなら、終わったことを出来事に出す。
    fn set_progress(&mut self, progress: Progress) {
        if let Progress::Finished(outcome) = progress {
            self.emit(Event::GameEnded { outcome });
        }
        self.stack_mut().progress = progress;
    }

    /// 判断を返す。答えた数が上限に達していれば、代わりに対戦を打ち切る。
    fn offer(&mut self, decision: PendingDecision) -> StepResult {
        if self.decision_limit_reached() {
            let outcome = Outcome::Aborted(AbortReason::DecisionLimit);
            self.set_progress(Progress::Finished(outcome));
            return StepResult::Finished(outcome);
        }
        self.remember_offered(decision.clone());
        StepResult::Decision(decision)
    }

    /// 答えた判断の数が、設定の上限に達したか。
    fn decision_limit_reached(&self) -> bool {
        let stack = self.stack();
        stack
            .config
            .max_decisions
            .is_some_and(|max| stack.answered >= max)
    }

    /// 対戦の設定を変える。答えた判断の数はそのまま数え続ける。
    #[must_use]
    pub fn with_config(mut self, config: GameConfig) -> Self {
        self.stack_mut().config = config;
        self
    }

    /// 対戦の設定。
    pub fn config(&self) -> GameConfig {
        self.stack().config
    }

    /// これまでに答えた判断の数。
    pub fn decisions(&self) -> u32 {
        self.stack().answered
    }

    /// `step` が返した判断に答える。続きは次の `step` で進める。
    ///
    /// # Errors
    ///
    /// - 判断待ちではない：[`ChoiceError::NotWaiting`]
    /// - `choice` が判断の選択肢に無い：[`ChoiceError::NotOffered`]
    /// - 答えた判断の数が上限に達している：[`ChoiceError::NotWaiting`]。次の `step` で打ち切る
    ///
    /// どのときも、状態は変えない。
    ///
    /// # Panics
    ///
    /// デバッグビルドでだけ、選択を受け付けたあとの状態が不変条件を破っていれば panic する
    /// （[`GameState::step`] と同じ）。
    pub fn apply(&mut self, choice: Choice) -> Result<(), ChoiceError> {
        self.apply_if(choice, |_, decision| decision.offers(choice))
    }

    /// 待っている判断が `accepts` を満たすときだけ、`choice` で答える。
    pub(crate) fn apply_if(
        &mut self,
        choice: Choice,
        accepts: impl FnOnce(&GameState, &PendingDecision) -> bool,
    ) -> Result<(), ChoiceError> {
        #[cfg(debug_assertions)]
        let before = self.baseline();
        self.apply_unchecked(choice, accepts)?;
        #[cfg(debug_assertions)]
        self.assert_invariants(&before);
        Ok(())
    }

    fn apply_unchecked(
        &mut self,
        choice: Choice,
        accepts: impl FnOnce(&GameState, &PendingDecision) -> bool,
    ) -> Result<(), ChoiceError> {
        // `step` を経ずに上限を下げた設定に変えたときも、上限を超えて答えさせない。
        if self.decision_limit_reached() {
            return Err(ChoiceError::NotWaiting);
        }
        let Progress::Waiting(frame) = &self.stack().progress else {
            return Err(ChoiceError::NotWaiting);
        };
        let offers = match self.offered() {
            Some(decision) => Some(accepts(self, decision)),
            None => frame
                .decision(self)
                .map(|decision| accepts(self, &decision)),
        };
        match offers {
            Some(true) => {}
            Some(false) => return Err(ChoiceError::NotOffered(choice)),
            None => return Err(ChoiceError::NotWaiting),
        }
        let frame = match mem::replace(&mut self.stack_mut().progress, Progress::Running) {
            Progress::Waiting(frame) => frame,
            // 上で判断待ちと確かめたので来ない。
            other @ (Progress::Running | Progress::Finished(_) | Progress::Flipping) => {
                self.stack_mut().progress = other;
                return Err(ChoiceError::NotWaiting);
            }
        };
        self.stack_mut().answered = self.stack().answered.saturating_add(1);
        // 選択は正しかったので、続きで食い違いが見つかっても選択のエラーにはせず、対戦を打ち切る。
        if let Err(error) = frame.answer(self, choice) {
            self.set_progress(abort_internal(error));
        }
        Ok(())
    }

    /// ルールの外の理由（投了、時間切れなど）で、`loser` の負けとして対戦を終える。もう終わっていれば、
    /// 何も変えずに `false` を返す。
    pub fn forfeit(&mut self, loser: PlayerId) -> bool {
        if matches!(self.stack().progress, Progress::Finished(_)) {
            return false;
        }
        self.set_progress(Progress::Finished(Outcome::Win(loser.opponent())));
        true
    }

    /// `step` が返した [`StepResult::Chance`] に、コインの結果を与える。続きは次の `step` で進める。
    /// 答えた判断の数には数えない。
    ///
    /// # Errors
    ///
    /// コインの結果を待っていない：[`ChoiceError::NotWaiting`]。状態は変えない。
    pub fn apply_chance(&mut self, outcome: ChanceOutcome) -> Result<(), ChoiceError> {
        if self.stack().progress != Progress::Flipping {
            return Err(ChoiceError::NotWaiting);
        }
        let stack = self.stack_mut();
        stack.coin = Some(match outcome {
            ChanceOutcome::Heads => CoinFace::Heads,
            ChanceOutcome::Tails => CoinFace::Tails,
        });
        stack.progress = Progress::Running;
        Ok(())
    }

    /// `player` がコインを 1 回投げる。対戦のはじめのほかのコインは、すべてここで投げる。投げるコインがすべて
    /// ウラになる効果を受けていれば、投げずにウラとする。`None` の意味は [`GameState::flip_coin`] と同じ。
    pub(crate) fn flip_coin_by(&mut self, player: PlayerId) -> Option<CoinFace> {
        if self.may_make_coins_tails() && self.derived().coins_are_tails(player) {
            return Some(CoinFace::Tails);
        }
        self.flip_coin()
    }

    /// コインをウラにする効果が、対戦にあるか。無ければ、派生値を求めなおさずに投げる。
    fn may_make_coins_tails(&self) -> bool {
        self.catalog().traits_in_game().makes_coins_tails
            || self.player_effects().make_coins_tails()
    }

    /// `player` がワザ・特性・トレーナーズの効果で、コインを 1 回投げる。こんらん、ポケモンチェック、対戦準備のほかの
    /// コインは、すべてここで投げる。結果を選ぶ効果を受けていれば、先に選ばせる（公式 Q&A のイツキ）。`None` の意味は
    /// [`GameState::flip_coin`] と同じ。
    pub(crate) fn flip_effect_coin(&mut self, player: PlayerId) -> Option<CoinFace> {
        if self.stack().coin.is_none() && self.player_effects().coin_chooser(player).is_some() {
            if self.may_make_coins_tails() && self.derived().coins_are_tails(player) {
                // 選んでもウラになる（公式 Q&A のカラマネロ「あまのじゃく」）ので、聞かずに使ったことにする。
                self.player_effects_mut().spend_coin_choice(player);
            } else {
                self.stack_mut().choosing_coin = Some(player);
                return None;
            }
        }
        self.flip_coin_by(player)
    }

    /// `player` が選んだコインの結果を、これから投げるコインに使う。
    pub(crate) fn choose_coin(&mut self, player: PlayerId, face: CoinFace) {
        self.player_effects_mut().spend_coin_choice(player);
        self.stack_mut().coin = Some(face);
    }

    /// `card` の持ち主が、特殊状態のためにコインを 1 回投げる（[`GameState::flip_coin_by`]）。
    pub(crate) fn flip_coin_of(&mut self, card: CardIdx) -> Option<CoinFace> {
        match self.card(card).map(CardInstance::owner) {
            Some(owner) => self.flip_coin_by(owner),
            None => self.flip_coin(),
        }
    }

    /// 効果を見ずに、コインを 1 回投げる。`None` は、結果が外から与えられるのを待つこと。
    /// 呼んだフレームは、投げる所から続けられる形で自分をスタックにもどし、[`Progress::Flipping`] を返す。
    pub(crate) fn flip_coin(&mut self) -> Option<CoinFace> {
        if let Some(face) = self.stack().coin {
            self.stack_mut().coin = None;
            return Some(face);
        }
        match self.config().chance {
            ChanceMode::Internal => Some(self.rng_mut().flip_coin()),
            ChanceMode::External => None,
        }
    }

    /// 今の判断待ち。`step` が判断を返したあとだけ `Some` になる。状態は変えない。
    /// 答えた判断の数が上限に達していれば、`apply` が受け付けないので `None` にする。
    pub(crate) fn pending_decision(&self) -> Option<PendingDecision> {
        if self.decision_limit_reached() {
            return None;
        }
        self.waiting_decision()
    }

    /// 判断待ちのフレームの判断。覚えていればそれを使う。判断待ちでなければ `None`。
    fn waiting_decision(&self) -> Option<PendingDecision> {
        match &self.stack().progress {
            Progress::Waiting(frame) => self.offered().cloned().or_else(|| frame.decision(self)),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => None,
        }
    }

    /// 判断を待っているフレーム。
    pub(crate) fn waiting_frame(&self) -> Option<&Frame> {
        match &self.stack().progress {
            Progress::Waiting(frame) => Some(frame),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => None,
        }
    }

    /// ルールの処理の不具合で対戦を打ち切ったか。
    #[cfg(debug_assertions)]
    pub(crate) fn is_aborted(&self) -> bool {
        matches!(
            self.stack().progress,
            Progress::Finished(Outcome::Aborted(_))
        )
    }

    /// 判断待ちか。
    pub(crate) fn is_waiting(&self) -> bool {
        matches!(self.stack().progress, Progress::Waiting(_))
    }

    /// 準備の途中か。準備のフレームが、判断待ちかスタックにある。
    pub(crate) fn in_setup(&self) -> bool {
        self.has_frame(|frame| matches!(frame, Frame::Setup(_)))
    }

    /// 番の進行の途中か。番の進行のフレームが、判断待ちかスタックにある。
    pub(crate) fn in_turns(&self) -> bool {
        self.has_frame(|frame| matches!(frame, Frame::Turn(_)))
    }

    /// `matches` を満たすフレームが、判断待ちかスタックにあるか。
    pub(crate) fn has_frame(&self, matches: impl Fn(&Frame) -> bool) -> bool {
        let waiting = match &self.stack().progress {
            Progress::Waiting(frame) => matches(frame),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => false,
        };
        waiting || self.stack().frames.iter().any(matches)
    }

    /// 判断待ちのフレームと、スタックのフレーム。
    pub(crate) fn frames(&self) -> impl Iterator<Item = &Frame> {
        let waiting = match &self.stack().progress {
            Progress::Waiting(frame) => Some(frame),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => None,
        };
        waiting.into_iter().chain(&self.stack().frames)
    }

    /// 判断待ちのフレームと、スタックのフレーム。次に処理するものが先。
    pub(crate) fn frames_inside_out(&self) -> impl Iterator<Item = &Frame> {
        let waiting = match &self.stack().progress {
            Progress::Waiting(frame) => Some(frame),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => None,
        };
        waiting.into_iter().chain(self.stack().frames.iter().rev())
    }

    /// [`GameState::frames`] を、書き換えられる形で借りる。
    pub(crate) fn frames_mut(&mut self) -> impl Iterator<Item = &mut Frame> {
        let Stack {
            frames, progress, ..
        } = self.stack_mut();
        let waiting = match progress {
            Progress::Waiting(frame) => Some(frame),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => None,
        };
        waiting.into_iter().chain(frames)
    }

    /// 次に処理するフレームを、書き換えられる形で借りる。
    pub(crate) fn innermost_frame_mut(&mut self) -> Option<&mut Frame> {
        let Stack {
            frames, progress, ..
        } = self.stack_mut();
        match progress {
            Progress::Waiting(frame) => Some(frame),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => frames.last_mut(),
        }
    }

    /// 判断待ちのフレームが、今の盤面で判断を出せるか。判断待ちでなければ `true`。
    pub(crate) fn waiting_has_decision(&self) -> bool {
        match &self.stack().progress {
            Progress::Waiting(frame) => frame.decision(self).is_some(),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => true,
        }
    }

    /// 覚えている判断が、今の盤面から作り直した判断と同じか。覚えていなければ `true`。
    pub(crate) fn offered_is_current(&self) -> bool {
        let Some(offered) = self.offered() else {
            return true;
        };
        match &self.stack().progress {
            Progress::Waiting(frame) => frame.decision(self).as_ref() == Some(offered),
            Progress::Running | Progress::Finished(_) | Progress::Flipping => false,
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
        // 出来事は複製されないので、入れ替えるときに前の出来事を引き継ぐ。
        let mut next = self.clone();
        for (i, &choice) in choices.iter().enumerate() {
            match next.step() {
                StepResult::Decision(_) => next.apply(choice).map_err(|error| (i, error))?,
                StepResult::Chance(_) | StepResult::Finished(_) => {
                    return Err((i, ChoiceError::NotWaiting));
                }
            }
        }
        let earlier = std::mem::take(self.events_mut());
        next.events_mut().prepend(earlier);
        *self = next;
        Ok(())
    }

    /// 判断待ちのフレームをスタックにもどし、その上に `frames` を、先頭のものから処理されるように
    /// 積む。テストで、番の中の行動を待っている間に効果を割り込ませるのに使う。対戦が終わって
    /// いれば何もしない。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn interrupt_with(&mut self, frames: impl DoubleEndedIterator<Item = Frame>) {
        let stack = self.stack_mut();
        match mem::replace(&mut stack.progress, Progress::Running) {
            Progress::Waiting(waiting) => stack.frames.push(waiting),
            Progress::Running | Progress::Flipping => {}
            finished @ Progress::Finished(_) => {
                stack.progress = finished;
                return;
            }
        }
        stack.frames.extend(frames.rev());
    }

    /// スタックの上にフレームを積む。次の `step` で、最後に積んだものから処理する。
    pub(crate) fn push_frame(&mut self, frame: Frame) {
        self.stack_mut().frames.push(frame);
    }

    /// スタックのいちばん上のフレームが `wanted` を満たせば、取り出す。
    pub(crate) fn pop_frame_if(&mut self, wanted: impl Fn(&Frame) -> bool) -> Option<Frame> {
        self.stack_mut().frames.pop_if(|frame| wanted(frame))
    }

    /// `frames` を、先頭のものから順に処理されるように積む。
    pub(crate) fn push_frames(&mut self, frames: impl DoubleEndedIterator<Item = Frame>) {
        for frame in frames.rev() {
            self.push_frame(frame);
        }
    }
}

/// ルールの処理の中の食い違いで、対戦を打ち切る。
fn abort_internal(error: InternalError) -> Progress {
    Progress::Finished(Outcome::Aborted(AbortReason::Internal(error)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::testing::{all_basic, restore, restore_json};
    use crate::decision::{DecisionKind, Picks};
    use crate::ids::{CardId, CardIdx, PlayerId};
    use crate::state::ZoneError;
    use crate::zones::{FieldPokemon, Location, Zone};

    /// 仕組みを確かめるためだけのフレーム。ルールとは関係しない。
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    pub(crate) enum TestFrame {
        /// 手札のカードを 1 つずつ選んでベンチに出す。
        PickToBench { player: PlayerId, picks: Picks },
        /// 対戦を終える。
        Finish(Outcome),
        /// アリーナに無いカードを動かそうとする（ルールの処理の不具合を模す）。
        MoveMissingCard,
        /// プレイヤー 0 の手札のカードを、相手の手札へ動かす（不変条件を破る不具合を模す）。
        MisplaceHandCard,
        /// 手札のカードを 1 枚選ばせ、相手の手札へ動かす（答えで不変条件を破る不具合を模す）。
        PickToOpponentHand { player: PlayerId },
        /// アリーナにカードを足す（カードの総数を変える不具合を模す）。
        AddCard,
        /// 判断を出さずに、あと `remaining` 回自分を積み直す。
        Spin { remaining: u32 },
    }

    impl TestFrame {
        pub(super) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
            match *self {
                TestFrame::PickToBench { player, picks } => {
                    let hand = state.zones(player).hand();
                    let remaining = hand.iter().map(|&card| Choice::Card(card)).collect();
                    let choices = picks.choices(remaining)?;
                    PendingDecision::new(player, DecisionKind::SetupBench, choices, picks)
                }
                TestFrame::PickToOpponentHand { player } => {
                    let hand = state.zones(player).hand();
                    let choices = hand.iter().map(|&card| Choice::Card(card)).collect();
                    PendingDecision::new(player, DecisionKind::SetupBench, choices, Picks::ONE)
                }
                TestFrame::Finish(_)
                | TestFrame::MoveMissingCard
                | TestFrame::MisplaceHandCard
                | TestFrame::AddCard
                | TestFrame::Spin { .. } => None,
            }
        }

        pub(super) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
            match self {
                // 判断が自動で終わった。
                TestFrame::PickToBench { .. } => Ok(Progress::Running),
                TestFrame::Finish(outcome) => Ok(Progress::Finished(outcome)),
                TestFrame::MoveMissingCard => {
                    let hand = Location::new(PlayerId::P0, Zone::Hand);
                    let bench = Location::new(PlayerId::P0, Zone::Bench);
                    state.move_card(CardIdx(999), hand, bench)?;
                    Ok(Progress::Running)
                }
                TestFrame::MisplaceHandCard => {
                    let card = state.zones(PlayerId::P0).hand()[0];
                    move_to_opponent_hand(state, PlayerId::P0, card)?;
                    Ok(Progress::Running)
                }
                TestFrame::PickToOpponentHand { .. } => Ok(Progress::Running),
                TestFrame::AddCard => {
                    state.add_card_to_deck(CardId(1), PlayerId::P0);
                    Ok(Progress::Running)
                }
                TestFrame::Spin { remaining } => {
                    if let Some(remaining) = remaining.checked_sub(1) {
                        state.push_frame(Frame::Test(TestFrame::Spin { remaining }));
                    }
                    Ok(Progress::Running)
                }
            }
        }

        pub(super) fn answer(
            self,
            state: &mut GameState,
            choice: Choice,
        ) -> Result<(), InternalError> {
            if let TestFrame::PickToOpponentHand { player } = self {
                let Choice::Card(card) = choice else {
                    panic!("出していない選択 {choice:?}");
                };
                return move_to_opponent_hand(state, player, card);
            }
            let TestFrame::PickToBench { player, picks } = self else {
                panic!("判断を出さないフレームに答えた");
            };
            if choice == Choice::Done {
                return Ok(());
            }
            let Choice::Card(card) = choice else {
                panic!("出していない選択 {choice:?}");
            };
            state.move_card(
                card,
                Location::new(player, Zone::Hand),
                Location::new(player, Zone::Bench),
            )?;
            state.push_frame(Frame::Test(TestFrame::PickToBench {
                player,
                picks: picks.after_pick(),
            }));
            Ok(())
        }
    }

    /// `player` の手札の `card` を、相手の手札へ動かす。カードは持ち主の領域にしか置かないので、
    /// ルールの処理の不具合。
    fn move_to_opponent_hand(
        state: &mut GameState,
        player: PlayerId,
        card: CardIdx,
    ) -> Result<(), InternalError> {
        state.move_card(
            card,
            Location::new(player, Zone::Hand),
            Location::new(player.opponent(), Zone::Hand),
        )?;
        Ok(())
    }

    /// プレイヤー 0 の手札に 3 枚、山札に 2 枚あり、手札からベンチに `min..=max` 枚出したあと、
    /// プレイヤー 0 の勝ちで終わる状態。
    fn waiting_state(min: u8, max: u8) -> GameState {
        let deck: Vec<CardId> = (1..=5).map(CardId).collect();
        let mut state = GameState::with_decks(all_basic(), [deck.clone(), deck], [0; 32]).unwrap();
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
        state
            .zones(PlayerId::P0)
            .bench()
            .iter()
            .map(FieldPokemon::card)
            .collect()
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
    fn only_the_answering_player_observes_the_decision() {
        // docs/design-decisions.md 7.2：相手の判断は出さない。
        let mut state = waiting_state(0, 2);
        assert_eq!(state.observe(PlayerId::P0).decision(), None);
        let pending = decision(&mut state);
        assert_eq!(state.observe(PlayerId::P0).decision(), Some(&pending));
        let theirs = state.observe(PlayerId::P1);
        assert_eq!(theirs.decision(), None);
        // 選択肢のカード（プレイヤー 0 の手札）は、相手の観測のどこにも出ない。
        let json = serde_json::to_value(&theirs).unwrap();
        assert_eq!(json["decision"], serde_json::Value::Null);
        assert_eq!(json["players"][0]["hand"]["known"], serde_json::json!([]));
        assert!(!json.to_string().contains("Card"), "{json}");
    }

    #[test]
    fn empty_stack_aborts_the_game() {
        let mut state =
            GameState::with_decks(all_basic(), [Vec::new(), Vec::new()], [0; 32]).unwrap();
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::NoFrame))
        );
    }

    /// 2 回の判断で、上限が `max_decisions` の対戦を終わりまで進める。
    fn play_two_decisions(max_decisions: Option<u32>) -> (GameState, StepResult) {
        let mut state = waiting_state(2, 2).with_config(GameConfig {
            max_decisions,
            ..GameConfig::default()
        });
        loop {
            match state.step() {
                StepResult::Decision(decision) => state.apply(decision.choices()[0]).unwrap(),
                result @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
                    return (state, result);
                }
            }
        }
    }

    #[test]
    fn game_ends_normally_with_exactly_the_limit_of_decisions() {
        for max_decisions in [None, Some(2), Some(3)] {
            let (state, result) = play_two_decisions(max_decisions);
            assert_eq!(result, StepResult::Finished(Outcome::Win(PlayerId::P0)));
            assert_eq!(state.decisions(), 2);
        }
    }

    #[test]
    fn game_over_the_decision_limit_is_aborted() {
        // docs/design-runtime.md 3.2：上限に達した対戦は、引き分けではなく打ち切りにする。
        for (max_decisions, answered) in [(0, 0), (1, 1)] {
            let (mut state, result) = play_two_decisions(Some(max_decisions));
            let aborted = StepResult::Finished(Outcome::Aborted(AbortReason::DecisionLimit));
            assert_eq!(result, aborted);
            assert_eq!(state.decisions(), answered);
            assert_eq!(state.step(), aborted);
            assert_eq!(state.apply(Choice::Done), Err(ChoiceError::NotWaiting));
        }
    }

    #[test]
    fn lowering_the_limit_while_waiting_rejects_the_answer() {
        let mut state = waiting_state(2, 2);
        let pending = decision(&mut state);
        state.apply(pending.choices()[0]).unwrap();
        let pending = decision(&mut state);
        let mut state = state.with_config(GameConfig {
            max_decisions: Some(1),
            ..GameConfig::default()
        });
        let before = state.clone();
        assert_eq!(state.observe(PlayerId::P0).decision(), None);
        assert_eq!(
            state.apply(pending.choices()[0]),
            Err(ChoiceError::NotWaiting)
        );
        assert_eq!(state, before);
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::DecisionLimit))
        );
    }

    #[test]
    fn decision_count_and_limit_survive_save_and_restore() {
        let mut state = waiting_state(2, 2).with_config(GameConfig {
            max_decisions: Some(1),
            ..GameConfig::default()
        });
        let pending = decision(&mut state);
        state.apply(pending.choices()[0]).unwrap();
        let mut restored = restore_json(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(restored.decisions(), 1);
        assert_eq!(restored.config(), state.config());
        assert_eq!(
            restored.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::DecisionLimit))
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
    fn the_offered_decision_is_remembered_until_the_state_changes() {
        let mut state = waiting_state(1, 1);
        let before = decision(&mut state);
        assert_eq!(state.offered(), Some(&before));
        assert_eq!(state.clone().offered(), Some(&before));
        assert!(state.offered_is_current());

        // 判断待ちの間に盤面を変えても、古い選択肢は使わない。
        let Choice::Card(card) = before.choices()[0] else {
            panic!("カードを選ぶ判断のはず");
        };
        let at = |zone| Location::new(PlayerId::P0, zone);
        state
            .move_card(card, at(Zone::Hand), at(Zone::Discard))
            .unwrap();
        assert_eq!(state.offered(), None);
        assert_eq!(
            state.apply(Choice::Card(card)),
            Err(ChoiceError::NotOffered(Choice::Card(card)))
        );
        let after = decision(&mut state);
        assert!(!after.offers(Choice::Card(card)));

        // 覚えた判断が食い違えば、不変条件の違反になる。
        state.remember_offered(before);
        assert!(
            state
                .check_invariants()
                .unwrap_err()
                .contains(&crate::state::InvariantViolation::StaleDecision)
        );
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
        let mut restored = restore_json(&json).unwrap();
        assert_eq!(restored, state);

        let card = hand(&state)[0];
        state.apply(Choice::Card(card)).unwrap();
        restored.apply(Choice::Card(card)).unwrap();
        assert_eq!(decision(&mut restored), decision(&mut state));
        assert_eq!(restored, state);
    }

    /// 保存データの中で、プレイヤー 0 の手札の `card` をトラッシュへ移す。両者が知る。
    fn discard_in_json(value: &mut serde_json::Value, card: CardIdx) {
        value["cards"][usize::from(card.0)]["known"] = serde_json::json!([true, true]);
        let player = &mut value["players"][0];
        player["hand"]
            .as_array_mut()
            .unwrap()
            .retain(|v| *v != serde_json::json!(card.0));
        player["discard"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!(card.0));
    }

    #[test]
    fn restored_decision_follows_the_restored_board() {
        let mut state = waiting_state(0, 2);
        decision(&mut state);
        let [a, b, c] = hand(&state)[..] else {
            panic!("手札が 3 枚ではない");
        };
        // 判断は保存せず盤面から作り直すので、盤面だけを書き換えても食い違わない。
        let mut value = serde_json::to_value(&state).unwrap();
        discard_in_json(&mut value, b);
        let mut restored = restore(value).unwrap();
        assert_eq!(
            decision(&mut restored).choices(),
            [Choice::Card(a), Choice::Card(c), Choice::Done]
        );
        assert_eq!(
            restored.apply(Choice::Card(b)),
            Err(ChoiceError::NotOffered(Choice::Card(b)))
        );
    }

    #[test]
    fn restoring_a_waiting_state_without_choices_fails() {
        let mut state = waiting_state(0, 2);
        decision(&mut state);
        let mut value = serde_json::to_value(&state).unwrap();
        for card in hand(&state) {
            discard_in_json(&mut value, card);
        }
        let error = restore(value).unwrap_err();
        assert!(error.to_string().contains("NoDecision"), "{error}");
    }

    #[test]
    fn waiting_without_choices_aborts_instead_of_panicking() {
        // 復元では拒むので、ルールの処理の不具合でだけ起きる。
        let mut state =
            GameState::with_decks(all_basic(), [Vec::new(), Vec::new()], [0; 32]).unwrap();
        state.stack_mut().progress = Progress::Waiting(Frame::Test(TestFrame::PickToBench {
            player: PlayerId::P0,
            picks: Picks::new(0, 2).unwrap(),
        }));
        let snapshot = state.clone();
        assert_eq!(state.apply(Choice::Done), Err(ChoiceError::NotWaiting));
        assert_eq!(state, snapshot);
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::NoChoices))
        );
    }

    #[test]
    fn internal_error_while_running_aborts_instead_of_panicking() {
        let mut state =
            GameState::with_decks(all_basic(), [Vec::new(), Vec::new()], [0; 32]).unwrap();
        state.push_frame(Frame::Test(TestFrame::MoveMissingCard));
        let unknown = ZoneError::UnknownCard(CardIdx(999));
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
                InternalError::Zone(unknown)
            )))
        );
    }

    #[test]
    fn internal_error_while_answering_aborts_instead_of_panicking() {
        let mut state = waiting_state(0, 2);
        decision(&mut state);
        // 選択肢を作るときには見ていないベンチの枠を 0 にして、答えたときの移動を失敗させる。
        state.set_bench_capacity(PlayerId::P0, 0).unwrap();
        let card = hand(&state)[0];
        assert_eq!(state.apply(Choice::Card(card)), Ok(()));
        let bench = Location::new(PlayerId::P0, Zone::Bench);
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
                InternalError::Zone(ZoneError::LocationFull(bench))
            )))
        );
    }

    /// `frame` を積んで、プレイヤー 0 の勝ちで終わる状態。手札は [`waiting_state`] と同じ 3 枚。
    fn state_running(frame: TestFrame) -> GameState {
        let mut state = waiting_state(0, 0);
        state.stack_mut().frames.pop();
        state.push_frame(Frame::Test(frame));
        state
    }

    #[test]
    fn processing_without_a_decision_is_aborted_at_the_limit() {
        // Finish の前に、Spin が remaining + 1 回処理される。
        let ok = MAX_RUNS_WITHOUT_DECISION - 2;
        let mut state = state_running(TestFrame::Spin { remaining: ok });
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
        let mut state = state_running(TestFrame::Spin { remaining: ok + 1 });
        let aborted = StepResult::Finished(Outcome::Aborted(AbortReason::SpinLimit));
        assert_eq!(state.step(), aborted);
        assert!(state.has_frame(
            |frame| *frame == Frame::Test(TestFrame::Finish(Outcome::Win(PlayerId::P0)))
        ));
        assert_eq!(state.step(), aborted);
    }

    #[test]
    fn the_limit_counts_only_within_one_step() {
        // 判断を挟めば数え直すので、合わせて上限を超えても打ち切らない。
        let mut state = waiting_state(0, 2);
        state.push_frame(Frame::Test(TestFrame::Spin {
            remaining: MAX_RUNS_WITHOUT_DECISION - 1,
        }));
        decision(&mut state);
        state.apply(Choice::Done).unwrap();
        state.push_frame(Frame::Test(TestFrame::Spin {
            remaining: MAX_RUNS_WITHOUT_DECISION - 2,
        }));
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "状態の不変条件の違反：[WrongOwner")]
    fn step_that_breaks_an_invariant_panics_in_debug_builds() {
        let mut state = state_running(TestFrame::MisplaceHandCard);
        state.step();
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "状態の不変条件の違反：[WrongOwner")]
    fn apply_that_breaks_an_invariant_panics_in_debug_builds() {
        let mut state = state_running(TestFrame::PickToOpponentHand {
            player: PlayerId::P0,
        });
        let card = decision(&mut state).choices()[0];
        let _ = state.apply(card);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "カードの総数か、カードの ID・持ち主が変わった：10 枚から 11 枚")]
    fn step_that_changes_the_number_of_cards_panics_in_debug_builds() {
        let mut state = state_running(TestFrame::AddCard);
        state.step();
    }

    #[test]
    fn a_state_broken_before_step_is_not_blamed_on_step() {
        // 壊したのは step の外なので、step は進める。復元は壊れた状態を拒むので、
        // こうした状態はクレートの中でしか作れない。
        let mut state = state_running(TestFrame::Finish(Outcome::Win(PlayerId::P1)));
        let card = hand(&state)[0];
        move_to_opponent_hand(&mut state, PlayerId::P0, card).unwrap();
        assert!(state.check_invariants().is_err());
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P1))
        );
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_builds_do_not_check_invariants_after_step() {
        // 大量の対戦の速さのため、リリースビルドでは確かめない。
        let mut state = state_running(TestFrame::MisplaceHandCard);
        assert_eq!(
            state.step(),
            StepResult::Finished(Outcome::Win(PlayerId::P0))
        );
        assert!(state.check_invariants().is_err());
    }
}
