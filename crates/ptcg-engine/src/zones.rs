//! プレイヤーごとの領域（山札、手札、トラッシュ、サイド、バトル場、ベンチ）。
//!
//! 領域はカードの添字（[`CardIdx`]）だけを持つ。カードを領域の間で動かす操作と、
//! 「どのカードもちょうど 1 つの領域にある」の検査は `state` が担当する。
//! スタジアム、ロストゾーン、ポケモンに付いているカード（エネルギー、どうぐ、進化前）は、
//! 使う Issue で足す。

use arrayvec::ArrayVec;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use smallvec::SmallVec;

use crate::ids::{CardIdx, PlayerId};

/// ベンチの最大の枠の数。スタジアムで増えたとき（8 枠）を含む。
pub const MAX_BENCH: usize = 8;

/// ベンチの通常の枠の数。
pub const DEFAULT_BENCH_CAPACITY: u8 = 5;

/// 領域の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Zone {
    /// 山札。
    Deck,
    /// 手札。
    Hand,
    /// トラッシュ。
    Discard,
    /// サイド。
    Prizes,
    /// バトル場。
    Active,
    /// ベンチ。
    Bench,
}

impl Zone {
    /// すべての領域の種類。
    pub const ALL: [Zone; 6] = [
        Zone::Deck,
        Zone::Hand,
        Zone::Discard,
        Zone::Prizes,
        Zone::Active,
        Zone::Bench,
    ];

    /// 置かれたカードを両者が見られる領域か（バトル場、ベンチ、トラッシュ）。
    #[must_use]
    pub fn is_public(self) -> bool {
        match self {
            Zone::Active | Zone::Bench | Zone::Discard => true,
            Zone::Deck | Zone::Hand | Zone::Prizes => false,
        }
    }
}

/// カードのある場所。どのプレイヤーの、どの領域か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Location {
    /// 領域を持つプレイヤー。
    pub player: PlayerId,
    /// 領域の種類。
    pub zone: Zone,
}

impl Location {
    /// `player` の `zone`。
    #[must_use]
    pub fn new(player: PlayerId, zone: Zone) -> Self {
        Self { player, zone }
    }
}

// 山札、手札、トラッシュ、サイドは、インラインの大きさまではヒープを確保しない配列にする
// （design-runtime.md 4.2）。状態の複製でメモリの確保を減らすためで、超えたときはヒープに移る。
// CardIdx は 2 バイトなので、インラインの分は 1 人あたり (64 + 16 + 32 + 8) × 2 = 240 バイト。
// - 山札 64：デッキは 60 枚で、対戦の始めから終わりまで 64 枚に収まることが多い。
// - 手札 16：初手の 7 枚に、引いたりサーチしたりした分を足しても、多くの場合に収まる。
// - トラッシュ 32：対戦の後半には超えることがあるが、山札と同じ 64 にすると状態が大きくなりすぎる。
// - サイド 8：準備で置くのは 6 枚。効果で足されても多くの場合に収まる。
// smallvec 1 系で const_generics の機能なしに使える大きさから選んだ。
// 速さを計測して、必要なら見直す。
type DeckCards = SmallVec<[CardIdx; 64]>;
type HandCards = SmallVec<[CardIdx; 16]>;
type DiscardCards = SmallVec<[CardIdx; 32]>;
type PrizeCards = SmallVec<[CardIdx; 8]>;

/// 1 人のプレイヤーの領域。
///
/// 中身を変えるのは `GameState` の操作だけにし、外からは読むだけにする。
///
/// 復元のときは、領域だけで判定できる条件（ベンチの枠の数が [`MAX_BENCH`] 以下で、
/// ベンチの枚数が枠の数以下）を確かめ、違反があれば復元のエラーにする。
/// アリーナとの整合は `GameState` の復元で確かめる（`GameState` の復元では、
/// 領域の条件もそこでまとめて確かめる）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayerZones {
    /// 末尾が山札の上。
    deck: DeckCards,
    hand: HandCards,
    discard: DiscardCards,
    /// 準備で置くのは 6 枚だが、効果で足されることがあるので上限を設けない。
    prizes: PrizeCards,
    active: Option<CardIdx>,
    bench: ArrayVec<CardIdx, MAX_BENCH>,
    /// 今のベンチの枠の数。`MAX_BENCH` 以下。
    bench_capacity: u8,
}

/// 復元の途中の形。`PlayerZones` と同じフィールドを持ち、条件を確かめる前の値を受け取る。
/// 名前を `PlayerZones` にそろえ、保存と復元で同じ構造体の名前にする。
///
/// `GameState` の復元はこの形で読み、領域の条件をアリーナとの整合と合わせて
/// `GameState::check_invariants` で 1 回だけ確かめる。
#[derive(Deserialize)]
#[serde(rename = "PlayerZones")]
pub(crate) struct UncheckedPlayerZones {
    deck: DeckCards,
    hand: HandCards,
    discard: DiscardCards,
    prizes: PrizeCards,
    active: Option<CardIdx>,
    bench: ArrayVec<CardIdx, MAX_BENCH>,
    bench_capacity: u8,
}

impl UncheckedPlayerZones {
    /// 条件を確かめずに `PlayerZones` にする。呼ぶ側が、そのあとで条件を確かめる。
    pub(crate) fn into_zones_unchecked(self) -> PlayerZones {
        let Self {
            deck,
            hand,
            discard,
            prizes,
            active,
            bench,
            bench_capacity,
        } = self;
        PlayerZones {
            deck,
            hand,
            discard,
            prizes,
            active,
            bench,
            bench_capacity,
        }
    }
}

impl<'de> Deserialize<'de> for PlayerZones {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let zones = UncheckedPlayerZones::deserialize(deserializer)?.into_zones_unchecked();
        let bench_capacity = zones.bench_capacity;
        if usize::from(bench_capacity) > MAX_BENCH {
            return Err(D::Error::custom(format!(
                "ベンチの枠の数 {bench_capacity} は {MAX_BENCH} を超える"
            )));
        }
        // 同じプレイヤーの領域の中で、同じカードが 2 回以上あってはならない。
        // 両プレイヤーにまたがる重複とアリーナとの整合は、GameState の復元で確かめる。
        let mut all: Vec<CardIdx> = Zone::ALL
            .iter()
            .flat_map(|&zone| zones.cards(zone))
            .copied()
            .collect();
        all.sort_unstable();
        if let Some(pair) = all.windows(2).find(|pair| pair.first() == pair.last()) {
            return Err(D::Error::custom(format!(
                "同じカード {:?} が領域に 2 回以上ある",
                pair.first()
            )));
        }
        if zones.bench.len() > usize::from(bench_capacity) {
            return Err(D::Error::custom(format!(
                "ベンチの {} 枚が枠の数 {bench_capacity} を超える",
                zones.bench.len()
            )));
        }
        Ok(zones)
    }
}

impl Default for PlayerZones {
    fn default() -> Self {
        Self {
            deck: SmallVec::new(),
            hand: SmallVec::new(),
            discard: SmallVec::new(),
            prizes: SmallVec::new(),
            active: None,
            bench: ArrayVec::new(),
            bench_capacity: DEFAULT_BENCH_CAPACITY,
        }
    }
}

impl PlayerZones {
    /// 山札。先頭が山札の下、末尾が山札の上。
    #[must_use]
    pub fn deck(&self) -> &[CardIdx] {
        &self.deck
    }

    /// 手札。並びは加えた順。
    #[must_use]
    pub fn hand(&self) -> &[CardIdx] {
        &self.hand
    }

    /// トラッシュ。並びはトラッシュした順。
    #[must_use]
    pub fn discard(&self) -> &[CardIdx] {
        &self.discard
    }

    /// サイド。
    #[must_use]
    pub fn prizes(&self) -> &[CardIdx] {
        &self.prizes
    }

    /// バトル場のポケモン。いなければ `None`。
    #[must_use]
    pub fn active(&self) -> Option<CardIdx> {
        self.active
    }

    /// ベンチのポケモン。並びは出した順。
    #[must_use]
    pub fn bench(&self) -> &[CardIdx] {
        &self.bench
    }

    /// 今のベンチの枠の数（通常は 5、スタジアムなどで変わる）。
    #[must_use]
    pub fn bench_capacity(&self) -> u8 {
        self.bench_capacity
    }

    /// `zone` にあるカード。
    pub(crate) fn cards(&self, zone: Zone) -> &[CardIdx] {
        match zone {
            Zone::Deck => &self.deck,
            Zone::Hand => &self.hand,
            Zone::Discard => &self.discard,
            Zone::Prizes => &self.prizes,
            Zone::Active => self.active.as_slice(),
            Zone::Bench => &self.bench,
        }
    }

    /// `zone` にもう 1 枚置けるか。
    pub(crate) fn has_room(&self, zone: Zone) -> bool {
        match zone {
            Zone::Deck | Zone::Hand | Zone::Discard | Zone::Prizes => true,
            Zone::Active => self.active.is_none(),
            Zone::Bench => {
                self.bench.len() < usize::from(self.bench_capacity) && !self.bench.is_full()
            }
        }
    }

    /// `zone` から `card` を取り除く。無ければ `false` を返し、何も変えない。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "GameState の移動の操作から使い、その操作は今はテストからだけ使う"
        )
    )]
    pub(crate) fn remove(&mut self, zone: Zone, card: CardIdx) -> bool {
        if zone == Zone::Active {
            if self.active == Some(card) {
                self.active = None;
                return true;
            }
            return false;
        }
        let Some(position) = self.cards(zone).iter().position(|&c| c == card) else {
            return false;
        };
        match zone {
            Zone::Deck => {
                self.deck.remove(position);
            }
            Zone::Hand => {
                self.hand.remove(position);
            }
            Zone::Discard => {
                self.discard.remove(position);
            }
            Zone::Prizes => {
                self.prizes.remove(position);
            }
            Zone::Bench => {
                self.bench.remove(position);
            }
            // 上で扱って戻っている。
            Zone::Active => {}
        }
        true
    }

    /// `zone` に `card` を置く。山札なら上に、ほかは末尾に置く。
    /// 置けなければ `false` を返し、何も変えない。
    pub(crate) fn insert(&mut self, zone: Zone, card: CardIdx) -> bool {
        if !self.has_room(zone) {
            return false;
        }
        match zone {
            Zone::Deck => self.deck.push(card),
            Zone::Hand => self.hand.push(card),
            Zone::Discard => self.discard.push(card),
            Zone::Prizes => self.prizes.push(card),
            Zone::Active => self.active = Some(card),
            Zone::Bench => return self.bench.try_push(card).is_ok(),
        }
        true
    }

    /// 山札を切り混ぜるための、並びを書き換えられる山札。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "山札を切るルール（#15 以降）ができるまでは、テストからだけ使う"
        )
    )]
    pub(crate) fn deck_mut(&mut self) -> &mut [CardIdx] {
        &mut self.deck
    }

    /// 山札の上のカードを取り除いて返す。山札が無ければ `None`。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "GameState の移動の操作から使い、その操作は今はテストからだけ使う"
        )
    )]
    pub(crate) fn pop_deck_top(&mut self) -> Option<CardIdx> {
        self.deck.pop()
    }

    /// ベンチの枠の数を変える。呼ぶ側が範囲（`MAX_BENCH` 以下で、今の枚数以上）を確かめる。
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "GameState の移動の操作から使い、その操作は今はテストからだけ使う"
        )
    )]
    pub(crate) fn set_bench_capacity(&mut self, capacity: u8) {
        self.bench_capacity = capacity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_has_room_up_to_capacity() {
        let mut zones = PlayerZones::default();
        for i in 0..5 {
            assert!(zones.insert(Zone::Bench, CardIdx(i)));
        }
        assert!(!zones.has_room(Zone::Bench));
        assert!(!zones.insert(Zone::Bench, CardIdx(5)));
        assert_eq!(zones.bench().len(), 5);

        // スタジアムで 8 枠に増えたとき。
        zones.set_bench_capacity(8);
        for i in 5..8 {
            assert!(zones.insert(Zone::Bench, CardIdx(i)));
        }
        assert!(!zones.insert(Zone::Bench, CardIdx(8)));
    }

    #[test]
    fn active_holds_one_card() {
        let mut zones = PlayerZones::default();
        assert!(zones.insert(Zone::Active, CardIdx(0)));
        assert!(!zones.insert(Zone::Active, CardIdx(1)));
        assert_eq!(zones.active(), Some(CardIdx(0)));
        assert!(!zones.remove(Zone::Active, CardIdx(1)));
        assert!(zones.remove(Zone::Active, CardIdx(0)));
        assert_eq!(zones.active(), None);
    }

    #[test]
    fn deserializing_checks_bench_capacity() {
        let mut zones = PlayerZones::default();
        for i in 0..5 {
            assert!(zones.insert(Zone::Bench, CardIdx(i)));
        }
        let value = serde_json::to_value(&zones).unwrap();
        assert_eq!(
            serde_json::from_value::<PlayerZones>(value.clone()).unwrap(),
            zones
        );

        // 枠の数が MAX_BENCH を超える。
        let mut broken = value.clone();
        broken["bench_capacity"] = serde_json::json!(9);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // ベンチの枚数が枠の数を超える。
        let mut broken = value;
        broken["bench_capacity"] = serde_json::json!(4);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());
    }

    #[test]
    fn deserializing_rejects_a_card_twice_in_one_players_zones() {
        let mut zones = PlayerZones::default();
        assert!(zones.insert(Zone::Hand, CardIdx(0)));
        assert!(zones.insert(Zone::Bench, CardIdx(1)));
        let value = serde_json::to_value(&zones).unwrap();
        assert_eq!(
            serde_json::from_value::<PlayerZones>(value.clone()).unwrap(),
            zones
        );

        // 別の領域に同じカードがある（手札とトラッシュ）。
        let mut broken = value.clone();
        broken["discard"] = serde_json::json!([0]);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // 同じ領域に同じカードが 2 回ある。
        let mut broken = value.clone();
        broken["hand"] = serde_json::json!([0, 0]);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());

        // バトル場とベンチに同じカードがある。
        let mut broken = value;
        broken["active"] = serde_json::json!(1);
        assert!(serde_json::from_value::<PlayerZones>(broken).is_err());
    }

    #[test]
    fn remove_keeps_order_of_others() {
        let mut zones = PlayerZones::default();
        for i in 0..4 {
            assert!(zones.insert(Zone::Hand, CardIdx(i)));
        }
        assert!(zones.remove(Zone::Hand, CardIdx(1)));
        assert_eq!(zones.hand(), &[CardIdx(0), CardIdx(2), CardIdx(3)]);
        assert!(!zones.remove(Zone::Hand, CardIdx(1)));
    }
}
