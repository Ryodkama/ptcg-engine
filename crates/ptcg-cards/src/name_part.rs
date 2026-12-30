//! 「名前に「ロトム」とつくポケモン」のような、名前に含まれる言葉。
//!
//! 言葉は名前のどこにあってもよい（公式 Q&A：「パルデア ケンタロス」は、名前に「ケンタロス」とつく）。
//! 「マタドガス」は「ドガース」を含まないので、別の言葉として並べる。

use ptcg_engine::NamePartId;

/// 効果文が指す言葉。並び順が [`NamePartId`] で、保存した対戦にも残るので、足すときは最後に足す。
pub const NAME_PARTS: [&str; 28] = [
    "ロケット団",
    "ロトム",
    "ケンタロス",
    "ドガース",
    "マタドガス",
    "ニドキング",
    "タイレーツ",
    "伝説",
    "アクロマ",
    "スピアー",
    "古びた",
    "オーガポン",
    "ワザマシン",
    "ヒスイ",
    "ガラル",
    "ボール",
    "プラズマエネルギー",
    "エーフィV",
    "ブラッキーV",
    "シャワーズV",
    "サンダースV",
    "ブースターV",
    "ニンフィアV",
    "リーフィアV",
    "グレイシアV",
    "化石",
    "アローラ",
    "フェアリーチャーム",
];

/// 言葉 `part` の ID。[`NAME_PARTS`] に無ければ `None`。
#[must_use]
pub fn name_part_id(part: &str) -> Option<NamePartId> {
    let index = NAME_PARTS.iter().position(|&known| known == part)?;
    u16::try_from(index).ok().map(NamePartId)
}

/// 1 つの名前につく言葉の集まり。対戦の中で何度も調べるので、読み込みのときに求めておく。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NameParts(u64);

// `NameParts` は、言葉 1 つに 1 ビットを使う。
const _: () = assert!(NAME_PARTS.len() <= u64::BITS as usize);

impl NameParts {
    /// 名前 `name` につく言葉。
    pub(crate) fn of(name: &str) -> Self {
        let bits = (0..).zip(NAME_PARTS).fold(0, |bits, (index, part)| {
            bits | (u64::from(name.contains(part)) << index)
        });
        Self(bits)
    }

    /// 言葉 `part` がつくか。知らない ID なら `false`。
    pub(crate) fn contains(self, part: NamePartId) -> bool {
        self.0.checked_shr(part.0.into()).unwrap_or(0) & 1 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_can_be_anywhere_in_the_name() {
        let has = |name, part| NameParts::of(name).contains(name_part_id(part).unwrap());
        assert!(has("パルデア ケンタロス", "ケンタロス"));
        assert!(has("ケンタロス", "ケンタロス"));
        // 公式 Q&A：「ロケット団参上！」も、名前に「ロケット団」とつくサポート
        assert!(has("ロケット団参上！", "ロケット団"));
        assert!(!has("ロケット団のマタドガス", "ドガース"));
        for unknown in [26, 63, 64, u16::MAX] {
            assert!(!NameParts::of("ロトム").contains(NamePartId(unknown)));
        }
        assert_eq!(name_part_id("ピカチュウ"), None);
    }

    /// 保存した対戦が別の言葉を指さないように、値を変えない。
    #[test]
    fn name_part_ids_are_stable() {
        let known = [
            "ロケット団",
            "ロトム",
            "ケンタロス",
            "ドガース",
            "マタドガス",
            "ニドキング",
            "タイレーツ",
            "伝説",
            "アクロマ",
            "スピアー",
            "古びた",
            "オーガポン",
            "ワザマシン",
            "ヒスイ",
            "ガラル",
            "ボール",
            "プラズマエネルギー",
            "エーフィV",
            "ブラッキーV",
            "シャワーズV",
            "サンダースV",
            "ブースターV",
            "ニンフィアV",
            "リーフィアV",
            "グレイシアV",
        ];
        assert_eq!(NAME_PARTS[..known.len()], known);
    }
}
