//! 対戦の再生、ランダム対戦、性能の計測、デッキの検証、カードの登録の進み具合を見るコマンド。

mod cards;
mod deck;
mod pick;
mod random;
mod sample;

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use ptcg_cards::CardDb;

use crate::deck::{DeckFile, DeckPool, Decks};
use crate::random::{Check, Settings, Summary};

/// ポケモンカードゲームのシミュレータのコマンド。
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// 選べる行動から無作為に選ぶ対戦を回し、panic と不変条件の違反が無いかを確かめる。
    ///
    /// 打ち切り（ルールの不具合）が 1 つでもあれば、失敗の終了コードで終わる。
    Random(RandomArgs),
    /// カードの登録の進み具合と、1 枚の定義を見る。
    #[command(subcommand)]
    Cards(cards::CardsCommand),
    /// デッキのファイルを扱う。
    #[command(subcommand)]
    Deck(DeckCommand),
}

#[derive(Subcommand)]
enum DeckCommand {
    /// デッキが対戦に使えるかを確かめる（60 枚、たねポケモン、同じ名前は 4 枚まで、
    /// ACE SPEC は 1 枚まで、効果を書いていないカードを含まない）。
    ///
    /// 受け付けないデッキが 1 つでもあれば、失敗の終了コードで終わる。
    Check(DeckCheckArgs),
}

#[derive(clap::Args)]
struct DeckCheckArgs {
    /// carddata が書いた基本データ。
    #[arg(long, default_value = "data/cards.json")]
    cards: PathBuf,
    /// デッキのファイル。1 行に `<枚数> <カード ID>`。`#` から行の終わりまでは読み飛ばす。
    #[arg(required = true)]
    decks: Vec<PathBuf>,
}

#[derive(clap::Args)]
struct RandomArgs {
    /// 対戦の数。
    #[arg(long, default_value_t = 1000)]
    games: u64,
    /// 全体のシード。各対戦のシードとデッキは、これと対戦の番号から決まる。
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// 最初の対戦の番号。失敗した対戦を `--start 番号 --games 1` で再現する。
    #[arg(long, default_value_t = 0)]
    start: u64,
    /// carddata が書いた基本データ（例：data/cards.json）。省くと架空のカードで回す。
    #[arg(long)]
    cards: Option<PathBuf>,
    /// デッキのファイル。繰り返して 2 つ以上を渡すと、対戦ごとにプレイヤーそれぞれのデッキを
    /// 無作為に選ぶ。省くとカードのデータベースから乱数で組む。どれか 1 つでも検証を通らなければ、
    /// 対戦を始めずに止まる。
    #[arg(long = "deck")]
    decks: Vec<PathBuf>,
    /// リリースビルドでも、`step` のたびに不変条件を確かめる（デバッグビルドでは常に確かめる）。
    #[arg(long)]
    check: bool,
    /// 1 対戦の判断の数の上限。超えたら止まらない不具合として打ち切りに数える。
    #[arg(long, default_value_t = 10_000)]
    max_decisions: u32,
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Random(args) => random(&args),
        Command::Cards(command) => {
            cards::run(&command)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Deck(DeckCommand::Check(args)) => check_decks(&args),
    }
}

fn check_decks(args: &DeckCheckArgs) -> Result<ExitCode> {
    let db = cards::load(&args.cards)?;
    let mut out = io::stdout().lock();
    // 読めないファイルがあっても、残りのデッキの結果を出す
    let mut accepted = true;
    for path in &args.decks {
        match DeckFile::read(path) {
            Ok(file) => accepted &= deck::write_checks(&mut out, &db, &[file])?,
            Err(error) => {
                accepted = false;
                writeln!(out, "{}：読めない（{error:#}）", path.display())?;
            }
        }
    }
    Ok(if accepted {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `--deck` のファイルを読んで確かめる。1 つでも受け付けなければ、理由を書いてエラーにする。
fn checked_decks(db: &CardDb, paths: &[PathBuf]) -> Result<Vec<DeckFile>> {
    let files = paths
        .iter()
        .map(|path| DeckFile::read(path))
        .collect::<Result<Vec<_>>>()?;
    let mut report = Vec::new();
    if !deck::write_checks(&mut report, db, &files)? {
        bail!(
            "検証を通らないデッキがある\n{}",
            String::from_utf8_lossy(&report).trim_end()
        );
    }
    Ok(files)
}

fn random(args: &RandomArgs) -> Result<ExitCode> {
    let db = match &args.cards {
        Some(path) => cards::load(path)?,
        None => sample::card_db().context("架空のカードの定義が壊れている")?,
    };
    for warning in db.warnings() {
        eprintln!("警告: {warning}");
    }
    let db = Arc::new(db);
    let decks = if args.decks.is_empty() {
        Decks::Random(DeckPool::new(&db)?)
    } else {
        Decks::Files(checked_decks(&db, &args.decks)?)
    };
    let settings = Settings {
        seed: args.seed,
        start: args.start,
        games: args.games,
        max_decisions: args.max_decisions,
        check: if args.check {
            Check::EveryStep
        } else {
            Check::Engine
        },
    };
    let started = Instant::now();
    let summary = random::run(&db, &decks, settings);
    let elapsed = started.elapsed();
    report(&mut io::stdout().lock(), args, &summary, elapsed)?;
    Ok(if summary.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn report(
    out: &mut impl Write,
    args: &RandomArgs,
    summary: &Summary,
    elapsed: Duration,
) -> io::Result<()> {
    let games = summary.games();
    let cards = args
        .cards
        .as_ref()
        .map_or_else(|| "架空のカード".to_owned(), |p| p.display().to_string());
    let decks = if args.decks.is_empty() {
        "乱数で組んだデッキ".to_owned()
    } else {
        let paths: Vec<String> = args.decks.iter().map(|p| p.display().to_string()).collect();
        format!("デッキ {}", paths.join(", "))
    };
    let build = if cfg!(debug_assertions) {
        "デバッグ"
    } else {
        "リリース"
    };
    let check = if args.check || cfg!(debug_assertions) {
        "あり"
    } else {
        "なし"
    };
    writeln!(
        out,
        "{games} 対戦（シード {}、{} 番から、{cards}、{decks}、{build}ビルド、不変条件の確認 {check}）",
        args.seed, args.start
    )?;
    writeln!(
        out,
        "勝ち P0 {}、P1 {}、引き分け {}、打ち切り {}",
        summary.wins[0],
        summary.wins[1],
        summary.draws,
        summary.failures.len()
    )?;
    writeln!(
        out,
        "平均の番の数 {}、平均の判断の数 {}",
        hundredths(summary.turns, games),
        hundredths(summary.decisions, games)
    )?;
    let millis = elapsed.as_millis();
    let per_second = u128::from(games)
        .saturating_mul(1000)
        .checked_div(millis)
        .map_or_else(|| "-".to_owned(), |n| n.to_string());
    writeln!(
        out,
        "所要時間 {}.{:03} 秒（{per_second} 対戦/秒）",
        elapsed.as_secs(),
        elapsed.subsec_millis()
    )?;
    writeln!(out, "結果の要約 {:016x}", summary.digest)?;
    for record in &summary.failures {
        let failure = match &record.end {
            random::GameEnd::Failed(failure) => failure.to_string(),
            end @ (random::GameEnd::Win(_) | random::GameEnd::Draw) => format!("{end:?}"),
        };
        writeln!(
            out,
            "打ち切り：シード {} の {} 番（{}）、番 {}、判断 {}：{failure}",
            args.seed,
            record.index,
            rerun_args(args, record.index),
            record.turns,
            record.decisions
        )?;
    }
    Ok(())
}

/// `index` 番の対戦だけを、同じ条件で回し直す引数。
fn rerun_args(args: &RandomArgs, index: u64) -> String {
    let mut rerun = format!(
        "--seed {} --start {index} --games 1 --max-decisions {}",
        args.seed, args.max_decisions
    );
    if let Some(path) = &args.cards {
        rerun.push_str(&format!(" --cards {}", path.display()));
    }
    for path in &args.decks {
        rerun.push_str(&format!(" --deck {}", path.display()));
    }
    if args.check {
        rerun.push_str(" --check");
    }
    rerun
}

/// 小数点以下 2 桁の割り算。浮動小数点の計算は lint で禁じているので整数で行う。
fn hundredths(numerator: u64, denominator: u64) -> String {
    let Some(scaled) = numerator.saturating_mul(100).checked_div(denominator) else {
        return "-".to_owned();
    };
    format!("{}.{:02}", scaled / 100, scaled % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundredths_rounds_down_and_handles_zero() {
        assert_eq!(hundredths(2345, 100), "23.45");
        assert_eq!(hundredths(7, 3), "2.33");
        assert_eq!(hundredths(1, 0), "-");
    }

    #[test]
    fn rerun_args_keep_the_given_options() {
        let parse = |argv: &[&str]| {
            let Command::Random(args) = Cli::try_parse_from(argv).unwrap().command else {
                panic!("random のはず");
            };
            args
        };
        let args = parse(&["ptcg-cli", "random", "--seed", "3"]);
        assert_eq!(
            rerun_args(&args, 7),
            "--seed 3 --start 7 --games 1 --max-decisions 10000"
        );
        let args = parse(&[
            "ptcg-cli",
            "random",
            "--seed",
            "3",
            "--cards",
            "data/cards.json",
            "--check",
            "--max-decisions",
            "50",
            "--deck",
            "a.txt",
            "--deck",
            "b.txt",
        ]);
        assert_eq!(
            rerun_args(&args, 7),
            "--seed 3 --start 7 --games 1 --max-decisions 50 --cards data/cards.json \
             --deck a.txt --deck b.txt --check"
        );
    }

    #[test]
    fn cli_parses_random_arguments() {
        let cli = Cli::try_parse_from([
            "ptcg-cli", "random", "--games", "5", "--seed", "3", "--check",
        ])
        .unwrap();
        let Command::Random(args) = cli.command else {
            panic!("random のはず");
        };
        assert_eq!((args.games, args.seed, args.start), (5, 3, 0));
        assert!(args.check);
        assert!(args.cards.is_none());
    }
}
