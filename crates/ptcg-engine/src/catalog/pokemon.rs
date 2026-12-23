//! ポケモンの、ワザ、ダメージ計算、きぜつに使う定義（最大 HP、タイプ、弱点、抵抗力、ワザ、
//! とられるサイドの枚数、タグ）。
//!
//! 形は基本データのファイルと同じで、`ptcg-cards` はこの型でファイルを読む（#15 の決まり）。

use serde::{Deserialize, Serialize};

use super::{EnergyType, Hp, PrizeCount};
use crate::ids::OwnerId;

/// ポケモンの、ワザ、ダメージ計算、きぜつに使う定義。[`super::CardCatalog::pokemon`] が返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PokemonStats<'a> {
    /// 最大 HP。
    pub hp: Hp,
    /// ポケモンのタイプ。
    pub pokemon_type: EnergyType,
    /// 弱点。無ければ `None`。
    pub weakness: Option<Weakness>,
    /// 抵抗力。無ければ `None`。
    pub resistance: Option<Resistance>,
    /// ワザ。並び順はカードの表記どおりで、[`crate::AttackIndex`] はこの並びの位置。
    pub attacks: &'a [Attack],
    /// きぜつしたときに相手がとるサイドの枚数。
    pub prizes: PrizeCount,
    /// ポケモンex、テラスタル、持ち主などのタグ。
    pub tags: PokemonTags,
}

/// ポケモンのタグ（docs/design-cards.md 3 章）。
///
/// カードに印刷された区分のほかに、効果文が 1 つのまとまりとして指す [`PokemonTag::ExOrV`] と
/// [`PokemonTag::OwnedBy`] がある。この 2 つは基本データのファイルには書かない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PokemonTag {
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
    /// 「古代」のポケモン。
    Ancient,
    /// 「未来」のポケモン。
    Future,
    /// 「ポケモンex・V」。[`PokemonTag::Ex`] か [`PokemonTag::V`] を持つ。
    ExOrV,
    /// 「ロケット団のポケモン」のような、この持ち主のポケモン。
    OwnedBy(OwnerId),
}

impl PokemonTag {
    /// カードに印刷された区分。
    const PRINTED: [Self; 7] = [
        Self::Ex,
        Self::MegaEx,
        Self::Terastal,
        Self::RuleBox,
        Self::V,
        Self::Ancient,
        Self::Future,
    ];

    /// 印刷された区分なら、[`PokemonTags`] の中の位置。
    fn bit(self) -> Option<u32> {
        match self {
            Self::Ex => Some(1),
            Self::MegaEx => Some(1 << 1),
            Self::Terastal => Some(1 << 2),
            Self::RuleBox => Some(1 << 3),
            Self::V => Some(1 << 4),
            Self::Ancient => Some(1 << 5),
            Self::Future => Some(1 << 6),
            Self::ExOrV | Self::OwnedBy(_) => None,
        }
    }
}

/// カードに印刷された「古代」「未来」の区分。ポケモンにもトレーナーズにも付く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardLabel {
    /// 「古代」。
    Ancient,
    /// 「未来」。
    Future,
}

impl CardLabel {
    /// すべての区分。
    pub const ALL: [Self; 2] = [Self::Ancient, Self::Future];

    /// この区分のポケモンが持つタグ。
    #[must_use]
    pub fn tag(self) -> PokemonTag {
        match self {
            Self::Ancient => PokemonTag::Ancient,
            Self::Future => PokemonTag::Future,
        }
    }
}

/// ポケモンのタグの集まり。ファイルでは、印刷された区分の [`PokemonTag`] の配列で、重複は無い。
///
/// メガシンカex はポケモンex で、ポケモンex とポケモンV はルールを持つ。この含みを満たさない組は
/// 作れない。持ち主はファイルに書かず、読み込む側が [`PokemonTags::owned_by`] で足す。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "Vec<PokemonTag>", try_from = "Vec<PokemonTag>")]
pub struct PokemonTags {
    printed: u32,
    owner: Option<OwnerId>,
}

impl PokemonTags {
    /// 印刷された区分 `tags` からなる、持ち主の無い集まり。
    ///
    /// # Errors
    ///
    /// 同じタグが 2 つあるか、タグどうしの含みを満たさないか、印刷された区分でないタグがあるとき。
    pub fn new(tags: impl IntoIterator<Item = PokemonTag>) -> Result<Self, PokemonTagsError> {
        let mut set = Self::default();
        for tag in tags {
            let bit = tag.bit().ok_or(PokemonTagsError::NotPrinted(tag))?;
            if set.printed & bit != 0 {
                return Err(PokemonTagsError::Duplicate(tag));
            }
            set.printed |= bit;
        }
        let implies = [
            (PokemonTag::MegaEx, PokemonTag::Ex),
            (PokemonTag::Ex, PokemonTag::RuleBox),
            (PokemonTag::V, PokemonTag::RuleBox),
        ];
        for (tag, implied) in implies {
            if set.contains(tag) && !set.contains(implied) {
                return Err(PokemonTagsError::Missing { tag, implied });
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
    pub fn contains(self, tag: PokemonTag) -> bool {
        match tag {
            PokemonTag::Ex
            | PokemonTag::MegaEx
            | PokemonTag::Terastal
            | PokemonTag::RuleBox
            | PokemonTag::V
            | PokemonTag::Ancient
            | PokemonTag::Future => tag.bit().is_some_and(|bit| self.printed & bit != 0),
            PokemonTag::ExOrV => self.contains(PokemonTag::Ex) || self.contains(PokemonTag::V),
            PokemonTag::OwnedBy(owner) => self.owner == Some(owner),
        }
    }

    /// 「古代」か「未来」の区分。
    #[must_use]
    pub fn label(self) -> Option<CardLabel> {
        CardLabel::ALL
            .into_iter()
            .find(|label| self.contains(label.tag()))
    }

    /// 「古代」「未来」の区分を `label` に取り替える。
    #[must_use]
    pub fn labelled(self, label: Option<CardLabel>) -> Self {
        let bits = |label: CardLabel| label.tag().bit().unwrap_or(0);
        let others = CardLabel::ALL
            .into_iter()
            .fold(self.printed, |printed, label| printed & !bits(label));
        Self {
            printed: others | label.map_or(0, bits),
            ..self
        }
    }

    /// タグを 1 つも持たないか。
    #[must_use]
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }

    /// 持つタグのうち、印刷された区分。並びは [`PokemonTag`] の定義の順。
    pub fn iter(self) -> impl Iterator<Item = PokemonTag> {
        PokemonTag::PRINTED
            .into_iter()
            .filter(move |&tag| self.contains(tag))
    }
}

impl From<PokemonTags> for Vec<PokemonTag> {
    fn from(tags: PokemonTags) -> Self {
        tags.iter().collect()
    }
}

impl TryFrom<Vec<PokemonTag>> for PokemonTags {
    type Error = PokemonTagsError;

    fn try_from(tags: Vec<PokemonTag>) -> Result<Self, Self::Error> {
        Self::new(tags)
    }
}

/// [`PokemonTags::new`] の誤り。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PokemonTagsError {
    /// 同じタグが 2 つある。
    Duplicate(PokemonTag),
    /// 印刷された区分ではない。
    NotPrinted(PokemonTag),
    /// `tag` を持つのに、それが含む `implied` を持たない。
    Missing {
        /// 持っているタグ。
        tag: PokemonTag,
        /// 足りないタグ。
        implied: PokemonTag,
    },
}

impl std::fmt::Display for PokemonTagsError {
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

impl std::error::Error for PokemonTagsError {}

/// 弱点。カードの表記は `×2` か `＋20`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawWeakness")]
pub struct Weakness {
    /// 弱点のタイプ。
    #[serde(rename = "type")]
    pub energy_type: EnergyType,
    /// ダメージの変わり方。
    #[serde(flatten)]
    pub modifier: WeaknessModifier,
}

/// 弱点で受けるダメージの変わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaknessModifier {
    /// `×2` なら 2
    Times(u16),
    /// `＋20` なら 20
    Plus(u16),
}

/// 弱点を読むときの形。flatten した enum では、`times` と `plus` の両方があっても
/// 片方が黙って捨てられるため、ここでちょうど一方だけを受け付ける。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeakness {
    #[serde(rename = "type")]
    energy_type: EnergyType,
    times: Option<u16>,
    plus: Option<u16>,
}

impl TryFrom<RawWeakness> for Weakness {
    type Error = &'static str;

    fn try_from(raw: RawWeakness) -> Result<Self, Self::Error> {
        let modifier = match (raw.times, raw.plus) {
            (Some(n), None) => WeaknessModifier::Times(n),
            (None, Some(n)) => WeaknessModifier::Plus(n),
            (Some(_), Some(_)) | (None, None) => {
                return Err("弱点には times と plus のちょうど一方が要る");
            }
        };
        Ok(Self {
            energy_type: raw.energy_type,
            modifier,
        })
    }
}

/// 抵抗力。カードの表記 `－30` を、減らす量 30 として持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resistance {
    /// 抵抗力のタイプ。
    #[serde(rename = "type")]
    pub energy_type: EnergyType,
    /// 減らすダメージの量。
    pub minus: u16,
}

/// ワザ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attack {
    /// ワザの名前。
    pub name: String,
    /// 空ならエネルギーなしで使える。
    pub cost: Vec<EnergyType>,
    /// ダメージの表記が無いワザは `None`。
    pub damage: Option<Damage>,
}

/// ワザのダメージの表記。`30＋` なら `base` が 30、`mark` が `Plus`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Damage {
    /// 記号の前の数。
    pub base: u16,
    /// 数の後の記号。無ければ `None`。
    pub mark: Option<DamageMark>,
}

/// ダメージの後の記号。増やし方や減らし方は効果文が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageMark {
    /// ＋
    Plus,
    /// ×
    Times,
    /// －
    Minus,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_round_trip_in_definition_order() {
        let tags: PokemonTags = serde_json::from_str(r#"["terastal", "rule_box", "ex"]"#).unwrap();
        assert!(tags.contains(PokemonTag::Terastal));
        assert!(!tags.contains(PokemonTag::MegaEx));
        assert_eq!(
            serde_json::to_string(&tags).unwrap(),
            r#"["ex","terastal","rule_box"]"#
        );
        assert!(PokemonTags::default().is_empty());
    }

    #[test]
    fn duplicate_or_missing_implied_tags_are_errors() {
        use PokemonTag::{Ex, MegaEx, RuleBox};
        assert_eq!(
            PokemonTags::new([RuleBox, RuleBox]),
            Err(PokemonTagsError::Duplicate(RuleBox))
        );
        assert_eq!(
            PokemonTags::new([MegaEx, RuleBox]),
            Err(PokemonTagsError::Missing {
                tag: MegaEx,
                implied: Ex
            })
        );
        assert_eq!(
            PokemonTags::new([Ex]),
            Err(PokemonTagsError::Missing {
                tag: Ex,
                implied: RuleBox
            })
        );
        assert_eq!(
            PokemonTags::new([PokemonTag::V]),
            Err(PokemonTagsError::Missing {
                tag: PokemonTag::V,
                implied: RuleBox
            })
        );
        assert!(serde_json::from_str::<PokemonTags>(r#"["ex"]"#).is_err());
    }

    /// 「ポケモンex・V」は、どちらかであれば満たす。ほかのルールを持つポケモンは含まない。
    #[test]
    fn ex_or_v_contains_either() {
        use PokemonTag::{Ex, ExOrV, RuleBox, V};
        let tags = |tags: &[PokemonTag]| PokemonTags::new(tags.iter().copied()).unwrap();
        assert!(tags(&[Ex, RuleBox]).contains(ExOrV));
        assert!(tags(&[V, RuleBox]).contains(ExOrV));
        assert!(!tags(&[RuleBox]).contains(ExOrV));
        assert!(!tags(&[Ex, RuleBox]).contains(V));
    }

    #[test]
    fn label_can_be_read_and_replaced() {
        use PokemonTag::{Ex, Future, RuleBox};
        let ex = PokemonTags::new([Ex, RuleBox]).unwrap();
        assert_eq!(ex.label(), None);
        let ancient = ex.labelled(Some(CardLabel::Ancient));
        assert_eq!(ancient.label(), Some(CardLabel::Ancient));
        let future = ancient.labelled(Some(CardLabel::Future));
        assert_eq!(future, PokemonTags::new([Ex, RuleBox, Future]).unwrap());
        assert_eq!(future.labelled(None), ex);
    }

    #[test]
    fn owner_is_compared_by_id_and_kept_out_of_the_file() {
        const ROCKET: OwnerId = OwnerId(0);
        let tags = PokemonTags::new([PokemonTag::Ancient])
            .unwrap()
            .owned_by(Some(ROCKET));
        assert!(tags.contains(PokemonTag::OwnedBy(ROCKET)));
        assert!(!tags.contains(PokemonTag::OwnedBy(OwnerId(1))));
        assert!(!PokemonTags::default().contains(PokemonTag::OwnedBy(ROCKET)));
        assert!(!PokemonTags::default().owned_by(Some(ROCKET)).is_empty());
        assert_eq!(serde_json::to_string(&tags).unwrap(), r#"["ancient"]"#);
        for tag in [PokemonTag::ExOrV, PokemonTag::OwnedBy(ROCKET)] {
            assert_eq!(
                PokemonTags::new([tag]),
                Err(PokemonTagsError::NotPrinted(tag))
            );
        }
    }
}
