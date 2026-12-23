//! 効果文の進み具合（docs/design-cards.md 7 章）。
//!
//! 範囲のカードの効果文を数え、登録の無い効果文を、それだけで使えるようになるカードの多い順に
//! 並べる。置き換えの形の文（docs/design-effects.md 5 章）も数える。表示はコマンドが行う。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::{CardDb, EffectSlot, EffectSource};
use crate::data::CardData;
use crate::registry::{TextKind, normalize};

/// 範囲のカードの、効果文の進み具合。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Coverage {
    /// 範囲のカードの枚数（カード ID の数）。
    pub cards: usize,
    /// そのうち、効果がすべて書いてあるカード。
    pub supported_cards: usize,
    /// 種類ごとの、異なる効果文の数。ワザ、特性、トレーナーズの順。
    pub texts: Vec<(TextKind, TextCount)>,
    /// 登録の無い効果文。それだけで使えるようになるカードの多い順。
    pub missing: Vec<MissingText>,
    /// 置き換えの形ごとの、その句を含む異なる効果文。
    pub replacements: Vec<(ReplacementForm, Vec<String>)>,
}

/// 異なる効果文の数。空白を除いて同じ文は 1 つと数える。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextCount {
    /// すべて。
    pub total: usize,
    /// 範囲のどのカードでも登録が当たっている文。
    pub implemented: usize,
    /// そのうち、自動で組み立てた登録が当たっている文。残りは手で書いた登録。
    pub generated: usize,
}

/// 登録の無い効果文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingText {
    /// 鍵の空間。
    pub kind: TextKind,
    /// 効果文。最初に現れたカードの表記。効果文の無い「×」のワザは空。
    pub text: String,
    /// この文が未対応のカード。
    pub cards: usize,
    /// この文だけが未対応のカード。この文を書けば使えるようになる。
    pub unlocks: usize,
}

/// 置き換える効果の文に現れる句（docs/design-effects.md 5 章）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReplacementForm {
    /// 「かわりに」
    Instead,
    /// 「きぜつせず」
    NotKnockedOut,
    /// 「トラッシュせず」
    NotDiscarded,
}

impl ReplacementForm {
    /// すべての形。
    pub const ALL: [ReplacementForm; 3] = [
        ReplacementForm::Instead,
        ReplacementForm::NotKnockedOut,
        ReplacementForm::NotDiscarded,
    ];

    /// 効果文に現れる句。
    #[must_use]
    pub fn phrase(self) -> &'static str {
        match self {
            ReplacementForm::Instead => "かわりに",
            ReplacementForm::NotKnockedOut => "きぜつせず",
            ReplacementForm::NotDiscarded => "トラッシュせず",
        }
    }
}

impl fmt::Display for ReplacementForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "「{}」", self.phrase())
    }
}

/// 数えている途中の、1 つの効果文。
struct TextState {
    text: String,
    missing: bool,
    generated: bool,
    cards: usize,
    unlocks: usize,
}

impl CardDb {
    /// `include` が真のカードの、効果文の進み具合。
    #[must_use]
    pub fn coverage(&self, include: impl Fn(&CardData) -> bool) -> Coverage {
        let mut texts: BTreeMap<(TextKind, String), TextState> = BTreeMap::new();
        let mut cards = 0;
        let mut supported_cards = 0;
        for card in self.cards.iter().filter(|c| include(c)) {
            cards += 1;
            let mut missing = BTreeSet::new();
            for (slot, source) in self.effect_sources(card.id()).unwrap_or_default() {
                let text = card.effect_text(*slot).unwrap_or_default();
                let key = (kind_of(*slot), normalize(text));
                let is_missing = match source {
                    EffectSource::Missing => true,
                    EffectSource::NoText
                    | EffectSource::Exact(_)
                    | EffectSource::Template { .. }
                    | EffectSource::Generated { .. }
                    | EffectSource::Override => false,
                };
                if key.1.is_empty() && !is_missing {
                    continue;
                }
                let state = texts.entry(key.clone()).or_insert_with(|| TextState {
                    text: text.to_owned(),
                    missing: false,
                    generated: false,
                    cards: 0,
                    unlocks: 0,
                });
                state.generated |= matches!(source, EffectSource::Generated { .. });
                if is_missing {
                    state.missing = true;
                    missing.insert(key);
                }
            }
            if missing.is_empty() {
                supported_cards += 1;
            }
            let unlocks = missing.len() == 1;
            for key in &missing {
                if let Some(state) = texts.get_mut(key) {
                    state.cards += 1;
                    state.unlocks += usize::from(unlocks);
                }
            }
        }
        Coverage {
            cards,
            supported_cards,
            texts: count_texts(&texts),
            missing: missing_texts(&texts),
            replacements: replacements(&texts),
        }
    }
}

fn kind_of(slot: EffectSlot) -> TextKind {
    match slot {
        EffectSlot::Attack(_) => TextKind::Attack,
        EffectSlot::Ability(_) => TextKind::Ability,
        EffectSlot::Trainer => TextKind::Trainer,
    }
}

/// 効果文の無い「×」のワザ（鍵の文が空）は、効果文として数えない。
fn count_texts(texts: &BTreeMap<(TextKind, String), TextState>) -> Vec<(TextKind, TextCount)> {
    [TextKind::Attack, TextKind::Ability, TextKind::Trainer]
        .into_iter()
        .map(|kind| {
            let mut count = TextCount::default();
            for ((k, key), state) in texts {
                if *k == kind && !key.is_empty() {
                    count.total += 1;
                    count.implemented += usize::from(!state.missing);
                    count.generated += usize::from(!state.missing && state.generated);
                }
            }
            (kind, count)
        })
        .collect()
}

fn missing_texts(texts: &BTreeMap<(TextKind, String), TextState>) -> Vec<MissingText> {
    let mut missing: Vec<MissingText> = texts
        .iter()
        .filter(|(_, state)| state.missing)
        .map(|((kind, _), state)| MissingText {
            kind: *kind,
            text: state.text.clone(),
            cards: state.cards,
            unlocks: state.unlocks,
        })
        .collect();
    // 同じ数どうしは鍵の順のまま
    missing.sort_by(|a, b| b.unlocks.cmp(&a.unlocks).then(b.cards.cmp(&a.cards)));
    missing
}

fn replacements(
    texts: &BTreeMap<(TextKind, String), TextState>,
) -> Vec<(ReplacementForm, Vec<String>)> {
    ReplacementForm::ALL
        .into_iter()
        .map(|form| {
            let found = texts
                .iter()
                .filter(|((_, key), _)| key.contains(form.phrase()))
                .map(|(_, state)| state.text.clone())
                .collect();
            (form, found)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{Effect, Target, TrainerKind};

    use super::*;
    use crate::data::{CardDataFile, FORMAT_VERSION};
    use crate::generated::GeneratedAttacks;
    use crate::registry::{
        AttackText, Entry, Registrations, Registry, TrainerText, also_damage,
        trainer as trainer_text,
    };
    use crate::testing::{ability, attack as attack_data, basic, energy, trainer};

    const ATTACKS: &[Entry<AttackText>] = &[Entry {
        key: "このポケモンにも10ダメージ。",
        build: |_| Ok(also_damage(Target::This, 10)),
    }];

    const TRAINERS: &[Entry<TrainerText>] =
        &[trainer_text! { "手で書いた登録。" => Effect::seq([]) }];

    fn db(cards: Vec<CardData>) -> CardDb {
        let registry = Registry::new(Registrations {
            attacks: GeneratedAttacks::of_test(&[ATTACKS]),
            abilities: &[],
            trainers: TRAINERS,
            generated_abilities: &[],
            generated_trainers: &[],
            ability_overrides: &[],
            trainer_overrides: &[],
        })
        .unwrap();
        CardDb::with_registry(
            CardDataFile {
                v: FORMAT_VERSION,
                cards,
            },
            &registry,
        )
        .unwrap()
    }

    /// ID `id` の、効果文 `attacks` のワザと `abilities` の特性を持つポケモン。
    fn pokemon(id: u32, attacks: &[&str], abilities: &[&str]) -> CardData {
        let mut p = basic(id, &format!("ポケモン{id}"), 100);
        p.attacks = attacks
            .iter()
            .map(|t| attack_data(Some((30, None)), t))
            .collect();
        p.abilities = abilities.iter().map(|t| ability(t)).collect();
        CardData::Pokemon(p)
    }

    #[test]
    fn missing_texts_are_ordered_by_cards_they_unlock() {
        let db = db(vec![
            // 実装済みの型と効果文の無いワザだけなので使える
            pokemon(1, &["このポケモンにも10ダメージ。", ""], &[]),
            // A だけが未対応
            pokemon(2, &["A"], &[]),
            // B と、空白だけが違う B が未対応
            pokemon(3, &["B", "B "], &[]),
            pokemon(4, &["B"], &["C"]),
            pokemon(5, &["B"], &["C"]),
            energy(6),
            trainer(7, TrainerKind::Item, "D"),
        ]);
        let coverage = db.coverage(|_| true);
        assert_eq!((coverage.cards, coverage.supported_cards), (7, 2));
        let missing: Vec<_> = coverage
            .missing
            .iter()
            .map(|m| (m.kind, m.text.as_str(), m.cards, m.unlocks))
            .collect();
        assert_eq!(
            missing,
            [
                (TextKind::Attack, "B", 3, 1),
                (TextKind::Attack, "A", 1, 1),
                (TextKind::Trainer, "D", 1, 1),
                (TextKind::Ability, "C", 2, 0),
            ]
        );
        assert_eq!(
            coverage.texts,
            [
                (
                    TextKind::Attack,
                    TextCount {
                        total: 3,
                        implemented: 1,
                        generated: 1,
                    }
                ),
                (
                    TextKind::Ability,
                    TextCount {
                        total: 1,
                        implemented: 0,
                        generated: 0,
                    }
                ),
                (
                    TextKind::Trainer,
                    TextCount {
                        total: 1,
                        implemented: 0,
                        generated: 0,
                    }
                ),
            ]
        );
    }

    #[test]
    fn generated_texts_are_counted_apart() {
        let db = db(vec![
            pokemon(1, &["このポケモンにも10ダメージ。", "A"], &[]),
            trainer(2, TrainerKind::Item, "手で書いた登録。"),
        ]);
        let texts = db.coverage(|_| true).texts;
        assert_eq!(
            texts[0].1,
            TextCount {
                total: 2,
                implemented: 1,
                generated: 1,
            }
        );
        assert_eq!(
            texts[2].1,
            TextCount {
                total: 1,
                implemented: 1,
                generated: 0,
            }
        );
    }

    #[test]
    fn include_limits_the_cards() {
        let db = db(vec![pokemon(1, &["A"], &[]), pokemon(2, &["B"], &[])]);
        let coverage = db.coverage(|c| c.id().0 == 2);
        assert_eq!(coverage.cards, 1);
        assert_eq!(coverage.missing.len(), 1);
        assert_eq!(coverage.missing[0].text, "B");
    }

    #[test]
    fn times_attack_without_text_is_missing_but_not_a_text() {
        let mut p = basic(1, "ポケモン1", 100);
        p.attacks.push(attack_data(
            Some((30, Some(ptcg_engine::DamageMark::Times))),
            "",
        ));
        let coverage = db(vec![CardData::Pokemon(p)]).coverage(|_| true);
        assert_eq!(coverage.supported_cards, 0);
        assert_eq!(coverage.missing.len(), 1);
        assert_eq!(coverage.missing[0].text, "");
        assert_eq!(coverage.texts[0].1, TextCount::default());
    }

    #[test]
    fn replacement_forms_are_counted_across_kinds() {
        let db = db(vec![
            pokemon(
                1,
                &["きぜつせず、残る。"],
                &["トラッシュせず、手札にもどす。"],
            ),
            pokemon(2, &["きぜつせず、残る。"], &[]),
            trainer(3, TrainerKind::Tool, "かわりに、トラッシュせず置く。"),
        ]);
        let replacements = db.coverage(|_| true).replacements;
        let counts: Vec<_> = replacements.iter().map(|(f, t)| (*f, t.len())).collect();
        assert_eq!(
            counts,
            [
                (ReplacementForm::Instead, 1),
                (ReplacementForm::NotKnockedOut, 1),
                (ReplacementForm::NotDiscarded, 2),
            ]
        );
    }
}
