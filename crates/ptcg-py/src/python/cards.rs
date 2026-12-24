//! カードの定義とデッキ。

use std::path::PathBuf;

use ptcg_engine::CardId;
use pyo3::prelude::*;

use super::convert::{Int, card_ids, to_python};
use super::errors::{CardDataError, deck_error};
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
