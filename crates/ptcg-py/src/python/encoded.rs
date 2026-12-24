//! 観測と選べる行動の配列。

use pyo3::buffer::PyBuffer;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::arrays;
use super::convert::{Int, to_python};
use crate::encode::{self, Encoding, Table};

/// 1 つ以上の観測と、それぞれの選べる行動の配列。列の意味は `encoding_schema` にある。
///
/// 行の数が観測ごとに違う配列は、続けて並べ、区切りを `*_offsets` に持つ。
#[pyclass(module = "ptcg_py", frozen, get_all)]
pub(super) struct Encoded {
    /// 対戦全体。`int32[n, 列]`。
    globals: Py<PyAny>,
    /// 見えているカード。`int32[行, 列]`。
    entities: Py<PyAny>,
    /// `i` 番目の観測の行は `entity_offsets[i]` から `entity_offsets[i + 1]` の前まで。`int64[n + 1]`。
    entity_offsets: Py<PyAny>,
    /// 場のポケモンの今の値。`entities` の先頭の行と同じ順。`int32[行, 列]`。
    pokemon: Py<PyAny>,
    /// `pokemon` の区切り。`int64[n + 1]`。
    pokemon_offsets: Py<PyAny>,
    /// 受けている効果。`int32[行, 列]`。
    effects: Py<PyAny>,
    /// `effects` の区切り。`int64[n + 1]`。
    effect_offsets: Py<PyAny>,
    /// 解決している途中の効果。`int32[行, 列]`。
    resolving: Py<PyAny>,
    /// `resolving` の区切り。`int64[n + 1]`。
    resolving_offsets: Py<PyAny>,
    /// きぜつと、使ったトレーナーズ、特性、ワザ。`int32[行, 列]`。
    history: Py<PyAny>,
    /// `history` の区切り。`int64[n + 1]`。
    history_offsets: Py<PyAny>,
    /// 選べる行動。`int32[行, 列]`。
    actions: Py<PyAny>,
    /// `actions` の区切り。`int64[n + 1]`。
    action_offsets: Py<PyAny>,
}

impl Encoded {
    pub(super) fn new<'a>(
        py: Python<'_>,
        encodings: impl Iterator<Item = &'a Encoding> + Clone,
    ) -> PyResult<Self> {
        let rows = |table: Table| {
            let parts = encodings.clone().map(move |e| e.values(table));
            arrays::i32_rows(py, parts, table.width())
        };
        let offsets = |table: Table| {
            let ends = encodings.clone().scan(0, |end, encoding| {
                *end += encoding.values(table).len() / table.width();
                Some(i64::try_from(*end).unwrap_or(i64::MAX))
            });
            let offsets: Vec<i64> = [0].into_iter().chain(ends).collect();
            arrays::i64s(py, &offsets)
        };
        Ok(Self {
            globals: rows(Table::Globals)?,
            entities: rows(Table::Entities)?,
            entity_offsets: offsets(Table::Entities)?,
            pokemon: rows(Table::Pokemon)?,
            pokemon_offsets: offsets(Table::Pokemon)?,
            effects: rows(Table::Effects)?,
            effect_offsets: offsets(Table::Effects)?,
            resolving: rows(Table::Resolving)?,
            resolving_offsets: offsets(Table::Resolving)?,
            history: rows(Table::History)?,
            history_offsets: offsets(Table::History)?,
            actions: rows(Table::Actions)?,
            action_offsets: offsets(Table::Actions)?,
        })
    }
}

#[pymethods]
impl Encoded {
    /// 観測ごとの行の数をそろえた配列 `int32[n, width, 列]` と、行があるかの `bool[n, width]`。
    ///
    /// `table` は `globals` のほかの配列の名前。足りない行は、ほかの行を指す列を -1、
    /// ほかの列を 0 で埋める。`width` を省くと、最も多い観測に合わせる。`width` に収まらない観測があれば ValueError。
    #[pyo3(signature = (table, width = None))]
    fn padded(
        &self,
        py: Python<'_>,
        table: &str,
        width: Option<Int<usize>>,
    ) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
        let (rows, offsets, table) = match table {
            "entities" => (&self.entities, &self.entity_offsets, Table::Entities),
            "pokemon" => (&self.pokemon, &self.pokemon_offsets, Table::Pokemon),
            "resolving" => (&self.resolving, &self.resolving_offsets, Table::Resolving),
            "effects" => (&self.effects, &self.effect_offsets, Table::Effects),
            "history" => (&self.history, &self.history_offsets, Table::History),
            "actions" => (&self.actions, &self.action_offsets, Table::Actions),
            _ => {
                return Err(PyValueError::new_err(
                    "table は \"entities\"、\"pokemon\"、\"effects\"、\"resolving\"、\"history\"、\"actions\" のどれかにする",
                ));
            }
        };
        let values = PyBuffer::<i32>::get(rows.bind(py))?.to_vec(py)?;
        let offsets = PyBuffer::<i64>::get(offsets.bind(py))?.to_vec(py)?;
        let columns = table.width();
        // 区切りは Python から書き換えられる。
        let parts: Vec<&[i32]> = offsets
            .windows(2)
            .map(|pair| {
                let [start, end] = pair else { return None };
                let at = |row: &i64| usize::try_from(*row).ok()?.checked_mul(columns);
                values.get(at(start)?..at(end)?)
            })
            .collect::<Option<_>>()
            .ok_or_else(|| PyValueError::new_err("区切りが行の範囲の外を指している"))?;
        let longest = parts.iter().map(|part| part.len() / columns).max();
        let longest = longest.unwrap_or(0);
        let width = width.map_or(longest.max(1), |Int(width)| width);
        if width == 0 || longest > width {
            return Err(PyValueError::new_err(format!(
                "width {width} に収まらない（{longest} 行の観測がある）"
            )));
        }
        arrays::padded(py, &parts, width, &table.padding())
    }
}

/// 配列の列の名前、意味、語彙。版は `ENCODING_VERSION`。
#[pyfunction]
pub(super) fn encoding_schema(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    to_python(py, &encode::schema())
}
