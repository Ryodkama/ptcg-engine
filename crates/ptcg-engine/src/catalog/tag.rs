//! カードのタグ：ポケモンex、「古代」などの区分と、持ち主。
//!
//! 形は基本データのファイルと同じで、`ptcg-cards` はこの型でファイルを読む（#15 の決まり）。

use serde::{Deserialize, Serialize};

use crate::ids::OwnerId;

/// ポケモンのタグ（docs/design-cards.md 3 章）。
///
/// カードに印刷された区分のほかに、効果文が 1 つのまとまりとして指す [`CardTag::ExOrV`] と
/// [`CardTag::OwnedBy`] がある。この 2 つは基本データのファイルには書かない。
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
    /// 「古代」のポケモン。
    Ancient,
    /// 「未来」のポケモン。
    Future,
    /// 「ポケモンex・V」。[`CardTag::Ex`] か [`CardTag::V`] を持つ。
    ExOrV,
    /// 「ロケット団のポケモン」のような、この持ち主のポケモン。
    OwnedBy(OwnerId),
}

impl CardTag {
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

    /// 印刷された区分なら、[`CardTags`] の中の位置。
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
    pub fn tag(self) -> CardTag {
        match self {
            Self::Ancient => CardTag::Ancient,
            Self::Future => CardTag::Future,
        }
    }
}

/// ポケモンのタグの集まり。ファイルでは、印刷された区分の [`CardTag`] の配列で、重複は無い。
///
/// メガシンカex はポケモンex で、ポケモンex とポケモンV はルールを持つ。この含みを満たさない組は
/// 作れない。持ち主はファイルに書かず、読み込む側が [`CardTags::owned_by`] で足す。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "Vec<CardTag>", try_from = "Vec<CardTag>")]
pub struct CardTags {
    printed: u32,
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
        let implies = [
            (CardTag::MegaEx, CardTag::Ex),
            (CardTag::Ex, CardTag::RuleBox),
            (CardTag::V, CardTag::RuleBox),
        ];
        for (tag, implied) in implies {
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
        match tag {
            CardTag::Ex
            | CardTag::MegaEx
            | CardTag::Terastal
            | CardTag::RuleBox
            | CardTag::V
            | CardTag::Ancient
            | CardTag::Future => tag.bit().is_some_and(|bit| self.printed & bit != 0),
            CardTag::ExOrV => self.contains(CardTag::Ex) || self.contains(CardTag::V),
            CardTag::OwnedBy(owner) => self.owner == Some(owner),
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

    #[test]
    fn label_can_be_read_and_replaced() {
        use CardTag::{Ex, Future, RuleBox};
        let ex = CardTags::new([Ex, RuleBox]).unwrap();
        assert_eq!(ex.label(), None);
        let ancient = ex.labelled(Some(CardLabel::Ancient));
        assert_eq!(ancient.label(), Some(CardLabel::Ancient));
        let future = ancient.labelled(Some(CardLabel::Future));
        assert_eq!(future, CardTags::new([Ex, RuleBox, Future]).unwrap());
        assert_eq!(future.labelled(None), ex);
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
        for tag in [CardTag::ExOrV, CardTag::OwnedBy(ROCKET)] {
            assert_eq!(CardTags::new([tag]), Err(CardTagsError::NotPrinted(tag)));
        }
    }
}
