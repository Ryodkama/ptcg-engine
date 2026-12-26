//! 数の配列の受け渡し。
//!
//! 配列は、`bytearray` を型付きの `memoryview` にして返す。numpy に依存せず、`numpy.asarray` では
//! 複製せずに読み書きできる。`unsafe` も要らない。

use pyo3::buffer::{PyBuffer, PyUntypedBuffer};
use pyo3::exceptions::{PyOverflowError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyMemoryView, PySlice};

use ptcg_engine::CardId;

use super::convert::{Int, card_ids};
use super::errors::InvalidActionError;
use crate::search::CardRows;

/// `format` は `struct` の型の文字で、`bytes` はその型のこの機械での並び。
fn view<'py>(
    py: Python<'py>,
    bytes: &[u8],
    format: &str,
    shape: &[usize],
) -> PyResult<Bound<'py, PyAny>> {
    cast(&PyByteArray::new(py, bytes), format, shape)
}

/// `shape` のうち 0 でよいのは、先頭（行の数）だけ。
fn cast<'py>(
    bytes: &Bound<'py, PyByteArray>,
    format: &str,
    shape: &[usize],
) -> PyResult<Bound<'py, PyAny>> {
    if let [0, columns @ ..] = shape {
        // `memoryview.cast` は長さ 0 を受け付けないので、1 行の配列から 0 行を切り出す。
        let py = bytes.py();
        let size: usize = match format {
            "q" => 8,
            "i" | "f" => 4,
            _ => 1,
        };
        let row = vec![0; size * columns.iter().product::<usize>()];
        let shape: Vec<usize> = [1].into_iter().chain(columns.iter().copied()).collect();
        let row = cast(&PyByteArray::new(py, &row), format, &shape)?;
        return row.get_item(PySlice::new(py, 0, 0, 1));
    }
    PyMemoryView::from(bytes)?.call_method1("cast", (format, shape.to_vec()))
}

pub(super) fn bools(py: Python<'_>, values: &[bool]) -> PyResult<Py<PyAny>> {
    let bytes: Vec<u8> = values.iter().map(|&value| u8::from(value)).collect();
    Ok(view(py, &bytes, "?", &[values.len()])?.unbind())
}

pub(super) fn u8s(py: Python<'_>, values: &[u8]) -> PyResult<Py<PyAny>> {
    Ok(view(py, values, "B", &[values.len()])?.unbind())
}

pub(super) fn i32s(py: Python<'_>, values: &[i32]) -> PyResult<Py<PyAny>> {
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_ne_bytes()).collect();
    Ok(view(py, &bytes, "i", &[values.len()])?.unbind())
}

/// 幅 `width` の行を続けた `parts` をつなげて、2 次元の配列にする。
pub(super) fn i32_rows<'a>(
    py: Python<'_>,
    parts: impl Iterator<Item = &'a [i32]> + Clone,
    width: usize,
) -> PyResult<Py<PyAny>> {
    let len: usize = parts.clone().map(<[i32]>::len).sum();
    let bytes = PyByteArray::new_with(py, len * size_of::<i32>(), |mut bytes| {
        for part in parts {
            let (head, rest) = bytes.split_at_mut(size_of_val(part));
            write_i32s(head, part);
            bytes = rest;
        }
        Ok(())
    })?;
    Ok(cast(&bytes, "i", &[len / width, width])?.unbind())
}

/// `filler` と同じ幅の行を続けた `parts` を、それぞれ `width` 行の配列に並べたものと、行があるかの
/// 配列。`parts` は `width` 行に収まり、足りない行は `filler` で埋める。
pub(super) fn padded(
    py: Python<'_>,
    parts: &[&[i32]],
    width: usize,
    filler: &[i32],
) -> PyResult<(Py<PyAny>, Py<PyAny>)> {
    let columns = filler.len();
    let too_big = || PyValueError::new_err("width が大きすぎる");
    let rows = parts.len().checked_mul(width).ok_or_else(too_big)?;
    let row_bytes = size_of_val(filler);
    let bytes = rows.checked_mul(row_bytes).ok_or_else(too_big)?;
    let values = PyByteArray::new_with(py, bytes, |bytes| {
        for (block, part) in bytes.chunks_exact_mut(width * row_bytes).zip(parts) {
            let (rows, rest) = block.split_at_mut(size_of_val(*part));
            write_i32s(rows, part);
            for row in rest.chunks_exact_mut(row_bytes) {
                write_i32s(row, filler);
            }
        }
        Ok(())
    })?;
    let mask = PyByteArray::new_with(py, rows, |bytes| {
        for (block, part) in bytes.chunks_exact_mut(width).zip(parts) {
            for (flag, _) in block.iter_mut().zip(part.chunks_exact(columns)) {
                *flag = 1;
            }
        }
        Ok(())
    })?;
    let values = cast(&values, "i", &[parts.len(), width, columns])?;
    let mask = cast(&mask, "?", &[parts.len(), width])?;
    Ok((values.unbind(), mask.unbind()))
}

fn write_i32s(bytes: &mut [u8], values: &[i32]) {
    for (bytes, value) in bytes.as_chunks_mut().0.iter_mut().zip(values) {
        *bytes = value.to_ne_bytes();
    }
}

pub(super) fn i64s(py: Python<'_>, values: &[i64]) -> PyResult<Py<PyAny>> {
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_ne_bytes()).collect();
    Ok(view(py, &bytes, "q", &[values.len()])?.unbind())
}

/// 行ごとに 2 つの値を持つ、2 次元の配列。
pub(super) fn f32_pairs(py: Python<'_>, values: &[[f32; 2]]) -> PyResult<Py<PyAny>> {
    let bytes: Vec<u8> = values
        .iter()
        .flatten()
        .flat_map(|v| v.to_ne_bytes())
        .collect();
    Ok(view(py, &bytes, "f", &[values.len(), 2])?.unbind())
}

/// 64 ビットか 32 ビットの整数の配列の、中身と形。ほかのものは `None`。
fn int_buffer(values: &Bound<'_, PyAny>) -> PyResult<Option<(Vec<i64>, Vec<usize>)>> {
    if let Ok(buffer) = PyUntypedBuffer::get(values) {
        // PyO3 0.30 は、リトルエンディアンの機械で `>` を機械と同じ順番とみなし、逆に読む。
        let foreign: &[u8] = if cfg!(target_endian = "little") {
            b">!"
        } else {
            b"<"
        };
        let order = buffer.format().to_bytes().first();
        if order.is_some_and(|order| foreign.contains(order)) {
            return Err(PyValueError::new_err(
                "配列のバイトの順番が、この機械と違う",
            ));
        }
    }
    if let Ok(buffer) = PyBuffer::<i64>::get(values) {
        return Ok(Some((buffer.to_vec(values.py())?, buffer.shape().to_vec())));
    }
    if let Ok(buffer) = PyBuffer::<i32>::get(values) {
        let ints = buffer.to_vec(values.py())?;
        let ints = ints.into_iter().map(i64::from).collect();
        return Ok(Some((ints, buffer.shape().to_vec())));
    }
    Ok(None)
}

/// カードの ID の表。`[行, 列]` の整数の配列か、行の列。1 次元なら 1 行とする。
pub(super) fn card_rows(values: &Bound<'_, PyAny>) -> PyResult<CardRows> {
    let uneven = || PyValueError::new_err("カードの表の行の長さがそろっていない");
    let card = |id: i64| match u32::try_from(id) {
        Ok(id) => Ok(CardId(id)),
        Err(_) => Err(PyValueError::new_err(format!("{id} はカードの ID でない"))),
    };
    if let Some((ids, shape)) = int_buffer(values)? {
        let (rows, width) = match *shape {
            [width] => (1, width),
            [rows, width] => (rows, width),
            _ => {
                return Err(PyValueError::new_err("カードの表は 2 次元の配列にする"));
            }
        };
        let cards = ids.into_iter().map(card).collect::<PyResult<Vec<_>>>()?;
        return CardRows::new(rows, width, cards).ok_or_else(uneven);
    }
    let items = values.try_iter()?.collect::<PyResult<Vec<_>>>()?;
    // 数が並んでいれば、それが 1 行。
    if items
        .first()
        .is_none_or(|item| item.extract::<Int<i64>>().is_ok())
    {
        let cards = items
            .iter()
            .map(|item| Ok(CardId(item.extract::<Int<u32>>()?.0)));
        let cards = cards.collect::<PyResult<Vec<_>>>()?;
        return CardRows::new(1, items.len(), cards).ok_or_else(uneven);
    }
    let mut cards = Vec::new();
    let mut width = None;
    for item in &items {
        let before = cards.len();
        match int_buffer(item)? {
            Some((ids, shape)) if shape.len() == 1 => {
                for id in ids {
                    cards.push(card(id)?);
                }
            }
            _ => cards.extend(card_ids(item.extract::<Vec<Int<u32>>>()?)),
        }
        let len = cards.len() - before;
        if *width.get_or_insert(len) != len {
            return Err(uneven());
        }
    }
    CardRows::new(items.len(), width.unwrap_or(0), cards).ok_or_else(uneven)
}

/// 行動の番号の列。64 ビットか 32 ビットの整数の配列はそのまま写し、ほかは 1 つずつ読む。
pub(super) fn actions(values: &Bound<'_, PyAny>) -> PyResult<Vec<i64>> {
    let one_dimension = || PyValueError::new_err("行動は 1 次元の配列にする");
    if let Ok(buffer) = PyUntypedBuffer::get(values)
        && buffer.dimensions() != 1
    {
        return Err(one_dimension());
    }
    if let Some((actions, _)) = int_buffer(values)? {
        return Ok(actions);
    }
    values.try_iter()?.map(|value| action(&value?)).collect()
}

/// 行動の番号 1 つ。`i64` に収まらない値も、選べない行動として扱う。
pub(super) fn action(value: &Bound<'_, PyAny>) -> PyResult<i64> {
    value.extract().map_err(|error: PyErr| {
        if error.is_instance_of::<PyOverflowError>(value.py()) {
            return InvalidActionError::new_err(format!("行動 {value} は選べない"));
        }
        error
    })
}
