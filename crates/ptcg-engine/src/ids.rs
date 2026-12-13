//! 識別子の型。カードの種類、状態の中のカード、場のポケモン、プレイヤーを取り違えないように分ける。
//!
//! ワザや特性の ID、同名グループの ID は、使う Issue で足す。

use serde::{Deserialize, Serialize};

/// カードの ID。公式カードデータベースのカード ID（カードの種類を表す）。
///
/// 同じカードを 4 枚入れたデッキでは、4 枚とも同じ `CardId` を持つ。
/// 1 枚ずつを区別するときは [`CardIdx`] を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CardId(pub u32);

/// 状態の中の 1 枚のカードを指す、アリーナ（カードの置き場）の添字。
///
/// 対戦の間、同じカードは同じ添字のままで、どの領域に動いても変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CardIdx(pub u16);

impl CardIdx {
    /// アリーナの `Vec` の添字として使う値。
    pub(crate) fn as_usize(self) -> usize {
        usize::from(self.0)
    }
}

/// 場のポケモンの番号（docs/design-effects.md 9.1）。
///
/// 場に出たときに新しい番号を振り、進化や入れ替えでは変えない。場を離れて戻ったポケモンは
/// 新しい番号になり、別のポケモンとして扱う（上級ガイド p.50、56、60）。
/// 一度振った番号は、対戦の間ほかのポケモンに振らない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PokemonId(pub u32);

/// バトルポケモンのワザの並び順（0 から）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AttackIndex(pub u8);

/// プレイヤー。対戦は 2 人で行う。
///
/// 先攻・後攻とは別のもので、対戦の始めに決まり、対戦の間は変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlayerId {
    /// プレイヤー 0。
    P0,
    /// プレイヤー 1。
    P1,
}

impl PlayerId {
    /// 2 人のプレイヤー。プレイヤーごとに処理するときに使う。
    pub const ALL: [PlayerId; 2] = [PlayerId::P0, PlayerId::P1];

    /// 相手のプレイヤー。
    #[must_use]
    pub fn opponent(self) -> PlayerId {
        match self {
            PlayerId::P0 => PlayerId::P1,
            PlayerId::P1 => PlayerId::P0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opponent_of_opponent_is_self() {
        for player in PlayerId::ALL {
            assert_ne!(player.opponent(), player);
            assert_eq!(player.opponent().opponent(), player);
        }
    }
}
