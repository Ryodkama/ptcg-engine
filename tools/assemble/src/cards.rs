//! 基本データのワザ、特性、トレーナーズを、効果文と文脈にして並べる。

use std::collections::BTreeMap;

use ptcg_cards::parts::{TrainerText, normalize};
use ptcg_cards::{CardData, CardDb, Damage, EffectSlot, EffectSource};
use ptcg_engine::{Ability, AbilityIndex, AttackIndex, CardCatalog, CardId, TrainerKind};

use crate::{Assembler, Assembly, CardContext, Rejection, Step, UsageAssembly};

/// 効果文のあるワザ 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackCase {
    /// ワザを持つカード。
    pub card: CardId,
    /// ワザの並び順。
    pub index: AttackIndex,
    /// 正規化した効果文。
    pub text: String,
    /// ダメージの表記。
    pub printed: Option<Damage>,
    /// そのポケモンのワザの名前。並び順どおり。
    pub attacks: Vec<String>,
    /// 手で書いた登録が当たっていれば、その鍵。カード ID の上書きなら空。
    pub hand_written: Option<&'static str>,
}

/// 基本データのワザと、名前からカードを引く表。
#[derive(Debug)]
pub struct AttackCases {
    /// 効果文のあるワザ。カード ID、並び順の順。
    pub cases: Vec<AttackCase>,
    pub(crate) names: BTreeMap<String, Option<CardId>>,
}

impl AttackCases {
    /// `db` の効果文のあるワザ。`db` は手で書いた登録だけを当てたもの
    /// （[`CardDb::from_json_hand_written`]）を渡す。
    #[must_use]
    pub fn new(db: &CardDb) -> Self {
        let mut cases = Vec::new();
        for card in db.cards() {
            let CardData::Pokemon(pokemon) = card else {
                continue;
            };
            let attacks: Vec<String> = pokemon.attacks.iter().map(|a| a.name.clone()).collect();
            for (index, attack) in (0..=u8::MAX).map(AttackIndex).zip(&pokemon.attacks) {
                let text = normalize(&attack.text);
                if text.is_empty() {
                    continue;
                }
                cases.push(AttackCase {
                    card: pokemon.id,
                    index,
                    text,
                    printed: attack.damage,
                    attacks: attacks.clone(),
                    hand_written: hand_written(db, pokemon.id, EffectSlot::Attack(index)),
                });
            }
        }
        Self {
            cases,
            names: names(db.cards()),
        }
    }

    /// `case` の効果文を組み立てる。
    ///
    /// # Errors
    ///
    /// [`Assembler::attack`] と同じとき。
    pub fn assemble(
        &self,
        assembler: &Assembler,
        case: &AttackCase,
    ) -> Result<Assembly, Rejection> {
        let context = CardContext {
            card_of: &|name| self.card(name),
            attacks: &case.attacks,
        };
        assembler.attack(&case.text, context)
    }

    /// 正規化した名前 `name` を持つカード。
    pub(crate) fn card(&self, name: &str) -> Option<CardId> {
        self.names.get(name).copied().flatten()
    }
}

/// 正規化した名前から、その名前を持つカード（ID の最も小さいもの）。空白だけが違う別の名前が
/// あって決まらない名前は `None`（手で書く登録の読み込みと同じ扱い）。
fn names(cards: &[CardData]) -> BTreeMap<String, Option<CardId>> {
    let mut seen: BTreeMap<String, (String, Option<CardId>)> = BTreeMap::new();
    for card in cards {
        let key = normalize(card.name());
        match seen.get_mut(&key) {
            None => {
                seen.insert(key, (card.name().to_owned(), Some(card.id())));
            }
            Some((name, id)) => {
                if name != card.name() {
                    *id = None;
                } else if let Some(existing) = id {
                    *existing = CardId(existing.0.min(card.id().0));
                }
            }
        }
    }
    seen.into_iter().map(|(k, (_, id))| (k, id)).collect()
}

/// 特性かトレーナーズの効果文 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageCase {
    /// 効果文を持つカード。
    pub card: CardId,
    /// カードの中の位置。
    pub slot: EffectSlot,
    /// 正規化した効果文。
    pub text: String,
    /// 効果文を持つもの。
    pub holder: UsageHolder,
    /// 手で書いた登録が当たっていれば、その鍵。カード ID の上書きなら空。
    pub hand_written: Option<&'static str>,
}

/// 特性かトレーナーズ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageHolder {
    /// 特性。
    Ability {
        /// 特性の名前。
        name: String,
        /// 特性を持つポケモンのワザの名前。並び順どおり。
        attacks: Vec<String>,
    },
    /// トレーナーズ。
    Trainer(TrainerKind),
}

/// 特性かトレーナーズの、組み立てた定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageDef {
    /// 特性。名前は空。
    Ability(Box<Ability>),
    /// トレーナーズ。
    Trainer(TrainerText),
}

/// 基本データの特性とトレーナーズと、名前からカードを引く表。
#[derive(Debug)]
pub struct UsageCases {
    /// 効果文。カード ID、並び順の順。
    pub cases: Vec<UsageCase>,
    pub(crate) names: BTreeMap<String, Option<CardId>>,
}

impl UsageCases {
    /// `db` の特性とトレーナーズ。`db` は手で書いた登録だけを当てたものを渡す。
    #[must_use]
    pub fn new(db: &CardDb) -> Self {
        let mut cases = Vec::new();
        for card in db.cards() {
            match card {
                CardData::Pokemon(pokemon) => {
                    let attacks: Vec<String> =
                        pokemon.attacks.iter().map(|a| a.name.clone()).collect();
                    for (index, ability) in (0..=u8::MAX).map(AbilityIndex).zip(&pokemon.abilities)
                    {
                        let slot = EffectSlot::Ability(index);
                        cases.push(UsageCase {
                            card: pokemon.id,
                            slot,
                            text: normalize(&ability.text),
                            holder: UsageHolder::Ability {
                                name: ability.name.clone(),
                                attacks: attacks.clone(),
                            },
                            hand_written: hand_written(db, pokemon.id, slot),
                        });
                    }
                }
                CardData::Trainer(trainer) => cases.push(UsageCase {
                    card: trainer.id,
                    slot: EffectSlot::Trainer,
                    text: normalize(&trainer.text),
                    holder: UsageHolder::Trainer(trainer.trainer_kind),
                    hand_written: hand_written(db, trainer.id, EffectSlot::Trainer),
                }),
                CardData::BasicEnergy(_) => {}
            }
        }
        Self {
            cases,
            names: names(db.cards()),
        }
    }

    /// `case` の効果文を組み立てる。
    ///
    /// # Errors
    ///
    /// [`Assembler::ability`]、[`Assembler::trainer`] と同じとき。
    pub fn assemble(
        &self,
        assembler: &Assembler,
        case: &UsageCase,
    ) -> Result<(Vec<Step>, UsageDef), Rejection> {
        let card_of = |name: &str| self.card(name);
        let context = |attacks| CardContext {
            card_of: &card_of,
            attacks,
        };
        match &case.holder {
            UsageHolder::Ability { name, attacks } => {
                let UsageAssembly { steps, definition } =
                    assembler.ability(&case.text, name, context(attacks))?;
                Ok((steps, UsageDef::Ability(Box::new(definition))))
            }
            UsageHolder::Trainer(kind) => {
                let UsageAssembly { steps, definition } =
                    assembler.trainer(&case.text, *kind, context(&[]))?;
                Ok((steps, UsageDef::Trainer(definition)))
            }
        }
    }

    /// `case` に手で書いた登録から作った定義。特性の名前は空にする。
    #[must_use]
    pub fn registered(db: &CardDb, case: &UsageCase) -> Option<UsageDef> {
        match case.slot {
            EffectSlot::Ability(index) => {
                let ability = db.abilities(case.card).get(usize::from(index.0))?;
                Some(UsageDef::Ability(Box::new(Ability {
                    name: String::new(),
                    ..ability.clone()
                })))
            }
            EffectSlot::Trainer => Some(UsageDef::Trainer(db.trainer_text(case.card)?.clone())),
            EffectSlot::Attack(_) => None,
        }
    }

    /// 正規化した名前 `name` を持つカード。
    pub(crate) fn card(&self, name: &str) -> Option<CardId> {
        self.names.get(name).copied().flatten()
    }
}

fn hand_written(db: &CardDb, card: CardId, slot: EffectSlot) -> Option<&'static str> {
    let (_, source) = db.effect_sources(card)?.iter().find(|(s, _)| *s == slot)?;
    match source {
        EffectSource::Exact(key) | EffectSource::Template { key, .. } => Some(key),
        EffectSource::Override => Some(""),
        EffectSource::NoText | EffectSource::Missing | EffectSource::Generated { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attacks_with_text_are_listed_with_their_hand_written_registration() {
        let json = r#"{"v":@V@,"cards":[{
            "kind":"pokemon","id":1,"name":"A","expansion":"SV1S","regulations":[],
            "stage":"basic","hp":60,"type":"fire","weakness":null,"resistance":null,"retreat":1,
            "evolves_from":null,"prizes":1,"attacks":[
                {"name":"ジャブ","cost":[],"damage":{"base":10}},
                {"name":"ドロー","cost":[],"damage":null,"text":"自分の山札を 2枚引く。"},
                {"name":"マヒ","cost":[],"damage":null,
                 "text":"コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。"}
            ]}]}"#
            .replace("@V@", &ptcg_cards::FORMAT_VERSION.to_string());
        let attacks = AttackCases::new(&CardDb::from_json_hand_written(&json).unwrap());
        let listed: Vec<_> = attacks
            .cases
            .iter()
            .map(|c| (c.index.0, c.text.as_str(), c.hand_written))
            .collect();
        assert_eq!(
            listed,
            [
                (1, "自分の山札を2枚引く。", None),
                (
                    2,
                    "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
                    None
                ),
            ]
        );
        assert_eq!(attacks.cases[0].attacks, ["ジャブ", "ドロー", "マヒ"]);
    }
}
