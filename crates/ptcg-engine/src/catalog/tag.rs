//! カードのタグ：ポケモンex、「古代」などの区分と、持ち主。
//!
//! 形は基本データのファイルと同じで、`ptcg-cards` はこの型でファイルを読む（#15 の決まり）。

use serde::{Deserialize, Serialize};

use crate::ids::OwnerId;

/// カードのタグ（docs/design-cards.md 3 章）。区分によって、ポケモンのほかにトレーナーズやエネルギーにも付く。
///
/// カードに印刷された区分のほかに、効果文が 1 つのまとまりとして指す [`CardTag::ExOrV`]、
/// [`CardTag::VOrGx`]、[`CardTag::GxOrOldEx`]、[`CardTag::OwnedBy`] がある。この 4 つは基本データのファイルには書かない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardTag {
    /// ポケモンex。メガシンカex も含む。
    Ex,
    /// メガシンカex。
    MegaEx,
    /// テラスタル。ベンチにいるかぎり、ワザのダメージを受けない。
    Terastal,
    /// ルールを持つポケモン。カードに「●●（の）ルール」と書かれている（上級ガイド p.49〜50）。
    RuleBox,
    /// ポケモンV。ポケモンVMAX、VSTAR、V-UNION も含む。
    V,
    /// 「古代」。トレーナーズにも付く。
    Ancient,
    /// 「未来」。トレーナーズにも付く。
    Future,
    /// ポケモンVMAX。
    VMax,
    /// ポケモンVSTAR。
    VStar,
    /// ポケモンV-UNION。
    VUnion,
    /// 「いちげき」。トレーナーズとエネルギーにも付く。「れんげき」「フュージョン」と一緒に持つカードもある。
    SingleStrike,
    /// 「れんげき」。トレーナーズとエネルギーにも付く。
    RapidStrike,
    /// 「フュージョン」。トレーナーズとエネルギーにも付く。
    FusionStrike,
    /// かがやくポケモン。
    Radiant,
    /// ポケモンGX。TAG TEAM も含む。
    Gx,
    /// TAG TEAM。
    TagTeam,
    /// ◇（プリズムスター）。トレーナーズとエネルギーにも付く。
    PrismStar,
    /// ウルトラビースト。
    UltraBeast,
    /// アローラポケモン。
    Alolan,
    /// ポケモンEX（XY 期まで）。[`CardTag::Ex`] とは別の区分。
    OldEx,
    /// M進化ポケモン。ゲンシカイキも含む。
    MegaEvolution,
    /// ゲンシカイキしたポケモン。
    Primal,
    /// BREAK進化ポケモン。
    Break,
    /// 復元ポケモン。
    Restored,
    /// 2 つのタイプを持つポケモン。
    DualType,
    /// 「古代能力」を持つポケモン。[`CardTag::Ancient`] とは別の区分。
    AncientTrait,
    /// 「プラズマ団」。トレーナーズとエネルギーにも付く。
    TeamPlasma,
    /// フレア団ハイパーギア。相手のポケモンにつけるどうぐ。
    FlareGear,
    /// グレートポケモン。
    Great,
    /// 伝説ポケモン（LEGEND）。名前に「伝説」とつくスタジアムとは別。
    Legend,
    /// SPポケモン。
    Sp,
    /// ポケモンLV.X。
    LvX,
    /// ポケモン☆。
    Star,
    /// ACE SPEC。トレーナーズとエネルギーに付く。
    AceSpec,
    /// 「ポケモンex・V」。[`CardTag::Ex`] か [`CardTag::V`] を持つ。
    ExOrV,
    /// 「ポケモンV・GX」。[`CardTag::V`] か [`CardTag::Gx`] を持つ。
    VOrGx,
    /// 「ポケモンGX・EX」。[`CardTag::Gx`] か [`CardTag::OldEx`] を持つ。
    GxOrOldEx,
    /// 「ロケット団のポケモン」のような、この持ち主のポケモン。
    OwnedBy(OwnerId),
}

/// タグを持つかの決め方。
enum Place {
    /// 印刷された区分。値は [`CardTags`] の中の位置。
    Printed(u32),
    /// どちらかの区分を持つ。
    Either(CardTag, CardTag),
    /// 持ち主。
    Owner(OwnerId),
}

impl CardTag {
    /// カードに印刷された区分。
    pub(crate) const PRINTED: [Self; 34] = [
        Self::Ex,
        Self::MegaEx,
        Self::Terastal,
        Self::RuleBox,
        Self::V,
        Self::Ancient,
        Self::Future,
        Self::VMax,
        Self::VStar,
        Self::VUnion,
        Self::SingleStrike,
        Self::RapidStrike,
        Self::FusionStrike,
        Self::Radiant,
        Self::Gx,
        Self::TagTeam,
        Self::PrismStar,
        Self::UltraBeast,
        Self::Alolan,
        Self::OldEx,
        Self::MegaEvolution,
        Self::Primal,
        Self::Break,
        Self::Restored,
        Self::DualType,
        Self::AncientTrait,
        Self::TeamPlasma,
        Self::FlareGear,
        Self::Great,
        Self::Legend,
        Self::Sp,
        Self::LvX,
        Self::Star,
        Self::AceSpec,
    ];

    /// 持てば、もう一方も必ず持つ区分の組。◇（プリズムスター）は、ポケモンだけがルールを持つので入れない。
    pub(crate) const IMPLIES: [(Self, Self); 13] = [
        (Self::MegaEx, Self::Ex),
        (Self::Ex, Self::RuleBox),
        (Self::VMax, Self::V),
        (Self::VStar, Self::V),
        (Self::VUnion, Self::V),
        (Self::V, Self::RuleBox),
        (Self::Radiant, Self::RuleBox),
        (Self::TagTeam, Self::Gx),
        (Self::Gx, Self::RuleBox),
        (Self::Primal, Self::MegaEvolution),
        (Self::MegaEvolution, Self::OldEx),
        (Self::OldEx, Self::RuleBox),
        (Self::Break, Self::RuleBox),
    ];

    fn place(self) -> Place {
        match self {
            Self::Ex => Place::Printed(0),
            Self::MegaEx => Place::Printed(1),
            Self::Terastal => Place::Printed(2),
            Self::RuleBox => Place::Printed(3),
            Self::V => Place::Printed(4),
            Self::Ancient => Place::Printed(5),
            Self::Future => Place::Printed(6),
            Self::VMax => Place::Printed(7),
            Self::VStar => Place::Printed(8),
            Self::VUnion => Place::Printed(9),
            Self::SingleStrike => Place::Printed(10),
            Self::RapidStrike => Place::Printed(11),
            Self::FusionStrike => Place::Printed(12),
            Self::Radiant => Place::Printed(13),
            Self::Gx => Place::Printed(14),
            Self::TagTeam => Place::Printed(15),
            Self::PrismStar => Place::Printed(16),
            Self::UltraBeast => Place::Printed(17),
            Self::Alolan => Place::Printed(18),
            Self::OldEx => Place::Printed(19),
            Self::MegaEvolution => Place::Printed(20),
            Self::Primal => Place::Printed(21),
            Self::Break => Place::Printed(22),
            Self::Restored => Place::Printed(23),
            Self::DualType => Place::Printed(24),
            Self::AncientTrait => Place::Printed(25),
            Self::TeamPlasma => Place::Printed(26),
            Self::FlareGear => Place::Printed(27),
            Self::Great => Place::Printed(28),
            Self::Legend => Place::Printed(29),
            Self::Sp => Place::Printed(30),
            Self::LvX => Place::Printed(31),
            Self::Star => Place::Printed(32),
            Self::AceSpec => Place::Printed(33),
            Self::ExOrV => Place::Either(Self::Ex, Self::V),
            Self::VOrGx => Place::Either(Self::V, Self::Gx),
            Self::GxOrOldEx => Place::Either(Self::Gx, Self::OldEx),
            Self::OwnedBy(owner) => Place::Owner(owner),
        }
    }

    /// 印刷された区分なら、[`CardTags`] の中のビット。
    fn bit(self) -> Option<u64> {
        match self.place() {
            Place::Printed(index) => Some(1 << index),
            Place::Either(..) | Place::Owner(_) => None,
        }
    }

    /// ポケモンに付く区分か。
    #[must_use]
    pub fn fits_pokemon(self) -> bool {
        !matches!(self, Self::FlareGear | Self::AceSpec)
    }

    /// 特殊エネルギーに付く区分か。
    #[must_use]
    pub fn fits_energies(self) -> bool {
        matches!(
            self,
            Self::SingleStrike
                | Self::RapidStrike
                | Self::FusionStrike
                | Self::PrismStar
                | Self::TeamPlasma
                | Self::AceSpec
        )
    }

    /// トレーナーズに付く区分か。
    #[must_use]
    pub fn fits_trainers(self) -> bool {
        matches!(
            self,
            Self::Ancient
                | Self::Future
                | Self::SingleStrike
                | Self::RapidStrike
                | Self::FusionStrike
                | Self::PrismStar
                | Self::TeamPlasma
                | Self::FlareGear
                | Self::AceSpec
        )
    }
}

/// カードのタグの集まり。ファイルでは、印刷された区分の [`CardTag`] の配列で、重複は無い。
///
/// メガシンカex はポケモンex で、ポケモンex はルールを持つ。このような含みを満たさない組は作れない。
/// 持ち主はファイルに書かず、読み込む側が [`CardTags::owned_by`] で足す。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "Vec<CardTag>", try_from = "Vec<CardTag>")]
pub struct CardTags {
    printed: u64,
    owner: Option<OwnerId>,
}

impl CardTags {
    /// 印刷された区分 `tags` からなる、持ち主の無い集まり。
    ///
    /// # Errors
    ///
    /// 同じタグが 2 つあるか、タグどうしの含みを満たさないか、印刷された区分でないタグがあるとき。
    pub fn new(tags: impl IntoIterator<Item = CardTag>) -> Result<Self, CardTagsError> {
        let mut set = Self::default();
        for tag in tags {
            let bit = tag.bit().ok_or(CardTagsError::NotPrinted(tag))?;
            if set.printed & bit != 0 {
                return Err(CardTagsError::Duplicate(tag));
            }
            set.printed |= bit;
        }
        for (tag, implied) in CardTag::IMPLIES {
            if set.contains(tag) && !set.contains(implied) {
                return Err(CardTagsError::Missing { tag, implied });
            }
        }
        Ok(set)
    }

    /// 持ち主を `owner` にする。
    #[must_use]
    pub fn owned_by(self, owner: Option<OwnerId>) -> Self {
        Self { owner, ..self }
    }

    /// `tag` を持つか。
    #[must_use]
    pub fn contains(self, tag: CardTag) -> bool {
        match tag.place() {
            Place::Printed(index) => self.printed & (1 << index) != 0,
            Place::Either(a, b) => self.contains(a) || self.contains(b),
            Place::Owner(owner) => self.owner == Some(owner),
        }
    }

    /// `tag` を足した集まり。印刷された区分でなければ足さない。
    pub(crate) fn with(self, tag: CardTag) -> Self {
        Self {
            printed: self.printed | tag.bit().unwrap_or_default(),
            ..self
        }
    }

    /// 印刷された区分を、どちらかが持つものすべてにした集まり。持ち主は無い。
    #[must_use]
    pub fn printed_in_either(self, other: Self) -> Self {
        Self {
            printed: self.printed | other.printed,
            ..Self::default()
        }
    }

    /// タグを 1 つも持たないか。
    #[must_use]
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    /// 持つタグのうち、印刷された区分。並びは [`CardTag`] の定義の順。
    pub fn iter(self) -> impl Iterator<Item = CardTag> {
        CardTag::PRINTED
            .into_iter()
            .filter(move |&tag| self.contains(tag))
    }
}

impl From<CardTags> for Vec<CardTag> {
    fn from(tags: CardTags) -> Self {
        tags.iter().collect()
    }
}

impl TryFrom<Vec<CardTag>> for CardTags {
    type Error = CardTagsError;

    fn try_from(tags: Vec<CardTag>) -> Result<Self, Self::Error> {
        Self::new(tags)
    }
}

/// [`CardTags::new`] の誤り。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTagsError {
    /// 同じタグが 2 つある。
    Duplicate(CardTag),
    /// 印刷された区分ではない。
    NotPrinted(CardTag),
    /// `tag` を持つのに、それが含む `implied` を持たない。
    Missing {
        /// 持っているタグ。
        tag: CardTag,
        /// 足りないタグ。
        implied: CardTag,
    },
}

impl std::fmt::Display for CardTagsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Duplicate(tag) => write!(f, "タグ {tag:?} が 2 つある"),
            Self::NotPrinted(tag) => write!(f, "タグ {tag:?} は印刷された区分ではない"),
            Self::Missing { tag, implied } => {
                write!(f, "タグ {tag:?} があるのに {implied:?} が無い")
            }
        }
    }
}

impl std::error::Error for CardTagsError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_round_trip_in_definition_order() {
        let tags: CardTags = serde_json::from_str(r#"["terastal", "rule_box", "ex"]"#).unwrap();
        assert!(tags.contains(CardTag::Terastal));
        assert!(!tags.contains(CardTag::MegaEx));
        assert_eq!(
            serde_json::to_string(&tags).unwrap(),
            r#"["ex","terastal","rule_box"]"#
        );
        assert!(CardTags::default().is_empty());
    }

    #[test]
    fn duplicate_or_missing_implied_tags_are_errors() {
        use CardTag::{Ex, MegaEx, RuleBox};
        assert_eq!(
            CardTags::new([RuleBox, RuleBox]),
            Err(CardTagsError::Duplicate(RuleBox))
        );
        assert_eq!(
            CardTags::new([MegaEx, RuleBox]),
            Err(CardTagsError::Missing {
                tag: MegaEx,
                implied: Ex
            })
        );
        assert_eq!(
            CardTags::new([Ex]),
            Err(CardTagsError::Missing {
                tag: Ex,
                implied: RuleBox
            })
        );
        assert_eq!(
            CardTags::new([CardTag::V]),
            Err(CardTagsError::Missing {
                tag: CardTag::V,
                implied: RuleBox
            })
        );
        assert!(serde_json::from_str::<CardTags>(r#"["ex"]"#).is_err());
    }

    /// 「ポケモンex・V」は、どちらかであれば満たす。ほかのルールを持つポケモンは含まない。
    #[test]
    fn ex_or_v_contains_either() {
        use CardTag::{Ex, ExOrV, RuleBox, V};
        let tags = |tags: &[CardTag]| CardTags::new(tags.iter().copied()).unwrap();
        assert!(tags(&[Ex, RuleBox]).contains(ExOrV));
        assert!(tags(&[V, RuleBox]).contains(ExOrV));
        assert!(!tags(&[RuleBox]).contains(ExOrV));
        assert!(!tags(&[Ex, RuleBox]).contains(V));
    }

    /// 「ポケモンV・GX」も同じ。ポケモンex は含まない。
    #[test]
    fn v_or_gx_contains_either() {
        use CardTag::{Ex, Gx, RuleBox, V, VOrGx};
        let tags = |tags: &[CardTag]| CardTags::new(tags.iter().copied()).unwrap();
        assert!(tags(&[V, RuleBox]).contains(VOrGx));
        assert!(tags(&[Gx, RuleBox]).contains(VOrGx));
        assert!(!tags(&[Ex, RuleBox]).contains(VOrGx));
    }

    /// 「ポケモンGX・EX」も同じ。EX は、BW と XY の「ポケモンEX」で、今の「ポケモンex」は含まない。
    #[test]
    fn gx_or_old_ex_contains_either() {
        use CardTag::{Ex, Gx, GxOrOldEx, OldEx, RuleBox, V};
        let tags = |tags: &[CardTag]| CardTags::new(tags.iter().copied()).unwrap();
        assert!(tags(&[Gx, RuleBox]).contains(GxOrOldEx));
        assert!(tags(&[OldEx, RuleBox]).contains(GxOrOldEx));
        assert!(!tags(&[Ex, RuleBox]).contains(GxOrOldEx));
        assert!(!tags(&[V, RuleBox]).contains(GxOrOldEx));
    }

    /// 印刷された区分は、それぞれ別のビットで、ファイルを通しても変わらない。
    #[test]
    fn every_printed_tag_is_distinct_and_round_trips() {
        let mut bits = 0;
        for tag in CardTag::PRINTED {
            let bit = tag.bit().unwrap();
            assert_eq!(bits & bit, 0, "{tag:?}");
            bits |= bit;
            let json = serde_json::to_string(&tag).unwrap();
            assert_eq!(serde_json::from_str::<CardTag>(&json).unwrap(), tag);
        }
        let all = CardTags::new(CardTag::PRINTED).unwrap();
        let json = serde_json::to_string(&all).unwrap();
        assert_eq!(serde_json::from_str::<CardTags>(&json).unwrap(), all);
        assert_eq!(all.iter().collect::<Vec<_>>(), CardTag::PRINTED);
    }

    /// 「ルールを持つポケモン」の一覧（公式 Q&A「ルールを持つポケモンとは、どのようなカードですか？」）と、
    /// 大きな区分に含まれる区分。
    #[test]
    fn narrower_groups_need_the_groups_that_contain_them() {
        use CardTag::{
            Break, Ex, Gx, MegaEvolution, MegaEx, OldEx, Primal, Radiant, RuleBox, TagTeam, V,
            VMax, VStar, VUnion,
        };
        let groups: [&[CardTag]; 13] = [
            &[RuleBox, Ex],
            &[RuleBox, Ex, MegaEx],
            &[RuleBox, V],
            &[RuleBox, V, VMax],
            &[RuleBox, V, VStar],
            &[RuleBox, V, VUnion],
            &[RuleBox, Radiant],
            &[RuleBox, Gx],
            &[RuleBox, Gx, TagTeam],
            &[RuleBox, OldEx],
            &[RuleBox, OldEx, MegaEvolution],
            &[RuleBox, OldEx, MegaEvolution, Primal],
            &[RuleBox, Break],
        ];
        for tags in groups {
            assert!(CardTags::new(tags.iter().copied()).is_ok(), "{tags:?}");
            let (last, rest) = tags.split_last().unwrap();
            for missing in rest {
                let short = tags.iter().copied().filter(|tag| tag != missing);
                assert!(
                    CardTags::new(short).is_err(),
                    "{last:?} に {missing:?} が無い"
                );
            }
        }
        // 「ルール」と書かれていない区分（公式 Q&A のチェリム「はるらんまん」、エンペルトV「エンペラーアイ」）
        for tag in [
            CardTag::SingleStrike,
            CardTag::RapidStrike,
            CardTag::FusionStrike,
            CardTag::TeamPlasma,
            CardTag::UltraBeast,
            CardTag::DualType,
            CardTag::AncientTrait,
            CardTag::Legend,
            CardTag::Sp,
            CardTag::LvX,
            CardTag::Great,
        ] {
            assert!(CardTags::new([tag]).is_ok(), "{tag:?}");
        }
    }

    #[test]
    fn owner_is_compared_by_id_and_kept_out_of_the_file() {
        const ROCKET: OwnerId = OwnerId(0);
        let tags = CardTags::new([CardTag::Ancient])
            .unwrap()
            .owned_by(Some(ROCKET));
        assert!(tags.contains(CardTag::OwnedBy(ROCKET)));
        assert!(!tags.contains(CardTag::OwnedBy(OwnerId(1))));
        assert!(!CardTags::default().contains(CardTag::OwnedBy(ROCKET)));
        assert!(!CardTags::default().owned_by(Some(ROCKET)).is_empty());
        assert_eq!(serde_json::to_string(&tags).unwrap(), r#"["ancient"]"#);
        for tag in [
            CardTag::ExOrV,
            CardTag::VOrGx,
            CardTag::GxOrOldEx,
            CardTag::OwnedBy(ROCKET),
        ] {
            assert_eq!(CardTags::new([tag]), Err(CardTagsError::NotPrinted(tag)));
        }
    }
}
