//! 「名前に「ロトム」とつくポケモン」のような、名前に含まれる言葉。
//!
//! 言葉は名前のどこにあってもよい（公式 Q&A：「パルデア ケンタロス」は、名前に「ケンタロス」とつく）。
//! 「マタドガス」は「ドガース」を含まないので、別の言葉として並べる。

use ptcg_engine::NamePartId;

/// 効果文が指す言葉。並び順が [`NamePartId`] で、保存した対戦にも残るので、足すときは最後に足す。
pub const NAME_PARTS: [&str; 9] = [
    "ロケット団",
    "ロトム",
    "ケンタロス",
    "ドガース",
    "マタドガス",
    "ニドキング",
    "タイレーツ",
    "伝説",
    "古びた",
];

/// 言葉 `part` の ID。[`NAME_PARTS`] に無ければ `None`。
#[must_use]
pub fn name_part_id(part: &str) -> Option<NamePartId> {
    let index = NAME_PARTS.iter().position(|&known| known == part)?;
    u16::try_from(index).ok().map(NamePartId)
}

/// 名前が `name` のカードに、言葉 `part` がつくか。知らない ID なら `false`。
#[must_use]
pub fn name_contains(name: &str, part: NamePartId) -> bool {
    NAME_PARTS
        .get(usize::from(part.0))
        .is_some_and(|part| name.contains(part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_can_be_anywhere_in_the_name() {
        let has = |name, part| name_contains(name, name_part_id(part).unwrap());
        assert!(has("パルデア ケンタロス", "ケンタロス"));
        assert!(has("ケンタロス", "ケンタロス"));
        // 公式 Q&A：「ロケット団参上！」も、名前に「ロケット団」とつくサポート
        assert!(has("ロケット団参上！", "ロケット団"));
        assert!(!has("ロケット団のマタドガス", "ドガース"));
        assert!(!name_contains("ロトム", NamePartId(u16::MAX)));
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
            "古びた",
        ];
        assert_eq!(NAME_PARTS[..known.len()], known);
    }
}
