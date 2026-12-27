//! 見えない情報を使わない探索。

use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use super::arrays;
use super::cards::Cards;
use super::convert::{
    Int, card_ids, chance_from, event_recording, from_python, player_from, to_python,
};
use super::encoded::Encoded;
use super::errors::{ZONE_NAMES, game_error};
use super::game::{Game, events};
use super::vec_env::{OUTCOME_NONE, outcome_code};
use crate::encode::Encoding;
use crate::search;
use crate::view::player_number;

/// 1 人のプレイヤーに見えるものだけを残した対戦の様子。元の対戦とはつながっていない。
#[pyclass(module = "ptcg_py", frozen)]
pub(super) struct InformationSet(pub(super) search::InformationSet);

#[pymethods]
impl InformationSet {
    /// 見ているプレイヤー。
    #[getter]
    fn player(&self) -> u8 {
        player_number(self.0.observation().me())
    }

    /// 選べる行動の数。見ているプレイヤーの判断でなければ 0。
    #[getter]
    fn num_actions(&self) -> usize {
        let decision = self.0.observation().decision();
        decision.map_or(0, |decision| decision.choices().len())
    }

    /// 見ているプレイヤーの `Game.observe` と同じ。
    fn observe<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, self.0.observation())
    }

    /// `Game.decision` と同じ。見ているプレイヤーの判断でなければ `None`。
    fn decision<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let decision = self.0.decision();
        decision
            .map(|decision| to_python(py, &decision))
            .transpose()
    }

    /// 見ているプレイヤーの `Game.encode` と同じ。
    fn encode(&self, py: Python<'_>) -> PyResult<Encoded> {
        Encoded::new(py, [&self.encoding()].into_iter())
    }

    /// `from_situation` に渡せる形で、分かっていることを書き出す。
    fn situation<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let situation = self.0.situation().map_err(|error| game_error(py, error))?;
        to_python(py, &situation)
    }

    /// 番の中の行動を選ぶ場面で分かっていることから組み立てる。
    #[staticmethod]
    fn from_situation(
        py: Python<'_>,
        cards: &Cards,
        situation: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        let situation = from_python(situation)?;
        search::InformationSet::from_situation(&cards.0, &situation)
            .map(Self)
            .map_err(|error| game_error(py, error))
    }

    /// 保存する。見えない情報は含まない。同じ版とカードの定義でだけ読める。
    fn save<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self.0.save().map_err(|error| game_error(py, error))?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// `save` で保存したものを読む。
    #[staticmethod]
    fn load(py: Python<'_>, cards: &Cards, data: &[u8]) -> PyResult<Self> {
        search::InformationSet::load(&cards.0, data)
            .map(Self)
            .map_err(|error| game_error(py, error))
    }

    /// `Game.action_keys` と同じ。
    fn action_keys(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        arrays::i64s(py, &self.encoding().action_keys().collect::<Vec<_>>())
    }

    /// 見えないカードを仮定で埋めた対戦を 1 つ作る。
    #[pyo3(signature = (opponent_deck, seed, *, chance = "internal"))]
    fn determinize(
        &self,
        py: Python<'_>,
        opponent_deck: Vec<Int<u32>>,
        seed: Int<u64>,
        chance: &str,
    ) -> PyResult<Game> {
        let chance = chance_from(chance)?;
        let deck = card_ids(opponent_deck);
        self.0
            .determinize(&deck, seed.0, chance)
            .map(Game)
            .map_err(|error| game_error(py, error))
    }

    /// 対戦を `count` 個、GIL を離して並列に作る。
    #[pyo3(signature = (opponent_decks, count, seed, *, chance = "internal", num_threads = None))]
    fn determinize_many(
        &self,
        py: Python<'_>,
        opponent_decks: Vec<Vec<Int<u32>>>,
        count: Int<usize>,
        seed: Int<u64>,
        chance: &str,
        num_threads: Option<Int<usize>>,
    ) -> PyResult<GameBatch> {
        let chance = chance_from(chance)?;
        let decks: Vec<_> = opponent_decks.into_iter().map(card_ids).collect();
        let threads = num_threads.map(|Int(threads)| threads);
        let info = &self.0;
        py.detach(|| info.determinize_many(&decks, count.0, seed.0, chance, threads))
            .map(GameBatch)
            .map_err(|error| game_error(py, error))
    }

    /// 見えない所の中身を指定して、仮定 1 つから 1 つずつ、GIL を離して並列に作る。
    #[pyo3(signature = (
        seed, *, opponent_deck_list = None, own_deck = None, own_prizes = None, opponent_deck = None,
        opponent_prizes = None, opponent_hand = None, opponent_active = None, opponent_bench = None,
        ordered = Vec::new(), count = None, chance = "internal", num_threads = None,
    ))]
    #[expect(clippy::too_many_arguments, reason = "Python のキーワード引数")]
    fn determinize_worlds(
        &self,
        py: Python<'_>,
        seed: Int<u64>,
        opponent_deck_list: Option<&Bound<'_, PyAny>>,
        own_deck: Option<&Bound<'_, PyAny>>,
        own_prizes: Option<&Bound<'_, PyAny>>,
        opponent_deck: Option<&Bound<'_, PyAny>>,
        opponent_prizes: Option<&Bound<'_, PyAny>>,
        opponent_hand: Option<&Bound<'_, PyAny>>,
        opponent_active: Option<&Bound<'_, PyAny>>,
        opponent_bench: Option<&Bound<'_, PyAny>>,
        ordered: Vec<String>,
        count: Option<Int<usize>>,
        chance: &str,
        num_threads: Option<Int<usize>>,
    ) -> PyResult<GameBatch> {
        let chance = chance_from(chance)?;
        let given = [
            own_deck,
            own_prizes,
            opponent_deck,
            opponent_prizes,
            opponent_hand,
            opponent_active,
            opponent_bench,
        ];
        let mut worlds = search::Worlds {
            opponent_deck_list: opponent_deck_list.map(arrays::card_rows).transpose()?,
            ..search::Worlds::default()
        };
        for ((_, zone), cards) in ZONE_NAMES.into_iter().zip(given) {
            if let Some(cards) = cards {
                worlds.zones.push((zone, arrays::card_rows(cards)?));
            }
        }
        for name in ordered {
            // 山札とサイドだけ。手札には順が無く、裏向きのポケモンは初めから並びの順。
            let zone = ZONE_NAMES.iter().take(4).find(|(zone, _)| *zone == name);
            let Some(&(_, zone)) = zone else {
                return Err(PyValueError::new_err(format!(
                    "ordered には、山札とサイドの引数の名前だけを書く（{name} がある）"
                )));
            };
            worlds.ordered.push(zone);
        }
        let threads = num_threads.map(|Int(threads)| threads);
        let count = count.map(|Int(count)| count);
        let info = &self.0;
        py.detach(|| info.determinize_worlds(&worlds, count, seed.0, chance, threads))
            .map(GameBatch)
            .map_err(|error| game_error(py, error))
    }

    fn __repr__(&self) -> String {
        format!(
            "InformationSet(player={}, num_actions={})",
            self.player(),
            self.num_actions()
        )
    }
}

impl InformationSet {
    fn encoding(&self) -> Encoding {
        let mut encoding = Encoding::default();
        self.0.encode(&mut encoding);
        encoding
    }
}

/// まとめて進める、探索用の対戦。配列は対戦の順に並び、呼ぶたびに今の様子から作る。
#[pyclass(module = "ptcg_py")]
pub(super) struct GameBatch(search::GameBatch);

impl GameBatch {
    fn per_game<T>(&self, value: impl Fn(&crate::game::Game) -> T) -> Vec<T> {
        self.0.games().iter().map(value).collect()
    }
}

#[pymethods]
impl GameBatch {
    /// 今答えるプレイヤー。終わっているか、コインの結果を待っていれば 255。`uint8[n]`。
    #[getter]
    fn players(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let players = self.per_game(|game| game.player().map_or(u8::MAX, player_number));
        arrays::u8s(py, &players)
    }

    /// 選べる行動か、待っているコインの結果の数。終わっていれば 0。`int32[n]`。
    #[getter]
    fn num_actions(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let numbers =
            self.per_game(|game| i32::try_from(search::num_options(game)).unwrap_or(i32::MAX));
        arrays::i32s(py, &numbers)
    }

    /// 終わったか。`bool[n]`。
    #[getter]
    fn dones(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        arrays::bools(py, &self.per_game(|game| game.end().is_some()))
    }

    /// 結果（`OUTCOME_*`）。`uint8[n]`。
    #[getter]
    fn outcomes(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let codes = self.per_game(|game| game.end().map_or(OUTCOME_NONE, |end| outcome_code(&end)));
        arrays::u8s(py, &codes)
    }

    /// プレイヤーごとの報酬。終わっていなければ 0。`float32[n, 2]`。
    #[getter]
    fn rewards(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let rewards = self.per_game(|game| game.end().map_or([0.0; 2], |end| end.rewards()));
        arrays::f32_pairs(py, &rewards)
    }

    /// 答えた判断の数。`InformationSet` から作ったときを 0 とする。`int32[n]`。
    #[getter]
    fn decisions(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let decisions = self.per_game(|game| i32::try_from(game.decisions()).unwrap_or(i32::MAX));
        arrays::i32s(py, &decisions)
    }

    /// 対戦ごとに 1 つの番号で答え、次に止まる所まで進める。
    fn step(&mut self, py: Python<'_>, actions: &Bound<'_, PyAny>) -> PyResult<()> {
        let actions = arrays::actions(actions)?;
        let games = &mut self.0;
        py.detach(|| games.step(&actions))
            .map_err(|error| game_error(py, error))
    }

    /// 対戦ごとに、無作為に選んで、終わるか、判断に `max_decisions` 回答えるまで進める。
    #[pyo3(signature = (seed, max_decisions = None))]
    fn rollout(&mut self, py: Python<'_>, seed: Int<u64>, max_decisions: Option<Int<u32>>) {
        let games = &mut self.0;
        py.detach(|| games.rollout(seed.0, max_decisions.map(|Int(max)| max)));
    }

    /// `indices` の対戦を、この順に複製した新しい一組。`seed` を渡すと、これから出るコインと
    /// 山札の切り方を、複製ごとに決め直す。
    #[pyo3(signature = (indices, seed = None))]
    fn select(
        &self,
        py: Python<'_>,
        indices: &Bound<'_, PyAny>,
        seed: Option<Int<u64>>,
    ) -> PyResult<Self> {
        let indices = arrays::actions(indices)?;
        let len = self.0.games().len();
        let inside = |index: &i64| usize::try_from(*index).is_ok_and(|index| index < len);
        if let Some(outside) = indices.iter().find(|index| !inside(index)) {
            return Err(PyIndexError::new_err(format!(
                "対戦 {outside} は無い（0 以上 {len} 未満）"
            )));
        }
        let games = &self.0;
        py.detach(|| games.select(&indices, seed.map(|Int(seed)| seed)))
            .map(Self)
            .map_err(|error| game_error(py, error))
    }

    /// 対戦ごとの観測と、選べる行動の配列。
    #[pyo3(signature = (player = None))]
    fn encode(&self, py: Python<'_>, player: Option<Int<u8>>) -> PyResult<Encoded> {
        let player = player.map(player_from).transpose()?;
        let games = &self.0;
        let encodings = py
            .detach(|| games.encode(player))
            .map_err(|error| game_error(py, error))?;
        Encoded::new(py, encodings.iter())
    }

    /// 対戦ごとの `Game.action_keys` を続けた `int64[行]` と、区切りの `int64[n + 1]`。
    fn action_keys(&self, py: Python<'_>) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
        let games = &self.0;
        let keys = py
            .detach(|| games.action_keys())
            .map_err(|error| game_error(py, error))?;
        let ends = keys.iter().scan(0, |end, keys| {
            *end += keys.len();
            Some(i64::try_from(*end).unwrap_or(i64::MAX))
        });
        let offsets: Vec<i64> = [0].into_iter().chain(ends).collect();
        Ok((
            arrays::i64s(py, &keys.concat())?,
            arrays::i64s(py, &offsets)?,
        ))
    }

    /// すべての対戦で、これからの出来事を記録するか、やめる。
    #[pyo3(signature = (enabled = true))]
    fn record_events(&mut self, enabled: bool) {
        self.0.set_event_recording(event_recording(enabled));
    }

    /// `index` 番目の対戦の、`player` に見える出来事のうち、前に受け取ったあとのもの。
    fn take_events<'py>(
        &mut self,
        py: Python<'py>,
        index: Int<usize>,
        player: Int<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let Int(index) = index;
        if index >= self.0.games().len() {
            return Err(PyIndexError::new_err(format!("対戦 {index} は無い")));
        }
        let taken = self.0.take_events(index, player_from(player)?);
        to_python(py, &events(py, taken)?)
    }

    /// `index` 番目の対戦の複製。
    fn game(&self, index: &Bound<'_, PyAny>) -> PyResult<Game> {
        let index = arrays::action(index).map_err(|_| PyIndexError::new_err("対戦の番号でない"))?;
        let game = usize::try_from(index)
            .ok()
            .and_then(|index| self.0.games().get(index));
        game.cloned().map(Game).ok_or_else(|| {
            PyIndexError::new_err(format!(
                "対戦 {index} は無い（0 以上 {} 未満）",
                self.0.games().len()
            ))
        })
    }

    fn __len__(&self) -> usize {
        self.0.games().len()
    }

    fn __repr__(&self) -> String {
        format!("GameBatch({} games)", self.0.games().len())
    }
}
