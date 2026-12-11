//! 状態の中の 1 枚のカード。
//!
//! カードの定義（HP、ワザなど）は持たず、どのカードか（`CardId`）と持ち主だけを持つ。
//! どの領域にあるかは領域の側（`zones`）が持つ。

use serde::{Deserialize, Serialize};

use crate::ids::{CardId, PlayerId};

/// 対戦に使われている 1 枚のカード。アリーナに置かれ、[`crate::CardIdx`] で指す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInstance {
    id: CardId,
    owner: PlayerId,
}

impl CardInstance {
    pub(crate) fn new(id: CardId, owner: PlayerId) -> Self {
        Self { id, owner }
    }

    /// どのカードか（公式のカード ID）。
    #[must_use]
    pub fn id(&self) -> CardId {
        self.id
    }

    /// カードの持ち主。デッキにこのカードを入れたプレイヤー。
    #[must_use]
    pub fn owner(&self) -> PlayerId {
        self.owner
    }
}
