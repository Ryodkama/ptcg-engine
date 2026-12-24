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
    /// `placed[p]`：プレイヤー p が、このカードが山札の何枚目にあるかを知っている。知っているカードで、
    /// 山札にある間だけ `true` になる。
    ///
    /// 知っているカードは少ないので、保存では、どちらも知らないときに省く。
    #[serde(default, skip_serializing_if = "is_unplaced")]
    placed: [bool; 2],
}

impl CardInstance {
    /// だれにも知られていないカード。
    pub(crate) fn new(id: CardId, owner: PlayerId) -> Self {
        Self {
            id,
            owner,
            known: [false; 2],
            placed: [false; 2],
        }
    }

    /// どのカードか（公式のカード ID）。
    #[must_use]
    pub fn id(&self) -> CardId {
        self.id
    }

    /// 見えないカードを、仮定したカードにする。
    pub(crate) fn assume(&mut self, id: CardId) {
        self.id = id;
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
        if !known {
            self.set_placed(player, false);
        }
    }

    /// `player` が、このカードが山札の何枚目にあるかを知っているか。
    pub(crate) fn is_placed_by(&self, player: PlayerId) -> bool {
        self.is_known_by(player) && self.claims_position(player)
    }

    /// `player` が位置を知っているという記録があるか。正しい状態では [`CardInstance::is_placed_by`] と同じ。
    pub(crate) fn claims_position(&self, player: PlayerId) -> bool {
        match player {
            PlayerId::P0 => self.placed[0],
            PlayerId::P1 => self.placed[1],
        }
    }

    pub(crate) fn set_placed(&mut self, player: PlayerId, placed: bool) {
        let slot = match player {
            PlayerId::P0 => &mut self.placed[0],
            PlayerId::P1 => &mut self.placed[1],
        };
        *slot = placed;
    }
}

/// serde が参照を渡す。
fn is_unplaced(placed: &[bool; 2]) -> bool {
    *placed == [false; 2]
}
