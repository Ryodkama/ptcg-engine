//! 対戦の設定（docs/design-runtime.md 3.2）。

use serde::{Deserialize, Serialize};

/// 対戦の設定。既定では上限を設けず、タイブレークも行わない。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameConfig {
    /// 答えられる判断の数の上限。答えた数がこれに達したあとに次の判断が来たら、
    /// [`AbortReason::DecisionLimit`](crate::AbortReason::DecisionLimit) で対戦を打ち切る。
    /// 実時間ではなく判断の数で数え、結果が機械の速さに左右されないようにする。
    pub max_decisions: Option<u32>,
    /// 引き分けのときに、タイブレーク（上級ガイド p.13）を始めるか。既定は始めず、引き分けで終える。
    pub tiebreak: bool,
}
