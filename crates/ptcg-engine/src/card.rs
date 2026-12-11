//! 状態の中の 1 枚のカード。
//!
//! カードの定義（HP、ワザなど）は持たず、どのカードか（`CardId`）と持ち主、
//! 各プレイヤーがそのカードを知っているかを持つ。どの領域にあるかは領域の側（`zones`）が持つ。

use serde::{Deserialize, Serialize};

use crate::ids::{CardId, PlayerId};

/// 対戦に使われている 1 枚のカード。アリーナに置かれ、[`crate::CardIdx`] で指す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInstance {
    id: CardId,
    owner: PlayerId,
    /// `known[p]`：プレイヤー p が、このカードが今の領域にあると知っている
    /// （docs/design-decisions.md 7.1）。
    known: [bool; 2],
}

impl CardInstance {
    /// だれにも知られていないカード。
    pub(crate) fn new(id: CardId, owner: PlayerId) -> Self {
        Self {
            id,
            owner,
            known: [false; 2],
        }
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

    /// `player` が、このカードが今の領域にあると知っているか。
    #[must_use]
    pub fn is_known_by(&self, player: PlayerId) -> bool {
        match player {
            PlayerId::P0 => self.known[0],
            PlayerId::P1 => self.known[1],
        }
    }

    pub(crate) fn set_known(&mut self, player: PlayerId, known: bool) {
        let slot = match player {
            PlayerId::P0 => &mut self.known[0],
            PlayerId::P1 => &mut self.known[1],
        };
        *slot = known;
    }
}
