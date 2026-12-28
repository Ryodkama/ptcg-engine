//! カードの定義とデッキ。

use std::path::PathBuf;

use ptcg_engine::CardId;
use pyo3::prelude::*;

use super::arrays;
use super::convert::{Int, card_ids, to_python};
use super::errors::{CardDataError, deck_error};
use crate::encode::{card_features, card_number};
use crate::{deck, game};

/// 読み込んだカードの定義。変化せず、スレッドの間で共有できる。
#[pyclass(name = "CardDb", module = "ptcg_py", frozen)]
pub(super) struct Cards(pub(super) game::Cards);

#[pymethods]
impl Cards {
    /// carddata が書いた JSON のファイルを読む。
    #[staticmethod]
    fn load(py: Python<'_>, path: PathBuf) -> PyResult<Self> {
        py.detach(|| {
            let json = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
            game::Cards::from_json(&json).map_err(|error| error.to_string())
        })
        .map(Self)
        .map_err(|error| CardDataError::new_err(format!("{}: {error}", path.display())))
    }

    /// carddata が書いた JSON の文字列を読む。
    #[staticmethod]
    fn from_json(py: Python<'_>, json: &str) -> PyResult<Self> {
        py.detach(|| game::Cards::from_json(json))
            .map(Self)
            .map_err(|error| CardDataError::new_err(error.to_string()))
    }

    /// カードの基本データ。無ければ `None`。
    fn card<'py>(&self, py: Python<'py>, card_id: Int<u32>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let card = self.0.db().get(CardId(card_id.0));
        card.map(|card| to_python(py, card)).transpose()
    }

    /// すべてのカードの、`card` と同じ基本データ。ID の昇順。
    fn cards<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        to_python(py, &self.0.db().cards())
    }

    /// カードの番号ごとの、公式のカード ID。`int64[カードの数 + 1]`。0 番は「無し」で 0。
    fn card_ids(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let cards = self.0.db().cards().iter();
        let ids = cards.map(|card| i64::from(card.id().0));
        arrays::i64s(py, &[0].into_iter().chain(ids).collect::<Vec<_>>())
    }

    /// 配列に出るカードの番号。無いカードは `None`。
    fn card_number(&self, card_id: Int<u32>) -> Option<i32> {
        Some(card_number(self.0.db(), CardId(card_id.0))).filter(|&number| number > 0)
    }

    /// カードの番号ごとの、変わらない性質。`int32[カードの数 + 1, 列]`。
    fn features(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let values = card_features(self.0.db());
        let width = values.len() / (self.__len__() + 1);
        arrays::i32_rows(py, [values.as_slice()].into_iter(), width)
    }

    /// カードの効果がすべて書いてあるか。無いカードは `False`。
    fn is_supported(&self, card_id: Int<u32>) -> bool {
        self.0.db().is_supported(CardId(card_id.0))
    }

    /// デッキの問題の一覧。対戦に使えるなら空。
    fn deck_problems(&self, deck: Vec<Int<u32>>) -> Vec<String> {
        deck::deck_problems(self.0.db(), &card_ids(deck))
    }

    /// デッキを対戦に使えなければ `DeckError` にする。
    fn check_deck(&self, py: Python<'_>, deck: Vec<Int<u32>>) -> PyResult<()> {
        let problems = self.deck_problems(deck);
        if problems.is_empty() {
            return Ok(());
        }
        let message = format!("デッキを受け付けない: {}", problems.join("、"));
        Err(deck_error(py, message, problems))
    }

    fn __len__(&self) -> usize {
        self.0.db().cards().len()
    }

    fn __repr__(&self) -> String {
        format!("CardDb({} cards)", self.__len__())
    }
}

/// デッキのファイルを読み、カード ID の一覧にする。形は `ptcg-cli` と同じ。
#[pyfunction]
pub(super) fn read_deck(py: Python<'_>, path: PathBuf) -> PyResult<Vec<u32>> {
    match deck::read_deck(&path) {
        Ok(cards) => Ok(cards.into_iter().map(|CardId(id)| id).collect()),
        Err(error) => {
            let problem = error.to_string();
            let message = format!("{}: {problem}", path.display());
            Err(deck_error(py, message, vec![problem]))
        }
    }
}
