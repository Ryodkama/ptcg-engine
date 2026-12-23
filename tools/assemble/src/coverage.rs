//! 組み立てられる割合を基本データで数える。句の型を足すときの手がかりにする。
//!
//! ワザ、特性、トレーナーズを分けて、件数と異なる文の数で数え、組み立てられなかった文を、当てはまらなかった句の
//! 多い順に並べる。

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::Result;
use assemble::{
    Assembler, AttackCases, PhraseUse, Rejection, Rule, Scope, Step, UsageCase, UsageCases,
    UsageHolder,
};
use ptcg_cards::CardDb;

#[derive(clap::Args)]
pub(crate) struct CoverageArgs {
    /// 基本データ（tools/carddata が書く）。
    #[arg(long, default_value = "data/cards.json")]
    pub(crate) cards: PathBuf,
    /// 数える効果文の種類。省くとすべて。
    #[arg(long, value_enum)]
    kind: Option<Kind>,
    /// 組み立てられなかった句を表示する件数。0 ならすべて。
    #[arg(long, default_value_t = 30)]
    limit: usize,
    /// 句の型が無いこと以外の理由で組み立てなかった効果文も表示する。
    #[arg(long)]
    rejected: bool,
}

/// 数える効果文の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Kind {
    /// ワザ
    Attack,
    /// 特性
    Ability,
    /// トレーナーズ
    Trainer,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Attack, Kind::Ability, Kind::Trainer];

    fn title(self) -> &'static str {
        match self {
            Kind::Attack => "効果文のあるワザ",
            Kind::Ability => "特性",
            Kind::Trainer => "トレーナーズ",
        }
    }
}

/// 異なる効果文 1 つの数え。
#[derive(Debug, Default)]
struct TextStat {
    /// 効果文を持つワザなどの数。
    cases: usize,
    /// そのうち組み立てられた数。
    assembled: usize,
    /// そのうち組み立てられたか、手で書いた登録が当たっている数。
    either: usize,
}

/// 手で書いた登録 1 つの、当たっている効果文で組み立てた定義との比較。
#[derive(Debug, Default)]
struct HandWritten {
    same: usize,
    different: usize,
    rejected: usize,
}

/// 1 つの種類の数え。
#[derive(Debug, Default)]
struct Tally {
    texts: BTreeMap<String, TextStat>,
    missing: BTreeMap<String, usize>,
    reasons: BTreeMap<&'static str, usize>,
    phrases: BTreeMap<String, usize>,
    others: BTreeMap<String, String>,
    hand_written: BTreeMap<&'static str, HandWritten>,
}

/// 効果文 1 つを組み立てた結果。
struct Case<'a> {
    text: &'a str,
    /// 手で書いた登録の鍵。ワザには無い。
    hand_written: Option<&'static str>,
    result: Result<Vec<Step>, Rejection>,
    /// 手で書いた登録と同じ定義か。
    same: bool,
}

impl Tally {
    fn add(&mut self, case: Case<'_>) {
        let stat = self.texts.entry(case.text.to_owned()).or_default();
        stat.cases += 1;
        stat.assembled += usize::from(case.result.is_ok());
        stat.either += usize::from(case.result.is_ok() || case.hand_written.is_some());
        if let Some(key) = case.hand_written {
            let count = self.hand_written.entry(key).or_default();
            match &case.result {
                Ok(_) if case.same => count.same += 1,
                Ok(_) => count.different += 1,
                Err(_) => count.rejected += 1,
            }
        }
        match case.result {
            Ok(steps) => {
                for step in steps {
                    if let Some(phrase) = step.phrase {
                        *self.phrases.entry(phrase_name(&phrase)).or_default() += 1;
                    }
                    for rule in &step.rules {
                        *self.phrases.entry(rule_name(rule)).or_default() += 1;
                    }
                }
            }
            Err(rejection) => {
                *self.reasons.entry(reason(&rejection)).or_default() += 1;
                if let Rejection::NoPhrase(clause) = &rejection {
                    *self.missing.entry(numbers_as_n(clause)).or_default() += 1;
                } else {
                    self.others
                        .insert(case.text.to_owned(), rejection.to_string());
                }
            }
        }
    }
}

/// `db` は手で書いた登録だけを当てたもの。
pub(crate) fn run(args: &CoverageArgs, db: &CardDb, assembler: &Assembler) -> Result<()> {
    let kinds = args.kind.map_or(Kind::ALL.to_vec(), |kind| vec![kind]);
    for kind in kinds {
        let tally = match kind {
            Kind::Attack => attacks(db, assembler),
            Kind::Ability | Kind::Trainer => usages(kind, db, assembler),
        };
        report(args, kind, &tally)?;
    }
    Ok(())
}

fn attacks(db: &CardDb, assembler: &Assembler) -> Tally {
    let attacks = AttackCases::new(db);
    let mut tally = Tally::default();
    for case in &attacks.cases {
        let result = attacks
            .assemble(assembler, case)
            .and_then(|a| Ok((a.steps.clone(), a.into_def(case.printed)?)));
        tally.add(Case {
            text: &case.text,
            hand_written: None,
            result: result.map(|(steps, _)| steps),
            same: false,
        });
    }
    tally
}

/// 特性かトレーナーズ。
fn usages(kind: Kind, db: &CardDb, assembler: &Assembler) -> Tally {
    let usages = UsageCases::new(db);
    let mut tally = Tally::default();
    let of_kind = |case: &&UsageCase| match case.holder {
        UsageHolder::Ability { .. } => kind == Kind::Ability,
        UsageHolder::Trainer(_) => kind == Kind::Trainer,
    };
    for case in usages.cases.iter().filter(of_kind) {
        let result = usages.assemble(assembler, case);
        let registered = UsageCases::registered(db, case).as_ref().map(numbered);
        let same = matches!(&result, Ok((_, def)) if registered == Some(numbered(def)));
        tally.add(Case {
            text: &case.text,
            hand_written: case.hand_written,
            result: result.map(|(steps, _)| steps),
            same,
        });
    }
    tally
}

/// 変数の番号を、現れた順に振り直した表記。番号だけが違う定義は同じ効果になる。
fn numbered(def: &impl fmt::Debug) -> String {
    const OPEN: &str = "Var(";
    let debug = format!("{def:?}");
    let mut parts = debug.split(OPEN);
    let mut out = parts.next().unwrap_or_default().to_owned();
    let mut seen = Vec::new();
    for part in parts {
        let (var, rest) = part.split_once(')').unwrap_or((part, ""));
        let index = seen.iter().position(|v| *v == var).unwrap_or_else(|| {
            seen.push(var);
            seen.len() - 1
        });
        let _ = write!(out, "{OPEN}{index}){rest}");
    }
    out
}

fn phrase_name(phrase: &PhraseUse) -> String {
    match phrase.scope {
        Scope::Clause => phrase.key.to_owned(),
        Scope::Whole => format!("（全体）{}", phrase.key),
    }
}

fn rule_name(rule: &Rule) -> String {
    format!("（規則）{}", rule.name())
}

fn report(args: &CoverageArgs, kind: Kind, tally: &Tally) -> Result<()> {
    let Tally {
        texts,
        missing,
        reasons,
        phrases,
        others,
        hand_written,
    } = tally;
    let cases: usize = texts.values().map(|s| s.cases).sum();
    let assembled: usize = texts.values().map(|s| s.assembled).sum();
    let either: usize = texts.values().map(|s| s.either).sum();
    // 異なる文は、その文を持つもののすべてで組み立てられたときに数える
    let texts_assembled = texts.values().filter(|s| s.assembled == s.cases).count();
    let texts_either = texts.values().filter(|s| s.either == s.cases).count();

    let mut out = io::stdout().lock();
    writeln!(
        out,
        "{}：{cases} 件、異なる文 {}",
        kind.title(),
        texts.len()
    )?;
    writeln!(
        out,
        "組み立てられた：{assembled} 件（{}）、異なる文 {texts_assembled}（{}）",
        percent(assembled, cases),
        percent(texts_assembled, texts.len()),
    )?;
    // ワザには手で書いた登録が無い
    if !hand_written.is_empty() {
        writeln!(
            out,
            "手で書いた登録と合わせて：{either} 件（{}）、異なる文 {texts_either}（{}）",
            percent(either, cases),
            percent(texts_either, texts.len()),
        )?;
    }

    writeln!(out, "\n組み立てなかった理由（件数）")?;
    for (reason, count) in reasons {
        writeln!(out, "  {count:>6}  {reason}")?;
    }

    writeln!(out, "\n使った句の型とつなぎの規則（件数）")?;
    let mut used: Vec<(&String, &usize)> = phrases.iter().collect();
    used.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    for (key, count) in used {
        writeln!(out, "  {count:>6}  {key}")?;
    }

    if !hand_written.is_empty() {
        writeln!(
            out,
            "\n手で書いた登録と、組み立てた定義の比較（件数：同じ、違う、組み立てられない。変数の番号の違いは除く）"
        )?;
    }
    for (key, count) in hand_written {
        writeln!(
            out,
            "  {:>4} {:>4} {:>4}  {key}",
            count.same, count.different, count.rejected
        )?;
    }

    let mut missing: Vec<(&String, &usize)> = missing.iter().collect();
    missing.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let shown = if args.limit == 0 {
        missing.len()
    } else {
        args.limit.min(missing.len())
    };
    writeln!(
        out,
        "\n句の型が無い句 {} 種（件数の多い順、{shown} 種を表示。数は {{n}} にした）",
        missing.len()
    )?;
    for (clause, count) in missing.into_iter().take(shown) {
        writeln!(out, "  {count:>6}  {clause}")?;
    }
    if args.rejected {
        writeln!(out, "\n句の型が無いこと以外の理由で組み立てなかった効果文")?;
        for (text, rejection) in others {
            writeln!(out, "  {text}\n    {rejection}")?;
        }
    }
    writeln!(out)?;
    Ok(())
}

fn reason(rejection: &Rejection) -> &'static str {
    match rejection {
        Rejection::Malformed => "文に分けられない",
        Rejection::NoPhrase(_) => "句の型が無い",
        Rejection::Ambiguous { .. } => "2 つ以上の型に当てはまる",
        Rejection::ReadTwice { .. } => "2 つ以上の読み方がある",
        Rejection::DefinedTwice { .. } => "全体の型と、文ごとの組み立ての両方で読める",
        Rejection::Unsupported { .. } => "値か言い回しの組み合わせを扱えない",
        Rejection::Rule { .. } => "つなぎの規則に合わない",
        Rejection::Damage(_) => "ダメージの表記と合わない",
    }
}

/// 文の中の数を `{n}` にする。
fn numbers_as_n(text: &str) -> String {
    let mut out = String::new();
    let mut in_number = false;
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !in_number {
                out.push_str("{n}");
            }
            in_number = true;
        } else {
            out.push(c);
            in_number = false;
        }
    }
    out
}

/// 割合を小数 1 桁の百分率で。
fn percent(part: usize, total: usize) -> String {
    let per_mille = part
        .saturating_mul(1000)
        .checked_div(total)
        .unwrap_or_default();
    format!("{}.{}%", per_mille / 10, per_mille % 10)
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{AttackDef, Effect, Var};

    use super::*;

    fn moves(vars: &[u8]) -> String {
        numbered(&AttackDef {
            effects: Some(Effect::seq(vars.iter().map(|&v| Effect::Clear(Var(v))))),
            ..AttackDef::default()
        })
    }

    #[test]
    fn definitions_are_compared_without_variable_numbers() {
        assert_eq!(moves(&[5, 2, 5]), moves(&[0, 1, 0]));
        assert_ne!(moves(&[5, 2, 5]), moves(&[0, 1, 1]));
    }
}
