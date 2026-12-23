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
    /// 省略した設定も読めるよう、読み込みでも既定を使う。
    #[serde(default)]
    pub tiebreak: bool,
    /// 従うルール（docs/design.md 7 章）。省略した設定も読めるよう、読み込みでも既定を使う。
    #[serde(default)]
    pub rules: RuleSet,
}

/// 従うルール。C++ 版と違う点を、どちらに合わせるか（docs/design.md 7 章）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleSet {
    /// 公式ルールどおりに動く。
    #[default]
    Official,
    /// C++ 版の挙動に合わせる。差分テストで C++ 版と比べるときに使う。
    ///
    /// 対戦の準備（先攻・後攻を選ぶ人と、引き直しの手順）と、対戦の中の違い（docs/design.md 7 章の
    /// 表）を合わせる。C++ 版の不具合は再現しない。
    CabtCompatible,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omitted_settings_read_as_the_default() {
        let config: GameConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(config, GameConfig::default());
        let config: GameConfig = serde_json::from_str(r#"{"max_decisions":3000}"#).unwrap();
        assert!(!config.tiebreak);
        let config: GameConfig = serde_json::from_str(r#"{"tiebreak":true}"#).unwrap();
        assert!(config.tiebreak);
        assert_eq!(config.rules, RuleSet::Official);
        let config: GameConfig = serde_json::from_str(r#"{"rules":"official"}"#).unwrap();
        assert_eq!(config.rules, RuleSet::Official);
        let config: GameConfig = serde_json::from_str(r#"{"rules":"cabt_compatible"}"#).unwrap();
        assert_eq!(config.rules, RuleSet::CabtCompatible);
    }
}
