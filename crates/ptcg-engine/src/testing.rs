//! 盤面を組み立てて確かめるテストの道具（docs/design.md 9 章、docs/design-cards.md 6 章）。
//!
//! このクレートのテストと、`testing` の機能を有効にしたほかのクレートのテストが使う。
//! 食い違いは panic で知らせ、テストを失敗にする。

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "テストの道具なので、食い違いは panic でテストを失敗にする"
)]

mod cards;
mod hidden;
#[cfg(test)]
pub(crate) mod random_battle;
mod scenario;
#[cfg(test)]
mod search;

pub use cards::{TestCatalog, TestPokemon};
pub use hidden::{Checked, check_information_set, check_lockstep};
pub use scenario::{Game, OPPONENT, PokemonSpec, Scenario, Side, YOU, pokemon};
