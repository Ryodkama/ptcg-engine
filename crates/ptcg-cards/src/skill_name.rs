//! 「ワザ「りんしょう」を持つポケモン」のような、効果文が名前で指すワザと特性。

use ptcg_engine::{Skill, SkillNameId};

/// 効果文が指すワザと特性の名前。並び順が [`SkillNameId`] で、保存した対戦にも残るので、足すときは最後に足す。
pub const SKILL_NAMES: [&str; 25] = [
    "だんけつのつばさ",
    "りんしょう",
    "おまつりおんど",
    "ばけがくれ",
    "あんやのはばたき",
    "いたずらロック",
    "バグパニック",
    "ネコにこばん",
    "ガッツファイト",
    "マッドパーティ",
    "みんなでころがる",
    "きままにおよぐ",
    "かがくへんかガス",
    "ダストオキシン",
    "なまけがお",
    "ほっぺすりすり",
    "うたう",
    "ねこびより",
    "よるのこうしん",
    "いてつくひとみ",
    "たいあたり",
    "エアスラッシュ",
    "ドラゴンクロー",
    "キノコのほうし",
    "チクチクニードル",
];

/// 名前 `name` の ID。[`SKILL_NAMES`] に無ければ `None`。
#[must_use]
pub fn skill_name_id(name: &str) -> Option<SkillNameId> {
    let index = SKILL_NAMES.iter().position(|&known| known == name)?;
    u16::try_from(index).ok().map(SkillNameId)
}

/// 1 枚のポケモンに書かれた、名前で指すワザと特性。対戦の中で何度も調べるので、読み込みのときに求めておく。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Skills {
    attacks: u64,
    abilities: u64,
}

// `Skills` は、名前 1 つに 1 ビットを使う。
const _: () = assert!(SKILL_NAMES.len() <= u64::BITS as usize);

impl Skills {
    /// 名前が `attacks` のワザと、`abilities` の特性を持つポケモンのもの。
    pub(crate) fn of<'a>(
        attacks: impl IntoIterator<Item = &'a str>,
        abilities: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        Self {
            attacks: bits(attacks),
            abilities: bits(abilities),
        }
    }

    /// `skill` が書かれているか。知らない ID なら `false`。
    pub(crate) fn contains(self, skill: Skill) -> bool {
        let (bits, SkillNameId(id)) = match skill {
            Skill::Attack(id) => (self.attacks, id),
            Skill::Ability(id) => (self.abilities, id),
        };
        bits.checked_shr(id.into()).unwrap_or(0) & 1 != 0
    }
}

fn bits<'a>(names: impl IntoIterator<Item = &'a str>) -> u64 {
    names
        .into_iter()
        .filter_map(skill_name_id)
        .fold(0, |bits, SkillNameId(id)| bits | (1 << id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_and_abilities_of_the_same_name_are_different() {
        let id = |name| skill_name_id(name).unwrap();
        let skills = Skills::of(["りんしょう", "ひっかく"], ["ばけがくれ"]);
        assert!(skills.contains(Skill::Attack(id("りんしょう"))));
        assert!(!skills.contains(Skill::Ability(id("りんしょう"))));
        assert!(skills.contains(Skill::Ability(id("ばけがくれ"))));
        assert!(!skills.contains(Skill::Attack(id("だんけつのつばさ"))));
        for unknown in [63, 64, u16::MAX] {
            assert!(!skills.contains(Skill::Attack(SkillNameId(unknown))));
        }
        assert_eq!(skill_name_id("ひっかく"), None);
    }

    /// 保存した対戦が別の名前を指さないように、値を変えない。
    #[test]
    fn skill_name_ids_are_stable() {
        let known = [
            "だんけつのつばさ",
            "りんしょう",
            "おまつりおんど",
            "ばけがくれ",
            "あんやのはばたき",
            "いたずらロック",
            "バグパニック",
            "ネコにこばん",
            "ガッツファイト",
        ];
        assert_eq!(SKILL_NAMES[..known.len()], known);
    }
}
