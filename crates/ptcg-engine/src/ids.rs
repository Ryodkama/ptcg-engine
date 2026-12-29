//! 識別子の型。カードの種類、状態の中のカード、場のポケモン、プレイヤーを取り違えないように分ける。
//!
//! ワザや特性の ID は、使う Issue で足す。

use serde::{Deserialize, Serialize};

/// カードの ID。公式カードデータベースのカード ID（カードの種類を表す）。
///
/// 同じカードを 4 枚入れたデッキでは、4 枚とも同じ `CardId` を持つ。
/// 1 枚ずつを区別するときは [`CardIdx`] を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CardId(pub u32);

/// カードの名前の ID。名前が同じカードは、エキスパンションや効果が違っても同じ値を持つ。
///
/// デッキの 4 枚の制限、名前を指定する効果、進化元の照合に使う（docs/design.md 3 章）。
/// 値はカードのデータベースが読み込みのときに振るので、別のデータベースの値とは比べられない。
/// そのため保存しない（`Serialize` を付けない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NameId(pub u32);

/// ポケモンのカードの名前。どのカードかは表さない。
///
/// その名前のポケモンのうち、いちばん小さい [`CardId`] で表す。名前だけが分かっていて、どのカードかは分からない
/// ときに使う。[`NameId`] と違い、保存する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CardName(pub CardId);

/// 名前と効果が同じカードの ID。再録のように ID だけが違うカードは同じ値を持つ。
///
/// 効果の実装を共有する単位に使う（docs/design-cards.md 3 章）。[`NameId`] と同じく、
/// 値はデータベースごとに振るので保存しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DefId(pub u32);

/// 「ロケット団のポケモン」のような、ポケモンの持ち主の ID。
///
/// 効果の木に書いて保存するので、[`NameId`] と違い、値はデータベースごとに変わらない。どの持ち主が
/// どの値かは `ptcg-cards` が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OwnerId(pub u16);

/// 「名前に「ロトム」とつくポケモン」のような、名前に含まれる言葉の ID。[`OwnerId`] と同じく、効果の木に
/// 書いて保存し、どの言葉がどの値かは `ptcg-cards` が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NamePartId(pub u16);

/// 「ワザ「りんしょう」を持つポケモン」のような、名前で指すワザか特性の ID。[`OwnerId`] と同じく、効果の木に
/// 書いて保存し、どの名前がどの値かは `ptcg-cards` が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SkillNameId(pub u16);

/// 名前で指すワザか特性。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Skill {
    /// ワザ。
    Attack(SkillNameId),
    /// 特性。
    Ability(SkillNameId),
}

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

/// カードに書かれているワザ 1 つ。場のポケモンが、ほかのカードに書かれているワザを使うときに、どのワザかを
/// 表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AttackRef {
    /// ワザが書かれているカード。
    pub card: CardId,
    /// そのカードの中の並び順。
    pub attack: AttackIndex,
}

/// ポケモンの特性の並び順（0 から）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AbilityIndex(pub u8);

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
