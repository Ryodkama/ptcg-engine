//! トレーナーズと起動の特性を使うときの定義（docs/design-effects.md 2.1）。
//!
//! カードの定義が持つ形で、使えるかの判定と使う処理（`play`）がこの値を読む。

use serde::{Deserialize, Serialize};

use crate::effect::{CardFilter, Cond, Effect};

/// トレーナーズや起動の特性を使うときの定義。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UseEffect {
    /// 使える条件。満たさなければ使えない（「●●なら使える」）。使うトレーナーズ自身は、手札の枚数に数えない。
    pub condition: Cond,
    /// 使うためにすること。払えなければ使えない（「手札を 2 枚トラッシュしなければ使えない」）。
    pub cost: Option<UseCost>,
    /// 効果。
    pub effect: Effect,
    /// 先攻の最初の番に使えるか。サポートだけが読む。
    pub first_turn: FirstTurn,
    /// 手札から同時に使う、同じ名前のカードの枚数（「2枚同時にしか使えない」）。手札から使うトレーナーズだけが読む。
    /// 効果は、まとめて 1 回だけはたらく。
    #[serde(default = "one")]
    pub copies: u8,
    /// 同じ名前のカードを何枚か同時に使うこともできるなら（「1枚または4枚同時に使え」）、そのときの定義。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub or_together: Option<Box<UseEffect>>,
}

fn one() -> u8 {
    1
}

/// サポートとワザを先攻の最初の番に使えるか（上級ガイド p.10、あそびかた）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FirstTurn {
    /// ルールどおり使えない。
    #[default]
    Forbidden,
    /// 「このカード（ワザ）は、先攻プレイヤーの最初の番でも使える。」
    Allowed,
}

/// 場にも手札にも無いカードを使うときの、カードのある所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UseFrom {
    /// トラッシュにある（「このカードがトラッシュにあるなら、自分の番に使える」）。
    Discard,
    /// 自分の番のはじめに山札から引き、まだ手札に加えていない（「手札に加える前に使える」）。
    Drawn,
    /// 自分の番に、ウラになっている自分のサイドからとり、まだ手札に加えていない。
    Prize,
}

impl UseEffect {
    /// 条件もコストも無く、`effect` を行う定義。
    #[must_use]
    pub fn new(effect: Effect) -> Self {
        Self {
            condition: Cond::And(Vec::new()),
            cost: None,
            effect,
            first_turn: FirstTurn::Forbidden,
            copies: one(),
            or_together: None,
        }
    }

    /// 使える条件を `condition` にする。
    #[must_use]
    pub fn when(self, condition: Cond) -> Self {
        Self { condition, ..self }
    }

    /// 先攻の最初の番にも使えるようにする。
    #[must_use]
    pub fn usable_on_first_turn(self) -> Self {
        Self {
            first_turn: FirstTurn::Allowed,
            ..self
        }
    }

    /// 手札の同じ名前のカードを、`copies` 枚同時に使うようにする。
    #[must_use]
    pub fn played_together(self, copies: u8) -> Self {
        Self { copies, ..self }
    }

    /// 同じ名前のカードを何枚か同時に使うなら、`usage` になるようにする。
    #[must_use]
    pub fn or_together(self, usage: UseEffect) -> Self {
        Self {
            or_together: Some(Box::new(usage)),
            ..self
        }
    }

    /// 使うためのコストを `cost` にする。
    #[must_use]
    pub fn cost(self, cost: UseCost) -> Self {
        Self {
            cost: Some(cost),
            ..self
        }
    }
}

/// 使うためにすること。効果の前に行い、すべて払えないなら使えない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum UseCost {
    /// 使う人の手札から、`filter` のカードを `count` 枚選んでトラッシュする。
    /// 使っているトレーナーズ自身は数えない。
    DiscardFromHand {
        /// トラッシュできるカード。
        filter: CardFilter,
        /// 枚数。
        count: u8,
    },
    /// 「自分の手札を{n}枚、ロストゾーンに置かなければ使えない」。使っているトレーナーズ自身は数えない
    /// （公式 Q&A のロストスイーパー）。
    LoseFromHand {
        /// 枚数。
        count: u8,
    },
    /// 「使ったなら、このポケモンをきぜつさせる」。特性の効果で何も変わらなければ使えない（公式 Q&A の
    /// レアコイル、フォレトスex）。効果の相手が効果を受けなくても、このポケモンはきぜつする（同じく
    /// サマヨール「カースドボム」）。きぜつの処理は、特性の効果のあとに行う（同じくレアコイル）。
    KnockOutThis,
    /// 「使ったなら、このカードをトラッシュする」。手札にあるときに使う特性
    /// （[`Ability::activated_in_hand`](super::Ability::activated_in_hand)）だけが持つ。効果の前に、手札からトラッシュする。
    DiscardThis,
    /// 「このカードをベンチに出す」。[`UseCost::DiscardThis`] と同じく、手札にあるときに使う特性だけが持ち、
    /// 効果の前に出す。
    BenchThis,
    /// 「使ったなら、このカードをロストゾーンに置く」。[`UseCost::DiscardThis`] と同じく、手札にあるときに使う特性だけが
    /// 持つ。
    LoseThis,
    /// 「このカードを手札から直接バトル場に出す。その場合、バトルポケモンはベンチへもどす」。ベンチに空きが要る。
    /// [`UseCost::BenchThis`] と同じく、手札にあるときに使う特性だけが持ち、効果の前に出す。
    ActiveThis,
}

impl UseCost {
    /// 「このカードは、自分の手札を{n}枚トラッシュしなければ使えない」。どのカードでもよい。
    #[must_use]
    pub fn discard_from_hand(count: u8) -> Self {
        UseCost::DiscardFromHand {
            filter: CardFilter::Any,
            count,
        }
    }
}

/// 起動の特性。自分の番に、番の中の行動として使う。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Activated {
    /// 使える回数。
    pub limit: AbilityLimit,
    /// 使うときの定義。
    pub usage: UseEffect,
}

/// 起動の特性を使える回数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityLimit {
    /// 何回でも使える。
    Unlimited,
    /// 「自分の番に 1 回使える」。1 匹ごとに数え、場を離れて出直したポケモンはまた使える
    /// （上級ガイド p.56、60）。
    OncePerTurn,
    /// 「この番、すでに別の『●●』を使っていたなら、この特性は使えない」。同じ名前の特性は、
    /// どのポケモンのものでも番に 1 回だけ。使ったポケモンが場を離れても数える（上級ガイド p.57〜58）。
    OncePerTurnByName,
    /// VSTAR パワー。「対戦中、自分は VSTAR パワーを1回しか使えない」。
    VstarPower,
}
