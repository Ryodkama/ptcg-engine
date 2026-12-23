//! 組み立てた効果を、`crates/ptcg-cards/src/generated/` の登録のファイルにする
//! （docs/design-cards.md 10.5）。
//!
//! 同じ基本データと句の型からは、同じ内容になる。効果文の順に並べ、日時やカードの情報は書かない。
//! 整形（rustfmt）とファイルへの書き出しはコマンドが行う。

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ptcg_cards::parts::Template;

use crate::cards::AttackCases;
use crate::code::{Uses, Writer};
use crate::describe::describe;
use crate::{Assembler, Assembly, Step};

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
}

impl Module {
    /// すべてのファイル。登録が無くても書く。
    pub const ALL: [Module; 6] = [
        Module::Cards,
        Module::Damage,
        Module::Energy,
        Module::Field,
        Module::NextTurn,
        Module::Status,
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
        }
    }

    fn of(steps: &[Step]) -> Self {
        let key = steps
            .iter()
            .find_map(|step| step.phrase.as_ref())
            .map_or("", |phrase| phrase.key);
        let has = |words: &[&str]| words.iter().any(|word| key.contains(word));
        if key.starts_with("次の") {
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

/// 生成した登録。
#[derive(Debug)]
pub struct Generated {
    /// ファイルの中身。整形はしていない。
    pub files: BTreeMap<Module, String>,
    /// 登録の数。
    pub entries: usize,
    /// 組み立てられるワザがあるのに生成しなかった効果文と、理由。
    pub skipped: Vec<(String, String)>,
}

/// 1 つの登録。鍵は [`generate`] の表が持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    module: Module,
    /// 文ごとの、句の型と規則。
    comments: Vec<String>,
    /// 部品を作る式。
    code: String,
    uses: Uses,
}

/// 手で書いた登録の無い効果文のうち、組み立てられるものの登録を作る。
///
/// 登録は効果文だけで引かれるので、同じ鍵に当てはまるすべてのワザで組み立てられ、同じコードに
/// なるときだけ作る。1 つでも違えば、読み込みのときのエラーか、誤った効果になる。
#[must_use]
pub fn generate(attacks: &AttackCases, assembler: &Assembler) -> Generated {
    let mut entries: BTreeMap<String, Result<Entry, String>> = BTreeMap::new();
    let mut rejected: BTreeMap<&str, String> = BTreeMap::new();
    for case in attacks.cases.iter().filter(|c| c.hand_written.is_none()) {
        let assembly = attacks.assemble(assembler, case).and_then(|assembly| {
            assembly.clone().into_def(case.printed)?;
            Ok(assembly)
        });
        let assembly = match assembly {
            Ok(assembly) => assembly,
            Err(rejection) => {
                rejected.insert(&case.text, rejection.to_string());
                continue;
            }
        };
        let (key, entry) = match key(&assembly.steps) {
            Ok((key, names)) => (key, entry(&assembly, &names, &case.attacks)),
            Err(reason) => (case.text.clone(), Err(reason)),
        };
        entries
            .entry(key)
            .and_modify(|seen| {
                if seen.is_ok() && *seen != entry {
                    *seen = Err("ワザによって違うコードになる".to_owned());
                }
            })
            .or_insert(entry);
    }
    for (key, entry) in &mut entries {
        if let Some((_, reason)) = rejected.iter().find(|(text, _)| covers(key, text)) {
            *entry = Err(format!("組み立てられないワザがある（{reason}）"));
        }
    }

    let mut skipped = Vec::new();
    let mut by_module: BTreeMap<Module, Vec<(String, Entry)>> = BTreeMap::new();
    let mut count = 0_usize;
    for (key, entry) in entries {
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
    let files = Module::ALL
        .into_iter()
        .map(|module| {
            let entries = by_module.remove(&module).unwrap_or_default();
            (module, file(module, &entries))
        })
        .collect();
    Generated {
        files,
        entries: count,
        skipped,
    }
}

/// 登録の鍵と、鍵の `{card_name}` に当たる名前。名前のほかは効果文のまま。
fn key(steps: &[Step]) -> Result<(String, Vec<String>), String> {
    let mut key = String::new();
    let mut names = Vec::new();
    for step in steps {
        let mut text = step.text.clone();
        for name in step.card_names() {
            let quoted = format!("「{name}」");
            if text.matches(&quoted).count() != 1 {
                return Err(format!("{quoted} の位置が決まらない"));
            }
            text = text.replace(&quoted, "「{card_name}」");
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

fn entry(assembly: &Assembly, names: &[String], attacks: &[String]) -> Result<Entry, String> {
    let mut writer = Writer::new(names, attacks);
    let code = writer
        .attack_text(assembly.parts())
        .map_err(|error| error.to_string())?;
    Ok(Entry {
        module: Module::of(&assembly.steps),
        comments: assembly.steps.iter().map(|s| describe(s, names)).collect(),
        code,
        uses: writer.into_uses(),
    })
}

fn file(module: Module, entries: &[(String, Entry)]) -> String {
    let mut uses = Uses::default();
    for (_, entry) in entries {
        uses.engine.extend(&entry.uses.engine);
        uses.registry.extend(&entry.uses.registry);
        uses.helpers.extend(&entry.uses.helpers);
    }
    uses.registry.extend(["AttackText", "Entry"]);

    // 文字列への書き込みは失敗しない。
    let mut out = String::new();
    let _ = writeln!(
        out,
        "//! 自動で組み立てたワザの登録：{}から始まる効果文。\n//!\n\
         //! @generated `tools/assemble` の `generate` が書く。手で直さない。\n",
        module.title()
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
    let _ = writeln!(out, "\npub(super) const ATTACKS: &[Entry<AttackText>] = &[");
    for (key, entry) in entries {
        for comment in &entry.comments {
            let _ = writeln!(out, "// {comment}");
        }
        let params = if entry.code.contains("p.attack(") {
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
    use ptcg_cards::Damage;
    use ptcg_engine::{AttackIndex, CardId};

    use super::*;
    use crate::cards::AttackCase;

    /// ワザの名前、ダメージの表記、効果文。
    type Attack<'a> = (&'a str, Option<u16>, &'a str);

    /// カードごとのワザから生成する。
    fn generated(cards: &[&[Attack<'_>]]) -> Generated {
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
                        hand_written: None,
                    })
            })
            .filter(|case| !case.text.is_empty())
            .collect();
        let attacks = AttackCases {
            cases,
            names: BTreeMap::new(),
        };
        generate(&attacks, &Assembler::new().unwrap())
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
                 Effect::FlipCoins { flips: Flips::Times(n(1)), store: Var(0) }, \
                 Effect::when(Cond::heads(Var(0)), Effect::apply_condition(\
                 Target::Active(PlayerSpec::Opponent), SpecialCondition::Paralyzed))]))) },"
            ),
            "{file}"
        );
        assert!(file.contains("use super::{n};"), "{file}");
    }

    #[test]
    fn unassembled_texts_are_not_generated() {
        let generated = generated(&[&[("ワザ", None, "知らない文。")]]);
        assert_eq!(generated.entries, 0);
        assert!(generated.skipped.is_empty());
        assert_eq!(generated.files.len(), Module::ALL.len());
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
