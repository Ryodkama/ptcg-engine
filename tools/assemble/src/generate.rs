//! 組み立てた効果を、`crates/ptcg-cards/src/generated/` の登録のファイルにする
//! （docs/design-cards.md 10.5）。
//!
//! 同じ基本データと句の型からは、同じ内容になる。効果文の順に並べ、日時やカードの情報は書かない。
//! 整形（rustfmt）とファイルへの書き出しはコマンドが行う。

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use ptcg_cards::parts::{EX_SUFFIXES, NAME_QUOTES, Template, name_in_data};
use ptcg_engine::CardId;

use crate::cards::{AttackCases, UsageCases, UsageDef, UsageHolder};
use crate::code::{CodeError, EX_METHODS, Uses, Writer};
use crate::describe::describe;
use crate::{Assembler, Rejection, Rule, Scope, Step};

/// 生成するファイル。最初の句の型で分ける。効果文が増えても、ほかの効果文のファイルは変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Module {
    /// 山札、手札、トラッシュ。
    Cards,
    /// ダメージ。
    Damage,
    /// ついているエネルギー。
    Energy,
    /// 入れ替えなど、場のポケモン。
    Field,
    /// 次の番の効果。
    NextTurn,
    /// 特殊状態、回復、ダメカン。
    Status,
    /// 特性。
    Abilities,
    /// トレーナーズ。
    Trainers,
    /// 特殊エネルギー。
    SpecialEnergies,
}

impl Module {
    /// すべてのファイル。登録が無くても書く。
    pub const ALL: [Module; 9] = [
        Module::Cards,
        Module::Damage,
        Module::Energy,
        Module::Field,
        Module::NextTurn,
        Module::Status,
        Module::Abilities,
        Module::Trainers,
        Module::SpecialEnergies,
    ];

    /// ファイルの名前。`crates/ptcg-cards/src/generated.rs` の `mod` と合わせる。
    #[must_use]
    pub fn file_name(self) -> &'static str {
        match self {
            Module::Cards => "cards.rs",
            Module::Damage => "damage.rs",
            Module::Energy => "energy.rs",
            Module::Field => "field.rs",
            Module::NextTurn => "next_turn.rs",
            Module::Status => "status.rs",
            Module::Abilities => "abilities.rs",
            Module::Trainers => "trainers.rs",
            Module::SpecialEnergies => "special_energy.rs",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Module::Cards => "山札、手札、トラッシュの句",
            Module::Damage => "ダメージの句",
            Module::Energy => "ついているエネルギーの句",
            Module::Field => "場のポケモンの句",
            Module::NextTurn => "次の番の効果の句",
            Module::Status => "特殊状態、回復、ダメカンの句",
            Module::Abilities => "特性",
            Module::Trainers => "トレーナーズ",
            Module::SpecialEnergies => "特殊エネルギー",
        }
    }

    /// 登録の一覧の名前と、部品の型の名前、型のあるところ。
    fn table(self) -> (&'static str, &'static str, Home) {
        match self {
            Module::Cards
            | Module::Damage
            | Module::Energy
            | Module::Field
            | Module::NextTurn
            | Module::Status => ("ATTACKS", "AttackText", Home::Registry),
            Module::Abilities => ("ABILITIES", "Ability", Home::Engine),
            Module::Trainers => ("TRAINERS", "TrainerText", Home::Registry),
            Module::SpecialEnergies => ("ENERGIES", "SpecialEnergyDef", Home::Engine),
        }
    }

    /// 鍵の空間（`ptcg_cards::TextKind`）の名前。
    fn text_kind(self) -> &'static str {
        match self {
            Module::Cards
            | Module::Damage
            | Module::Energy
            | Module::Field
            | Module::NextTurn
            | Module::Status => "Attack",
            Module::Abilities => "Ability",
            Module::Trainers => "Trainer",
            Module::SpecialEnergies => "SpecialEnergy",
        }
    }

    /// ワザの登録を入れるファイル。
    fn of_attack(steps: &[Step]) -> Self {
        let key = steps
            .iter()
            .find_map(|step| step.phrase.as_ref())
            .map_or("", |phrase| phrase.key);
        let has = |words: &[&str]| words.iter().any(|word| key.contains(word));
        let also_bonus = steps.first().is_some_and(|step| {
            let mut rules = step.rules.iter();
            rules.any(|rule| matches!(rule, Rule::AlsoBonus(_)))
        });
        if also_bonus {
            Module::Damage
        } else if key.starts_with("次の") {
            Module::NextTurn
        } else if has(&["ダメージ", "このワザは失敗"]) {
            Module::Damage
        } else if has(&["についているエネルギー", "についている{energy"]) {
            Module::Energy
        } else if has(&[
            "山札",
            "手札を",
            "手札が",
            "手札から",
            "トラッシュから",
            "{pile}",
        ]) {
            Module::Cards
        } else if has(&["{condition}", "特殊状態", "HP", "ダメカン"]) {
            Module::Status
        } else {
            Module::Field
        }
    }
}

/// 部品の型を取り込む元。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Home {
    /// `ptcg_engine`
    Engine,
    /// `crate::registry`
    Registry,
}

/// 生成した登録。
#[derive(Debug)]
pub struct Generated {
    /// ファイルの中身。整形はしていない。
    pub files: BTreeMap<Module, String>,
    /// 効果文の全体の型の一覧（[`Generated::WHOLES_FILE`]）の中身。整形はしていない。
    pub wholes: String,
    /// 登録の数。
    pub entries: usize,
    /// 組み立てられるカードがあるのに生成しなかった効果文と、理由。
    pub skipped: Vec<(String, String)>,
}

impl Generated {
    /// 効果文の全体の型の一覧のファイルの名前。型ごとのテストがあることを `ptcg-cards` が確かめるのに使う。
    pub const WHOLES_FILE: &str = "wholes.rs";
}

/// 定義が 2 か所にある効果文と、理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleDefinitions(pub BTreeMap<String, Rejection>);

impl fmt::Display for DoubleDefinitions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("定義が 2 か所にある効果文がある")?;
        for reason in self.0.values() {
            write!(f, "\n  {reason}")?;
        }
        Ok(())
    }
}

impl std::error::Error for DoubleDefinitions {}

/// 1 つの登録。鍵は [`generate`] の表が持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    module: Module,
    /// 効果文の全体の型で組み立てたなら、その鍵。
    whole: Option<&'static str>,
    /// 文ごとの、句の型と規則。
    comments: Vec<String>,
    /// 部品を作る式。
    code: String,
    uses: Uses,
}

/// 1 枚のカードの効果文を読んだ結果。
struct Read<'a> {
    text: &'a str,
    /// 登録の鍵と登録。組み立てられなければ、その理由。
    result: Result<(String, Result<Entry, String>), Rejection>,
}

/// 組み立てられる効果文の登録を作る。
///
/// 登録は効果文だけで引かれるので、同じ鍵に当てはまるすべてのカードで組み立てられ、同じコードに
/// なるときだけ作る。1 つでも違えば、読み込みのときのエラーか、誤った効果になる。
///
/// # Errors
///
/// 定義が 2 か所にある効果文があるとき。
pub fn generate(
    attacks: &AttackCases,
    usages: &UsageCases,
    assembler: &Assembler,
) -> Result<Generated, DoubleDefinitions> {
    let attacks = attacks.cases.iter().map(|case| Read {
        text: &case.text,
        result: attacks.assemble(assembler, case).and_then(|assembly| {
            assembly.clone().into_def(case.printed)?;
            let module = Module::of_attack(&assembly.steps);
            let card_of = |name: &str| attacks.card(name);
            Ok(read(module, &assembly.steps, card_of, &case.attacks, |w| {
                w.attack_text(assembly.parts())
            }))
        }),
    });
    let usage = |kind: Module| {
        usages.cases.iter().filter_map(move |case| {
            let attacks: &[String] = match (&case.holder, kind) {
                (UsageHolder::Ability { attacks, .. }, Module::Abilities) => attacks,
                (UsageHolder::Trainer(_), Module::Trainers)
                | (UsageHolder::SpecialEnergy { .. }, Module::SpecialEnergies) => &[],
                (
                    UsageHolder::Ability { .. }
                    | UsageHolder::Trainer(_)
                    | UsageHolder::SpecialEnergy { .. },
                    _,
                ) => return None,
            };
            let assembled = usages.assemble(assembler, case).map(|(steps, def)| {
                let card_of = |name: &str| usages.card(name);
                read(kind, &steps, card_of, attacks, |w| match &def {
                    UsageDef::Ability(ability) => w.ability(ability),
                    UsageDef::Trainer(text) => w.trainer(text),
                    UsageDef::SpecialEnergy(def) => w.special_energy(def),
                })
            });
            Some(Read {
                text: &case.text,
                result: assembled,
            })
        })
    };
    // 鍵の空間ごとに分けてまとめる
    let mut twice = BTreeMap::new();
    let entries = [
        merge(attacks, &mut twice),
        merge(usage(Module::Abilities), &mut twice),
        merge(usage(Module::Trainers), &mut twice),
        merge(usage(Module::SpecialEnergies), &mut twice),
    ];
    if !twice.is_empty() {
        return Err(DoubleDefinitions(twice));
    }

    let mut skipped = Vec::new();
    let mut by_module: BTreeMap<Module, Vec<(String, Entry)>> = BTreeMap::new();
    let mut count = 0_usize;
    for (key, entry) in entries.into_iter().flatten() {
        match entry {
            Ok(entry) => {
                count = count.saturating_add(1);
                by_module
                    .entry(entry.module)
                    .or_default()
                    .push((key, entry));
            }
            Err(reason) => skipped.push((key, reason)),
        }
    }
    let wholes = wholes_file(&by_module);
    let files = Module::ALL
        .into_iter()
        .map(|module| {
            let entries = by_module.remove(&module).unwrap_or_default();
            (module, file(module, &entries))
        })
        .collect();
    Ok(Generated {
        files,
        wholes,
        entries: count,
        skipped,
    })
}

/// 同じ鍵の登録を 1 つにまとめる。定義が 2 か所にある効果文は `twice` に入れる。
fn merge<'a>(
    reads: impl Iterator<Item = Read<'a>>,
    twice: &mut BTreeMap<String, Rejection>,
) -> BTreeMap<String, Result<Entry, String>> {
    let mut entries: BTreeMap<String, Result<Entry, String>> = BTreeMap::new();
    let mut rejected: BTreeMap<&str, String> = BTreeMap::new();
    for Read { text, result } in reads {
        let (key, entry) = match result {
            Ok(read) => read,
            Err(rejection) => {
                if rejection.is_double_definition() {
                    twice.insert(text.to_owned(), rejection);
                    continue;
                }
                rejected.insert(text, rejection.to_string());
                continue;
            }
        };
        entries
            .entry(key)
            .and_modify(|seen| {
                if seen.is_ok() && *seen != entry {
                    *seen = Err("カードによって違うコードになる".to_owned());
                }
            })
            .or_insert(entry);
    }
    for (key, entry) in &mut entries {
        if let Some((_, reason)) = rejected.iter().find(|(text, _)| covers(key, text)) {
            *entry = Err(format!("組み立てられないカードがある（{reason}）"));
        }
    }
    // 「」がカードの名前の効果文と、種類の言葉の効果文が、名前を除いて同じことがある
    let texts: Vec<String> = entries.keys().cloned().collect();
    for (key, entry) in &mut entries {
        let other = texts.iter().find(|text| *text != key && covers(key, text));
        if let Some(text) = other.filter(|_| entry.is_ok()) {
            *entry = Err(format!("ほかの登録の効果文にも当てはまる（{text}）"));
        }
    }
    entries
}

/// 登録の鍵と、鍵の `{card_name}` に当たる名前。名前のほかは効果文のまま。同じ名前が 2 回以上出る効果文では、
/// どれもカードの名前のときだけ決まる。
fn key(steps: &[Step]) -> Result<(String, Vec<String>), String> {
    let mut key = String::new();
    let mut names = Vec::new();
    for step in steps {
        let mut text = step.text.clone();
        for name in step.card_names() {
            let quoted =
                NAME_QUOTES.map(|(open, close)| (open, format!("{open}{name}{close}"), close));
            let places: usize = (quoted.iter())
                .map(|(_, quoted, _)| step.text.matches(quoted).count())
                .sum();
            let named = step.card_names().filter(|other| *other == name).count();
            if places != named {
                return Err(format!("「{name}」の位置が決まらない"));
            }
            for (open, quoted, close) in &quoted {
                if let Some(at) = text.find(quoted) {
                    let key = format!("{open}{{card_name}}{close}");
                    text.replace_range(at..at + quoted.len(), &key);
                    break;
                }
            }
            names.push(name.to_owned());
        }
        key.push_str(&text);
    }
    Ok((key, names))
}

/// 登録の鍵 `key` が効果文 `text` に当てはまるか。
fn covers(key: &str, text: &str) -> bool {
    match Template::parse(key) {
        Ok(Some(template)) => template.matches(text).is_some(),
        Ok(None) => key == text,
        Err(_) => false,
    }
}

/// 読み方 `steps` から、登録の鍵と登録を作る。`card_of` は名前を持つカードを引き、`write` は部品を
/// 作る式を書く。
fn read(
    module: Module,
    steps: &[Step],
    card_of: impl Fn(&str) -> Option<CardId>,
    attacks: &[String],
    write: impl FnOnce(&mut Writer<'_>) -> Result<String, CodeError>,
) -> (String, Result<Entry, String>) {
    let (key, names) = match key(steps) {
        Ok(key) => key,
        Err(reason) => {
            let text = steps.iter().map(|step| step.text.as_str()).collect();
            return (text, Err(reason));
        }
    };
    let cards: Vec<_> = names
        .iter()
        .map(|name| card_of(name_in_data(name)))
        .collect();
    let ex_cards: Vec<_> = (names.iter())
        .map(|name| EX_SUFFIXES.map(|suffix| card_of(&format!("{name}{suffix}"))))
        .collect();
    let mut writer = Writer::new(&names, &cards, attacks).with_ex_cards(&ex_cards);
    let entry = write(&mut writer)
        .map_err(|error| error.to_string())
        .map(|code| Entry {
            module,
            whole: whole_key(steps),
            comments: steps.iter().map(|s| describe(s, &names)).collect(),
            code,
            uses: writer.into_uses(),
        });
    (key, entry)
}

/// 効果文の全体の型で組み立てたなら、その鍵。
fn whole_key(steps: &[Step]) -> Option<&'static str> {
    let mut phrases = steps.iter().filter_map(|step| step.phrase.as_ref());
    let whole = phrases.find(|phrase| phrase.scope == Scope::Whole)?;
    Some(whole.key)
}

/// 使った効果文の全体の型と、その型で組み立てた登録の鍵の一覧。
fn wholes_file(by_module: &BTreeMap<Module, Vec<(String, Entry)>>) -> String {
    let mut wholes: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for (module, entries) in by_module {
        for (key, entry) in entries {
            if let Some(whole) = entry.whole {
                wholes
                    .entry((module.text_kind(), whole))
                    .or_default()
                    .push(key);
            }
        }
    }
    let mut out = String::from(
        "//! 効果文の全体の型と、その型で組み立てた登録の鍵。型ごとにテストがあることを確かめるのに使う。\n//!\n\
         //! @generated `tools/assemble` の `generate` が書く。手で直さない。\n\n\
         use crate::registry::TextKind;\n\n\
         pub(super) const WHOLES: &[(TextKind, &str, &[&str])] = &[\n",
    );
    for ((kind, whole), keys) in &wholes {
        let keys: Vec<String> = keys.iter().map(|key| literal(key)).collect();
        let _ = writeln!(
            out,
            "(TextKind::{kind}, {}, &[{}]),",
            literal(whole),
            keys.join(", ")
        );
    }
    out.push_str("];\n");
    out
}

fn file(module: Module, entries: &[(String, Entry)]) -> String {
    let mut uses = Uses::default();
    for (_, entry) in entries {
        uses.engine.extend(&entry.uses.engine);
        uses.registry.extend(&entry.uses.registry);
        uses.helpers.extend(&entry.uses.helpers);
    }
    let (table, ty, home) = module.table();
    match home {
        Home::Engine => uses.engine.insert(ty),
        Home::Registry => uses.registry.insert(ty),
    };
    uses.registry.insert("Entry");

    // 文字列への書き込みは失敗しない。
    let mut out = String::new();
    let _ = writeln!(
        out,
        "//! 自動で組み立てた{}。\n//!\n\
         //! @generated `tools/assemble` の `generate` が書く。手で直さない。\n",
        if table == "ATTACKS" {
            format!("ワザの登録：{}から始まる効果文", module.title())
        } else {
            format!("{}の登録", module.title())
        }
    );
    for (path, names) in [
        ("ptcg_engine", &uses.engine),
        ("super", &uses.helpers),
        ("crate::registry", &uses.registry),
    ] {
        if !names.is_empty() {
            let names: Vec<&str> = names.iter().copied().collect();
            let _ = writeln!(out, "use {path}::{{{}}};", names.join(", "));
        }
        if path == "ptcg_engine" {
            out.push('\n');
        }
    }
    let _ = writeln!(out, "\npub(super) const {table}: &[Entry<{ty}>] = &[");
    for (key, entry) in entries {
        for comment in &entry.comments {
            let _ = writeln!(out, "// {comment}");
        }
        let by_name = ["attack", "card", "card_name"]
            .into_iter()
            .chain(EX_METHODS);
        let params = if by_name
            .map(|method| format!("p.{method}("))
            .any(|call| entry.code.contains(&call))
        {
            "p"
        } else {
            "_"
        };
        let _ = writeln!(
            out,
            "Entry {{ key: {}, build: |{params}| Ok({}) }},",
            literal(key),
            entry.code
        );
    }
    out.push_str("];\n");
    out
}

/// 1 行の文字数の上限。全角で、字下げと合わせて rustfmt の 100 桁に収まる数。
const LINE_CHARS: usize = 36;

/// 2 行目からの字下げ。1 行目の文字にそろえる。文字列の中なので rustfmt は変えない。
const KEY_INDENT: &str = "              ";

/// 効果文の文字列リテラル。長い文は、句読点のあとで `\` で改行する。はみ出す行があると、rustfmt は
/// その登録全体を整形しない。
fn literal(text: &str) -> String {
    let mut lines = Vec::new();
    let mut rest: Vec<char> = text.chars().collect();
    while rest.len() > LINE_CHARS {
        let line = rest.get(..LINE_CHARS).unwrap_or_default();
        let end = ['。', '、']
            .iter()
            .find_map(|mark| line.iter().rposition(|c| c == mark))
            .map_or(LINE_CHARS, |at| at.saturating_add(1));
        let tail = rest.split_off(end);
        lines.push(rest);
        rest = tail;
    }
    lines.push(rest);
    let lines: Vec<String> = lines
        .iter()
        .map(|line| {
            let line: String = line.iter().collect();
            line.replace('\\', "\\\\").replace('"', "\\\"")
        })
        .collect();
    format!("\"{}\"", lines.join(&format!("\\\n{KEY_INDENT}")))
}

#[cfg(test)]
mod tests {
    use ptcg_cards::parts::AttackText;
    use ptcg_cards::{Damage, EffectSlot};
    use ptcg_engine::{AbilityIndex, AttackIndex};

    use super::*;
    use crate::cards::{AttackCase, UsageCase};
    use crate::matcher::Matcher;
    use crate::whole::Whole;

    /// ワザの名前、ダメージの表記、効果文。
    type Attack<'a> = (&'a str, Option<u16>, &'a str);

    /// カードごとのワザから生成する。
    fn generated(cards: &[&[Attack<'_>]]) -> Generated {
        try_generated(cards, &Assembler::new().unwrap()).unwrap()
    }

    fn try_generated(
        cards: &[&[Attack<'_>]],
        assembler: &Assembler,
    ) -> Result<Generated, DoubleDefinitions> {
        let cases = (1..)
            .map(CardId)
            .zip(cards)
            .flat_map(|(card, attacks)| {
                let names: Vec<String> = attacks.iter().map(|a| a.0.to_owned()).collect();
                (0..)
                    .map(AttackIndex)
                    .zip(*attacks)
                    .map(move |(index, &(_, base, text))| AttackCase {
                        card,
                        index,
                        text: text.to_owned(),
                        printed: base.map(|base| Damage { base, mark: None }),
                        attacks: names.clone(),
                    })
            })
            .filter(|case| !case.text.is_empty())
            .collect();
        let attacks = AttackCases {
            cases,
            names: BTreeMap::new(),
        };
        let usages = UsageCases {
            cases: Vec::new(),
            names: BTreeMap::new(),
        };
        generate(&attacks, &usages, assembler)
    }

    const PARALYZE: &str = "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。";
    const LOCKED: &str = "自分の山札を1枚引く。次の自分の番、このポケモンは「ジャブ」が使えない。";

    #[test]
    fn entries_have_the_text_the_phrases_and_the_parts() {
        let generated = generated(&[&[("ワザ", Some(30), PARALYZE)]]);
        assert_eq!(generated.entries, 1);
        let file = &generated.files[&Module::Status];
        assert!(
            file.contains(
                "// 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。\
                 （値 マヒ、相手のバトルポケモン）\n\
                 Entry { key: \"コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。\", \
                 build: |_| Ok(effects(Effect::seq([\
                 Effect::FlipCoins { player: PlayerSpec::You, flips: Flips::Times(n(1)), store: Var(0) }, \
                 Effect::when(Cond::heads(Var(0)), Effect::apply_condition(\
                 Target::Active(PlayerSpec::Opponent), SpecialCondition::Paralyzed))]))) },"
            ),
            "{file}"
        );
        assert!(file.contains("use super::{n};"), "{file}");
    }

    /// 全体の型でも文ごとにも読める効果文は、どちらかを消すまで生成しない。
    #[test]
    fn a_text_defined_twice_is_an_error() {
        const DRAW: &[Whole<AttackText>] = &[Whole {
            key: "自分の山札を{n}枚引く。",
            build: |_, _| Ok(AttackText::default()),
        }];
        let mut assembler = Assembler::new().unwrap();
        assembler.whole_attacks = Matcher::new(DRAW).unwrap();
        let text = "自分の山札を2枚引く。";
        let error = try_generated(
            &[&[("ワザ", Some(30), text)], &[("ワザ", Some(30), PARALYZE)]],
            &assembler,
        )
        .unwrap_err();
        assert_eq!(error.0.keys().collect::<Vec<_>>(), [text]);
        let message = error.to_string();
        assert!(
            message.contains(text) && message.contains(DRAW[0].key),
            "{message}"
        );
    }

    #[test]
    fn unassembled_texts_are_not_generated() {
        let generated = generated(&[&[("ワザ", None, "知らない文。")]]);
        assert_eq!(generated.entries, 0);
        assert!(generated.skipped.is_empty());
        assert_eq!(generated.files.len(), Module::ALL.len());
    }

    /// 数だけが違う効果文も、1 つの全体の型にまとめて書く。
    #[test]
    fn whole_texts_are_listed_with_their_keys() {
        const LOOK: &[Whole<AttackText>] = &[Whole {
            key: "知らない文を{n}回。",
            build: |_, _| Ok(ptcg_cards::parts::without_weakness()),
        }];
        let mut assembler = Assembler::new().unwrap();
        assembler.whole_attacks = Matcher::new(LOOK).unwrap();
        let attack = |text| ("ワザ", Some(30), text);
        let cards: &[&[_]] = &[&[
            attack("知らない文を2回。"),
            attack(PARALYZE),
            attack("知らない文を1回。"),
        ]];
        let generated = try_generated(cards, &assembler).unwrap();
        assert_eq!(generated.entries, 3);
        assert!(
            generated.wholes.contains(
                "&[\n(TextKind::Attack, \"知らない文を{n}回。\", \
                 &[\"知らない文を1回。\", \"知らない文を2回。\"]),\n];"
            ),
            "{}",
            generated.wholes
        );
    }

    /// ワザの並び順はカードごとに違うので、名前を型にして読み込みのときに引く。
    #[test]
    fn attack_names_become_placeholders_shared_by_cards() {
        let other = LOCKED.replace("ジャブ", "アッパー");
        let generated = generated(&[
            &[("ジャブ", Some(30), LOCKED)],
            &[("べつ", Some(10), ""), ("アッパー", Some(30), &other)],
        ]);
        assert_eq!(generated.entries, 1);
        let file = &generated.files[&Module::Cards];
        assert!(
            file.contains("このポケモンは「{card_name}」が使えない。\""),
            "{file}"
        );
        assert!(file.contains("build: |p| "), "{file}");
        assert!(file.contains("CannotUseAttack(p.attack(0)?)"), "{file}");
        assert!(
            !file.contains("ジャブ") && !file.contains("アッパー"),
            "{file}"
        );
    }

    /// 1 枚でも組み立てられなければ、その効果文の登録は読み込みを壊すか、誤った効果になる。
    #[test]
    fn a_key_is_skipped_unless_every_card_it_covers_assembles() {
        // 2 枚目は、効果文の名前のワザを持たない
        let result = generated(&[
            &[("ジャブ", Some(30), LOCKED)],
            &[("べつ", Some(30), LOCKED)],
        ]);
        assert_eq!(result.entries, 0);
        assert_eq!(result.skipped.len(), 1);
        assert!(result.skipped[0].0.contains("{card_name}"));
        // 表記の無いワザでは、弱点を計算しないダメージが無い
        let text = "このワザのダメージは弱点・抵抗力を計算しない。";
        let result = generated(&[&[("ワザ", Some(30), text)], &[("ワザ", None, text)]]);
        assert_eq!(result.entries, 0);
        assert_eq!(result.skipped[0].0, text);
    }

    /// 特性の名前と効果文から生成する。「カラミンゴ」「ルナトーン」「ルナトーンex」のカードがある。
    fn generated_abilities(abilities: &[(&str, &str)]) -> Generated {
        let cases = (1..)
            .map(CardId)
            .zip(abilities)
            .map(|(card, &(name, text))| UsageCase {
                card,
                slot: EffectSlot::Ability(AbilityIndex(0)),
                text: text.to_owned(),
                holder: UsageHolder::Ability {
                    name: name.to_owned(),
                    attacks: Vec::new(),
                },
            })
            .collect();
        let names = [("カラミンゴ", 70), ("ルナトーン", 71), ("ルナトーンex", 72)];
        let usages = UsageCases {
            cases,
            names: names
                .map(|(name, id)| (name.to_owned(), Some(CardId(id))))
                .into(),
        };
        let attacks = AttackCases {
            cases: Vec::new(),
            names: BTreeMap::new(),
        };
        generate(&attacks, &usages, &Assembler::new().unwrap()).unwrap()
    }

    const TAKE: &str = "自分の番に1回使える。自分のトラッシュから「カラミンゴ」を2枚まで選び、相手に見せて、手札に加える。";

    /// カードの名前も ID も書かず、読み込みのときに名前から引く。
    #[test]
    fn card_names_become_placeholders() {
        let other = TAKE.replace("カラミンゴ", "ルナトーン");
        let generated = generated_abilities(&[("A", TAKE), ("B", &other)]);
        assert_eq!(generated.entries, 1);
        let file = &generated.files[&Module::Abilities];
        assert!(file.contains("「{card_name}」を2枚まで選び"), "{file}");
        assert!(file.contains("CardFilter::SameName(p.card(0)?)"), "{file}");
        assert!(file.contains("build: |p| "), "{file}");
        assert!(
            !file.contains("カラミンゴ") && !file.contains("ルナトーン"),
            "{file}"
        );
    }

    /// 「（『ポケモンex』をふくむ）」の 2 つの名前も、読み込みのときに引く。「ポケモンex」が無ければ、同じカードを並べる。
    #[test]
    fn a_name_can_include_its_ex() {
        let text = |name| {
            format!(
                "このポケモンがいるかぎり、自分のバトル場の「{name}（『ポケモンex』をふくむ）」が、\
                 相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。"
            )
        };
        let generated = generated_abilities(&[("A", &text("ルナトーン"))]);
        let file = &generated.files[&Module::Abilities];
        assert!(
            file.contains("「{card_name}（『ポケモンex』をふくむ）」が"),
            "{file}"
        );
        assert!(file.contains("[p.card(0)?, p.ex_card(0)?]"), "{file}");
        let generated = generated_abilities(&[("A", &text("カラミンゴ"))]);
        let file = &generated.files[&Module::Abilities];
        assert!(file.contains("[p.card(0)?, p.card(0)?]"), "{file}");
    }

    /// 型が当てはまる効果文の「」がカードの名前でなければ、登録があると読み込みのエラーになる。
    #[test]
    fn a_named_key_is_skipped_when_it_covers_a_group_of_cards() {
        let group = TAKE.replace("カラミンゴ", "ためす種類");
        let generated = generated_abilities(&[("A", TAKE), ("B", &group)]);
        assert_eq!(generated.entries, 0);
        assert!(generated.skipped[0].0.contains("{card_name}"));
    }

    /// 種類の言葉の効果文を別の登録にするので、名前の型と両方が当てはまると、読み込みのエラーになる。
    #[test]
    fn a_named_key_is_skipped_when_it_covers_another_registration() {
        let group = TAKE.replace("カラミンゴ", "ポケモンex");
        let generated = generated_abilities(&[("A", TAKE), ("B", &group)]);
        assert_eq!(generated.entries, 1);
        let file = &generated.files[&Module::Abilities];
        assert!(
            file.contains("「ポケモンex」") && !file.contains("{card_name}"),
            "{file}"
        );
        assert!(generated.skipped[0].0.contains("{card_name}"));
    }

    /// 「別の「●●」を使った番は」は、特性の名前だけが違う文を 1 つの登録にする。
    #[test]
    fn ability_names_become_placeholders() {
        let text = |name: &str| {
            format!(
                "自分の番に1回使える。自分の山札を2枚引く。この特性は別の「{name}」を使った番は使えない。"
            )
        };
        let generated = generated_abilities(&[("A", &text("A")), ("B", &text("B"))]);
        assert_eq!(generated.entries, 1);
        let file = &generated.files[&Module::Abilities];
        assert!(file.contains("別の「{card_name}」を使った番は"), "{file}");
        assert!(file.contains("AbilityLimit::OncePerTurnByName"), "{file}");
        assert!(file.contains("build: |_| "), "{file}");
    }

    #[test]
    fn output_does_not_depend_on_the_order_of_cards() {
        let (a, b): (&[_], &[_]) = (
            &[("ワザ", Some(30), PARALYZE)],
            &[("ジャブ", Some(30), LOCKED)],
        );
        assert_eq!(generated(&[a, b]).files, generated(&[b, a, b]).files);
    }

    #[test]
    fn long_keys_are_broken_after_punctuation() {
        assert_eq!(literal("短い。"), "\"短い。\"");
        let head = format!("{}。", "あ".repeat(20));
        let tail = "い".repeat(40);
        assert_eq!(
            literal(&format!("{head}{tail}")),
            format!(
                "\"{head}\\\n{KEY_INDENT}{}\\\n{KEY_INDENT}{}\"",
                "い".repeat(36),
                "い".repeat(4)
            )
        );
        assert_eq!(literal("\"\\"), r#""\"\\""#);
    }
}
