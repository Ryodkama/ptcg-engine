//! 組み立てられる割合を基本データで数える。句の型を足すときの手がかりにする。
//!
//! ワザ、特性、トレーナーズ、特殊エネルギーを分けて、件数と異なる文の数で数え、組み立てられなかった文を、当てはまらなかった句の
//! 多い順に並べる。

use std::collections::BTreeMap;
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
    /// 特殊エネルギー
    SpecialEnergy,
}

impl Kind {
    const ALL: [Kind; 4] = [
        Kind::Attack,
        Kind::Ability,
        Kind::Trainer,
        Kind::SpecialEnergy,
    ];

    fn title(self) -> &'static str {
        match self {
            Kind::Attack => "効果文のあるワザ",
            Kind::Ability => "特性",
            Kind::Trainer => "トレーナーズ",
            Kind::SpecialEnergy => "特殊エネルギー",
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
}

/// 1 つの種類の数え。
#[derive(Debug, Default)]
struct Tally {
    texts: BTreeMap<String, TextStat>,
    missing: BTreeMap<String, usize>,
    reasons: BTreeMap<&'static str, usize>,
    phrases: BTreeMap<String, usize>,
    others: BTreeMap<String, String>,
}

/// 効果文 1 つを組み立てた結果。
struct Case<'a> {
    text: &'a str,
    result: Result<Vec<Step>, Rejection>,
}

impl Tally {
    fn add(&mut self, case: Case<'_>) {
        let stat = self.texts.entry(case.text.to_owned()).or_default();
        stat.cases += 1;
        stat.assembled += usize::from(case.result.is_ok());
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

pub(crate) fn run(args: &CoverageArgs, db: &CardDb, assembler: &Assembler) -> Result<()> {
    let kinds = args.kind.map_or(Kind::ALL.to_vec(), |kind| vec![kind]);
    for kind in kinds {
        let tally = match kind {
            Kind::Attack => attacks(db, assembler),
            Kind::Ability | Kind::Trainer | Kind::SpecialEnergy => usages(kind, db, assembler),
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
            result: result.map(|(steps, _)| steps),
        });
    }
    tally
}

/// 特性、トレーナーズ、特殊エネルギーのどれか。
fn usages(kind: Kind, db: &CardDb, assembler: &Assembler) -> Tally {
    let usages = UsageCases::new(db);
    let mut tally = Tally::default();
    let of_kind = |case: &&UsageCase| match case.holder {
        UsageHolder::Ability { .. } => kind == Kind::Ability,
        UsageHolder::Trainer(_) => kind == Kind::Trainer,
        UsageHolder::SpecialEnergy { .. } => kind == Kind::SpecialEnergy,
    };
    for case in usages.cases.iter().filter(of_kind) {
        let result = usages.assemble(assembler, case);
        tally.add(Case {
            text: &case.text,
            result: result.map(|(steps, _)| steps),
        });
    }
    tally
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
    } = tally;
    let cases: usize = texts.values().map(|s| s.cases).sum();
    let assembled: usize = texts.values().map(|s| s.assembled).sum();
    // 異なる文は、その文を持つもののすべてで組み立てられたときに数える
    let texts_assembled = texts.values().filter(|s| s.assembled == s.cases).count();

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
