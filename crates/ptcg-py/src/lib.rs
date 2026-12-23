//! Python から対戦を動かす拡張モジュール（docs/design-runtime.md 3.1）。
//!
//! 対戦の進め方は Python に依存しない部分に置き、`cargo test` に Python が要らないようにする。

mod deck;
mod error;
mod game;
mod seed;
mod vec_env;
mod view;

#[cfg(test)]
mod testing;

pub use deck::{deck_problems, parse_deck, read_deck};
pub use error::{DeckFileError, GameError};
pub use game::{Cards, End, Game, GameSettings};
pub use seed::{Matchup, RandomChooser};
pub use vec_env::{FinishedGame, Slot, VecEnv, VecEnvSettings};
pub use view::{ActionField, ActionView, CardRef, DecisionView};
