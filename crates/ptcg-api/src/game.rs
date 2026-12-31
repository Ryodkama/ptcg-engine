//! 1 つの対戦を、判断ごとに進める口。画面、ボット、対戦のサーバーが使う。
//!
//! [`Game`] は審判で、相手の手札や山札の並びも含む。画面には渡さず、[`Game::view`] と [`Game::preview`] の
//! 結果だけを JSON にして渡す。画面からは [`Answer`] を受け取る。通信、認証、時計は扱わない。
//!
//! 使う順は次のとおり。`examples/json_table` が、この口だけで対戦を最後まで進める。
//!
//! 1. [`Game::view`] を、それぞれのプレイヤーに渡す。つなぎ直した画面にも、これだけで足りる。
//! 2. 何枚か選ぶ間は、選んだ答えの列を画面が持ち、変えるたびに [`Game::preview`] で続きを見る。1 つを
//!    外すには、列から除いて渡し直す。
//! 3. [`Game::apply`] で確定する。

mod replay;
mod solo;
mod timeline;

use std::fmt;
use std::sync::Arc;

use ptcg_engine::{
    AbortReason, CardCatalog, CardId, ChanceNode, ChanceOutcome, Choice, ChoiceCopies, ChoiceError,
    DeterminizeError, Event, EventLog, EventRecording, GameConfig, GameState, InformationSet,
    NewGameError, Observation, Outcome, PlayerId, StepResult,
};
use serde::de::Error as _;
use serde::{Deserialize, Serialize};

use replay::ReplayLog;
pub use replay::{
    Checkpoint, Digest, Mismatch, MismatchKind, Played, REPLAY_FORMAT, Replay, ReplayError,
    ReplayStep, Seed,
};
pub use solo::{Rewind, SoloError, SoloOpponent, SoloSetup, SoloStatus, TurnStart};
use solo::{Solo, Step};
pub use timeline::{
    CardLabel, FullFrame, FullTimeline, HiddenCards, PlayerFrame, PlayerTimeline, TIMELINE_FORMAT,
};

/// 画面とやり取りする JSON の形の版。[`View`]、[`Preview`]、[`Answer`] のどれかの形を変えたら上げる。
/// 2 で [`Event::DamageCountersMoved`] を、3 で [`Event::HandAbilityUsed`] を足した。4 で
/// [`Event::AbilityUsed`] にどうぐ（`of`）を、対戦の状況に VSTAR パワーを使ったかを足した。5 で
/// ロストゾーンを、6 で効果で持った特性を、7 で GX ワザを使ったかを、8 で選択肢ごとの行き先（`by_choice`）を、
/// 9 で場にも手札にも無いカードを使う判断、[`Event::UsedOutsidePlay`]、ジャンケンを、10 でとったサイドを使う判断を、
/// 11 で [`Choice::PlayTogether`]、ポケモンの前の番の記録、使ったポケモンがいるあいだ続く効果を、
/// 12 で、バトル場でワザのダメージを受けたかを、
/// 13 で、スタジアムの向きと [`Choice::PlayTurned`] を、
/// 14 で、組み合わせて 1 匹になっているカード（`united_with`）を、
/// 15 で、同じ番に使った最後より前のワザ（`earlier_attacks`）、使ったワザの効果で GX ワザを使ったか、ウラのポケモンのタイプを答える判断、
/// [`Event::TypeAnswered`] を、
/// 16 で、使えば先攻になるカードをデッキから使うかの判断（[`DecisionKind::FirstTurnCard`]）を、
/// 17 で、コインの結果を選ぶ判断を、
/// 18 で、使ったプレイヤーに代わって選ぶ相手（`decider`）を足した。
pub const VIEW_FORMAT: u32 = 18;

/// 保存の形の版。形を変えたら上げる。2 で一人回しを、3 で
/// [`Event::DamageCountersMoved`] を、4 で [`Event::HandAbilityUsed`] を、5 で VSTAR パワーと、続けて行う番を、
/// 6 でロストゾーンを、7 で受けたワザのダメージに、それを聞く効果を、8 で効果で持った特性を、9 で GX ワザを使ったかを、
/// 10 で場にも手札にも無いカードを使う判断、[`Event::UsedOutsidePlay`]、ジャンケンを、
/// 11 で特性をなくす効果などが働き始めた順を、12 で出来事に手札から出たかを、
/// きぜつの記録に、ダメージを受ける前の HP がまんたんだったかを、13 でとったサイドを使う判断を、
/// 14 で前の番の記録と、使ったポケモンがいるあいだ続く効果を、15 でバトル場でワザのダメージを受けたかを、
/// 16 でスタジアムの向きと、かかっている効果をなくしたあとも残る効果を、
/// 17 で、相手が投げたコインの投げなおしと、投げなおせなくなった記録を、
/// 18 で、コインで減るダメージと、トラッシュで使った特性の記録を、
/// 19 できぜつの記録に、きぜつするときの場所で決まるサイドの枚数を、ワザの途中に、使い始めたときの HP を、
/// プレイヤーが受けている効果に、GX ワザの効果かを、
/// 20 で、何枚かを組み合わせたポケモンを、
/// 21 できぜつの記録に、ロストゾーンに置くかを、
/// 22 で、番のはじめに引いたもう 1 枚のカードと、使えるワザ、引く枚数、スタジアムの効果を変える効果を、
/// 23 で、同じ番に使った最後より前のワザ、使ったワザの効果で GX ワザを使ったか、きぜつしたポケモンの行き先を変える効果の
/// 順番、次のバトルポケモンを相手が選ぶか、ウラのポケモンのタイプを答える判断を、
/// 24 で、ポケモンのカードがどうぐやエネルギーとしてつくことと、上にかさねたポケモンの下のカードを、
/// 25 で、コインの結果を選ぶ判断を、
/// 26 で、使ったプレイヤーに代わって選ぶ相手を足した。
const SAVE_FORMAT: u32 = 26;

/// 読める最も古い形の版。足したものが無いだけで、ほかは今と同じ。
const OLDEST_SAVE_FORMAT: u32 = 1;

/// 対戦の始め方。項目を足しても使う側が変わらないように、[`GameSetup::new`] から作る。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GameSetup {
    /// プレイヤー 0 と 1 のデッキ。
    pub decks: [Vec<CardId>; 2],
    /// すべてのコインと山札の並びを決める値。サーバーでは推測できない値にし、画面に渡さない。
    pub seed: [u8; 32],
    /// ルールの設定。
    pub config: GameConfig,
    /// 一人回しの設定。`None` なら、ふつうの対戦。
    pub solo: Option<SoloSetup>,
}

impl GameSetup {
    /// ふつうの対戦。
    #[must_use]
    pub fn new(decks: [Vec<CardId>; 2], seed: [u8; 32]) -> Self {
        Self {
            decks,
            seed,
            config: GameConfig::default(),
            solo: None,
        }
    }

    /// ルールの設定を変える。
    #[must_use]
    pub fn with_config(self, config: GameConfig) -> Self {
        Self { config, ..self }
    }

    /// 一人回しにする。対戦のサーバーでは使わない。
    #[must_use]
    pub fn with_solo(self, solo: SoloSetup) -> Self {
        Self {
            solo: Some(solo),
            ..self
        }
    }
}

/// 対戦が、次に何を待っているか。どちらのプレイヤーにも見せてよい。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Waiting {
    /// このプレイヤーの答え。何を選ぶかは、本人の観測の [`Observation::decision`] で分かる。
    Decision(PlayerId),
    /// コインの結果。[`ChanceMode::External`](crate::ChanceMode::External) のときだけ。
    Chance(ChanceNode),
    /// 何も待っていない。対戦が終わった。
    Finished(End),
}

/// 対戦の終わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum End {
    /// ルールで勝敗が決まり、このプレイヤーが勝った。
    Win(PlayerId),
    /// 引き分け。
    Draw,
    /// ルールの外の理由で、`loser` の負けにした。
    Forfeit {
        /// 負けたプレイヤー。
        loser: PlayerId,
        /// 理由。
        reason: ForfeitReason,
    },
    /// 判断か処理の数の上限で打ち切った。
    LimitReached,
    /// エンジンの不具合で続けられない。詳しくは [`Game::fault`]。
    Fault,
}

/// ルールの外で負けになった理由。どれにするかは呼ぶ側が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForfeitReason {
    /// 投了した。
    Conceded,
    /// 持ち時間が切れた。
    TimeOut,
    /// 接続が切れてもどらない、反則など。
    Other,
}

/// 1 人のプレイヤーの判断の番号。本人が答えたとき、コインの結果が出たとき、対戦が終わったときに増える。
/// 一人回しで [`Game::rewind`] か [`Game::shuffle_unseen`] を行ったときも増える。
///
/// 相手が答えても増えない。選べるものが無い判断は飛ばすので、増えた数で相手の手札が分かってしまうため。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Revision(pub u64);

/// 画面からの答え。続けて選ぶものは、まとめて送れる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// 画面が使う形の版（[`VIEW_FORMAT`]）。
    pub format: u32,
    /// 答える判断の [`View::revision`]。
    pub revision: Revision,
    /// 選んだ順の答え。
    pub choices: Vec<Choice>,
}

impl Answer {
    /// `revision` の判断への答え。
    #[must_use]
    pub fn new(revision: Revision, choices: Vec<Choice>) -> Self {
        Self {
            format: VIEW_FORMAT,
            revision,
            choices,
        }
    }
}

/// 答えを受け付けなかった理由。答えたプレイヤーに見せてよい。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Refusal {
    /// 画面と形の版が違う。
    Format {
        /// こちらの版。
        expected: u32,
    },
    /// 今の判断への答えではない。
    Stale {
        /// 今の番号。
        current: Revision,
    },
    /// 答えたプレイヤーの判断を待っていない。
    NotYourDecision,
    /// 答えが 1 つも無い。
    Empty,
    /// 選べない答え。
    Choice(ChoiceError),
    /// ここまでの答えは選べるが、その先は確定しないと見せられない。コインの結果か、見えていなかったカードが
    /// 分かるか、本人の判断が続かないとき。
    CommitRequired,
}

/// 答えを受け付けなかった所と理由。対戦は変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ApplyError {
    /// [`Answer::choices`] の中の位置（0 から）。
    pub index: usize,
    /// 理由。
    pub reason: Refusal,
}

impl fmt::Display for ApplyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} 番目の答え: ", self.index)?;
        match self.reason {
            Refusal::Format { expected } => write!(f, "形の版が違う（{expected} にする）"),
            Refusal::Stale { current } => {
                write!(f, "今の判断への答えではない（今は {}）", current.0)
            }
            Refusal::NotYourDecision => write!(f, "このプレイヤーの判断を待っていない"),
            Refusal::Empty => write!(f, "答えが無い"),
            Refusal::Choice(error) => error.fmt(f),
            Refusal::CommitRequired => write!(f, "この先は、確定しないと分からない"),
        }
    }
}

impl std::error::Error for ApplyError {}

/// 1 人の画面に出すものすべて。相手だけが知ることは含まない。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// 形の版（[`VIEW_FORMAT`]）。
    pub format: u32,
    /// 見ているプレイヤーの判断の番号。[`Answer`] に付けて返す。相手が進めても変わらない。
    pub revision: Revision,
    /// 次に待っているもの。相手が答えるたびに画面へ送ると、相手の判断の数と、かかった時間が分かる。
    pub waiting: Waiting,
    /// 盤面と、本人が答える番なら判断。
    pub observation: Observation,
    /// 選択肢ごとの、同じカードの 1 枚 1 枚。並びは判断の選択肢と同じ。本人の番でなければ空。
    pub choices: Vec<ChoiceCopies>,
    /// `events` の最初の出来事の番号。頼んだ番号より後なら、その間は [`Game::forget_events`] で捨てた。
    pub events_from: usize,
    /// 本人に見える形の出来事。起きた順。
    pub events: Vec<Event>,
    /// 次に [`Game::view`] に渡す番号。
    pub next_event: usize,
}

/// 確定する前に見る、答えたあとの様子。相手だけが知ることは含まない。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preview {
    /// 答えたあとの様子。[`Observation::decision`] に、続けて答える本人の判断が必ずある。その
    /// [`picks`](crate::PendingDecision::picks) で選んだ数と残りが、[`Observation::picked`] で、効果の中で
    /// 選んだカードが選んだ順に分かる。
    pub observation: Observation,
    /// 続けて選べる答え。[`View::choices`] と同じ形。[`Choice::Done`] があれば、ここでやめられる。
    pub choices: Vec<ChoiceCopies>,
}

/// 対戦を保存か復元できなかった理由。
#[derive(Debug)]
pub enum SaveError {
    /// [`Game::save`] の形でない。
    NotASave,
    /// 違う版で保存したもの。
    Version {
        /// 保存の形の版。
        format: u32,
        /// 保存したこのクレートの版。
        version: String,
    },
    /// 保存したときと、カードの定義が違う。
    Cards,
    /// JSON の誤りか、対戦の状態の食い違い。隠れた情報を含みうるので、プレイヤーに見せない。
    State(serde_json::Error),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::NotASave => write!(f, "対戦を保存したものでない"),
            SaveError::Version { format, version } => {
                write!(f, "版 {version}（形 {format}）で保存したものは読めない")
            }
            SaveError::Cards => write!(f, "保存したときとカードの定義が違う"),
            SaveError::State(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SaveError {}

impl From<serde_json::Error> for SaveError {
    fn from(error: serde_json::Error) -> Self {
        SaveError::State(error)
    }
}

/// 保存の 1 行目。2 行目に [`Session`]、3 行目に状態を書く。
#[derive(Serialize, Deserialize)]
struct SaveHeader {
    format: u32,
    version: String,
    /// [`CardCatalog::fingerprint`]。
    cards: Option<u64>,
}

/// 状態のほかに [`Game`] が持つもの。
///
/// 足した項目の無い保存も読めるように、無い項目は既定の値にする。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct Session {
    /// プレイヤー 0 と 1 の、判断の番号。
    revisions: [u64; 2],
    /// プレイヤー 0 と 1 の出来事。
    events: [Events; 2],
    forfeit: Option<(PlayerId, ForfeitReason)>,
    /// [`Game::replay`] のもと。一人回しと、持たない版で保存した対戦では `None`。
    replay: Option<ReplayLog>,
    /// 一人回しのときだけ持つ。
    #[serde(skip_serializing_if = "Option::is_none")]
    solo: Option<Solo>,
}

/// 1 人に見える出来事の列。
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
struct Events {
    /// 捨てた数。
    forgotten: usize,
    kept: Vec<Event>,
}

/// 1 つの対戦。いつも、答えかコインの結果を待つ所か、対戦の終わりまで進めてある。
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    state: GameState,
    result: StepResult,
    session: Session,
    cards: Option<u64>,
    /// 一人回しで、戻すときに使う、始める前の状態。
    start: Option<GameState>,
}

// サーバーで、対戦ごとに別のスレッドで動かせるように。
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<Game>();
};

impl Game {
    /// 対戦を始め、最初の判断まで進める。
    ///
    /// # Errors
    ///
    /// デッキか、一人回しの最初の手札の指定で、対戦を始められないとき。枚数などのデッキの決まりは
    /// 確かめない。
    pub fn new(catalog: Arc<dyn CardCatalog>, mut setup: GameSetup) -> Result<Self, NewGameError> {
        let cards = catalog.fingerprint();
        if let Some(solo) = setup.solo.take() {
            let solo = Solo::new(&setup, solo);
            let state = solo.start(catalog)?;
            return Ok(Self::begin(state, cards, solo.into_session()));
        }
        let session = Session {
            replay: Some(ReplayLog::new(setup.seed)),
            ..Session::default()
        };
        let state = GameState::new(catalog, setup.decks, setup.seed)?;
        let mut state = state.with_config(setup.config);
        state.set_event_recording(EventRecording::On);
        Ok(Self::begin(state, cards, session))
    }

    /// まだ何も進めていない `state` から、最初に待つ所まで進める。
    fn begin(mut state: GameState, cards: Option<u64>, session: Session) -> Self {
        let start = session.solo.is_some().then(|| state.clone());
        let result = state.step();
        let mut game = Self {
            state,
            result,
            session,
            cards,
            start,
        };
        let log = game.state.take_events();
        game.record(&log);
        game.settle();
        game
    }

    /// 次に待っているもの。
    #[must_use]
    pub fn waiting(&self) -> Waiting {
        let outcome = match &self.result {
            StepResult::Decision(decision) => return Waiting::Decision(decision.player()),
            StepResult::Chance(node) => return Waiting::Chance(node.clone()),
            StepResult::Finished(outcome) => outcome,
        };
        if let Some((loser, reason)) = self.session.forfeit {
            return Waiting::Finished(End::Forfeit { loser, reason });
        }
        Waiting::Finished(match outcome {
            Outcome::Win(player) => End::Win(*player),
            Outcome::Draw => End::Draw,
            Outcome::Aborted(AbortReason::DecisionLimit | AbortReason::SpinLimit) => {
                End::LimitReached
            }
            Outcome::Aborted(
                AbortReason::NoFrame | AbortReason::NoChoices | AbortReason::Internal(_),
            ) => End::Fault,
        })
    }

    /// [`End::Fault`] の詳しい理由。隠れた情報を含みうるので、記録にだけ使い、プレイヤーに見せない。
    #[must_use]
    pub fn fault(&self) -> Option<AbortReason> {
        match (&self.result, self.waiting()) {
            (StepResult::Finished(Outcome::Aborted(reason)), Waiting::Finished(End::Fault)) => {
                Some(*reason)
            }
            _ => None,
        }
    }

    /// `me` の判断の番号。
    #[must_use]
    pub fn revision(&self, me: PlayerId) -> Revision {
        let [p0, p1] = self.session.revisions;
        Revision(match me {
            PlayerId::P0 => p0,
            PlayerId::P1 => p1,
        })
    }

    /// `me` から見える対戦の様子。`me` が答える番なら、判断と選択肢も含む。同じプログラムの中で AI に
    /// 渡すときなど、[`Game::view`] のほかの部分が要らないときに使う。
    #[must_use]
    pub fn observe(&self, me: PlayerId) -> Observation {
        self.state.observe(me)
    }

    /// `me` に見えるものだけを残した対戦の様子。AI が、見えないカードを仮定して探索するときに渡す。
    ///
    /// # Errors
    ///
    /// 解決中の効果に、`me` に見えないカードが関わっているとき。
    pub fn information_set(&self, me: PlayerId) -> Result<InformationSet, DeterminizeError> {
        self.state.information_set(me)
    }

    /// `me` の画面に出すもの。出来事は `from` 番目（0 から）より後を付ける。
    ///
    /// 読んでも何も変わらないので、画面が落ちても、最後に受け取った番号から読み直せる。
    #[must_use]
    pub fn view(&self, me: PlayerId, from: usize) -> View {
        let events = self.events(me);
        let next_event = events.forgotten.saturating_add(events.kept.len());
        let events_from = from.clamp(events.forgotten, next_event);
        let skipped = events_from.saturating_sub(events.forgotten);
        View {
            format: VIEW_FORMAT,
            revision: self.revision(me),
            waiting: self.waiting(),
            observation: self.state.observe(me),
            choices: self.state.choice_copies(me),
            events_from,
            events: events.kept.iter().skip(skipped).copied().collect(),
            next_event,
        }
    }

    /// `me` の出来事のうち、`before` 番目より前のものを捨てる。長い対戦でメモリと保存を小さくするとき。
    pub fn forget_events(&mut self, me: PlayerId, before: usize) {
        let [p0, p1] = &mut self.session.events;
        let events = match me {
            PlayerId::P0 => p0,
            PlayerId::P1 => p1,
        };
        let count = before.saturating_sub(events.forgotten);
        let count = count.min(events.kept.len());
        events.kept.drain(..count);
        events.forgotten = events.forgotten.saturating_add(count);
    }

    fn events(&self, me: PlayerId) -> &Events {
        let [p0, p1] = &self.session.events;
        match me {
            PlayerId::P0 => p0,
            PlayerId::P1 => p1,
        }
    }

    /// `me` の答えを、すべて確かめてから行う。[`View::choices`] にある 1 枚 1 枚は、どれも受け付ける。
    ///
    /// 続きの答えがあるのに [`Refusal::CommitRequired`] になる列は受け付けない。失敗する列で先のことを
    /// 調べられないようにするため。
    ///
    /// # Errors
    ///
    /// 受け付けられない答えの位置と理由。どの答えも行わず、対戦は変わらない。
    pub fn apply(&mut self, me: PlayerId, answer: &Answer) -> Result<(), ApplyError> {
        self.check(me, answer)?;
        let Some((&last, before)) = answer.choices.split_last() else {
            return Err(ApplyError {
                index: 0,
                reason: Refusal::Empty,
            });
        };
        let mut next = self.follow(me, before)?;
        next.answer(me, before.len(), last)?;
        self.state = next.state;
        self.result = next.result;
        self.log_steps(answer.choices.iter().copied().map(ReplayStep::Choice));
        self.advance(Some(me), &next.logs);
        self.finish_step(|| Step::Answer(me, answer.choices.clone()));
        Ok(())
    }

    /// `me` が `answer` の順に答えたあとの様子。対戦は変えない。空の列なら今の様子。
    ///
    /// 確定するときは [`Game::apply`] に同じ答えを渡す。
    ///
    /// # Errors
    ///
    /// [`Game::apply`] と同じ。最後の答えの位置で [`Refusal::CommitRequired`] なら、列はすべて選べて、
    /// 確定するだけになっている。
    pub fn preview(&self, me: PlayerId, answer: &Answer) -> Result<Preview, ApplyError> {
        self.check(me, answer)?;
        let next = self.follow(me, &answer.choices)?;
        Ok(Preview {
            observation: next.state.observe(me),
            choices: next.state.choice_copies(me),
        })
    }

    fn check(&self, me: PlayerId, answer: &Answer) -> Result<(), ApplyError> {
        let reason = if answer.format != VIEW_FORMAT {
            Refusal::Format {
                expected: VIEW_FORMAT,
            }
        } else if answer.revision != self.revision(me) {
            Refusal::Stale {
                current: self.revision(me),
            }
        } else if self.waiting() != Waiting::Decision(me) {
            Refusal::NotYourDecision
        } else {
            return Ok(());
        };
        Err(ApplyError { index: 0, reason })
    }

    /// 写した状態で `choices` に答える。どれかの先を `me` に見せられなければ断る。相手の判断に移ったことも、
    /// 相手の手札で決まることがあるので（準備で出せるたねポケモンがあるかなど）、同じ理由で断る。
    fn follow(&self, me: PlayerId, choices: &[Choice]) -> Result<Branch, ApplyError> {
        let mut next = Branch {
            state: self.state.clone(),
            result: self.result.clone(),
            logs: Vec::with_capacity(choices.len()),
        };
        for (index, &choice) in choices.iter().enumerate() {
            next.answer(me, index, choice)?;
            let mine = matches!(&next.result, StepResult::Decision(d) if d.player() == me);
            if !mine || next.state.reveals_since(&self.state, me) {
                return Err(ApplyError {
                    index,
                    reason: Refusal::CommitRequired,
                });
            }
        }
        Ok(next)
    }

    /// 待っているコインの結果を与えて進める。
    ///
    /// # Errors
    ///
    /// コインの結果を待っていないとき。対戦は変わらない。
    pub fn apply_chance(&mut self, outcome: ChanceOutcome) -> Result<(), ChoiceError> {
        self.state.apply_chance(outcome)?;
        self.log_steps([ReplayStep::Chance(outcome)]);
        self.result = self.state.step();
        let log = self.state.take_events();
        self.advance(None, &[log]);
        self.finish_step(|| Step::Chance(outcome));
        Ok(())
    }

    /// 投了や時間切れなど、ルールの外の理由で、`loser` の負けにして対戦を終える。どちらの番でもよい。
    /// もう終わっていれば、何も変えずに `false` を返す。
    pub fn forfeit(&mut self, loser: PlayerId, reason: ForfeitReason) -> bool {
        if !self.state.forfeit(loser) {
            return false;
        }
        self.session.forfeit = Some((loser, reason));
        self.log_steps([ReplayStep::Forfeit { loser, reason }]);
        self.result = self.state.step();
        let log = self.state.take_events();
        self.advance(None, &[log]);
        self.finish_step(|| Step::Forfeit(loser, reason));
        true
    }

    /// `answered` は答えたプレイヤー。コインの結果など、両者に見えることで進んだなら `None`。
    fn advance(&mut self, answered: Option<PlayerId>, logs: &[EventLog]) {
        let finished = matches!(self.result, StepResult::Finished(_));
        for (player, revision) in PlayerId::ALL.into_iter().zip(&mut self.session.revisions) {
            if finished || answered.is_none_or(|answered| answered == player) {
                *revision = revision.saturating_add(1);
            }
        }
        for log in logs {
            self.record(log);
        }
    }

    /// 出来事を、プレイヤーごとの見え方にしてためる。
    fn record(&mut self, log: &EventLog) {
        for (player, events) in PlayerId::ALL.into_iter().zip(&mut self.session.events) {
            // 不具合の理由は、隠れたカードを指すことがある。
            let shown = |event: &Event| {
                !matches!(
                    event,
                    Event::GameEnded {
                        outcome: Outcome::Aborted(AbortReason::Internal(_))
                    }
                )
            };
            events
                .kept
                .extend(log.view(player).into_iter().filter(shown));
        }
    }

    /// 対戦を保存する。同じ版の [`Game::restore`] で、効果の途中の判断からでも続けられる。番号と出来事も含む。
    ///
    /// 相手の手札、山札の並び、これからのコインの結果も含むので、プレイヤーに渡さない。
    ///
    /// # Errors
    ///
    /// JSON にできないとき。
    pub fn save(&self) -> Result<Vec<u8>, SaveError> {
        let mut bytes = serde_json::to_vec(&SaveHeader {
            format: SAVE_FORMAT,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            cards: self.cards,
        })?;
        bytes.push(b'\n');
        serde_json::to_writer(&mut bytes, &self.session)?;
        bytes.push(b'\n');
        serde_json::to_writer(&mut bytes, &self.state)?;
        Ok(bytes)
    }

    /// 保存した対戦の続きを始める。カードの定義は保存しないので、保存したときと同じ `catalog` を渡す。
    ///
    /// # Errors
    ///
    /// 形か版かカードの定義が違うとき、壊れているとき。
    pub fn restore(catalog: Arc<dyn CardCatalog>, bytes: &[u8]) -> Result<Self, SaveError> {
        let mut lines = bytes.splitn(3, |&byte| byte == b'\n');
        let header = lines.next().unwrap_or_default();
        let header: SaveHeader = serde_json::from_slice(header).map_err(|_| SaveError::NotASave)?;
        let readable = OLDEST_SAVE_FORMAT..=SAVE_FORMAT;
        if !readable.contains(&header.format) || header.version != env!("CARGO_PKG_VERSION") {
            return Err(SaveError::Version {
                format: header.format,
                version: header.version,
            });
        }
        if header.cards != catalog.fingerprint() {
            return Err(SaveError::Cards);
        }
        let (Some(session), Some(state)) = (lines.next(), lines.next()) else {
            return Err(SaveError::NotASave);
        };
        let session: Session = serde_json::from_slice(session)?;
        let mut json = serde_json::Deserializer::from_slice(state);
        let mut state = GameState::restore(&mut json, Arc::clone(&catalog))?;
        json.end()?;
        let start = session.solo.as_ref().map(|solo| solo.start(catalog));
        let start = start.transpose().map_err(serde_json::Error::custom)?;
        state.set_event_recording(EventRecording::On);
        // 待っている所まで進めてから保存しているので、ここでは進まない。
        let result = state.step();
        Ok(Self {
            state,
            result,
            session,
            cards: header.cards,
            start,
        })
    }
}

/// 確定する前の、写した状態。
struct Branch {
    state: GameState,
    result: StepResult,
    logs: Vec<EventLog>,
}

impl Branch {
    /// `index` 番目の答えとして `choice` を行い、次に待つ所まで進める。
    fn answer(&mut self, me: PlayerId, index: usize, choice: Choice) -> Result<(), ApplyError> {
        let refused = |reason| ApplyError { index, reason };
        match &self.result {
            StepResult::Decision(decision) if decision.player() == me => {}
            StepResult::Decision(_) | StepResult::Chance(_) | StepResult::Finished(_) => {
                return Err(refused(Refusal::NotYourDecision));
            }
        }
        let applied = self.state.apply_copy(choice);
        applied.map_err(|error| refused(Refusal::Choice(error)))?;
        self.result = self.state.step();
        self.logs.push(self.state.take_events());
        Ok(())
    }
}

#[cfg(test)]
mod tests;
