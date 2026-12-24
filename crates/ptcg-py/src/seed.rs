//! 全体のシードと対戦の番号から、対戦ごとのシード、デッキ、無作為な選択を決める。
//!
//! `ptcg-cli random` と同じ決め方にし、同じシードと番号から同じ対戦を作る。

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

/// 乱数の使い道。`Choices` までは `ptcg-cli random` の番号に合わせる。
#[derive(Debug, Clone, Copy)]
enum Purpose {
    Game = 0,
    Decks = 1,
    Choices = 2,
    Determinize = 3,
    Rollout = 4,
    RolloutGame = 5,
    Select = 6,
}

fn derive_seed(seed: u64, game_index: u64, purpose: Purpose) -> [u8; 32] {
    let mut bytes = [0; 32];
    let parts = seed
        .to_le_bytes()
        .into_iter()
        .chain(game_index.to_le_bytes())
        .chain([purpose as u8]);
    for (byte, part) in bytes.iter_mut().zip(parts) {
        *byte = part;
    }
    bytes
}

/// 見えないカードの置き方と、作った対戦の乱数を決めるシード。`index` はまとめて作るときの番号。
pub(crate) fn determinize_seed(seed: u64, index: u64) -> [u8; 32] {
    derive_seed(seed, index, Purpose::Determinize)
}

/// 無作為に進める `index` 番の対戦の乱数を決めるシード。行動を選ぶ乱数とは別の列にする。
pub(crate) fn rollout_seed(seed: u64, index: u64) -> [u8; 32] {
    derive_seed(seed, index, Purpose::RolloutGame)
}

/// 複製した `index` 番の対戦の乱数を決めるシード。
pub(crate) fn select_seed(seed: u64, index: u64) -> [u8; 32] {
    derive_seed(seed, index, Purpose::Select)
}

/// `game_index` 番の対戦のデッキの組と、対戦のシード。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matchup {
    /// プレイヤー 0 と 1 のデッキの番号。
    pub decks: [usize; 2],
    /// 対戦のシード。
    pub seed: [u8; 32],
}

impl Matchup {
    /// `deck_count` 個のデッキから、プレイヤーごとに無作為に選ぶ。デッキが無ければ `None`。
    #[must_use]
    pub fn new(seed: u64, game_index: u64, deck_count: usize) -> Option<Self> {
        let mut rng = ChaCha8Rng::from_seed(derive_seed(seed, game_index, Purpose::Decks));
        Some(Self {
            decks: [
                pick_index(&mut rng, deck_count)?,
                pick_index(&mut rng, deck_count)?,
            ],
            seed: derive_seed(seed, game_index, Purpose::Game),
        })
    }
}

/// 選べる行動から無作為に 1 つを選ぶ。
#[derive(Debug, Clone)]
pub struct RandomChooser {
    rng: ChaCha8Rng,
}

impl RandomChooser {
    /// `game_index` 番の対戦で使う乱数。
    #[must_use]
    pub fn new(seed: u64, game_index: u64) -> Self {
        Self {
            rng: ChaCha8Rng::from_seed(derive_seed(seed, game_index, Purpose::Choices)),
        }
    }

    /// `index` 番の対戦を無作為に進めるときに使う乱数。
    pub(crate) fn for_rollout(seed: u64, index: u64) -> Self {
        Self {
            rng: ChaCha8Rng::from_seed(derive_seed(seed, index, Purpose::Rollout)),
        }
    }

    /// `0..len` から 1 つを選ぶ。`len` が 0 なら `None`。
    pub fn choose(&mut self, len: usize) -> Option<usize> {
        pick_index(&mut self.rng, len)
    }
}

/// 余りを取るだけなので小さい番号がわずかに出やすいが、`len` は 2^64 に比べて小さく無視できる。
fn pick_index(rng: &mut ChaCha8Rng, len: usize) -> Option<usize> {
    let len = u64::try_from(len).ok().filter(|&len| len > 0)?;
    usize::try_from(rng.next_u64() % len).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_differ_by_game_and_purpose() {
        let a = Matchup::new(1, 0, 4).unwrap();
        assert_eq!(a, Matchup::new(1, 0, 4).unwrap());
        assert_ne!(a.seed, Matchup::new(1, 1, 4).unwrap().seed);
        assert_ne!(a.seed, Matchup::new(2, 0, 4).unwrap().seed);
        assert_ne!(a.seed, derive_seed(1, 0, Purpose::Choices));
        assert_eq!(Matchup::new(1, 0, 0), None);
    }

    #[test]
    fn chooser_covers_every_index() {
        let mut chooser = RandomChooser::new(0, 0);
        assert_eq!(chooser.choose(0), None);
        let mut seen = [false; 3];
        for _ in 0..100 {
            seen[chooser.choose(3).unwrap()] = true;
        }
        assert_eq!(seen, [true; 3]);
    }
}
