//! 状態の中の 1 枚のカード。
//!
//! カードの定義（HP、ワザなど）は持たず、どのカードか（`CardId`）と持ち主、
//! 各プレイヤーがそのカードを知っているかを持つ。どの領域にあるかは領域の側（`zones`）が持つ。

use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};

use crate::ids::{CardId, PlayerId};

/// 対戦に使われている 1 枚のカード。アリーナに置かれ、[`crate::CardIdx`] で指す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInstance {
    id: CardId,
    owner: PlayerId,
    /// `known[p]`：プレイヤー p が、このカードが今の領域にあると知っている
    /// （docs/design-decisions.md 7.1）。
    known: [bool; 2],
    /// `placed[p]`：プレイヤー p が、このカードが山札かサイドの何枚目にあるかを知っている。知っているカードで、
    /// 山札かサイドにある間だけ `true` になる。
    ///
    /// 知っているカードは少ないので、保存では、どちらも知らないときに省く。
    #[serde(default, skip_serializing_if = "is_unplaced")]
    placed: [bool; 2],
    /// `group[p]`：プレイヤー p が、同じ番号のカードの組が、今それらのある山札の位置の組にあることを
    /// 知っている。どれがどの位置かは知らない（切って山札の下にもどしたカードなど）。0 は組に入らない。
    #[serde(default, skip_serializing_if = "is_ungrouped")]
    group: [u8; 2],
    /// サイドで、オモテになっているか。両者が位置を知っている。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    face_up: bool,
}

impl CardInstance {
    /// だれにも知られていないカード。
    pub(crate) fn new(id: CardId, owner: PlayerId) -> Self {
        Self {
            id,
            owner,
            known: [false; 2],
            placed: [false; 2],
            group: [0; 2],
            face_up: false,
        }
    }

    /// どのカードか（公式のカード ID）。
    #[must_use]
    pub fn id(&self) -> CardId {
        self.id
    }

    /// サイドで、オモテになっているか。
    pub(crate) fn is_face_up(&self) -> bool {
        self.face_up
    }

    pub(crate) fn set_face_up(&mut self, face_up: bool) {
        self.face_up = face_up;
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
            self.forget_position(player);
        }
    }

    /// `player` が、このカードが山札かサイドの何枚目にあるかを知っているか。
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

    /// `player` が知っている、位置の組の番号。
    pub(crate) fn group_of(&self, player: PlayerId) -> Option<NonZeroU8> {
        NonZeroU8::new(match player {
            PlayerId::P0 => self.group[0],
            PlayerId::P1 => self.group[1],
        })
    }

    pub(crate) fn set_group(&mut self, player: PlayerId, group: Option<NonZeroU8>) {
        let slot = match player {
            PlayerId::P0 => &mut self.group[0],
            PlayerId::P1 => &mut self.group[1],
        };
        *slot = group.map_or(0, NonZeroU8::get);
    }

    /// `player` が、位置か、位置の組を知っているか。
    pub(crate) fn is_anchored_by(&self, player: PlayerId) -> bool {
        self.claims_position(player) || self.group_of(player).is_some()
    }

    /// 位置と位置の組の知識を消す。どこの領域にあるかの知識は残す。
    pub(crate) fn forget_position(&mut self, player: PlayerId) {
        self.set_placed(player, false);
        self.set_group(player, None);
    }

    /// 位置を知っているかを変える。知れば、位置の組からは抜ける。
    pub(crate) fn set_placed(&mut self, player: PlayerId, placed: bool) {
        if placed {
            self.set_group(player, None);
        }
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

/// serde が参照を渡す。
fn is_ungrouped(group: &[u8; 2]) -> bool {
    *group == [0; 2]
}
