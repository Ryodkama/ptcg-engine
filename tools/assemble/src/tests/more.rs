//! 山札からベンチに出す、1 枚ずつつける、のぞんで追加するダメージなどの、句の型とつなぎの規則のテスト（#218）。

use std::collections::BTreeSet;

use ptcg_cards::parts::{generated_abilities, generated_trainers};

use super::usage::{ability_steps, trainer_steps};
use super::*;
use crate::phrase::{cards, field, fossils, lost_zone, sun_moon};

/// 登録の鍵を、ワザの効果文にする。名前は 2 つ目のワザの名前で、「ワザ「●●」を持つ」と「「●●」で投げるコイン」だけは
/// 一覧にあるワザの名前。
pub(super) fn attack_text(key: &str) -> String {
    let key = key.replace("ワザ「{card_name}」を持つ", "ワザ「ほっぺすりすり」を持つ");
    let key = key.replace(
        "「{card_name}」で投げるコイン",
        "「チクチクニードル」で投げるコイン",
    );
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

/// #218 と #227、#327 で足した型は、どれも実際の効果文が使う。
#[test]
fn every_new_phrase_is_used() {
    let mut used = attack_phrases();
    for registered in generated_abilities() {
        used.extend(keys(&ability_steps(registered.key())));
    }
    for registered in generated_trainers() {
        used.extend(keys(&trainer_steps(registered.key())));
    }
    let phrases = [
        cards::PHRASES,
        cards::NAMED,
        field::PHRASES,
        field::NAMED,
        fossils::PHRASES,
        fossils::NAMED,
        lost_zone::PHRASES,
        sun_moon::PHRASES,
        sun_moon::NAMED,
    ];
    let conditions = [
        field::CONDITIONS,
        field::NAMED_CONDITIONS,
        lost_zone::CONDITIONS,
        sun_moon::CONDITIONS,
    ];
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

/// 前の文が無いか、指すものが違えば読まない。
#[test]
fn words_that_point_back_need_what_they_point_to() {
    let attacks = attack_names();
    let context = CardContext {
        card_of: &|_| Some(FLAMIGO),
        attacks: &attacks,
    };
    let reads = |text: &str| assembler().attack(&normalize(text), context).is_ok();
    let paralyze = "相手のバトルポケモンをマヒにする。";
    for (read, rejected) in [
        // 「その場合、」
        (
            "のぞむなら、100ダメージ追加。その場合、次の自分の番、このポケモンはワザが使えない。"
                .to_owned(),
            "その場合、次の自分の番、このポケモンはワザが使えない。".to_owned(),
        ),
        // コインの数の条件は、投げ方に合うものだけ。
        (
            format!("コインを2回投げ、オモテの数×90ダメージ。1回でもオモテなら、{paralyze}"),
            format!("1回でもオモテなら、{paralyze}"),
        ),
        (
            format!("コインを2回投げ、オモテの数×90ダメージ。すべてウラなら、{paralyze}"),
            format!("コインを2回投げ、オモテの数×90ダメージ。最初のコインがウラなら、{paralyze}"),
        ),
        // 「回復したポケモン」
        (
            "自分のベンチポケモン1匹のHPを、すべて回復する。".to_owned(),
            "回復したポケモンについているエネルギーを、すべてトラッシュする。".to_owned(),
        ),
    ] {
        assert!(reads(&read), "{read}");
        assert!(!reads(&rejected), "{rejected}");
    }
}
