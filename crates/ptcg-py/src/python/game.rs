//! 1 つの対戦と、その結果。

use ptcg_engine::{ChanceOutcome, Event};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use super::arrays;
use super::cards::Cards;
use super::convert::{
    Int, card_ids, event_recording, player_from, seed_from, settings_from, to_json, to_python,
};
use super::encoded::Encoded;
use super::errors::game_error;
use super::replay::Replay;
use super::search::InformationSet;
use crate::encode::Encoding;
use crate::error::GameError;
use crate::game::{self, End};
use crate::seed;
use crate::view::{EventView, player_number};

/// 対戦の結果。
#[pyclass(module = "ptcg_py", frozen, get_all, eq)]
#[derive(Clone, PartialEq)]
pub(super) struct Outcome {
    /// `"win"`、`"draw"`、`"aborted"`（上限で打ち切った）、`"error"`（engine の不具合）。
    kind: &'static str,
    /// 勝ったプレイヤー。勝ちでなければ `None`。
    winner: Option<u8>,
    /// 打ち切りか不具合の理由。
    reason: Option<String>,
    /// プレイヤー 0 と 1 の報酬。勝ちは 1、負けは -1、ほかは 0。
    rewards: (f32, f32),
}

#[pymethods]
impl Outcome {
    pub(super) fn __repr__(&self) -> String {
        match (self.winner, &self.reason) {
            (Some(winner), _) => format!("Outcome(win, winner={winner})"),
            (None, Some(reason)) => format!("Outcome({}, {reason})", self.kind),
            (None, None) => format!("Outcome({})", self.kind),
        }
    }
}

impl From<&End> for Outcome {
    fn from(end: &End) -> Self {
        let [p0, p1] = end.rewards();
        let (kind, winner, reason) = match end {
            End::Win(player) => ("win", Some(player_number(*player)), None),
            End::Draw => ("draw", None, None),
            End::Aborted(reason) => ("aborted", None, Some(reason.clone())),
            End::Error(reason) => ("error", None, Some(reason.clone())),
        };
        Self {
            kind,
            winner,
            reason,
            rewards: (p0, p1),
        }
    }
}

/// 1 つの対戦。
#[pyclass(module = "ptcg_py")]
pub(super) struct Game(pub(super) game::Game);

#[pymethods]
impl Game {
    /// 対戦を始める。`decks` はプレイヤー 0 と 1 のカード ID の一覧。
    #[new]
    #[pyo3(signature = (cards, decks, seed, *, max_decisions = Some(Int(10_000)), tiebreak = false, rules = "official", record_events = false))]
    // Python の引数をそのまま受ける。
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        cards: &Cards,
        decks: [Vec<Int<u32>>; 2],
        seed: &Bound<'_, PyAny>,
        max_decisions: Option<Int<u32>>,
        tiebreak: bool,
        rules: &str,
        record_events: bool,
    ) -> PyResult<Self> {
        let settings = settings_from(py, max_decisions, tiebreak, rules, record_events)?;
        let decks = decks.map(card_ids);
        game::Game::new(&cards.0, decks, seed_from(seed)?, settings)
            .map(Self)
            .map_err(|error| game_error(py, error))
    }

    /// 同じ設定で始め直す。`decks` を省くと、同じデッキを使う。
    #[pyo3(signature = (seed, decks = None))]
    fn reset(
        &mut self,
        py: Python<'_>,
        seed: &Bound<'_, PyAny>,
        decks: Option<[Vec<Int<u32>>; 2]>,
    ) -> PyResult<()> {
        let decks = decks.map(|decks| decks.map(card_ids));
        let game = self.0.restart(decks, seed_from(seed)?);
        self.0 = game.map_err(|error| game_error(py, error))?;
        Ok(())
    }

    /// 選べる行動の番号で答え、次の判断まで進める。対戦が終わったら `True`。
    fn step(&mut self, py: Python<'_>, action: &Bound<'_, PyAny>) -> PyResult<bool> {
        let action = arrays::action(action)?;
        let game = &mut self.0;
        py.detach(|| game.step(action))
            .map_err(|error| game_error(py, error))?;
        Ok(self.done())
    }

    /// 対戦が終わったか。
    #[getter]
    fn done(&self) -> bool {
        self.0.end().is_some()
    }

    /// 今答えるプレイヤー（0 か 1）。終わっているか、コインの結果を待っていれば `None`。
    #[getter]
    fn player(&self) -> Option<u8> {
        self.0.player().map(player_number)
    }

    /// 選べる行動の数。`step` には、これより小さい番号を渡す。
    #[getter]
    fn num_actions(&self) -> usize {
        self.0.num_actions()
    }

    /// 待っているコインの、起こりうる結果の名前と確率。待っていなければ `None`。
    #[getter]
    fn chance(&self) -> Option<Vec<(&'static str, f64)>> {
        let node = self.0.chance()?;
        let outcomes = node.outcomes().iter().map(|&outcome| {
            let name = match outcome {
                ChanceOutcome::Heads => "heads",
                ChanceOutcome::Tails => "tails",
            };
            (name, node.probability(outcome))
        });
        Some(outcomes.collect())
    }

    /// コインの結果を `chance` の番号で与え、次に止まる所まで進める。対戦が終わったら `True`。
    fn apply_chance(&mut self, py: Python<'_>, outcome: &Bound<'_, PyAny>) -> PyResult<bool> {
        let outcome = arrays::action(outcome)?;
        let game = &mut self.0;
        py.detach(|| game.apply_chance(outcome))
            .map_err(|error| game_error(py, error))?;
        Ok(self.done())
    }

    /// 結果。続いていれば `None`。
    #[getter]
    fn outcome(&self) -> Option<Outcome> {
        self.0.end().as_ref().map(Outcome::from)
    }

    /// 番の数。準備の間は 0。
    #[getter]
    fn turn(&self) -> u32 {
        self.0.turn()
    }

    /// 答えた判断の数。
    #[getter]
    fn decisions(&self) -> u32 {
        self.0.decisions()
    }

    /// 今の判断と、選べる行動の説明。カードは、答えるプレイヤーに見えるものだけを出す。
    fn decision<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let decision = self.0.decision().map_err(|error| game_error(py, error))?;
        to_python(py, &decision)
    }

    /// `player` から見える対戦の様子。相手の手札など、見えない情報は含まない。
    fn observe<'py>(&self, py: Python<'py>, player: Int<u8>) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, &self.observation(py, player)?)
    }

    /// `observe` と同じ内容の JSON。
    fn observe_json(&self, py: Python<'_>, player: Int<u8>) -> PyResult<String> {
        to_json(&self.observation(py, player)?)
    }

    /// `player` の観測と、`player` が答える判断の選べる行動を、数の配列にする。`observe` と `decision` と
    /// 同じく、見えないカードは出さない。`player` を省くと、今答えるプレイヤー。
    #[pyo3(signature = (player = None))]
    fn encode(&self, py: Python<'_>, player: Option<Int<u8>>) -> PyResult<Encoded> {
        let player = match player {
            Some(player) => player_from(player)?,
            None => self.acting_player(py)?,
        };
        let mut encoding = Encoding::default();
        self.0
            .encode(player, &mut encoding)
            .map_err(|error| game_error(py, error))?;
        Encoded::new(py, [&encoding].into_iter())
    }

    /// 選べる行動ごとの、内容から決まる値。`int64[num_actions]`。
    fn action_keys(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let keys = self
            .0
            .action_keys()
            .map_err(|error| game_error(py, error))?;
        arrays::i64s(py, &keys)
    }

    /// `player` に見えるものだけを残した対戦の様子。`player` を省くと、今答えるプレイヤー。
    #[pyo3(signature = (player = None))]
    fn information_set(&self, py: Python<'_>, player: Option<Int<u8>>) -> PyResult<InformationSet> {
        let player = match player {
            Some(player) => player_from(player)?,
            None => self.acting_player(py)?,
        };
        let info = self.0.information_set(player);
        info.map(InformationSet)
            .map_err(|error| game_error(py, error))
    }

    /// これからの出来事を記録するか、やめる。やめると、まだ受け取っていないものは捨てる。
    #[pyo3(signature = (enabled = true))]
    fn record_events(&mut self, enabled: bool) {
        self.0.set_event_recording(event_recording(enabled));
    }

    /// `player` に見える出来事のうち、前に受け取ったあとのもの。
    fn take_events<'py>(
        &mut self,
        py: Python<'py>,
        player: Int<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, &events(py, self.0.take_events(player_from(player)?))?)
    }

    /// `take_events` と同じ内容の JSON。
    fn take_events_json(&mut self, py: Python<'_>, player: Int<u8>) -> PyResult<String> {
        to_json(&events(py, self.0.take_events(player_from(player)?))?)
    }

    /// 対戦を丸ごと複製する。
    ///
    /// 複製は、相手の手札、山札の並び、これからのコインの結果も持つ。複製を進めて手を選ぶと、
    /// 見えない情報を使ったことになる。
    fn copy(&self) -> Self {
        Self(self.0.clone())
    }

    fn __copy__(&self) -> Self {
        self.copy()
    }

    fn __deepcopy__(&self, _memo: &Bound<'_, PyAny>) -> Self {
        self.copy()
    }

    /// 始めから今までの記録。見えない情報も含む。
    fn replay(&self, py: Python<'_>) -> PyResult<Replay> {
        let game = &self.0;
        let replay = py.detach(|| game.replay());
        replay.map(Replay).map_err(|error| game_error(py, error))
    }

    /// 対戦を保存する。見えない情報も含む。同じ版とカードの定義でだけ読める。
    fn save<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self.0.save().map_err(|error| game_error(py, error))?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// `save` で保存した対戦を読む。
    #[staticmethod]
    fn load(py: Python<'_>, cards: &Cards, data: &[u8]) -> PyResult<Self> {
        game::Game::load(&cards.0, data)
            .map(Self)
            .map_err(|error| game_error(py, error))
    }

    fn __repr__(&self) -> String {
        match (self.player(), self.outcome()) {
            (Some(player), _) => format!(
                "Game(turn={}, player={player}, num_actions={})",
                self.turn(),
                self.num_actions()
            ),
            (None, Some(outcome)) => {
                format!("Game(turn={}, {})", self.turn(), outcome.__repr__())
            }
            (None, None) => format!("Game(turn={}, waiting for a coin)", self.turn()),
        }
    }
}

/// 受け取った出来事の説明。
pub(super) fn events(
    py: Python<'_>,
    taken: Result<Vec<Event>, GameError>,
) -> PyResult<Vec<EventView>> {
    let events = taken.map_err(|error| game_error(py, error))?;
    Ok(events.iter().map(EventView::new).collect())
}

impl Game {
    fn acting_player(&self, py: Python<'_>) -> PyResult<ptcg_engine::PlayerId> {
        let error = || match self.0.chance() {
            Some(_) => GameError::WaitingForChance,
            None => GameError::Finished,
        };
        self.0.player().ok_or_else(|| game_error(py, error()))
    }

    fn observation(&self, py: Python<'_>, player: Int<u8>) -> PyResult<ptcg_engine::Observation> {
        self.0
            .observe(player_from(player)?)
            .map_err(|error| game_error(py, error))
    }
}

/// 全体のシードと対戦の番号から決まる、デッキの組と対戦のシード。`VecEnv` と
/// `ptcg-cli random` も、同じ決め方で対戦を作る。
#[pyclass(module = "ptcg_py", frozen, get_all)]
pub(super) struct Matchup {
    /// プレイヤー 0 と 1 のデッキの番号。
    decks: (usize, usize),
    /// `Game` に渡すシード。
    seed: Py<PyBytes>,
}

#[pymethods]
impl Matchup {
    #[new]
    fn new(
        py: Python<'_>,
        seed: Int<u64>,
        game_index: Int<u64>,
        num_decks: Int<usize>,
    ) -> PyResult<Self> {
        let matchup = seed::Matchup::new(seed.0, game_index.0, num_decks.0)
            .ok_or_else(|| PyValueError::new_err("num_decks は 1 以上にする"))?;
        Ok(Self {
            decks: matchup.decks.into(),
            seed: PyBytes::new(py, &matchup.seed).unbind(),
        })
    }
}

/// 選べる行動から無作為に選ぶ。`ptcg-cli random` と同じ列になる。
#[pyclass(module = "ptcg_py")]
pub(super) struct RandomChooser(seed::RandomChooser);

#[pymethods]
impl RandomChooser {
    #[new]
    #[pyo3(signature = (seed, game_index = Int(0)))]
    fn new(seed: Int<u64>, game_index: Int<u64>) -> Self {
        Self(seed::RandomChooser::new(seed.0, game_index.0))
    }

    /// 0 以上 `num_actions` 未満の番号を選ぶ。
    fn choose(&mut self, num_actions: Int<usize>) -> PyResult<usize> {
        self.0
            .choose(num_actions.0)
            .ok_or_else(|| PyValueError::new_err("num_actions は 1 以上にする"))
    }
}
