//! たくさんの対戦を並列に進める環境。

use pyo3::exceptions::{PyIndexError, PyOverflowError};
use pyo3::prelude::*;

use super::arrays;
use super::cards::Cards;
use super::convert::{Int, card_ids, player_from, settings_from, to_python};
use super::encoded::Encoded;
use super::errors::game_error;
use super::game::{Game, Outcome, events};
use crate::game::End;
use crate::vec_env::{self, Encodings, FinalGames, Slot, VecEnvSettings};
use crate::view::player_number;

/// 続いている。
pub(super) const OUTCOME_NONE: u8 = 0;
/// プレイヤー 0 の勝ち。
pub(super) const OUTCOME_WIN_P0: u8 = 1;
/// プレイヤー 1 の勝ち。
pub(super) const OUTCOME_WIN_P1: u8 = 2;
/// 引き分け。
pub(super) const OUTCOME_DRAW: u8 = 3;
/// 判断か処理の数の上限で打ち切った。
pub(super) const OUTCOME_ABORTED: u8 = 4;
/// engine の不具合で続けられない。
pub(super) const OUTCOME_ERROR: u8 = 5;

pub(super) fn outcome_code(end: &End) -> u8 {
    match end {
        End::Win(ptcg_engine::PlayerId::P0) => OUTCOME_WIN_P0,
        End::Win(ptcg_engine::PlayerId::P1) => OUTCOME_WIN_P1,
        End::Draw => OUTCOME_DRAW,
        End::Aborted(_) => OUTCOME_ABORTED,
        End::Error(_) => OUTCOME_ERROR,
    }
}

/// 終わった対戦の記録。
#[pyclass(module = "ptcg_py", frozen, get_all, eq)]
pub(super) struct FinishedGame {
    /// `VecEnv` の何番目か。
    env: usize,
    /// 対戦の番号。
    game_index: u64,
    /// プレイヤー 0 と 1 のデッキの番号。
    decks: (usize, usize),
    /// 結果。
    outcome: Outcome,
    /// 終わったときの番の数。
    turns: u32,
    /// 答えた判断の数。
    decisions: u32,
    /// 最後の状態。`keep_final` を付けたときだけ持つ。見えない情報も含む。
    final_game: Option<Py<Game>>,
}

/// `final_game` は Python の側で変えられるので比べない。
impl PartialEq for FinishedGame {
    fn eq(&self, other: &Self) -> bool {
        self.env == other.env
            && self.game_index == other.game_index
            && self.decks == other.decks
            && self.outcome == other.outcome
            && self.turns == other.turns
            && self.decisions == other.decisions
    }
}

#[pymethods]
impl FinishedGame {
    fn __repr__(&self) -> String {
        format!(
            "FinishedGame(env={}, game_index={}, outcome={}, turns={}, decisions={})",
            self.env,
            self.game_index,
            self.outcome.__repr__(),
            self.turns,
            self.decisions
        )
    }
}

impl FinishedGame {
    fn new(py: Python<'_>, game: vec_env::FinishedGame) -> PyResult<Py<Self>> {
        let final_game = game.final_game.map(|last| Py::new(py, Game(*last)));
        let game = Self {
            env: game.env,
            game_index: game.game_index,
            decks: game.decks.into(),
            outcome: Outcome::from(&game.end),
            turns: game.turns,
            decisions: game.decisions,
            final_game: final_game.transpose()?,
        };
        Py::new(py, game)
    }
}

/// 対戦ごとの、今の判断と、直前の `step` で終わった対戦の結果。配列は対戦の順に並ぶ。
#[pyclass(module = "ptcg_py", frozen, get_all)]
pub(super) struct Batch {
    /// 今答えるプレイヤー。`uint8[n]`。
    players: Py<PyAny>,
    /// 選べる行動の数。`int32[n]`。
    num_actions: Py<PyAny>,
    /// 直前の `step` で対戦が終わり、次の対戦を始めたか。`bool[n]`。
    dones: Py<PyAny>,
    /// 終わった対戦の結果（`OUTCOME_*`）。`uint8[n]`。
    outcomes: Py<PyAny>,
    /// 終わった対戦の、プレイヤーごとの報酬。`float32[n, 2]`。
    rewards: Py<PyAny>,
    /// 終わった対戦の記録。対戦の順。
    finished: Vec<Py<FinishedGame>>,
    /// 今の判断と、答えるプレイヤーの観測の配列。`encode` を付けたときだけ持つ。
    encoded: Option<Py<Encoded>>,
}

impl Batch {
    fn new(py: Python<'_>, slots: &[Slot], finished: Vec<vec_env::FinishedGame>) -> PyResult<Self> {
        let games = || slots.iter().map(Slot::game);
        // 始め直した対戦は必ず判断を待っている。
        let players: Vec<u8> = games()
            .map(|game| game.player().map_or(u8::MAX, player_number))
            .collect();
        let num_actions: Vec<i32> = games()
            .map(|game| i32::try_from(game.num_actions()).unwrap_or(i32::MAX))
            .collect();
        let mut dones = vec![false; slots.len()];
        let mut outcomes = vec![OUTCOME_NONE; slots.len()];
        let mut rewards = vec![[0.0; 2]; slots.len()];
        for game in &finished {
            let row = dones.get_mut(game.env).zip(outcomes.get_mut(game.env));
            if let Some(((done, outcome), reward)) = row.zip(rewards.get_mut(game.env)) {
                *done = true;
                *outcome = outcome_code(&game.end);
                *reward = game.end.rewards();
            }
        }
        let encodings = slots.iter().filter_map(Slot::encoding);
        let encoded = match encodings.clone().next() {
            Some(_) => Some(Py::new(py, Encoded::new(py, encodings)?)?),
            None => None,
        };
        Ok(Self {
            encoded,
            players: arrays::u8s(py, &players)?,
            num_actions: arrays::i32s(py, &num_actions)?,
            dones: arrays::bools(py, &dones)?,
            outcomes: arrays::u8s(py, &outcomes)?,
            rewards: arrays::f32_pairs(py, &rewards)?,
            finished: finished
                .into_iter()
                .map(|game| FinishedGame::new(py, game))
                .collect::<PyResult<_>>()?,
        })
    }
}

/// たくさんの対戦を、GIL を離して並列に進める。終わった対戦は、次の番号の対戦で始め直す。
#[pyclass(module = "ptcg_py")]
pub(super) struct VecEnv(vec_env::VecEnv);

#[pymethods]
impl VecEnv {
    /// `decks` から、対戦ごとにプレイヤーそれぞれのデッキを無作為に選ぶ。
    #[new]
    #[pyo3(signature = (cards, decks, num_envs, seed, *, num_threads = None, keep_final = false, encode = false, max_decisions = Some(Int(10_000)), tiebreak = false, rules = "official", record_events = false))]
    // Python の引数をそのまま受ける。
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        cards: &Cards,
        decks: Vec<Vec<Int<u32>>>,
        num_envs: Int<usize>,
        seed: Int<u64>,
        num_threads: Option<Int<usize>>,
        keep_final: bool,
        encode: bool,
        max_decisions: Option<Int<u32>>,
        tiebreak: bool,
        rules: &str,
        record_events: bool,
    ) -> PyResult<Self> {
        let settings = VecEnvSettings {
            num_envs: num_envs.0,
            seed: seed.0,
            num_threads: num_threads.map(|Int(threads)| threads),
            final_games: if keep_final {
                FinalGames::Keep
            } else {
                FinalGames::Drop
            },
            encodings: if encode {
                Encodings::On
            } else {
                Encodings::Off
            },
            game: settings_from(py, max_decisions, tiebreak, rules, record_events)?,
        };
        let cards = cards.0.clone();
        let decks = decks.into_iter().map(card_ids).collect();
        py.detach(|| vec_env::VecEnv::new(cards, decks, &settings))
            .map(Self)
            .map_err(|error| game_error(py, error))
    }

    /// 今の判断。
    fn current(&self, py: Python<'_>) -> PyResult<Batch> {
        Batch::new(py, self.0.slots(), Vec::new())
    }

    /// すべての対戦を、`seed` の最初の番号から始め直す。
    fn reset(&mut self, py: Python<'_>, seed: Int<u64>) -> PyResult<Batch> {
        let env = &mut self.0;
        py.detach(|| env.reset(seed.0))
            .map_err(|error| game_error(py, error))?;
        self.current(py)
    }

    /// 対戦ごとに 1 つの行動を行う。選べない番号が 1 つでもあれば、どの対戦も進めない。
    fn step(&mut self, py: Python<'_>, actions: &Bound<'_, PyAny>) -> PyResult<Batch> {
        let actions = arrays::actions(actions)?;
        let env = &mut self.0;
        let finished = py
            .detach(|| env.step(&actions))
            .map_err(|error| game_error(py, error))?;
        Batch::new(py, self.0.slots(), finished)
    }

    /// 対戦ごとに無作為に選んだ行動。`int64[n]`。呼ぶたびに対戦ごとの乱数が進む。
    fn random_actions(&mut self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        arrays::i64s(py, &self.0.random_actions())
    }

    /// `env` 番目の対戦の、`player` から見える様子。`player` を省くと、今答えるプレイヤー。
    #[pyo3(signature = (env, player = None))]
    fn observe<'py>(
        &self,
        py: Python<'py>,
        env: &Bound<'py, PyAny>,
        player: Option<Int<u8>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let game = self.slot(env)?.game();
        let player = match player {
            Some(player) => player_from(player)?,
            None => game.player().unwrap_or(ptcg_engine::PlayerId::P0),
        };
        let observation = game
            .observe(player)
            .map_err(|error| game_error(py, error))?;
        to_python(py, &observation)
    }

    /// `env` 番目の対戦の、今の判断と選べる行動の説明。
    fn decision<'py>(
        &self,
        py: Python<'py>,
        env: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let decision = self.slot(env)?.game().decision();
        to_python(py, &decision.map_err(|error| game_error(py, error))?)
    }

    /// `env` 番目の対戦の、`player` に見える出来事のうち、前に受け取ったあとのもの。
    fn take_events<'py>(
        &mut self,
        py: Python<'py>,
        env: &Bound<'py, PyAny>,
        player: Int<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let index = self.index(env)?;
        let events = events(py, self.0.take_events(index, player_from(player)?))?;
        to_python(py, &events)
    }

    /// `env` 番目の対戦の複製。`Game.copy` と同じく、見えない情報を持つ。
    fn game(&self, env: &Bound<'_, PyAny>) -> PyResult<Game> {
        Ok(Game(self.slot(env)?.game().clone()))
    }

    /// `env` 番目の対戦の番号。
    fn game_index(&self, env: &Bound<'_, PyAny>) -> PyResult<u64> {
        Ok(self.slot(env)?.game_index())
    }

    /// `env` 番目の対戦の、プレイヤー 0 と 1 のデッキの番号。
    fn deck_indices(&self, env: &Bound<'_, PyAny>) -> PyResult<(usize, usize)> {
        Ok(self.slot(env)?.decks().into())
    }

    /// 同時に進める対戦の数。
    #[getter]
    fn num_envs(&self) -> usize {
        self.0.slots().len()
    }

    fn __len__(&self) -> usize {
        self.num_envs()
    }
}

impl VecEnv {
    fn index(&self, env: &Bound<'_, PyAny>) -> PyResult<usize> {
        // 型に収まらない番号も、無い対戦として扱う。
        let index = match env.extract::<usize>() {
            Ok(index) => Some(index),
            Err(error) if error.is_instance_of::<PyOverflowError>(env.py()) => None,
            Err(error) => return Err(error),
        };
        index
            .filter(|&index| index < self.num_envs())
            .ok_or_else(|| self.no_game(env))
    }

    fn no_game(&self, env: &Bound<'_, PyAny>) -> PyErr {
        PyIndexError::new_err(format!("{env} 番目の対戦は無い（{} 個）", self.num_envs()))
    }

    fn slot(&self, env: &Bound<'_, PyAny>) -> PyResult<&Slot> {
        let slot = self.0.slots().get(self.index(env)?);
        slot.ok_or_else(|| self.no_game(env))
    }
}
