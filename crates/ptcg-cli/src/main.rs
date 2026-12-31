//! 対戦の再生、ランダム対戦、性能の計測、デッキの検証、カードの登録の進み具合を見るコマンド。

mod bench;
mod cards;
mod deck;
mod pick;
mod random;
mod replay;
mod sample;

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use ptcg_cards::CardDb;
use ptcg_engine::EventRecording;

use crate::deck::{DeckFile, DeckPool, Decks};
use crate::random::{Check, Settings, Summary};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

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
    /// 対戦の速さと、状態の複製、選択肢の作成、観測などの 1 回の時間を測る
    /// （docs/design-runtime.md 4.1）。リリースビルドで使う。
    Bench(BenchArgs),
    /// カードの登録の進み具合と、1 枚の定義を見る。
    #[command(subcommand)]
    Cards(cards::CardsCommand),
    /// デッキのファイルを扱う。
    #[command(subcommand)]
    Deck(DeckCommand),
    /// 対戦の記録を扱う。
    #[command(subcommand)]
    Replay(replay::ReplayCommand),
}

#[derive(Subcommand)]
enum DeckCommand {
    /// デッキが対戦に使えるかを確かめる（60 枚、たねポケモン、同じ名前は 4 枚まで、
    /// ACE SPEC やかがやくポケモンは 1 枚まで、効果を書いていないカードを含まない）。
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
    /// 対戦の記録を、1 行に 1 つずつこのファイルに書く。`replay` のコマンドで確かめたり見たりする。
    #[arg(long)]
    replays: Option<PathBuf>,
}

#[derive(clap::Args)]
struct BenchArgs {
    /// carddata が書いた基本データ（例：data/cards.json）。省くと架空のカードで測る。
    #[arg(long)]
    cards: Option<PathBuf>,
    /// デッキのファイル。`random` と同じ。
    #[arg(long = "deck")]
    decks: Vec<PathBuf>,
    /// 全体のシード。
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// 1 回の計測で回す対戦の数。
    #[arg(long, default_value_t = 500, value_parser = clap::value_parser!(u64).range(1..))]
    games: u64,
    /// 複製や観測などの時間を測るのに使う状態の数。対戦の途中の判断待ちから集める。
    #[arg(long, default_value_t = 2000, value_parser = clap::value_parser!(u32).range(1..))]
    states: u32,
    /// 計測を繰り返す回数。中央値と、最小〜最大を出す。
    #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..))]
    repeat: u32,
    /// 計測の前に、結果を捨てて回す回数。
    #[arg(long, default_value_t = 1)]
    warmup: u32,
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Command::Random(args) => random(&args),
        Command::Bench(args) => run_bench(&args),
        Command::Cards(command) => {
            cards::run(&command)?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Deck(DeckCommand::Check(args)) => check_decks(&args),
        Command::Replay(command) => replay::run(&command),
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

/// カードのデータベースを読む。`path` が無ければ架空のカード。
fn load_db(path: Option<&PathBuf>) -> Result<Arc<CardDb>> {
    let db = match path {
        Some(path) => cards::load(path)?,
        None => sample::card_db().context("架空のカードの定義が壊れている")?,
    };
    Ok(Arc::new(db))
}

/// `--deck` のファイル。無ければ、データベースから乱数で組む。
fn load_decks<'a>(db: &'a CardDb, paths: &[PathBuf]) -> Result<Decks<'a>> {
    Ok(if paths.is_empty() {
        Decks::Random(DeckPool::new(db)?)
    } else {
        Decks::Files(checked_decks(db, paths)?)
    })
}

fn run_bench(args: &BenchArgs) -> Result<ExitCode> {
    let db = load_db(args.cards.as_ref())?;
    let decks = load_decks(&db, &args.decks)?;
    if cfg!(debug_assertions) {
        eprintln!("警告: デバッグビルドの値は、速さの目安にならない");
    }
    let plan = bench::Plan {
        seed: args.seed,
        games: args.games,
        states: args.states,
        repeat: args.repeat,
        warmup: args.warmup,
    };
    bench::run(&mut io::stdout().lock(), &db, &decks, plan)?;
    Ok(ExitCode::SUCCESS)
}

fn random(args: &RandomArgs) -> Result<ExitCode> {
    let db = load_db(args.cards.as_ref())?;
    let decks = load_decks(&db, &args.decks)?;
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
        events: EventRecording::On,
    };
    let started = Instant::now();
    let summary = match &args.replays {
        None => random::run(&db, &decks, settings),
        Some(path) => {
            let file = File::create(path);
            let file = file.with_context(|| format!("{} に書けない", path.display()))?;
            let mut file = BufWriter::new(file);
            let summary = random::run_with_replays(&db, &decks, settings, |replay| {
                Ok(writeln!(file, "{}", replay.to_json()?)?)
            })?;
            file.flush()?;
            summary
        }
    };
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
    let per_second = |count: u64| {
        u128::from(count)
            .saturating_mul(1000)
            .checked_div(millis)
            .map_or_else(|| "-".to_owned(), |n| n.to_string())
    };
    writeln!(
        out,
        "所要時間 {}.{:03} 秒（{} 対戦/秒、{} 判断/秒）",
        elapsed.as_secs(),
        elapsed.subsec_millis(),
        per_second(games),
        per_second(summary.decisions)
    )?;
    writeln!(out, "結果の要約 {:016x}", summary.digest)?;
    write_pairings(out, &args.decks, summary)?;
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

/// デッキの組み合わせごとの結果。デッキのファイルが 1 つのときは、全体と同じなので出さない。
fn write_pairings(out: &mut impl Write, decks: &[PathBuf], summary: &Summary) -> io::Result<()> {
    if decks.len() < 2 {
        return Ok(());
    }
    // ファイル名が重なるときは、区別できるように渡したパスのまま出す。
    let names: Vec<String> = decks
        .iter()
        .map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .collect::<Option<_>>()
        .filter(|names: &Vec<String>| {
            names
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == names.len()
        })
        .unwrap_or_else(|| {
            decks
                .iter()
                .map(|path| path.display().to_string())
                .collect()
        });
    let name = |index: usize| names.get(index).map_or("?", String::as_str).to_owned();
    for (&(first, second), pairing) in &summary.pairings {
        let (games, draws, failures) = (pairing.games, pairing.draws, pairing.failures);
        if first == second {
            writeln!(
                out,
                "  {} どうし：{games} 対戦、引き分け {draws}、打ち切り {failures}",
                name(first)
            )?;
        } else {
            writeln!(
                out,
                "  {} 対 {}：{games} 対戦、勝ち {} 対 {}、引き分け {draws}、打ち切り {failures}",
                name(first),
                name(second),
                pairing.wins[0],
                pairing.wins[1]
            )?;
        }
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
    fn pairings_are_written_with_file_names() {
        let mut summary = Summary::default();
        let pairing = |games, wins, draws, failures| random::Pairing {
            games,
            wins,
            draws,
            failures,
        };
        summary.pairings.insert((0, 0), pairing(2, [2, 0], 0, 0));
        summary.pairings.insert((0, 1), pairing(5, [3, 1], 1, 0));
        let decks = [PathBuf::from("decks/a.txt"), PathBuf::from("decks/b.txt")];
        let mut out = Vec::new();
        write_pairings(&mut out, &decks, &summary).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "  a.txt どうし：2 対戦、引き分け 0、打ち切り 0\n  \
             a.txt 対 b.txt：5 対戦、勝ち 3 対 1、引き分け 1、打ち切り 0\n"
        );
        let mut out = Vec::new();
        write_pairings(&mut out, &decks[..1], &summary).unwrap();
        assert!(out.is_empty());
        // ファイル名が重なれば、渡したパスで区別する。
        let same_names = [PathBuf::from("old/a.txt"), PathBuf::from("new/a.txt")];
        let mut out = Vec::new();
        write_pairings(&mut out, &same_names, &summary).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "  old/a.txt どうし：2 対戦、引き分け 0、打ち切り 0\n  \
             old/a.txt 対 new/a.txt：5 対戦、勝ち 3 対 1、引き分け 1、打ち切り 0\n"
        );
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
