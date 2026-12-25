//! デッキの検証（docs/design.md 6 章、docs/analysis/04-rules.md）。60 枚、たねポケモンが
//! 1 枚以上、同じ名前は 4 枚まで（基本エネルギーを除く）。カードに書かれた決まりで、ACE SPEC、
//! かがやくポケモン、ポケモン☆ は、それぞれ合わせて 1 枚まで、◇（プリズムスター）は同じ名前で 1 枚まで。
//! 効果を書いていないカードは「未対応」として受け付けない。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_engine::{CardId, CardTag, Stage};

use super::{CardDb, EffectSlot};
use crate::data::CardData;

/// デッキの枚数。
pub const DECK_SIZE: usize = 60;
/// 同じ名前のカードをデッキに入れられる枚数（基本エネルギーを除く）。
pub const MAX_COPIES_PER_NAME: usize = 4;

/// 名前が違っても、合わせて 1 枚しかデッキに入れられない区分。カードに印刷された特別なルールの文による
/// （「かがやくポケモンは、デッキに1枚しか入れられない。」上級ガイド p.49。ACE SPEC は公式 Q&A の
/// ゴールドポーションとパソコン通信も同じ）。
const ONE_PER_DECK: [CardTag; 3] = [CardTag::AceSpec, CardTag::Radiant, CardTag::Star];

/// 同じ名前のカードをデッキに入れられる枚数。基本エネルギーは限りが無いので `None`。
fn copies_per_name(card: &CardData) -> Option<usize> {
    match card {
        CardData::BasicEnergy(_) => None,
        // 「同じ名前の◇のカードは、デッキに1枚しか入れられない」。別の名前なら、それぞれ 1 枚ずつ
        // 入れられる（公式 Q&A のアルセウス◇）。
        CardData::Pokemon(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_)
            if card.tags().contains(CardTag::PrismStar) =>
        {
            Some(1)
        }
        CardData::Pokemon(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => {
            Some(MAX_COPIES_PER_NAME)
        }
    }
}

impl CardDb {
    /// デッキが対戦に使えるかを確かめる。
    ///
    /// # Errors
    ///
    /// 決まりに合わないとき。問題をすべて、デッキ全体の問題、同じ名前の枚数（名前の ID の順）、
    /// カードごとの問題（ID の昇順）の順で返す。
    pub fn check_deck(&self, deck: &[CardId]) -> Result<(), DeckError> {
        let mut problems = Vec::new();
        if deck.len() != DECK_SIZE {
            problems.push(DeckProblem::WrongSize(deck.len()));
        }
        let cards: Vec<&CardData> = deck.iter().filter_map(|&id| self.get(id)).collect();
        if !cards
            .iter()
            .any(|c| matches!(c, CardData::Pokemon(p) if p.stage == Stage::Basic))
        {
            problems.push(DeckProblem::NoBasicPokemon);
        }
        for group in ONE_PER_DECK {
            let count = count_tagged(&cards, group);
            if count > 1 {
                problems.push(DeckProblem::MoreThanOneInGroup { group, count });
            }
        }
        problems.extend(self.too_many_copies(&cards));
        problems.extend(self.card_problems(deck));
        if problems.is_empty() {
            Ok(())
        } else {
            Err(DeckError(problems))
        }
    }

    /// 組んでいる途中のデッキ `deck` に、枚数の決まりを守って足せる `card` の枚数。デッキの大きさは見ない。
    /// 限りの無い基本エネルギーと、定義に無いカードは `None`。
    #[must_use]
    pub fn copies_left(&self, deck: &[CardId], card: CardId) -> Option<usize> {
        let adding = self.get(card)?;
        let per_name = copies_per_name(adding)?;
        let name = self.name_id(card);
        let same_name = deck.iter().filter(|&&id| self.name_id(id) == name).count();
        let by_name = per_name.saturating_sub(same_name);
        let mut groups = ONE_PER_DECK.into_iter();
        let Some(group) = groups.find(|&group| adding.tags().contains(group)) else {
            return Some(by_name);
        };
        let cards: Vec<&CardData> = deck.iter().filter_map(|&id| self.get(id)).collect();
        Some(by_name.min(1_usize.saturating_sub(count_tagged(&cards, group))))
    }

    /// 枚数が上限を超える名前。名前の ID で比べるので、別のエキスパンションの同じ名前も合わせて数える。
    fn too_many_copies(&self, cards: &[&CardData]) -> Vec<DeckProblem> {
        let mut counts = BTreeMap::new();
        for card in cards {
            if let (Some(limit), Some(name)) = (copies_per_name(card), self.name_id(card.id())) {
                let entry = counts.entry(name).or_insert((card.name(), limit, 0_usize));
                entry.2 += 1;
            }
        }
        counts
            .into_values()
            .filter(|&(_, limit, count)| count > limit)
            .map(|(name, limit, count)| DeckProblem::TooManyCopies {
                name: name.to_owned(),
                count,
                limit,
            })
            .collect()
    }

    /// 定義に無いカードと、未対応のカード。
    fn card_problems(&self, deck: &[CardId]) -> Vec<DeckProblem> {
        let ids: BTreeSet<CardId> = deck.iter().copied().collect();
        ids.into_iter()
            .filter_map(|id| match self.missing_effects(id) {
                None => Some(DeckProblem::UnknownCard(id)),
                Some([]) => None,
                Some(missing) => Some(DeckProblem::Unsupported {
                    id,
                    missing: missing.to_vec(),
                }),
            })
            .collect()
    }
}

/// `cards` のうち、`tag` を持つカードの枚数。
fn count_tagged(cards: &[&CardData], tag: CardTag) -> usize {
    cards.iter().filter(|c| c.tags().contains(tag)).count()
}

/// デッキを受け付けない理由の一覧。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckError(pub Vec<DeckProblem>);

/// デッキの問題の 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeckProblem {
    /// 枚数が [`DECK_SIZE`] でない。値はデッキの枚数。
    WrongSize(usize),
    /// たねポケモンが 1 枚も無い。
    NoBasicPokemon,
    /// デッキに 1 枚しか入れられない区分のカードが 2 枚以上ある。
    MoreThanOneInGroup {
        /// 区分（ACE SPEC、かがやくポケモン、ポケモン☆）。
        group: CardTag,
        /// その区分の枚数。
        count: usize,
    },
    /// 同じ名前のカードが上限より多い。
    TooManyCopies {
        /// カードの名前。
        name: String,
        /// その名前の枚数。
        count: usize,
        /// 入れられる枚数。[`MAX_COPIES_PER_NAME`] か、◇（プリズムスター）なら 1。
        limit: usize,
    },
    /// 定義に無いカード。
    UnknownCard(CardId),
    /// 効果を書いていない効果文があるカード（未対応）。
    Unsupported {
        /// カード。
        id: CardId,
        /// 効果を書いていない位置。
        missing: Vec<EffectSlot>,
    },
}

/// 区分の、カードでの呼び名。
fn group_name(group: CardTag) -> String {
    [
        (CardTag::AceSpec, "ACE SPEC"),
        (CardTag::Radiant, "かがやくポケモン"),
        (CardTag::Star, "ポケモン☆"),
    ]
    .into_iter()
    .find(|&(tag, _)| tag == group)
    .map_or_else(|| format!("{group:?}"), |(_, name)| name.to_owned())
}

impl fmt::Display for DeckProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeckProblem::WrongSize(len) => write!(f, "デッキが {len} 枚（{DECK_SIZE} 枚にする）"),
            DeckProblem::NoBasicPokemon => f.write_str("たねポケモンが無い"),
            DeckProblem::MoreThanOneInGroup { group, count } => {
                write!(f, "{} が {count} 枚（1 枚まで）", group_name(*group))
            }
            DeckProblem::TooManyCopies { name, count, limit } => {
                write!(f, "「{name}」が {count} 枚（{limit} 枚まで）")
            }
            DeckProblem::UnknownCard(id) => write!(f, "カード ID {} は定義に無い", id.0),
            DeckProblem::Unsupported { id, missing } => {
                write!(f, "カード ID {} は未対応（", id.0)?;
                for (i, slot) in missing.iter().enumerate() {
                    if i > 0 {
                        f.write_str("、")?;
                    }
                    write!(f, "{slot}")?;
                }
                f.write_str("）")
            }
        }
    }
}

impl fmt::Display for DeckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("デッキを受け付けない:")?;
        for problem in &self.0 {
            write!(f, " {problem}。")?;
        }
        Ok(())
    }
}

impl std::error::Error for DeckError {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ptcg_engine::{CardTags, Hp, TrainerKind};

    use super::*;
    use crate::testing::{basic, db, energy, trainer};

    const ITEM: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";

    /// たねポケモン（ID 1〜3。2 と 3 は HP の違う同じ名前）、基本エネルギー（ID 10）、
    /// 効果を書いたグッズ（ID 20）と、その効果文の ACE SPEC（ID 21、22）。かがやくポケモン（ID 30、31）、
    /// ◇ のポケモン（ID 40、41）とグッズ（ID 42）、ポケモン☆（ID 50、51）。
    fn cards() -> Arc<CardDb> {
        let tags = |tags: &[CardTag]| CardTags::new(tags.iter().copied()).unwrap();
        let tagged = |id: u32, name: &str, own: &[CardTag]| {
            let mut pokemon = basic(id, name, 60);
            pokemon.tags = tags(own);
            CardData::Pokemon(pokemon)
        };
        let item = |id: u32, own: &[CardTag]| match trainer(id, TrainerKind::Item, ITEM) {
            CardData::Trainer(mut t) => {
                t.tags = tags(own);
                CardData::Trainer(t)
            }
            other @ (CardData::Pokemon(_)
            | CardData::BasicEnergy(_)
            | CardData::SpecialEnergy(_)) => other,
        };
        let radiant = [CardTag::Radiant, CardTag::RuleBox];
        let prism = [CardTag::PrismStar, CardTag::RuleBox];
        let mut other_print = basic(3, "ヒノコ", 60);
        other_print.hp = Hp(70);
        db(vec![
            CardData::Pokemon(basic(1, "マルトリ", 60)),
            CardData::Pokemon(basic(2, "ヒノコ", 60)),
            CardData::Pokemon(other_print),
            energy(10),
            item(20, &[]),
            item(21, &[CardTag::AceSpec]),
            item(22, &[CardTag::AceSpec]),
            tagged(30, "かがやくマルトリ", &radiant),
            tagged(31, "かがやくヒノコ", &radiant),
            tagged(40, "マルトリ◇", &prism),
            tagged(41, "ヒノコ◇", &prism),
            item(42, &[CardTag::PrismStar]),
            tagged(50, "マルトリ☆", &[CardTag::Star]),
            tagged(51, "ヒノコ☆", &[CardTag::Star]),
        ])
    }

    fn more_than_one(group: CardTag, count: usize) -> DeckProblem {
        DeckProblem::MoreThanOneInGroup { group, count }
    }

    /// `cards` の枚数のカードに、基本エネルギーを足して 60 枚にする。
    fn deck(cards: &[(u32, usize)]) -> Vec<CardId> {
        let mut deck: Vec<CardId> = cards
            .iter()
            .flat_map(|&(id, n)| std::iter::repeat_n(CardId(id), n))
            .collect();
        deck.resize(DECK_SIZE, CardId(10));
        deck
    }

    #[test]
    fn groups_limited_to_one_are_named_as_on_the_card() {
        let text = |group| DeckProblem::MoreThanOneInGroup { group, count: 2 }.to_string();
        assert_eq!(text(CardTag::AceSpec), "ACE SPEC が 2 枚（1 枚まで）");
        assert_eq!(
            text(CardTag::Radiant),
            "かがやくポケモン が 2 枚（1 枚まで）"
        );
        assert_eq!(text(CardTag::Star), "ポケモン☆ が 2 枚（1 枚まで）");
    }

    #[test]
    fn sixty_cards_with_a_basic_pokemon_are_accepted() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(1, 4), (2, 2), (3, 2), (20, 4), (21, 1)])),
            Ok(())
        );
    }

    #[test]
    fn deck_must_have_exactly_sixty_cards() {
        let db = cards();
        let mut short = deck(&[(1, 4)]);
        short.pop();
        assert_eq!(
            db.check_deck(&short),
            Err(DeckError(vec![DeckProblem::WrongSize(59)]))
        );
        let mut long = deck(&[(1, 4)]);
        long.push(CardId(10));
        assert_eq!(
            db.check_deck(&long),
            Err(DeckError(vec![DeckProblem::WrongSize(61)]))
        );
    }

    #[test]
    fn deck_needs_a_basic_pokemon() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(20, 4)])),
            Err(DeckError(vec![DeckProblem::NoBasicPokemon]))
        );
    }

    /// 基本エネルギーは何枚でも入れられる。別の ID の同じ名前は合わせて数える。
    #[test]
    fn same_name_is_limited_to_four_except_basic_energy() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(1, 5), (2, 3), (3, 2), (20, 4)])),
            Err(DeckError(vec![
                DeckProblem::TooManyCopies {
                    name: "マルトリ".to_owned(),
                    count: 5,
                    limit: 4,
                },
                DeckProblem::TooManyCopies {
                    name: "ヒノコ".to_owned(),
                    count: 5,
                    limit: 4,
                },
            ]))
        );
    }

    #[test]
    fn only_one_ace_spec_is_allowed() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(1, 4), (21, 1), (22, 1)])),
            Err(DeckError(vec![more_than_one(CardTag::AceSpec, 2)]))
        );
    }

    /// 「かがやくポケモンは、デッキに1枚しか入れられない。」名前が違っても合わせて数える（上級ガイド p.49 の
    /// かがやくポケモンのルール）。ポケモン☆ も同じ形の文。
    #[test]
    fn only_one_radiant_or_star_pokemon_is_allowed() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(1, 4), (30, 1), (50, 1), (21, 1)])),
            Ok(())
        );
        for (cards, group) in [
            ([(30, 2), (1, 4)], CardTag::Radiant),
            ([(30, 1), (31, 1)], CardTag::Radiant),
            ([(50, 1), (51, 1)], CardTag::Star),
        ] {
            assert_eq!(
                db.check_deck(&deck(&cards)),
                Err(DeckError(vec![more_than_one(group, 2)])),
                "{cards:?}"
            );
        }
        let text = db.check_deck(&deck(&[(30, 2)])).unwrap_err().to_string();
        assert_eq!(
            text,
            "デッキを受け付けない: かがやくポケモン が 2 枚（1 枚まで）。"
        );
    }

    /// 「同じ名前の（プリズムスター）のカードは、デッキに1枚しか入れられない。」別の名前の ◇ は、それぞれ
    /// 1 枚ずつ入れられる（公式 Q&A のアルセウス◇）。
    #[test]
    fn each_prism_star_name_is_limited_to_one() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(1, 4), (40, 1), (41, 1), (42, 1)])),
            Ok(())
        );
        assert_eq!(
            db.check_deck(&deck(&[(40, 2), (41, 1)])),
            Err(DeckError(vec![DeckProblem::TooManyCopies {
                name: "マルトリ◇".to_owned(),
                count: 2,
                limit: 1,
            }]))
        );
    }

    /// 足せる枚数だけ足したデッキは決まりに合い、あと 1 枚足すと合わない。
    #[test]
    fn copies_left_agrees_with_the_deck_check() {
        let db = cards();
        assert_eq!(db.copies_left(&[], CardId(10)), None);
        assert_eq!(db.copies_left(&[], CardId(99)), None);
        for (before, card, expected) in [
            (&[][..], 1, 4),
            (&[1, 1, 1], 1, 1),
            (&[2, 2, 2], 3, 1),
            (&[], 30, 1),
            (&[30], 31, 0),
            (&[21], 22, 0),
            (&[21], 30, 1),
            (&[50], 51, 0),
            (&[40], 40, 0),
            (&[40], 41, 1),
            (&[], 42, 1),
        ] {
            let mut deck: Vec<CardId> = before.iter().map(|&id| CardId(id)).collect();
            let card = CardId(card);
            assert_eq!(db.copies_left(&deck, card), Some(expected), "{card:?}");
            deck.extend(std::iter::repeat_n(card, expected));
            if !deck.contains(&CardId(1)) {
                deck.push(CardId(1));
            }
            deck.resize(DECK_SIZE - 1, CardId(10));
            let with = |last| [deck.as_slice(), &[last]].concat();
            assert_eq!(db.check_deck(&with(CardId(10))), Ok(()), "{card:?}");
            assert!(db.check_deck(&with(card)).is_err(), "{card:?}");
        }
    }

    #[test]
    fn all_problems_are_listed() {
        let db = cards();
        let result = db.check_deck(&[CardId(21), CardId(21), CardId(99)]);
        assert_eq!(
            result,
            Err(DeckError(vec![
                DeckProblem::WrongSize(3),
                DeckProblem::NoBasicPokemon,
                more_than_one(CardTag::AceSpec, 2),
                DeckProblem::UnknownCard(CardId(99)),
            ]))
        );
        assert_eq!(
            result.unwrap_err().to_string(),
            "デッキを受け付けない: デッキが 3 枚（60 枚にする）。 たねポケモンが無い。 \
             ACE SPEC が 2 枚（1 枚まで）。 カード ID 99 は定義に無い。"
        );
    }
}
