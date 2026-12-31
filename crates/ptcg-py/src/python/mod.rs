//! PyO3 の口。値の変換と例外だけを受け持ち、対戦の進め方は持たない。

mod arrays;
mod cards;
mod convert;
mod encoded;
mod errors;
mod game;
mod replay;
mod search;
mod vec_env;

use pyo3::prelude::*;

// 拡張モジュールの中だけで使う。Python とほかのライブラリの確保は変わらない。
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// ポケモンカードゲームのシミュレータ。
#[pymodule]
mod ptcg_py {
    #[pymodule_export]
    use super::cards::{Cards, read_deck};
    #[pymodule_export]
    use super::encoded::{Encoded, encoding_schema};
    #[pymodule_export]
    use super::errors::{
        AssumptionError, CardDataError, ChanceError, DeckError, DeckMismatchError,
        DeterminizeError, EngineError, GameFinishedError, HiddenCardInEffectError,
        HiddenChoiceError, InvalidActionError, PtcgError, ReplayError, SaveError, SituationError,
    };
    #[pymodule_export]
    use super::game::{Game, Matchup, Outcome, RandomChooser};
    #[pymodule_export]
    use super::replay::{Replay, ReplayCheck};
    #[pymodule_export]
    use super::search::{GameBatch, InformationSet};
    #[pymodule_export]
    use super::vec_env::{Batch, FinishedGame, VecEnv};

    #[pymodule_export]
    const ENCODING_VERSION: u32 = crate::encode::SCHEMA_VERSION;
    #[pymodule_export]
    const OUTCOME_NONE: u8 = super::vec_env::OUTCOME_NONE;
    #[pymodule_export]
    const OUTCOME_WIN_P0: u8 = super::vec_env::OUTCOME_WIN_P0;
    #[pymodule_export]
    const OUTCOME_WIN_P1: u8 = super::vec_env::OUTCOME_WIN_P1;
    #[pymodule_export]
    const OUTCOME_DRAW: u8 = super::vec_env::OUTCOME_DRAW;
    #[pymodule_export]
    const OUTCOME_ABORTED: u8 = super::vec_env::OUTCOME_ABORTED;
    #[pymodule_export]
    const OUTCOME_ERROR: u8 = super::vec_env::OUTCOME_ERROR;
}
