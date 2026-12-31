//! 一人回し。1 人でデッキの動きを確かめる対戦で、ルールの処理はふつうの対戦と同じものを使う。
//!
//! [`GameSetup::with_solo`] で始めた対戦だけが一人回しになる。始めたあとに切り替える口は無い。
//!
//! 戻すときは、行ったことの記録を対戦の始めからやり直す。偶然はすべてシードから決まるので、同じ所では
//! 同じ様子になり、保存も記録だけで済む。

use std::fmt;
use std::sync::Arc;

use ptcg_engine::{
    CardCatalog, CardId, ChanceOutcome, Choice, DecisionKind, EventRecording, GameConfig,
    GameState, NewGameError, PendingDecision, PlayerId, StepResult,
};
use serde::{Deserialize, Serialize};

use super::{Answer, ForfeitReason, Game, GameSetup, Revision, Session, View};

/// 一人回しの設定。プレイヤー 0 が本人、プレイヤー 1 が相手の席になる。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SoloSetup {
    /// 相手の動き。
    pub opponent: SoloOpponent,
    /// 先攻のプレイヤー。決めなければ、ふつうの対戦と同じくコインと判断で決まる。決めれば、コインの結果に
    /// よらず、判断も出ない。
    pub first: Option<PlayerId>,
    /// プレイヤー 0 と 1 の、最初の手札に入れるカード。残りは無作為に決まる。空なら、ふつうに配る。
    ///
    /// たねポケモンが無いときの扱いは [`GameState::with_opening_hands`] のとおり。
    pub opening_hands: [Vec<CardId>; 2],
}

impl SoloSetup {
    /// 何もしない相手と、ふつうに始める。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 相手の動きを決める。
    #[must_use]
    pub fn with_opponent(self, opponent: SoloOpponent) -> Self {
        Self { opponent, ..self }
    }

    /// 先攻を決める。
    #[must_use]
    pub fn with_first(self, first: PlayerId) -> Self {
        Self {
            first: Some(first),
            ..self
        }
    }

    /// `player` の最初の手札に入れるカードを決める。
    #[must_use]
    pub fn with_opening_hand(mut self, player: PlayerId, cards: Vec<CardId>) -> Self {
        let [p0, p1] = &mut self.opening_hands;
        *match player {
            PlayerId::P0 => p0,
            PlayerId::P1 => p1,
        } = cards;
        self
    }
}

/// 一人回しの相手の動き。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SoloOpponent {
    /// 番が来たら、すぐに終える。ほかの判断は、断れるなら断り、断れなければ最初の選択肢を選ぶ。すぐに
    /// 対戦が終わらないように、準備ではたねポケモンを出せるだけベンチに出す。
    ///
    /// 答えはエンジンが行うので、[`Waiting`](super::Waiting) に相手の判断は出ない。
    #[default]
    Idle,
    /// 自分で動かす。相手の番にも、[`Game::apply`] にプレイヤー 1 の答えを渡す。
    Manual,
}

/// どこまで戻すか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rewind {
    /// 最後に行ったこと 1 つの前。
    Step,
    /// 今の番の始め。もう番の始めにいれば、前の番の始め。何もしない相手の番は飛ばす。
    Turn,
    /// [`SoloStatus::step`] がこの数だった所。0 なら対戦の始め。
    To(usize),
}

/// 一人回しの操作を受け付けなかった理由。対戦は変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SoloError {
    /// 一人回しではない。
    NotSolo,
    /// 戻す先が無い。
    NoSuchPoint,
    /// 番の中の行動を選ぶ所ではない。
    NotMainAction,
    /// 記録のとおりに進められない。エンジンの不具合か、書き換えられた保存。
    BrokenRecord,
}

impl fmt::Display for SoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SoloError::NotSolo => "一人回しではない",
            SoloError::NoSuchPoint => "戻す先が無い",
            SoloError::NotMainAction => "番の中の行動を選ぶときだけ行える",
            SoloError::BrokenRecord => "記録のとおりに進められない",
        })
    }
}

impl std::error::Error for SoloError {}

/// 一人回しの、戻せる所。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SoloStatus {
    /// これまでに行ったことの数。確定した答え 1 回、コインの結果、投了、[`Game::shuffle_unseen`] を
    /// 1 つと数える。
    pub step: usize,
    /// 番の始めの所。起きた順。
    pub turns: Vec<TurnStart>,
    /// 戻した回数。増えていたら、出来事は [`View::next_event`](super::View::next_event) より前だけが
    /// 残っているので、画面にためた分もそこまでにする。
    pub rewinds: u64,
}

/// 番の始めの所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnStart {
    /// 何番目の番か。
    pub turn: u32,
    /// この番の最初の判断が出たときの [`SoloStatus::step`]。
    pub step: usize,
}

/// 一人回しの対戦が持つ、始め方と記録。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Solo {
    decks: [Vec<CardId>; 2],
    seed: [u8; 32],
    config: GameConfig,
    setup: SoloSetup,
    steps: Vec<Step>,
    turns: Vec<TurnStart>,
    rewinds: u64,
}

/// 外から行ったこと 1 つ。何もしない相手の答えは、記録しなくても同じになる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Step {
    Answer(PlayerId, Vec<Choice>),
    Chance(ChanceOutcome),
    Forfeit(PlayerId, ForfeitReason),
    Shuffle([u8; 32]),
}

impl Solo {
    pub(super) fn new(setup: &GameSetup, solo: SoloSetup) -> Self {
        Self {
            decks: setup.decks.clone(),
            seed: setup.seed,
            config: setup.config,
            setup: solo,
            steps: Vec::new(),
            turns: Vec::new(),
            rewinds: 0,
        }
    }

    pub(super) fn into_session(self) -> Session {
        Session {
            solo: Some(self),
            ..Session::default()
        }
    }

    /// まだ何も進めていない状態。
    pub(super) fn start(&self, catalog: Arc<dyn CardCatalog>) -> Result<GameState, NewGameError> {
        let hands = self.setup.opening_hands.clone();
        let state = GameState::with_opening_hands(catalog, self.decks.clone(), self.seed, hands)?;
        let mut state = state.with_config(self.config);
        state.set_event_recording(EventRecording::On);
        Ok(state)
    }

    /// 人に聞かずに答える判断なら、その答え。
    fn automatic(&self, decision: &PendingDecision) -> Option<Choice> {
        let player = decision.player();
        // 先攻を指定しているなら、変わらないようにする。
        if decision.kind() == DecisionKind::FirstTurnCard && self.setup.first.is_some() {
            return Some(Choice::No);
        }
        if decision.kind() == DecisionKind::ChooseTurnOrder
            && self.steps.is_empty()
            && let Some(first) = self.setup.first
        {
            return Some(if first == player {
                Choice::GoFirst
            } else {
                Choice::GoSecond
            });
        }
        match self.setup.opponent {
            SoloOpponent::Idle if player == PlayerId::P1 => idle_choice(decision),
            SoloOpponent::Idle | SoloOpponent::Manual => None,
        }
    }
}

/// 何もしない相手の答え。
fn idle_choice(decision: &PendingDecision) -> Option<Choice> {
    const DECLINING: [Choice; 5] = [
        Choice::EndTurn,
        Choice::Done,
        Choice::No,
        Choice::Count(0),
        Choice::GoSecond,
    ];
    let first = decision.choices().first().copied();
    if decision.kind() == DecisionKind::SetupBench {
        return first;
    }
    let declined = DECLINING
        .into_iter()
        .find(|&c| decision.choices().contains(&c));
    declined.or(first)
}

impl Game {
    /// 一人回しなら、戻せる所。ふつうの対戦なら `None`。
    #[must_use]
    pub fn solo(&self) -> Option<SoloStatus> {
        let solo = self.session.solo.as_ref()?;
        Some(SoloStatus {
            step: solo.steps.len(),
            turns: solo.turns.clone(),
            rewinds: solo.rewinds,
        })
    }

    /// 前の所まで戻す。引いたあとやコインのあとでも戻せ、同じ手を選べば同じ結果になる。終わった対戦も
    /// 戻せる。一人回しだけで使える。
    ///
    /// 判断の番号は戻さずに増やすので、戻す前の画面からの答えは
    /// [`Refusal::Stale`](super::Refusal::Stale) になる。出来事は、戻した所までのものだけが残る。
    ///
    /// # Errors
    ///
    /// 一人回しでないとき、戻す先が無いとき。対戦は変わらない。
    pub fn rewind(&mut self, to: Rewind) -> Result<(), SoloError> {
        let (Some(solo), Some(start)) = (&self.session.solo, &self.start) else {
            return Err(SoloError::NotSolo);
        };
        let now = solo.steps.len();
        let to = match to {
            Rewind::Step => now.checked_sub(1),
            Rewind::Turn => {
                let mut steps = solo.turns.iter().rev().map(|turn| turn.step);
                steps.find(|&step| step < now)
            }
            Rewind::To(step) => Some(step).filter(|&step| step < now),
        };
        let to = to.ok_or(SoloError::NoSuchPoint)?;
        let fresh = Solo {
            steps: Vec::new(),
            turns: Vec::new(),
            rewinds: solo.rewinds.saturating_add(1),
            ..solo.clone()
        };
        let mut next = Self::begin(start.clone(), self.cards, fresh.into_session());
        for step in solo.steps.iter().take(to) {
            next.repeat(step).ok_or(SoloError::BrokenRecord)?;
        }
        next.session.revisions = self
            .session
            .revisions
            .map(|number| number.saturating_add(1));
        for player in PlayerId::ALL {
            next.forget_events(player, self.events(player).forgotten);
        }
        *self = next;
        Ok(())
    }

    /// 今の場面から、それぞれの山札とサイドのうち、持ち主に見えないカードの並びだけを `seed` で変える。
    /// 手札と、これから出るコインは変わらない。[`Game::rewind`] で取り消せる。一人回しだけで使える。
    ///
    /// 両者の判断の番号が増えるので、画面は [`Game::view`] を読み直す。
    ///
    /// # Errors
    ///
    /// 一人回しでないとき、番の中の行動を選ぶ所でないとき。対戦は変わらない。
    pub fn shuffle_unseen(&mut self, seed: [u8; 32]) -> Result<(), SoloError> {
        if self.session.solo.is_none() {
            return Err(SoloError::NotSolo);
        }
        if !self.state.shuffle_unseen(seed) {
            return Err(SoloError::NotMainAction);
        }
        self.result = self.state.step();
        self.advance(None, &[]);
        self.finish_step(|| Step::Shuffle(seed));
        Ok(())
    }

    /// 両方の席の [`Game::view`]。`from` は、プレイヤー 0 と 1 の出来事の番号。一人回しだけで使える。
    ///
    /// 対戦のサーバーは、両方を見たいという頼みにはこれを使い、[`Game::view`] には、つないできた本人の席
    /// だけを渡す。
    ///
    /// # Errors
    ///
    /// 一人回しでないとき。
    pub fn view_both(&self, from: [usize; 2]) -> Result<[View; 2], SoloError> {
        if self.session.solo.is_none() {
            return Err(SoloError::NotSolo);
        }
        let [p0, p1] = from;
        Ok([self.view(PlayerId::P0, p0), self.view(PlayerId::P1, p1)])
    }

    /// 外から行ったことが 1 つ済んだ。一人回しなら記録し、人に聞かない判断を進める。
    pub(super) fn finish_step(&mut self, step: impl FnOnce() -> Step) {
        if let Some(solo) = &mut self.session.solo {
            solo.steps.push(step());
            self.settle();
        }
    }

    /// 一人回しで、人に聞かない判断に答え、次に待つ所まで進める。
    pub(super) fn settle(&mut self) {
        while let Some(player) = self.answer_automatically() {
            self.result = self.state.step();
            let log = self.state.take_events();
            self.advance(player, &[log]);
        }
        // 山札を引けずに終わった番など、判断が出ないまま終わった番には戻れない。
        if matches!(self.result, StepResult::Finished(_)) {
            return;
        }
        let turn = self.state.turn().map(|turn| turn.number());
        if let (Some(solo), Some(turn)) = (&mut self.session.solo, turn)
            && solo.turns.last().is_none_or(|last| last.turn != turn)
        {
            let step = solo.steps.len();
            solo.turns.push(TurnStart { turn, step });
        }
    }

    /// 人に聞かない判断なら答える。答えたら、そのプレイヤーを返す（コインなら `None`）。
    fn answer_automatically(&mut self) -> Option<Option<PlayerId>> {
        let solo = self.session.solo.as_ref()?;
        match &self.result {
            StepResult::Decision(decision) => {
                let (player, choice) = (decision.player(), solo.automatic(decision)?);
                self.state.apply(choice).ok()?;
                Some(Some(player))
            }
            // 何も行っていないうちのコインは、先攻・後攻を選ぶプレイヤーを決めるもの。
            StepResult::Chance(_) if solo.steps.is_empty() && solo.setup.first.is_some() => {
                self.state.apply_chance(ChanceOutcome::Heads).ok()?;
                Some(None)
            }
            StepResult::Chance(_) | StepResult::Finished(_) => None,
        }
    }

    /// 記録した 1 つを、もう一度行う。
    fn repeat(&mut self, step: &Step) -> Option<()> {
        match step {
            Step::Answer(player, choices) => {
                let revision: Revision = self.revision(*player);
                let answer = Answer::new(revision, choices.clone());
                self.apply(*player, &answer).ok()
            }
            Step::Chance(outcome) => self.apply_chance(*outcome).ok(),
            Step::Forfeit(loser, reason) => self.forfeit(*loser, *reason).then_some(()),
            Step::Shuffle(seed) => self.shuffle_unseen(*seed).ok(),
        }
    }
}

#[cfg(test)]
mod tests;
