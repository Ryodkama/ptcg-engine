//! デッキの検証のうち、カードの定義で決まること。効果を書いていないカードは「未対応」として
//! 受け付けない（docs/design.md 6 章）。枚数や同じ名前の枚数の決まりは見ない。

use std::collections::BTreeSet;
use std::fmt;

use ptcg_engine::CardId;

use super::{CardDb, EffectSlot};

impl CardDb {
    /// デッキのカードがすべて定義にあり、効果がすべて書いてあるかを確かめる。
    ///
    /// # Errors
    ///
    /// 定義に無いか、未対応のカードがあるとき。そのすべてを ID の昇順で返す。
    pub fn check_deck(&self, deck: &[CardId]) -> Result<(), DeckError> {
        let ids: BTreeSet<CardId> = deck.iter().copied().collect();
        let problems: Vec<DeckProblem> = ids
            .into_iter()
            .filter_map(|id| match self.missing_effects(id) {
                None => Some(DeckProblem::UnknownCard(id)),
                Some([]) => None,
                Some(missing) => Some(DeckProblem::Unsupported {
                    id,
                    missing: missing.to_vec(),
                }),
            })
            .collect();
        if problems.is_empty() {
            Ok(())
        } else {
            Err(DeckError(problems))
        }
    }
}

/// デッキを受け付けない理由の一覧。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckError(pub Vec<DeckProblem>);

/// デッキの 1 種類のカードの問題。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeckProblem {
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

impl fmt::Display for DeckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("デッキを受け付けない:")?;
        for problem in &self.0 {
            match problem {
                DeckProblem::UnknownCard(id) => write!(f, " カード ID {} は定義に無い。", id.0)?,
                DeckProblem::Unsupported { id, missing } => {
                    write!(f, " カード ID {} は未対応（", id.0)?;
                    for (i, slot) in missing.iter().enumerate() {
                        if i > 0 {
                            f.write_str("、")?;
                        }
                        write!(f, "{slot}")?;
                    }
                    f.write_str("）。")?;
                }
            }
        }
        Ok(())
    }
}

impl std::error::Error for DeckError {}
