//! 引数と戻り値の変換。

use ptcg_engine::{CardId, ChanceMode, EventRecording, GameConfig, PlayerId, RuleSet};
use pyo3::exceptions::{PyOverflowError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyMapping, PySequence, PyString};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::errors::{EngineError, game_error};
use crate::game::GameSettings;

/// 整数の引数。型に収まらない値を、`OverflowError` でなく `ValueError` にする。
#[derive(Debug, Clone, Copy)]
pub(super) struct Int<T>(pub(super) T);

impl<'a, 'py, T> FromPyObject<'a, 'py> for Int<T>
where
    T: FromPyObject<'a, 'py>,
{
    type Error = PyErr;

    fn extract(value: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        value.extract().map(Self).map_err(|error: T::Error| {
            let error = error.into();
            if error.is_instance_of::<PyOverflowError>(value.py()) {
                return PyValueError::new_err(format!("{} は範囲の外", value.to_owned()));
            }
            error
        })
    }
}

pub(super) fn player_from(player: Int<u8>) -> PyResult<PlayerId> {
    match player.0 {
        0 => Ok(PlayerId::P0),
        1 => Ok(PlayerId::P1),
        _ => Err(PyValueError::new_err("player は 0 か 1 にする")),
    }
}

pub(super) fn card_ids(deck: Vec<Int<u32>>) -> Vec<CardId> {
    deck.into_iter().map(|Int(id)| CardId(id)).collect()
}

/// 整数のシードは、`ptcg-cli random` の同じシードの 0 番の対戦と同じ列にする。
pub(super) fn seed_from(seed: &Bound<'_, PyAny>) -> PyResult<[u8; 32]> {
    if let Ok(bytes) = seed.cast::<PyBytes>() {
        return bytes
            .as_bytes()
            .try_into()
            .map_err(|_| PyValueError::new_err("bytes の seed は 32 バイトにする"));
    }
    let mut bytes = [0; 32];
    for (byte, part) in bytes
        .iter_mut()
        .zip(seed.extract::<Int<u64>>()?.0.to_le_bytes())
    {
        *byte = part;
    }
    Ok(bytes)
}

pub(super) fn settings_from(
    py: Python<'_>,
    max_decisions: Option<Int<u32>>,
    tiebreak: bool,
    rules: &str,
    record_events: bool,
) -> PyResult<GameSettings> {
    let rules = match rules {
        "official" => RuleSet::Official,
        "cabt_compatible" => RuleSet::CabtCompatible,
        _ => {
            return Err(PyValueError::new_err(
                "rules は \"official\" か \"cabt_compatible\" にする",
            ));
        }
    };
    GameSettings::new(GameConfig {
        max_decisions: max_decisions.map(|Int(max)| max),
        tiebreak,
        rules,
        // コインを外から決めるのは、探索用に作る対戦だけ。
        chance: ChanceMode::Internal,
    })
    .map(|settings| settings.with_events(event_recording(record_events)))
    .map_err(|error| game_error(py, error))
}

pub(super) fn event_recording(record: bool) -> EventRecording {
    if record {
        EventRecording::On
    } else {
        EventRecording::Off
    }
}

pub(super) fn chance_from(chance: &str) -> PyResult<ChanceMode> {
    match chance {
        "internal" => Ok(ChanceMode::Internal),
        "external" => Ok(ChanceMode::External),
        _ => Err(PyValueError::new_err(
            "chance は \"internal\" か \"external\" にする",
        )),
    }
}

pub(super) fn to_json(value: &impl Serialize) -> PyResult<String> {
    serde_json::to_string(value).map_err(|error| EngineError::new_err(error.to_string()))
}

/// 読む値の、辞書と一覧の入れ子の上限。engine が受け取る効果の深さより余裕がある。
const MAX_NESTING: u32 = 100;

/// 辞書と一覧から読む。形が違うか、知らないキーがあれば `ValueError`。
pub(super) fn from_python<T: DeserializeOwned + Serialize>(
    value: &Bound<'_, PyAny>,
) -> PyResult<T> {
    // 読む側は値の深さだけ再帰するので、先に確かめる。
    if !is_nested_within(value, MAX_NESTING)? {
        return Err(PyValueError::new_err("入れ子が深すぎる"));
    }
    let given: Value =
        pythonize::depythonize(value).map_err(|error| PyValueError::new_err(error.to_string()))?;
    let invalid = |error: serde_json::Error| PyValueError::new_err(error.to_string());
    let read = T::deserialize(&given).map_err(invalid)?;
    let understood = serde_json::to_value(&read).map_err(invalid)?;
    match unknown_key(&given, &understood) {
        Some(key) => Err(PyValueError::new_err(format!("知らないキー `{key}`"))),
        None => Ok(read),
    }
}

/// 辞書と一覧の入れ子が `depth` 段までか。自分自身を含む値も、ここで断る。
fn is_nested_within(value: &Bound<'_, PyAny>, depth: u32) -> PyResult<bool> {
    let is_text = value.is_instance_of::<PyString>() || value.is_instance_of::<PyBytes>();
    let items = if let Ok(mapping) = value.cast::<PyMapping>() {
        mapping.values()?.into_any()
    } else if !is_text && value.cast::<PySequence>().is_ok() {
        value.clone()
    } else {
        return Ok(true);
    };
    let Some(depth) = depth.checked_sub(1) else {
        return Ok(false);
    };
    for item in items.try_iter()? {
        if !is_nested_within(&item?, depth)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `given` のうち、読んだものを書き直した `understood` に無いキー。省いたときと同じ値は書き直さないことが
/// あるので、`null` と `false` のキーは見逃す。
fn unknown_key<'a>(given: &'a Value, understood: &Value) -> Option<&'a str> {
    match (given, understood) {
        (Value::Object(given), Value::Object(understood)) => {
            given
                .iter()
                .find_map(|(key, value)| match understood.get(key) {
                    Some(understood) => unknown_key(value, understood),
                    None if value.is_null() || *value == Value::Bool(false) => None,
                    None => Some(key.as_str()),
                })
        }
        (Value::Array(given), Value::Array(understood)) => given
            .iter()
            .zip(understood)
            .find_map(|(given, understood)| unknown_key(given, understood)),
        _ => None,
    }
}

/// 辞書、一覧、組にする。JSON の文字列を経るより速い（docs/design-runtime.md 4.5）。
pub(super) fn to_python<'py>(
    py: Python<'py>,
    value: &impl Serialize,
) -> PyResult<Bound<'py, PyAny>> {
    pythonize::pythonize(py, value).map_err(PyErr::from)
}
