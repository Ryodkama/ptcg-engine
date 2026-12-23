//! 数の配列の受け渡し。
//!
//! 配列は、`bytearray` を型付きの `memoryview` にして返す。numpy に依存せず、`numpy.asarray` では
//! 複製せずに読み書きできる。`unsafe` も要らない。

use pyo3::buffer::PyBuffer;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyByteArray, PyMemoryView};

/// `format` は `struct` の型の文字で、`bytes` はその型のこの機械での並び。
fn view<'py>(
    py: Python<'py>,
    bytes: &[u8],
    format: &str,
    shape: &[usize],
) -> PyResult<Bound<'py, PyAny>> {
    PyMemoryView::from(&PyByteArray::new(py, bytes))?.call_method1("cast", (format, shape.to_vec()))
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

/// 行動の番号の列。64 ビットか 32 ビットの整数の配列はそのまま写し、ほかは 1 つずつ読む。
pub(super) fn actions(values: &Bound<'_, PyAny>) -> PyResult<Vec<i64>> {
    if let Ok(buffer) = PyBuffer::<i64>::get(values) {
        check_dimensions(buffer.dimensions())?;
        return buffer.to_vec(values.py());
    }
    if let Ok(buffer) = PyBuffer::<i32>::get(values) {
        check_dimensions(buffer.dimensions())?;
        let actions = buffer.to_vec(values.py())?;
        return Ok(actions.into_iter().map(i64::from).collect());
    }
    values.extract()
}

fn check_dimensions(dimensions: usize) -> PyResult<()> {
    if dimensions == 1 {
        return Ok(());
    }
    Err(PyValueError::new_err("行動は 1 次元の配列にする"))
}
