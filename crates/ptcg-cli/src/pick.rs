//! シード付きの乱数で、並びから 1 つを選ぶ。デッキの組み立てとランダムな選択に使う。

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::Rng;

/// `items` から 1 つを選ぶ。空なら `None`。
///
/// 余りを取るだけなので小さい添字がわずかに出やすいが、並びは数千程度で 2^64 に比べて
/// 小さく、偏りは無視できる。結果はどの環境でも同じになる。
pub(crate) fn pick<'a, T>(rng: &mut ChaCha8Rng, items: &'a [T]) -> Option<&'a T> {
    items.get(pick_index(rng, items.len())?)
}

/// `0..len` から 1 つを選ぶ。`len` が 0 なら `None`。乱数の使い方は [`pick`] と同じ。
pub(crate) fn pick_index(rng: &mut ChaCha8Rng, len: usize) -> Option<usize> {
    let len = u64::try_from(len).ok().filter(|&len| len > 0)?;
    usize::try_from(rng.next_u64() % len).ok()
}

#[cfg(test)]
mod tests {
    use rand_chacha::rand_core::SeedableRng;

    use super::*;

    #[test]
    fn picks_only_from_items() {
        let mut rng = ChaCha8Rng::from_seed([0; 32]);
        assert_eq!(pick::<u8>(&mut rng, &[]), None);
        let items = [1, 2, 3];
        let mut seen = [false; 3];
        for _ in 0..100 {
            let &item = pick(&mut rng, &items).unwrap();
            seen[item - 1] = true;
        }
        assert_eq!(seen, [true; 3]);
    }
}
