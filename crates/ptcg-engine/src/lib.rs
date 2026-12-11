//! ゲームの状態、進行、効果の仕組み、ルール。入出力はしない。

mod card;
mod ids;
mod rng;
mod state;
mod zones;

pub use card::CardInstance;
pub use ids::{CardId, CardIdx, PlayerId};
pub use rng::{CoinFace, GameRng};
pub use state::{GameState, InvariantViolation, ZoneError};
pub use zones::{DEFAULT_BENCH_CAPACITY, Location, MAX_BENCH, PlayerZones, Zone};
