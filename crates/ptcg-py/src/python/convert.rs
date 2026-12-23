//! 引数と戻り値の変換。

use ptcg_engine::{CardId, GameConfig, PlayerId, RuleSet};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use serde::Serialize;

use super::errors::{EngineError, game_error};
use crate::game::GameSettings;

pub(super) fn player_from(player: u8) -> PyResult<PlayerId> {
    match player {
        0 => Ok(PlayerId::P0),
        1 => Ok(PlayerId::P1),
        _ => Err(PyValueError::new_err("player は 0 か 1 にする")),
    }
}

pub(super) fn card_ids(deck: Vec<u32>) -> Vec<CardId> {
    deck.into_iter().map(CardId).collect()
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
    for (byte, part) in bytes.iter_mut().zip(seed.extract::<u64>()?.to_le_bytes()) {
        *byte = part;
    }
    Ok(bytes)
}

pub(super) fn settings_from(
    py: Python<'_>,
    max_decisions: Option<u32>,
    tiebreak: bool,
    rules: &str,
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
        max_decisions,
        tiebreak,
        rules,
    })
    .map_err(|error| game_error(py, error))
}

pub(super) fn to_json(value: &impl Serialize) -> PyResult<String> {
    serde_json::to_string(value).map_err(|error| EngineError::new_err(error.to_string()))
}

/// 辞書、一覧、組にする。JSON の文字列を経るより速い（docs/design-runtime.md 4.5）。
pub(super) fn to_python<'py>(
    py: Python<'py>,
    value: &impl Serialize,
) -> PyResult<Bound<'py, PyAny>> {
    pythonize::pythonize(py, value).map_err(PyErr::from)
}
