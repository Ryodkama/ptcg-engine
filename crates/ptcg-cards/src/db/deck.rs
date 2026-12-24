//! デッキの検証（docs/design.md 6 章、docs/analysis/04-rules.md）。60 枚、たねポケモンが
//! 1 枚以上、同じ名前は 4 枚まで（基本エネルギーを除く）、ACE SPEC は 1 枚まで。効果を
//! 書いていないカードは「未対応」として受け付けない。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_engine::{CardId, CardTag, Stage};

use super::{CardDb, EffectSlot};
use crate::data::CardData;

/// デッキの枚数。
pub const DECK_SIZE: usize = 60;
/// 同じ名前のカードをデッキに入れられる枚数（基本エネルギーを除く）。
pub const MAX_COPIES_PER_NAME: usize = 4;
/// ACE SPEC をデッキに入れられる枚数。
pub const MAX_ACE_SPECS: usize = 1;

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
        let aces = cards
            .iter()
            .filter(|c| c.tags().contains(CardTag::AceSpec))
            .count();
        if aces > MAX_ACE_SPECS {
            problems.push(DeckProblem::TooManyAceSpecs(aces));
        }
        problems.extend(self.too_many_copies(&cards));
        problems.extend(self.card_problems(deck));
        if problems.is_empty() {
            Ok(())
        } else {
            Err(DeckError(problems))
        }
    }

    /// 枚数が上限を超える名前。名前の ID で比べるので、別のエキスパンションの同じ名前も合わせて数える。
    fn too_many_copies(&self, cards: &[&CardData]) -> Vec<DeckProblem> {
        let mut counts = BTreeMap::new();
        for card in cards {
            if matches!(card, CardData::BasicEnergy(_)) {
                continue;
            }
            if let Some(name) = self.name_id(card.id()) {
                counts.entry(name).or_insert((card.name(), 0_usize)).1 += 1;
            }
        }
        counts
            .into_values()
            .filter(|&(_, count)| count > MAX_COPIES_PER_NAME)
            .map(|(name, count)| DeckProblem::TooManyCopies {
                name: name.to_owned(),
                count,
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
    /// ACE SPEC が [`MAX_ACE_SPECS`] より多い。値はその枚数。
    TooManyAceSpecs(usize),
    /// 同じ名前のカードが [`MAX_COPIES_PER_NAME`] より多い。
    TooManyCopies {
        /// カードの名前。
        name: String,
        /// その名前の枚数。
        count: usize,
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

impl fmt::Display for DeckProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeckProblem::WrongSize(len) => write!(f, "デッキが {len} 枚（{DECK_SIZE} 枚にする）"),
            DeckProblem::NoBasicPokemon => f.write_str("たねポケモンが無い"),
            DeckProblem::TooManyAceSpecs(count) => {
                write!(f, "ACE SPEC が {count} 枚（{MAX_ACE_SPECS} 枚まで）")
            }
            DeckProblem::TooManyCopies { name, count } => {
                write!(f, "「{name}」が {count} 枚（{MAX_COPIES_PER_NAME} 枚まで）")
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
    /// 効果を書いたグッズ（ID 20）と、その効果文の ACE SPEC（ID 21、22）。
    fn cards() -> Arc<CardDb> {
        let ace = |id: u32| match trainer(id, TrainerKind::Item, ITEM) {
            CardData::Trainer(mut t) => {
                t.tags = CardTags::new([CardTag::AceSpec]).unwrap();
                CardData::Trainer(t)
            }
            other @ (CardData::Pokemon(_) | CardData::BasicEnergy(_)) => other,
        };
        let mut other_print = basic(3, "ヒノコ", 60);
        other_print.hp = Hp(70);
        db(vec![
            CardData::Pokemon(basic(1, "マルトリ", 60)),
            CardData::Pokemon(basic(2, "ヒノコ", 60)),
            CardData::Pokemon(other_print),
            energy(10),
            trainer(20, TrainerKind::Item, ITEM),
            ace(21),
            ace(22),
        ])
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
                    count: 5
                },
                DeckProblem::TooManyCopies {
                    name: "ヒノコ".to_owned(),
                    count: 5
                },
            ]))
        );
    }

    #[test]
    fn only_one_ace_spec_is_allowed() {
        let db = cards();
        assert_eq!(
            db.check_deck(&deck(&[(1, 4), (21, 1), (22, 1)])),
            Err(DeckError(vec![DeckProblem::TooManyAceSpecs(2)]))
        );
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
                DeckProblem::TooManyAceSpecs(2),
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
