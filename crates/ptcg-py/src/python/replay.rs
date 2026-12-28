//! 対戦の記録。

use ptcg_engine::PlayerId;
use pyo3::prelude::*;

use super::cards::Cards;
use super::convert::{Int, player_from, to_json, to_python};
use super::errors::game_error;
use crate::replay;

/// 1 つの対戦の記録。両者のデッキとシードを持つので、プレイヤーに見せない。
#[pyclass(module = "ptcg_py", frozen, eq)]
#[derive(PartialEq)]
pub(super) struct Replay(pub(super) replay::Replay);

/// 記録を再生して確かめた結果。
#[pyclass(module = "ptcg_py", frozen, get_all)]
pub(super) struct ReplayCheck {
    /// 記録と同じ対戦になったか。
    same: bool,
    /// 違ったときの、場所と違い。
    mismatch: Option<String>,
    /// 違いを見つけるまでに行った手の数。
    mismatch_step: Option<usize>,
    /// 記録したときと定義が違うデッキのカードの ID。
    changed_cards: Vec<u32>,
}

#[pymethods]
impl ReplayCheck {
    fn __repr__(&self) -> String {
        match &self.mismatch {
            None => "ReplayCheck(same)".to_owned(),
            Some(mismatch) => format!("ReplayCheck({mismatch})"),
        }
    }
}

#[pymethods]
impl Replay {
    /// `to_json` で作った JSON を読む。
    #[staticmethod]
    fn from_json(py: Python<'_>, text: &str) -> PyResult<Self> {
        let replay = replay::Replay::from_json(text);
        replay.map(Self).map_err(|error| game_error(py, error))
    }

    /// 1 行の JSON にする。
    fn to_json(&self, py: Python<'_>) -> PyResult<String> {
        self.0.to_json().map_err(|error| game_error(py, error))
    }

    /// 記録した手の数。
    #[getter]
    fn steps(&self) -> usize {
        self.0.steps()
    }

    /// 再生し、記録と同じ対戦になるかを確かめる。
    fn check(&self, py: Python<'_>, cards: &Cards) -> PyResult<ReplayCheck> {
        let check = py.detach(|| self.0.check(&cards.0));
        let check = check.map_err(|error| game_error(py, error))?;
        Ok(ReplayCheck {
            same: check.mismatch.is_none(),
            mismatch: check.mismatch.map(|mismatch| mismatch.to_string()),
            mismatch_step: check.mismatch.map(|mismatch| mismatch.steps),
            changed_cards: check.changed_cards.iter().map(|id| id.0).collect(),
        })
    }

    /// 場面ごとの盤面、出来事、選択。`player` に見えるものだけで、`None` なら両者のすべて。
    fn timeline<'py>(
        &self,
        py: Python<'py>,
        cards: &Cards,
        player: Option<Int<u8>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match player.map(player_from).transpose()? {
            Some(player) => to_python(py, &self.seen_by(py, cards, player)?),
            None => to_python(py, &self.full(py, cards)?),
        }
    }

    /// `timeline` と同じ内容の JSON。
    fn timeline_json(
        &self,
        py: Python<'_>,
        cards: &Cards,
        player: Option<Int<u8>>,
    ) -> PyResult<String> {
        match player.map(player_from).transpose()? {
            Some(player) => to_json(&self.seen_by(py, cards, player)?),
            None => to_json(&self.full(py, cards)?),
        }
    }

    /// `timeline` を 1 手ずつ見る、1 つの HTML。
    fn html(&self, py: Python<'_>, cards: &Cards, player: Option<Int<u8>>) -> PyResult<String> {
        let page = match player.map(player_from).transpose()? {
            Some(player) => self.seen_by(py, cards, player)?.to_html(),
            None => self.full(py, cards)?.to_html(),
        };
        page.map_err(|error| game_error(py, error.into()))
    }

    fn __repr__(&self) -> String {
        format!("Replay(steps={})", self.steps())
    }
}

impl Replay {
    fn full(&self, py: Python<'_>, cards: &Cards) -> PyResult<ptcg_api::FullTimeline> {
        let timeline = py.detach(|| self.0.full_timeline(&cards.0));
        timeline.map_err(|error| game_error(py, error))
    }

    fn seen_by(
        &self,
        py: Python<'_>,
        cards: &Cards,
        player: PlayerId,
    ) -> PyResult<ptcg_api::PlayerTimeline> {
        let timeline = py.detach(|| self.0.player_timeline(&cards.0, player));
        timeline.map_err(|error| game_error(py, error))
    }
}
