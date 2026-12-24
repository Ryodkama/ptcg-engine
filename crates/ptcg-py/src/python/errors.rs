//! Python の例外。すべて `PtcgError` を継承する。

use ptcg_engine::DeterminizeError as Reason;
use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyRuntimeError, PyValueError};
use pyo3::prelude::*;

use crate::error::GameError;

create_exception!(
    ptcg_py,
    PtcgError,
    PyException,
    "このモジュールの例外の親。"
);
create_exception!(
    ptcg_py,
    CardDataError,
    PtcgError,
    "カードのデータを読めない。"
);
create_exception!(
    ptcg_py,
    DeckError,
    PtcgError,
    "デッキを読めないか、受け付けない。問題の一覧を `problems` に持つ。"
);
create_exception!(
    ptcg_py,
    InvalidActionError,
    PtcgError,
    "選べない行動。状態は変わらない。"
);
create_exception!(
    ptcg_py,
    GameFinishedError,
    PtcgError,
    "対戦はもう終わっている。"
);
create_exception!(
    ptcg_py,
    ChanceError,
    PtcgError,
    "コインの結果を待っているので判断が無いか、待っていないのに結果を与えようとした。"
);
create_exception!(
    ptcg_py,
    DeterminizeError,
    PtcgError,
    "見えないカードを仮定で埋めた対戦を作れない。"
);
create_exception!(
    ptcg_py,
    HiddenChoiceError,
    DeterminizeError,
    "相手が、見えないカードから選んでいる途中。"
);
create_exception!(
    ptcg_py,
    HiddenCardInEffectError,
    DeterminizeError,
    "解決中の効果が、見えないカードを持っている。"
);
create_exception!(
    ptcg_py,
    DeckMismatchError,
    DeterminizeError,
    "仮定したデッキが、見えているものと合わない。足りないカードの ID を `card_id` に持つ。"
);
create_exception!(ptcg_py, SaveError, PtcgError, "保存と読み込みに失敗した。");
create_exception!(
    ptcg_py,
    EngineError,
    PtcgError,
    "engine の不具合（panic を含む）。"
);

/// `problems` を持つ `DeckError` を作る。
pub(super) fn deck_error(py: Python<'_>, message: String, problems: Vec<String>) -> PyErr {
    let error = DeckError::new_err(message);
    match error.value(py).setattr("problems", problems) {
        Ok(()) => error,
        Err(failed) => failed,
    }
}

fn determinize_error(py: Python<'_>, message: String, reason: Reason) -> PyErr {
    let card_id = match reason {
        Reason::HiddenChoice => return HiddenChoiceError::new_err(message),
        Reason::HiddenCardInEffect => return HiddenCardInEffectError::new_err(message),
        Reason::MissingCard(id) | Reason::UndefinedCard(id) => Some(id.0),
        Reason::DeckSize { .. } | Reason::BasicPokemonMismatch => None,
    };
    let error = DeckMismatchError::new_err(message);
    match error.value(py).setattr("card_id", card_id) {
        Ok(()) => error,
        Err(failed) => failed,
    }
}

pub(super) fn game_error(py: Python<'_>, error: GameError) -> PyErr {
    let message = error.to_string();
    match error {
        GameError::InvalidAction { .. } | GameError::WrongActionCount { .. } => {
            InvalidActionError::new_err(message)
        }
        GameError::Finished => GameFinishedError::new_err(message),
        GameError::WaitingForChance | GameError::NoChance => ChanceError::new_err(message),
        GameError::Determinize(reason) => determinize_error(py, message, reason),
        GameError::Deck { problems, .. } => deck_error(py, message, problems),
        GameError::Settings(_) => PyValueError::new_err(message),
        GameError::Threads(_) => PyRuntimeError::new_err(message),
        GameError::Save(_) => SaveError::new_err(message),
        GameError::NewGame(_) | GameError::Engine(_) => EngineError::new_err(message),
    }
}
