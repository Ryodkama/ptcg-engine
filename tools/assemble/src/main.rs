//! ワザの効果文のうち、句の型とつなぎの規則で組み立てられるものを、基本データで数える
//! （docs/design-cards.md 10 章）。
//!
//! 効果文のあるワザを件数と異なる文の数で数え、組み立てられなかった文を、当てはまらなかった句の
//! 多い順に並べる。句の型を足すときの手がかりにする。

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use anyhow::{Context, Result};
use assemble::{Assembler, CardContext, Rejection, Rule};
use clap::Parser;
use ptcg_cards::parts::normalize;
use ptcg_cards::{CardData, CardDb, EffectSlot, EffectSource};
use ptcg_engine::{AttackIndex, CardId};

/// ワザの効果文を組み立てられる割合を数える。
#[derive(Parser)]
struct Cli {
    /// 基本データ（tools/carddata が書く）。
    #[arg(long, default_value = "data/cards.json")]
    cards: PathBuf,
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

fn main() -> Result<()> {
    let cli = Cli::parse();
    let json = fs::read_to_string(&cli.cards)
        .with_context(|| format!("{} を読めない", cli.cards.display()))?;
    let db = CardDb::from_json(&json).context("基本データを読めない")?;
    let assembler = Assembler::new()?;
    let names = names(db.cards());
    let card_of = |name: &str| names.get(name).copied().flatten();

    let mut texts: BTreeMap<String, TextStat> = BTreeMap::new();
    let mut missing: BTreeMap<String, usize> = BTreeMap::new();
    let mut reasons: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut phrases: BTreeMap<String, usize> = BTreeMap::new();
    let mut others: BTreeMap<String, String> = BTreeMap::new();
    for card in db.cards() {
        let CardData::Pokemon(pokemon) = card else {
            continue;
        };
        let attacks: Vec<String> = pokemon.attacks.iter().map(|a| a.name.clone()).collect();
        let context = CardContext {
            card_of: &card_of,
            attacks: &attacks,
        };
        for (i, attack) in pokemon.attacks.iter().enumerate() {
            let text = normalize(&attack.text);
            if text.is_empty() {
                continue;
            }
            let stat = texts.entry(text.clone()).or_default();
            stat.attacks += 1;
            let is_registered = registered(&db, pokemon.id, i);
            if is_registered {
                stat.registered += 1;
            }
            let result = assembler
                .attack(&text, context)
                .and_then(|a| Ok((a.steps.clone(), a.into_def(attack.damage)?)));
            if result.is_ok() || is_registered {
                stat.either += 1;
            }
            match result {
                Ok((steps, _)) => {
                    stat.assembled += 1;
                    for step in steps {
                        if let Some(phrase) = step.phrase {
                            *phrases.entry(phrase.key.to_owned()).or_default() += 1;
                        }
                        for rule in step.rules {
                            *phrases.entry(rule_name(&rule)).or_default() += 1;
                        }
                    }
                }
                Err(rejection) => {
                    *reasons.entry(reason(&rejection)).or_default() += 1;
                    if let Rejection::NoPhrase(clause) = &rejection {
                        *missing.entry(numbers_as_n(clause)).or_default() += 1;
                    } else {
                        others.insert(text.clone(), rejection.to_string());
                    }
                }
            }
        }
    }
    report(&cli, &texts, &missing, &reasons, &phrases)?;
    if cli.rejected {
        let mut out = io::stdout().lock();
        writeln!(out, "\n句の型が無いこと以外の理由で組み立てなかった効果文")?;
        for (text, rejection) in &others {
            writeln!(out, "  {text}\n    {rejection}")?;
        }
    }
    Ok(())
}

fn report(
    cli: &Cli,
    texts: &BTreeMap<String, TextStat>,
    missing: &BTreeMap<String, usize>,
    reasons: &BTreeMap<&'static str, usize>,
    phrases: &BTreeMap<String, usize>,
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

    let mut missing: Vec<(&String, &usize)> = missing.iter().collect();
    missing.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let shown = if cli.limit == 0 {
        missing.len()
    } else {
        cli.limit.min(missing.len())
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

/// 手で書いた登録がこのワザに当たっているか。
fn registered(db: &CardDb, card: CardId, index: usize) -> bool {
    let Ok(index) = u8::try_from(index) else {
        return false;
    };
    let slot = EffectSlot::Attack(AttackIndex(index));
    db.effect_sources(card)
        .and_then(|sources| sources.iter().find(|(s, _)| *s == slot))
        .is_some_and(|(_, source)| match source {
            EffectSource::Exact(_) | EffectSource::Template { .. } | EffectSource::Override => true,
            EffectSource::NoText | EffectSource::Missing => false,
        })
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

fn rule_name(rule: &Rule) -> String {
    match rule {
        Rule::Then => "（規則）その後、".to_owned(),
        Rule::Wish => "（規則）のぞむなら、".to_owned(),
        Rule::BeforeDamage => "（規則）ダメージを与える前に、".to_owned(),
        Rule::Coin(face) => format!("（規則）コインを1回投げ{face:?}なら、"),
        Rule::SameCoin(face) => format!("（規則）同じコインの{face:?}なら、"),
        Rule::If(phrase) => format!("（規則）{}なら、", phrase.key),
        Rule::Shuffle => "（規則）そして山札を切る。".to_owned(),
        Rule::Note(note) => format!("（規則）注記 {note}"),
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
