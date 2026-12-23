//! 組み立てられる割合を基本データで数える。句の型を足すときの手がかりにする。
//!
//! 効果文のあるワザを件数と異なる文の数で数え、組み立てられなかった文を、当てはまらなかった句の
//! 多い順に並べる。

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::Result;
use assemble::{Assembler, AttackCases, Rejection, Rule};
use ptcg_cards::CardDb;
use ptcg_engine::{AttackDef, CardCatalog};

#[derive(clap::Args)]
pub(crate) struct CoverageArgs {
    /// 基本データ（tools/carddata が書く）。
    #[arg(long, default_value = "data/cards.json")]
    pub(crate) cards: PathBuf,
    /// 組み立てられなかった句を表示する件数。0 ならすべて。
    #[arg(long, default_value_t = 30)]
    limit: usize,
    /// 句の型が無いこと以外の理由で組み立てなかった効果文も表示する。
    #[arg(long)]
    rejected: bool,
}

/// 異なる効果文 1 つの数え。
#[derive(Debug, Default)]
struct TextStat {
    /// 効果文を持つワザの数。
    attacks: usize,
    /// そのうち組み立てられた数。
    assembled: usize,
    /// そのうち手で書いた登録が当たっている数。
    registered: usize,
    /// そのうち組み立てられたか、手で書いた登録が当たっている数。
    either: usize,
}

/// 手で書いた登録 1 つの、当たっているワザで組み立てた定義との比較。
#[derive(Debug, Default)]
struct HandWritten {
    same: usize,
    different: usize,
    rejected: usize,
}

/// `db` は手で書いた登録だけを当てたもの。
pub(crate) fn run(args: &CoverageArgs, db: &CardDb, assembler: &Assembler) -> Result<()> {
    let attacks = AttackCases::new(db);
    let mut texts: BTreeMap<String, TextStat> = BTreeMap::new();
    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut phrases: BTreeMap<String, usize> = BTreeMap::new();
    let mut others: BTreeMap<String, String> = BTreeMap::new();
    let mut hand_written: BTreeMap<&'static str, HandWritten> = BTreeMap::new();
    for case in &attacks.cases {
        let stat = texts.entry(case.text.clone()).or_default();
        stat.attacks += 1;
        stat.registered += usize::from(case.hand_written.is_some());
        let result = attacks
            .assemble(assembler, case)
            .and_then(|a| Ok((a.steps.clone(), a.into_def(case.printed)?)));
        if result.is_ok() || case.hand_written.is_some() {
            stat.either += 1;
        }
        if let Some(key) = case.hand_written {
            let count = hand_written.entry(key).or_default();
            match &result {
                Ok((_, def))
                    if db.attack_def(case.card, case.index).map(numbered)
                        == Some(numbered(def)) =>
                {
                    count.same += 1;
                }
                Ok(_) => count.different += 1,
                Err(_) => count.rejected += 1,
            }
        }
        match result {
            Ok((steps, _)) => {
                stat.assembled += 1;
                for step in steps {
                    if let Some(phrase) = step.phrase {
                        *phrases.entry(phrase.key.to_owned()).or_default() += 1;
                    }
                    for rule in &step.rules {
                        *phrases.entry(rule_name(rule)).or_default() += 1;
                    }
                }
            }
            Err(rejection) => {
                *reasons.entry(reason(&rejection)).or_default() += 1;
                if let Rejection::NoPhrase(clause) = &rejection {
                    *missing.entry(numbers_as_n(clause)).or_default() += 1;
                } else {
                    others.insert(case.text.clone(), rejection.to_string());
                }
            }
        }
    }
    report(args, &texts, &missing, &reasons, &phrases, &hand_written)?;
    if args.rejected {
        let mut out = io::stdout().lock();
        writeln!(out, "\n句の型が無いこと以外の理由で組み立てなかった効果文")?;
        for (text, rejection) in &others {
            writeln!(out, "  {text}\n    {rejection}")?;
        }
    }
    Ok(())
}

/// 変数の番号を、現れた順に振り直した表記。番号だけが違う定義は同じ効果になる。
fn numbered(def: &AttackDef) -> String {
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

fn rule_name(rule: &Rule) -> String {
    format!("（規則）{}", rule.name())
}

fn report(
    args: &CoverageArgs,
    texts: &BTreeMap<String, TextStat>,
    missing: &BTreeMap<String, usize>,
    reasons: &BTreeMap<&'static str, usize>,
    phrases: &BTreeMap<String, usize>,
    hand_written: &BTreeMap<&'static str, HandWritten>,
) -> Result<()> {
    let attacks: usize = texts.values().map(|s| s.attacks).sum();
    let assembled: usize = texts.values().map(|s| s.assembled).sum();
    let either: usize = texts.values().map(|s| s.either).sum();
    // 異なる文は、その文を持つワザのすべてで組み立てられたときに数える
    let texts_assembled = texts.values().filter(|s| s.assembled == s.attacks).count();
    let texts_either = texts.values().filter(|s| s.either == s.attacks).count();

    let mut out = io::stdout().lock();
    writeln!(
        out,
        "効果文のあるワザ：{attacks} 件、異なる文 {}",
        texts.len()
    )?;
    writeln!(
        out,
        "組み立てられた：{assembled} 件（{}）、異なる文 {texts_assembled}（{}）",
        percent(assembled, attacks),
        percent(texts_assembled, texts.len()),
    )?;
    writeln!(
        out,
        "手で書いた登録と合わせて：{either} 件（{}）、異なる文 {texts_either}（{}）",
        percent(either, attacks),
        percent(texts_either, texts.len()),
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

    writeln!(
        out,
        "\n手で書いた登録と、組み立てた定義の比較（ワザの件数：同じ、違う、組み立てられない。変数の番号の違いは除く）"
    )?;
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
    Ok(())
}

fn reason(rejection: &Rejection) -> &'static str {
    match rejection {
        Rejection::Malformed => "文に分けられない",
        Rejection::NoPhrase(_) => "句の型が無い",
        Rejection::Ambiguous { .. } => "2 つ以上の句の型に当てはまる",
        Rejection::Unsupported { .. } => "値か言い回しの組み合わせを扱えない",
        Rejection::Rule { .. } => "つなぎの規則に合わない",
        Rejection::Damage(_) => "ダメージの表記と合わない",
        Rejection::PrintedDamage => "表記の無いワザだけの句に、表記がある",
        Rejection::TimesUnit { .. } => "×の数が表記と違う",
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
    use ptcg_engine::{Effect, Var};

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
