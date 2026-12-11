//! 外部に見せる型（判断待ち、選択、観測、ログ）と、その形式。
//!
//! 判断の型は `step` と `apply` が直接使うので `ptcg-engine` に定義し、ここから公開する。
//! 依存は ptcg-api から ptcg-engine への一方向に保つ。

pub use ptcg_engine::{
    AbortReason, AttackIndex, CardIdx, ChanceKind, ChanceNode, ChanceOutcome, Choice, ChoiceError,
    DecisionKind, NewActiveReason, Outcome, PendingDecision, Picks, PlayerId, StepResult,
};
