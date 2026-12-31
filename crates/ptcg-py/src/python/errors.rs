//! Python の例外。すべて `PtcgError` を継承する。

use ptcg_engine::{
    AssumedZone, DeterminizeError as Reason, SituationError as Mismatch, ZoneProblem,
};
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
create_exception!(
    ptcg_py,
    AssumptionError,
    DeterminizeError,
    "指定した所の中身が、分かっていることと合わない。所を `zone`、カードの ID を `card_id` に持つ。"
);
create_exception!(
    ptcg_py,
    SituationError,
    PtcgError,
    "分かっていることを書き出せないか、そこから組み立てられない。場面が違うなら、その場面を `scene` に持つ。"
);
create_exception!(ptcg_py, SaveError, PtcgError, "保存と読み込みに失敗した。");
create_exception!(
    ptcg_py,
    ReplayError,
    PtcgError,
    "対戦の記録を作れないか、読めないか、再生すると違う対戦になる。"
);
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
        Reason::Zone { zone, problem } => return assumption_error(py, message, zone, problem),
        Reason::HiddenChoice => return HiddenChoiceError::new_err(message),
        Reason::HiddenCardInEffect => return HiddenCardInEffectError::new_err(message),
        Reason::MissingCard(id) | Reason::UndefinedCard(id) => Some(id.0),
        Reason::DeckSize { .. }
        | Reason::BasicPokemonMismatch
        | Reason::NamedCard(_)
        | Reason::HiddenPokemon => None,
    };
    let error = DeckMismatchError::new_err(message);
    match error.value(py).setattr("card_id", card_id) {
        Ok(()) => error,
        Err(failed) => failed,
    }
}

/// Python での、中身を指定する所の名前。`determinize_worlds` の引数と同じ。
pub(super) const ZONE_NAMES: [(&str, AssumedZone); 7] = [
    ("own_deck", AssumedZone::OwnDeck),
    ("own_prizes", AssumedZone::OwnPrizes),
    ("opponent_deck", AssumedZone::OpponentDeck),
    ("opponent_prizes", AssumedZone::OpponentPrizes),
    ("opponent_hand", AssumedZone::OpponentHand),
    ("opponent_active", AssumedZone::OpponentActive),
    ("opponent_bench", AssumedZone::OpponentBench),
];

fn assumption_error(
    py: Python<'_>,
    message: String,
    zone: AssumedZone,
    problem: ZoneProblem,
) -> PyErr {
    let card_id = match problem {
        ZoneProblem::UndefinedCard(id)
        | ZoneProblem::MissingCard(id)
        | ZoneProblem::NoCopyLeft(id) => Some(id.0),
        ZoneProblem::Size { .. }
        | ZoneProblem::Position(_)
        | ZoneProblem::BasicPokemon
        | ZoneProblem::NamedCard(_)
        | ZoneProblem::HiddenPokemon
        | ZoneProblem::DeckListNeeded => None,
    };
    let name = ZONE_NAMES.iter().find(|(_, named)| *named == zone);
    let error = AssumptionError::new_err(message);
    let value = error.value(py);
    let set = value
        .setattr("zone", name.map(|(name, _)| *name))
        .and_then(|()| value.setattr("card_id", card_id));
    set.err().unwrap_or(error)
}

fn situation_error(py: Python<'_>, message: String, reason: &Mismatch) -> PyErr {
    let scene = if let Mismatch::Scene(scene) = reason {
        Some(format!("{scene:?}"))
    } else {
        None
    };
    let error = SituationError::new_err(message);
    let set = error.value(py).setattr("scene", scene);
    set.err().unwrap_or(error)
}

/// 先頭の仮定の理由の例外に、作れない仮定の番号を `worlds` として付ける。
fn worlds_error(py: Python<'_>, message: String, worlds: Vec<usize>, first: GameError) -> PyErr {
    let error = game_error(py, first);
    let value = error.value(py);
    let set = value
        .setattr("args", (message,))
        .and_then(|()| value.setattr("worlds", worlds));
    set.err().unwrap_or(error)
}

pub(super) fn game_error(py: Python<'_>, error: GameError) -> PyErr {
    let message = error.to_string();
    match error {
        GameError::InvalidAction { .. } | GameError::WrongActionCount { .. } => {
            InvalidActionError::new_err(message)
        }
        GameError::Finished => GameFinishedError::new_err(message),
        GameError::WaitingForChance | GameError::NoChance => ChanceError::new_err(message),
        GameError::Worlds { worlds, first } => worlds_error(py, message, worlds, *first),
        GameError::Determinize(reason) => determinize_error(py, message, reason),
        GameError::Situation(reason) => situation_error(py, message, &reason),
        GameError::Deck { problems, .. } => deck_error(py, message, problems),
        GameError::Settings(_) => PyValueError::new_err(message),
        GameError::Threads(_) => PyRuntimeError::new_err(message),
        GameError::Save(_) => SaveError::new_err(message),
        GameError::Replay(_) => ReplayError::new_err(message),
        GameError::NewGame(_) | GameError::Engine(_) => EngineError::new_err(message),
    }
}
