//! 外部に見せる型（判断待ち、選択、観測、ログ）と、その形式。
//!
//! 判断と観測の型は `step`、`apply`、`observe` が直接使うので `ptcg-engine` に定義し、
//! ここから公開する。
//! 依存は ptcg-api から ptcg-engine への一方向に保つ。

pub use ptcg_engine::{
    AbortReason, AttackIndex, CardId, CardIdx, CardView, ChanceKind, ChanceNode, ChanceOutcome,
    Choice, ChoiceError, DecisionKind, GameConfig, HiddenZone, InternalError, Location,
    NewActiveReason, Observation, OncePerTurn, Outcome, PendingDecision, Picks, PlayerId,
    PlayerView, PokemonView, SetupReport, StepResult, TurnInfo, Zone, ZoneError,
};
