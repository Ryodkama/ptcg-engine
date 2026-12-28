//! Python から対戦を動かす拡張モジュール（docs/design-runtime.md 3.1）。
//!
//! 対戦の進め方は Python に依存しない部分に置き、`python` の feature を付けたときだけ PyO3 の口を
//! 作る。こうすると、`cargo test` に Python が要らない。

mod deck;
mod encode;
mod error;
mod game;
mod hash;
mod replay;
mod saved;
mod search;
mod seed;
mod vec_env;
mod view;

#[cfg(feature = "python")]
mod python;

#[cfg(test)]
mod testing;

pub use deck::{deck_problems, parse_deck, read_deck};
pub use encode::{Encoding, SCHEMA_VERSION, Schema, Table, card_features, card_number, schema};
pub use error::{DeckFileError, GameError};
pub use game::{Cards, End, Game, GameSettings};
pub use replay::{Replay, ReplayCheck};
pub use search::{CardRows, GameBatch, InformationSet, Worlds};
pub use seed::{Matchup, RandomChooser};
pub use vec_env::{Encodings, FinalGames, FinishedGame, Slot, VecEnv, VecEnvSettings};
pub use view::{ActionField, ActionView, CardRef, DecisionView, EventView};
