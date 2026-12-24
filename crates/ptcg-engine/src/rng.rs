//! 対戦の中の偶然（山札を切る、コインを投げる）を、シードから決まる乱数で決める。
//!
//! どの OS・どの版の標準ライブラリでも同じ結果にするため、乱数の元は `ChaCha8Rng` だけにし、
//! 範囲の整数の取り方と Fisher-Yates は自前で書く（`rand` の `shuffle` や `gen_range` は、
//! 版によって使う乱数の量や取り方が変わりうるので使わない）。
//! 最初のシードを OS の乱数などから作るのは、このモジュールの外の役目。

use core::num::NonZeroU64;
#[cfg(any(test, feature = "testing"))]
use std::collections::VecDeque;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

/// 対戦の状態が持つ、シード付きの乱数。
///
/// 複製すると、複製した時点から元と同じ列を独立に出す（探索で状態を分けるときに使う）。
/// serde で保存・復元でき、復元したあとも保存した時点の続きの列を出す。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameRng {
    rng: ChaCha8Rng,
    /// テストが与えたコインの結果。投げるたびに先頭から使う。保存しない。
    #[cfg(any(test, feature = "testing"))]
    #[serde(skip)]
    forced_coins: VecDeque<CoinFace>,
}

impl GameRng {
    /// 32 バイトのシードから作る。同じシードからは、どの環境でも同じ列になる。
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self {
            rng: ChaCha8Rng::from_seed(seed),
            #[cfg(any(test, feature = "testing"))]
            forced_coins: VecDeque::new(),
        }
    }

    /// 次に投げるコインの結果を、`faces` の順に決めておく。使い切ったら、また乱数で投げる。
    /// 与えた結果を使う間は乱数を進めないので、山札を切る並びは与えないときと変わらない。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn force_coins(&mut self, faces: impl IntoIterator<Item = CoinFace>) {
        self.forced_coins.extend(faces);
    }

    /// [`GameRng::force_coins`] で与えて、まだ使っていない結果の数。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn forced_coins_left(&self) -> usize {
        self.forced_coins.len()
    }

    /// 並びを一様に切り混ぜる（山札を切る、など）。空や 1 要素のときは何もしない。
    ///
    /// 後ろから順に、自分を含む前の位置の 1 つと入れ替える Fisher-Yates。
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index_at_most(i);
            items.swap(i, j);
        }
    }

    /// コインを 1 回投げる。表と裏は同じ確率で出る。
    pub fn flip_coin(&mut self) -> CoinFace {
        #[cfg(any(test, feature = "testing"))]
        if let Some(face) = self.forced_coins.pop_front() {
            return face;
        }
        if self.rng.next_u32() & 1 == 0 {
            CoinFace::Heads
        } else {
            CoinFace::Tails
        }
    }

    /// 対戦のシードから、カードの番号を決める乱数を作る。対戦の中の偶然とは別の列なので、番号の決め方を
    /// 変えても、対戦の内容は変わらない。
    pub(crate) fn for_numbering(seed: [u8; 32]) -> Self {
        let mut rng = Self::from_seed(seed);
        rng.rng.set_stream(1);
        rng
    }

    /// この乱数から決めたシードで、別の列を出す乱数を作る。
    pub(crate) fn fork(&mut self) -> Self {
        let mut seed = [0; 32];
        self.rng.fill_bytes(&mut seed);
        Self::from_seed(seed)
    }

    /// `0..=max` から一様に 1 つ選ぶ。
    fn index_at_most(&mut self, max: usize) -> usize {
        // usize は Rust が対応するどの環境でも 64 ビット以下なので、u64 へ失わずに移せる。
        // 万一移せなくても、範囲の外の添字は返さない（0 を返す）。
        let Some(bound) = u64::try_from(max)
            .ok()
            .and_then(|max| max.checked_add(1))
            .and_then(NonZeroU64::new)
        else {
            return 0;
        };
        // 選んだ値は max 以下なので usize に収まる。
        usize::try_from(self.below(bound)).unwrap_or(0)
    }

    /// `0..bound` から偏り無く 1 つ選ぶ（拒否サンプリング）。
    ///
    /// 2^64 は bound で割り切れないことがあり、そのまま余りを取ると小さい値が出やすくなる。
    /// 2^64 を bound で割った余りより小さい値を捨てると、残る値の個数が bound の倍数になり、
    /// どの余りも同じ回数ずつ現れる。捨てる確率は 1/2 未満なので、繰り返しはすぐ終わる。
    fn below(&mut self, bound: NonZeroU64) -> u64 {
        // (2^64 - bound) % bound は 2^64 % bound と等しい。
        let threshold = bound.get().wrapping_neg() % bound;
        loop {
            let value = self.rng.next_u64();
            if value >= threshold {
                return value % bound;
            }
        }
    }
}

/// コインの面。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoinFace {
    /// オモテ。
    Heads,
    /// ウラ。
    Tails,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    /// 番号を決める列から、対戦の中の偶然が分かってはならない。
    #[test]
    fn numbering_does_not_share_the_stream_of_the_game() {
        for byte in 0..20 {
            let mut game = GameRng::from_seed(seed(byte));
            let mut numbering = GameRng::for_numbering(seed(byte));
            assert_ne!(shuffled(&mut game, 60), shuffled(&mut numbering, 60));
        }
    }

    fn shuffled(rng: &mut GameRng, len: u32) -> Vec<u32> {
        let mut items: Vec<u32> = (0..len).collect();
        rng.shuffle(&mut items);
        items
    }

    fn coins(rng: &mut GameRng, count: usize) -> Vec<CoinFace> {
        (0..count).map(|_| rng.flip_coin()).collect()
    }

    #[test]
    fn same_seed_gives_same_order() {
        let mut a = GameRng::from_seed(seed(7));
        let mut b = GameRng::from_seed(seed(7));
        assert_eq!(shuffled(&mut a, 60), shuffled(&mut b, 60));
        assert_eq!(coins(&mut a, 32), coins(&mut b, 32));
    }

    #[test]
    fn different_seed_gives_different_order() {
        let mut a = GameRng::from_seed(seed(1));
        let mut b = GameRng::from_seed(seed(2));
        assert_ne!(shuffled(&mut a, 60), shuffled(&mut b, 60));
    }

    #[test]
    fn shuffle_keeps_every_card() {
        let mut rng = GameRng::from_seed(seed(3));
        let mut items = shuffled(&mut rng, 60);
        items.sort_unstable();
        assert_eq!(items, (0..60).collect::<Vec<_>>());
    }

    /// 版や OS で列が変わったら気付けるように、期待する並びを固定値で書く。
    #[test]
    fn fixed_seed_gives_known_sequence() {
        let mut rng = GameRng::from_seed(seed(0));
        assert_eq!(shuffled(&mut rng, 10), vec![3, 0, 5, 9, 6, 7, 2, 4, 1, 8]);
        use CoinFace::{Heads, Tails};
        assert_eq!(
            coins(&mut rng, 8),
            vec![Tails, Tails, Heads, Tails, Heads, Tails, Heads, Tails]
        );
    }

    #[test]
    fn restored_rng_continues_same_sequence() {
        let mut rng = GameRng::from_seed(seed(5));
        // 途中まで進めてから保存し、続きが同じになるかを見る。
        shuffled(&mut rng, 60);
        let saved = serde_json::to_string(&rng).unwrap();
        let mut restored: GameRng = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored, rng);
        assert_eq!(shuffled(&mut restored, 60), shuffled(&mut rng, 60));
        assert_eq!(coins(&mut restored, 32), coins(&mut rng, 32));
    }

    #[test]
    fn cloned_rng_gives_same_sequence_independently() {
        let mut original = GameRng::from_seed(seed(9));
        coins(&mut original, 3);
        let mut copy = original.clone();
        let from_original = shuffled(&mut original, 60);
        // 元を進めても、複製の列は変わらない。
        coins(&mut original, 5);
        assert_eq!(shuffled(&mut copy, 60), from_original);
    }

    #[test]
    fn forced_coins_come_first_without_using_the_rng() {
        use CoinFace::{Heads, Tails};
        let mut forced = GameRng::from_seed(seed(8));
        let mut plain = forced.clone();
        forced.force_coins([Heads, Heads, Tails]);
        assert_eq!(forced.forced_coins_left(), 3);
        assert_eq!(coins(&mut forced, 3), [Heads, Heads, Tails]);
        // 使い切ったあとは、与えなかったときと同じ列にもどる。
        assert_eq!(forced, plain);
        assert_eq!(coins(&mut forced, 16), coins(&mut plain, 16));
    }

    #[test]
    fn forced_coins_are_not_saved() {
        let mut rng = GameRng::from_seed(seed(10));
        rng.force_coins([CoinFace::Heads]);
        let saved = serde_json::to_string(&rng).unwrap();
        let restored: GameRng = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored, GameRng::from_seed(seed(10)));
    }

    #[test]
    fn shuffle_handles_empty_and_single() {
        let mut rng = GameRng::from_seed(seed(4));
        let mut empty: [u32; 0] = [];
        rng.shuffle(&mut empty);
        assert!(empty.is_empty());
        let mut single = [42];
        rng.shuffle(&mut single);
        assert_eq!(single, [42]);
    }

    #[test]
    fn below_stays_in_range() {
        let mut rng = GameRng::from_seed(seed(6));
        for bound in [1, 2, 3, 7, 60, u64::MAX] {
            let bound = NonZeroU64::new(bound).unwrap();
            for _ in 0..100 {
                assert!(rng.below(bound) < bound.get());
            }
        }
    }
}
