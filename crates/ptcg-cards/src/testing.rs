//! テストの道具：効果文の登録のテスト（`#[effect_test]`）の確かめと、架空のカード
//! （docs/design-cards.md 6 章）。
//!
//! 登録（[`crate::generated`]）は、効果文ごとではなく句の型ごとのテスト（`tools/assemble`）で確かめる
//! （10.4）。ただし、効果文の全体の型は 1 つの文のために書くので、型ごとに対戦のテストが 1 つ以上要る。
//! 無ければ、ここのテストが失敗する。
//! テストの一覧は、このクレートのソースの `#[effect_test("…")]` の行から読む。

use std::path::Path;
use std::sync::Arc;

use ptcg_engine::{
    CardId, CardTags, Damage, DamageMark, EnergyType, Hp, PrizeCount, RetreatCost, Stage,
    TrainerKind,
};

use crate::data::{
    BasicEnergy, CardData, CardDataFile, FORMAT_VERSION, Pokemon, PokemonAbility, PokemonAttack,
    Regulation, Trainer,
};
use crate::db::CardDb;
use crate::generated::generated_wholes;
use crate::registry::{Registry, TextKind, normalize};

/// `#[effect_test]` の効果文が、1 つ以上の登録にあいまいでなく当てはまること。
pub(crate) fn assert_registered(text: &str) {
    let registry = Registry::builtin().unwrap();
    let tested = tested_keys(&registry, text);
    assert!(!tested.is_empty(), "{}", unregistered(text));
}

/// `text` のテストが確かめる登録。
fn tested_keys(registry: &Registry, text: &str) -> Vec<(TextKind, &'static str)> {
    registry.resolve_any(&normalize(text)).unwrap_or_default()
}

/// ソースの `#[effect_test("…")]` の効果文。
fn effect_test_texts() -> Vec<String> {
    let mut texts = Vec::new();
    collect_effect_tests(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut texts,
    );
    texts
}

fn collect_effect_tests(dir: &Path, texts: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_effect_tests(&path, texts);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = std::fs::read_to_string(&path).unwrap();
            texts.extend(attribute_texts(&source).unwrap_or_else(|line| {
                panic!(
                    "{} の {line} 行目の #[effect_test] を読めない",
                    path.display()
                )
            }));
        }
    }
}

/// 行の頭にある `#[effect_test("…")]` の文字列。読めなければ、その行の番号（1 から）。
fn attribute_texts(source: &str) -> Result<Vec<String>, usize> {
    const OPEN: &str = "#[effect_test(";
    let mut texts = Vec::new();
    let mut offset = 0;
    for (number, line) in source.split_inclusive('\n').enumerate() {
        let start = offset;
        offset += line.len();
        let Some(at) = line.find(OPEN).filter(|&at| line[..at].trim().is_empty()) else {
            continue;
        };
        let rest = &source[start + at + OPEN.len()..];
        texts.push(string_literal(rest.trim_start()).ok_or(number + 1)?);
    }
    Ok(texts)
}

/// `rest` の先頭の文字列リテラルの中身。`\` での改行と、`\"`、`\\`、`\n` だけを読む。
fn string_literal(rest: &str) -> Option<String> {
    let mut chars = rest.strip_prefix('"')?.chars().peekable();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(text),
            '\\' => match chars.next()? {
                '\n' => while chars.next_if(|c| c.is_whitespace()).is_some() {},
                'n' => text.push('\n'),
                escaped @ ('"' | '\\') => text.push(escaped),
                _ => return None,
            },
            _ => text.push(c),
        }
    }
    None
}

/// 炎のたねポケモン。弱点・抵抗力は無く、にげるは 1、サイドは 1 枚。
pub(crate) fn basic(id: u32, name: &str, hp: u16) -> Pokemon {
    Pokemon {
        id: CardId(id),
        name: name.to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: vec![Regulation::Standard],
        stage: Stage::Basic,
        hp: Hp(hp),
        pokemon_type: EnergyType::Fire,
        second_type: None,
        weakness: None,
        resistance: None,
        retreat: RetreatCost(1),
        ancient_trait: None,
        abilities: Vec::new(),
        attacks: Vec::new(),
        evolves_from: None,
        prizes: PrizeCount(1),
        union_parts: Vec::new(),
        tags: CardTags::default(),
    }
}

/// エネルギーの要らないワザ。
pub(crate) fn attack(damage: Option<(u16, Option<DamageMark>)>, text: &str) -> PokemonAttack {
    PokemonAttack {
        name: "ワザ".to_owned(),
        cost: Vec::new(),
        extra_cost: false,
        damage: damage.map(|(base, mark)| Damage { base, mark }),
        text: text.to_owned(),
    }
}

/// 特性。
pub(crate) fn ability(text: &str) -> PokemonAbility {
    PokemonAbility {
        name: "とくせい".to_owned(),
        text: text.to_owned(),
    }
}

/// 基本炎エネルギー。
pub(crate) fn energy(id: u32) -> CardData {
    CardData::BasicEnergy(BasicEnergy {
        id: CardId(id),
        name: "基本炎エネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: vec![Regulation::Standard],
        energy_type: EnergyType::Fire,
    })
}

/// トレーナーズ。
pub(crate) fn trainer(id: u32, kind: TrainerKind, text: &str) -> CardData {
    CardData::Trainer(Trainer {
        id: CardId(id),
        name: format!("トレーナーズ{id}"),
        expansion: "SV1S".to_owned(),
        regulations: vec![Regulation::Standard],
        trainer_kind: kind,
        tags: CardTags::default(),
        text: text.to_owned(),
        fossil: None,
        abilities: Vec::new(),
        attacks: Vec::new(),
        stadium_partner: None,
    })
}

/// 2 枚を組み合わせて出すスタジアムの、`ids` の 2 枚。
pub(crate) fn paired_stadium(ids: [u32; 2], text: &str) -> [CardData; 2] {
    let [left, right] = ids;
    [(left, right), (right, left)].map(|(id, partner)| {
        let mut half = trainer(id, TrainerKind::Stadium, text);
        if let CardData::Trainer(t) = &mut half {
            t.name = format!("トレーナーズ{left}");
            t.stadium_partner = Some(CardId(partner));
        }
        half
    })
}

/// 効果を試さないカードの効果文。登録は無い。
pub(crate) const NOT_TESTED: &str = "（試さない効果文）";

/// `cards` に、このクレートの登録を当てたデータベース。登録の無い効果文があれば失敗する
/// （[`NOT_TESTED`] のほか）。未対応の効果は何もしないので、気づかずに何も確かめないテストになるため。
pub(crate) fn db(cards: Vec<CardData>) -> Arc<CardDb> {
    let db = CardDb::new(CardDataFile {
        v: FORMAT_VERSION,
        cards,
    })
    .unwrap();
    for card in db.cards() {
        for slot in db.missing_effects(card.id()).unwrap() {
            let text = card.effect_text(*slot).unwrap();
            let expected = text.is_empty() || text == NOT_TESTED;
            assert!(expected, "{}", unregistered(text));
        }
    }
    Arc::new(db)
}

/// 登録の無い効果文のテストを直す手がかり。
fn unregistered(text: &str) -> String {
    format!(
        "効果文 {text:?} に当てはまる登録が無いか、あいまい。登録は基本データにある文だけなので、\
         架空のカードにも、基本データにある数やタイプの文を使う"
    )
}

/// `#[effect_test]` のある登録。
fn all_tested_keys(registry: &Registry) -> Vec<(TextKind, &'static str)> {
    effect_test_texts()
        .iter()
        .flat_map(|text| tested_keys(registry, text))
        .collect()
}

/// `wholes` のうち、どの登録にもテストの無い、効果文の全体の型。
fn untested_wholes<'a>(
    wholes: &[(TextKind, &'a str, &[&str])],
    tested: &[(TextKind, &str)],
) -> Vec<&'a str> {
    wholes
        .iter()
        .filter(|(kind, _, keys)| !keys.iter().any(|key| tested.contains(&(*kind, *key))))
        .map(|(_, whole, _)| *whole)
        .collect()
}

#[test]
fn every_whole_text_type_has_an_effect_test() {
    let tested = all_tested_keys(&Registry::builtin().unwrap());
    let untested = untested_wholes(generated_wholes(), &tested);
    assert!(
        untested.is_empty(),
        "#[effect_test] の無い、効果文の全体の型がある: {untested:?}"
    );
}

#[test]
fn a_whole_text_type_needs_a_test_of_one_of_its_texts() {
    const TABLE: &[(TextKind, &str, &[&str])] = &[
        (TextKind::Attack, "{n}回。", &["1回。", "2回。"]),
        (TextKind::Ability, "{n}枚。", &["1枚。"]),
    ];
    let tested = [(TextKind::Attack, "2回。"), (TextKind::Attack, "1枚。")];
    assert_eq!(untested_wholes(TABLE, &tested), ["{n}枚。"]);
}

#[test]
fn effect_test_attributes_are_read_from_source() {
    let source = "    #[effect_test(\"A\\\n     B\\\"C\")]\n// #[effect_test(\"コメント\")]\n#[effect_test(\"D\")]\n";
    assert_eq!(
        attribute_texts(source),
        Ok(vec!["AB\"C".to_owned(), "D".to_owned()])
    );
    // rustfmt が長い効果文を次の行に送った形
    assert_eq!(
        attribute_texts("#[effect_test(\n    \"E\"\n)]"),
        Ok(vec!["E".to_owned()])
    );
    assert_eq!(attribute_texts("#[effect_test(r\"A\")]"), Err(1));
    assert_eq!(attribute_texts("\n#[effect_test(\"A\\u{3042}\")]"), Err(2));
    assert!(effect_test_texts().len() >= 7);
}
