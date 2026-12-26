//! 山札からベンチに出す、1 枚ずつつける、のぞんで追加するダメージなどの、句の型とつなぎの規則のテスト（#218）。

use std::collections::BTreeSet;

use ptcg_cards::parts::{generated_abilities, generated_trainers};

use super::usage::{ability_steps, trainer_steps};
use super::*;
use crate::phrase::{cards, field};

/// 登録の鍵を、ワザの効果文にする。
fn attack_text(key: &str) -> String {
    normalize(&key.replace("{card_name}", ATTACKS[1]))
}

/// 読み方で使った、句の型と規則の型の鍵。
fn keys(steps: &[Step]) -> impl Iterator<Item = &'static str> {
    steps.iter().flat_map(|step| {
        let rules = step.rules.iter().filter_map(|rule| {
            if let Rule::If(phrase) | Rule::Lead(phrase) | Rule::Frame(phrase) = rule {
                Some(phrase.key)
            } else {
                None
            }
        });
        rules.chain(step.phrase.as_ref().map(|phrase| phrase.key))
    })
}

/// 生成したワザの登録が使う型。
pub(super) fn attack_phrases() -> BTreeSet<&'static str> {
    let attacks = attack_names();
    let context = CardContext {
        card_of: &|_| Some(FLAMIGO),
        attacks: &attacks,
    };
    let mut used = BTreeSet::new();
    for registered in generated_attacks() {
        let text = attack_text(registered.key());
        let assembly = assembler().attack(&text, context);
        let assembly = assembly.unwrap_or_else(|e| panic!("{text}: {e}"));
        used.extend(keys(&assembly.steps));
    }
    used
}

/// #218 で足した型は、どれも実際の効果文が使う。
#[test]
fn every_new_phrase_is_used() {
    let mut used = attack_phrases();
    for registered in generated_abilities() {
        used.extend(keys(&ability_steps(registered.key())));
    }
    for registered in generated_trainers() {
        used.extend(keys(&trainer_steps(registered.key())));
    }
    let phrases = [cards::PHRASES, cards::NAMED, field::PHRASES, field::NAMED];
    let conditions = [field::CONDITIONS, field::NAMED_CONDITIONS];
    let unused: Vec<&str> = phrases
        .iter()
        .flat_map(|table| table.iter().map(|phrase| phrase.key))
        .chain(
            conditions
                .iter()
                .flat_map(|table| table.iter().map(|c| c.key)),
        )
        .filter(|key| !used.contains(key))
        .collect();
    assert!(unused.is_empty(), "使われていない句の型：{unused:#?}");
}
