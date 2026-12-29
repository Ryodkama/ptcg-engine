//! C++ 版との差分テスト（#66、#153）。Rust 版で無作為な対戦を回して記録し、手元の C++ 版の
//! ドライバーで同じ対戦を進め、判断ごとの選択肢と盤面、結果を比べる。
//!
//! C++ 版のコード、ドライバー、カード ID の対応表はリポジトリに入れない。使い方とやり取りの形は
//! `tools/diff-harness/README.md`。

mod compare;
mod cover;
mod deck;
mod pool;
mod protocol;
mod record;
mod snapshot;
#[cfg(test)]
mod testing;
mod usage;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::io::{self, Read as _, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus, Stdio};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use ptcg_cards::{CardData, CardDb};
use ptcg_engine::{CardId, RuleSet};
use serde::Deserialize as _;
use serde::de::value::{Error as ValueError, StrDeserializer};

use crate::compare::{
    Divergence, compare, known_differences, nth_decision, prefix, split_games, stopped, stops,
};
use crate::deck::{DeckPool, Decks, read_deck};
use crate::pool::CardPool;
use crate::protocol::joined;
use crate::record::{GameRecord, Recorded, Settings, Skip, record};
use crate::usage::Use;

/// C++ 版との差分テスト。
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Mode,
}

#[derive(Subcommand)]
enum Mode {
    /// 対戦を記録し、記録（trace.txt）と、ドライバーが書くはずの行（expected.txt）を書く。
    Gen {
        #[command(flatten)]
        games: GameArgs,
        /// 書き出すディレクトリ。
        #[arg(long)]
        out: PathBuf,
    },
    /// 対戦を記録し、ドライバーに渡して結果を比べる。ずれがあれば失敗の終了コードで終わる。
    Run {
        #[command(flatten)]
        games: GameArgs,
        /// C++ 版のドライバー。対応表のパスを引数に、記録を標準入力から読み、観測を標準出力に書く。
        #[arg(long)]
        driver: PathBuf,
        /// 記録、両者の行、ずれの再現を書き出すディレクトリ。
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// 使えるカードを 1 枚ずつ、使われるまで無作為な対戦で動かす。C++ 版は要らない。打ち切り、エラー、
    /// 不変条件の違反があれば、失敗の終了コードで終わる。一度も使われなかったものも書く。
    Cover(cover::Args),
}

#[derive(clap::Args)]
struct GameArgs {
    /// carddata が書いた基本データ（例：data/cards.json）。
    #[arg(long)]
    cards: PathBuf,
    /// C++ 版の ID と公式のカード ID の対応表。各行が `<C++ 版の ID><タブ><公式の ID>`。
    /// ここにある公式のカードだけでデッキを組む。
    #[arg(long)]
    map: PathBuf,
    /// デッキのファイル（`<枚数> <カード ID>` の行）。対戦ごとに、プレイヤーごとに無作為に選ぶ。
    /// 無ければ、効果の無いカードで乱数で組む。
    #[arg(long, num_args = 1.., conflicts_with = "pool")]
    decks: Vec<PathBuf>,
    /// 対応表のカードのうち、使えるもの全部から乱数で組む。
    #[arg(long)]
    pool: bool,
    /// 従うルール。engine の `RuleSet` の名前（`official` など）。
    #[arg(long, default_value = "official", value_parser = parse_rules)]
    rules: RuleSet,
    /// 全体のシード。
    #[arg(long, default_value_t = 0)]
    seed: u64,
    /// 最初の対戦の番号。
    #[arg(long, default_value_t = 0)]
    start: u64,
    /// 対戦の数。
    #[arg(long, default_value_t = 1000)]
    games: u64,
    /// 1 対戦の判断の数の上限。
    #[arg(long, default_value_t = 10_000)]
    max_decisions: u32,
}

fn main() -> Result<ExitCode> {
    match Cli::parse().command {
        Mode::Gen { games, out } => {
            let (recorded, pool) = record_all(&games)?;
            fs::create_dir_all(&out).with_context(|| format!("{} を作れない", out.display()))?;
            write_records(&out, &recorded)?;
            let mut stdout = io::stdout().lock();
            writeln!(stdout, "{}", counts(&games, &recorded, &[]))?;
            if let Some(pool) = &pool {
                write!(stdout, "{}", pool.summary())?;
            }
            Ok(exit_code(rust_failed(&recorded)))
        }
        Mode::Run { games, driver, out } => run(&games, &driver, out.as_deref()),
        Mode::Cover(args) => Ok(exit_code(cover::run(&args)?)),
    }
}

fn record_all(args: &GameArgs) -> Result<(Vec<Recorded>, Option<PoolReport>)> {
    let Some(end) = args.start.checked_add(args.games) else {
        bail!("対戦の番号が u64 の範囲を超える");
    };
    let json = fs::read_to_string(&args.cards)
        .with_context(|| format!("{} を読めない", args.cards.display()))?;
    let db = Arc::new(
        CardDb::from_json(&json).with_context(|| format!("{} を読めない", args.cards.display()))?,
    );
    let allowed = read_map(&args.map)?;
    let decks = if args.pool {
        Decks::Pool(CardPool::new(&db, &allowed)?)
    } else if args.decks.is_empty() {
        Decks::Random(DeckPool::new(&db, &allowed)?)
    } else {
        Decks::Files(
            args.decks
                .iter()
                .map(|path| read_deck(&db, &allowed, path))
                .collect::<Result<_>>()?,
        )
    };
    let settings = Settings {
        seed: args.seed,
        max_decisions: args.max_decisions,
        rules: args.rules,
    };
    let report = match &decks {
        Decks::Pool(pool) => Some(PoolReport::new(&db, pool)),
        Decks::Random(_) | Decks::Files(_) => None,
    };
    let recorded = (args.start..end)
        .map(|index| record(&db, &decks, settings, index))
        .collect();
    Ok((recorded, report))
}

/// 使えるカード全部から組んだときに、結果と一緒に知らせること。
#[derive(Debug)]
struct PoolReport {
    /// デッキに入りうるカードの数。
    cards: usize,
    /// 使えるが、進化の系統がそろわないのでデッキに入らないカード。
    without_line: Vec<String>,
    /// 比べたい使い方と、そのカードの名前。
    wanted: BTreeMap<Use, String>,
}

impl PoolReport {
    fn new(db: &CardDb, pool: &CardPool<'_>) -> Self {
        let name = |id| db.get(id).map_or("", CardData::name).to_owned();
        let wanted = pool
            .cards()
            .flat_map(|id| usage::wanted(db, id).into_iter().map(move |u| (u, id)))
            .map(|(u, id)| (u, name(id)))
            .collect();
        Self {
            cards: pool.cards().count(),
            without_line: pool
                .without_line()
                .iter()
                .map(|p| format!("{} {}", p.id.0, p.name))
                .collect(),
            wanted,
        }
    }

    fn summary(&self) -> String {
        format!(
            "デッキに入りうるカード {} 枚、使えるが進化の系統がそろわないカード {} 枚：{}\n",
            self.cards,
            self.without_line.len(),
            joined(&self.without_line, "、"),
        )
    }

    /// 一致した対戦で使われた回数。1 行に `<カード ID> <使い方> <対戦の数> <名前>`。
    fn usage(&self, matched: &[&GameRecord]) -> (String, Vec<String>) {
        let counts = usage::count(
            self.wanted.keys().copied(),
            matched.iter().map(|game| &game.uses),
        );
        let mut text = String::new();
        let mut unused = Vec::new();
        for (used, count) in counts {
            let name = self.wanted.get(&used).map_or("", String::as_str);
            let _ = writeln!(text, "{used} {count} {name}");
            if count == 0 {
                unused.push(format!("{used} {name}"));
            }
        }
        (text, unused)
    }
}

/// `RuleSet` を、engine が保存に使う名前で読む。値が増えても、ここを直さずに選べる。
fn parse_rules(name: &str) -> Result<RuleSet, String> {
    RuleSet::deserialize(StrDeserializer::<ValueError>::new(name)).map_err(|e| e.to_string())
}

/// 対応表の公式のカード ID。
fn read_map(path: &Path) -> Result<BTreeSet<CardId>> {
    let text =
        fs::read_to_string(path).with_context(|| format!("{} を読めない", path.display()))?;
    let mut ids = BTreeSet::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(id) = line
            .split_whitespace()
            .nth(1)
            .and_then(|id| id.parse().ok())
        else {
            bail!("{} の {} 行目の形が違う", path.display(), number + 1);
        };
        ids.insert(CardId(id));
    }
    Ok(ids)
}

fn games(recorded: &[Recorded]) -> impl Iterator<Item = &GameRecord> {
    recorded.iter().filter_map(|r| match r {
        Recorded::Game(game) => Some(game),
        Recorded::Skipped(..) => None,
    })
}

fn trace_text(recorded: &[Recorded]) -> String {
    let mut text = String::new();
    for event in games(recorded).flat_map(|g| &g.events) {
        text.push_str(&event.line());
        text.push('\n');
    }
    text
}

fn write_records(out: &Path, recorded: &[Recorded]) -> Result<()> {
    write(&out.join("trace.txt"), &trace_text(recorded))?;
    let expected: Vec<&str> = games(recorded)
        .flat_map(|g| g.expected.iter().map(String::as_str))
        .collect();
    write(&out.join("expected.txt"), &(expected.join("\n") + "\n"))
}

fn write(path: &Path, text: &str) -> Result<()> {
    fs::write(path, text).with_context(|| format!("{} に書けない", path.display()))
}

fn run(args: &GameArgs, driver: &Path, out: Option<&Path>) -> Result<ExitCode> {
    let (recorded, pool) = record_all(args)?;
    // ドライバーが途中で落ちても調べられるように、記録を先に書き、出力は落ちても残す。
    if let Some(out) = out {
        fs::create_dir_all(out).with_context(|| format!("{} を作れない", out.display()))?;
        write_records(out, &recorded)?;
    }
    let finished = run_driver(driver, &args.map, &trace_text(&recorded))?;
    if let Some(out) = out {
        write(&out.join("actual.txt"), &finished.output)?;
    }
    if !finished.status.success() {
        bail!("ドライバーが失敗した（{}）", finished.status);
    }
    // 終わり方が正常なら、記録を書き切れなかったのはドライバーが読み切らずに終えたため。
    finished
        .written
        .context("ドライバーが記録を読み切らずに終えた")?;
    let output = finished.output;
    let actual = split_games(&output);
    let divergences: Vec<(&GameRecord, Divergence)> = games(&recorded)
        .filter_map(|game| {
            compare(game, actual.get(&game.index).map(Vec::as_slice)).map(|d| (game, d))
        })
        .collect();
    // 渡していない対戦の行は、ドライバーの読み違いなので失敗にする。
    let extra: Vec<u64> = actual
        .keys()
        .copied()
        .filter(|&index| games(&recorded).all(|g| g.index != index))
        .collect();
    if let Some(out) = out {
        for (game, divergence) in &divergences {
            write(
                &out.join(format!("repro-{}.txt", game.index)),
                &repro(game, divergence),
            )?;
        }
    }
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{}", counts(args, &recorded, &divergences))?;
    for (kind, (games, times)) in known_differences(&output) {
        writeln!(
            stdout,
            "読み替えた既知の違い：{kind}：{games} 対戦、{times} 回"
        )?;
    }
    for (reason, (games, _)) in stops(&output) {
        writeln!(stdout, "途中まで比べた対戦：{reason}：{games} 対戦")?;
    }
    for (game, divergence) in &divergences {
        write!(stdout, "{}", describe(args, game, divergence))?;
    }
    if let Some(pool) = &pool {
        let matched: Vec<&GameRecord> = games(&recorded)
            .filter(|game| divergences.iter().all(|(g, _)| g.index != game.index))
            .filter(|game| !actual.get(&game.index).is_some_and(|lines| stopped(lines)))
            .collect();
        let (text, unused) = pool.usage(&matched);
        if let Some(out) = out {
            write(&out.join("usage.txt"), &text)?;
        }
        write!(stdout, "{}", pool.summary())?;
        writeln!(
            stdout,
            "一致した対戦で一度も使われなかったもの {} 件：{}",
            unused.len(),
            joined(&unused, "、")
        )?;
    }
    if !extra.is_empty() {
        writeln!(stdout, "渡していない対戦の行がある：{extra:?}")?;
    }
    Ok(exit_code(
        rust_failed(&recorded) || !divergences.is_empty() || !extra.is_empty(),
    ))
}

fn rust_failed(recorded: &[Recorded]) -> bool {
    recorded
        .iter()
        .any(|r| matches!(r, Recorded::Skipped(_, Skip::Failed(_))))
}

fn exit_code(failed: bool) -> ExitCode {
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// ドライバーの終わり方と、それまでに書いた観測の行。
struct Finished {
    output: String,
    status: ExitStatus,
    /// 記録を書き切れたか。
    written: io::Result<()>,
}

/// ドライバーに記録を渡し、観測の行を受け取る。ドライバーが失敗しても、それまでの行を返す。
fn run_driver(driver: &Path, map: &Path, trace: &str) -> Result<Finished> {
    let mut child = Command::new(driver)
        .arg(map)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| format!("{} を起動できない", driver.display()))?;
    let mut stdin = child.stdin.take().context("ドライバーの標準入力が無い")?;
    let mut stdout = child.stdout.take().context("ドライバーの標準出力が無い")?;
    // 出力を読みながら書かないと、パイプが詰まって止まる。
    let writer = {
        let trace = trace.to_owned();
        std::thread::spawn(move || stdin.write_all(trace.as_bytes()))
    };
    let mut output = String::new();
    stdout
        .read_to_string(&mut output)
        .context("ドライバーの出力を読めない")?;
    let Ok(written) = writer.join() else {
        bail!("記録を書くスレッドが止まった");
    };
    let status = child.wait().context("ドライバーが終わらない")?;
    Ok(Finished {
        output,
        status,
        written,
    })
}

fn counts(
    args: &GameArgs,
    recorded: &[Recorded],
    divergences: &[(&GameRecord, Divergence)],
) -> String {
    let compared = games(recorded).count();
    let skipped = |want: fn(&Skip) -> bool| {
        recorded
            .iter()
            .filter(|r| matches!(r, Recorded::Skipped(_, skip) if want(skip)))
            .count()
    };
    let mulligans = skipped(|s| matches!(s, Skip::Mulligan));
    let unmapped = skipped(|s| matches!(s, Skip::Unmapped(_)));
    let failed = skipped(|s| matches!(s, Skip::Failed(_)));
    let mut text = format!(
        "{} 対戦（シード {}、{} 番から）：比べた {compared}、一致 {}、ずれ {}、引き直しで除いた {mulligans}、読み替えない判断で除いた {unmapped}、Rust 版で失敗 {failed}",
        recorded.len(),
        args.seed,
        args.start,
        compared - divergences.len(),
        divergences.len(),
    );
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for record in recorded {
        match record {
            Recorded::Skipped(index, Skip::Failed(reason)) => {
                let _ = write!(text, "\nRust 版で失敗：{index} 番：{reason}");
            }
            Recorded::Skipped(_, Skip::Unmapped(kind)) => *kinds.entry(kind).or_default() += 1,
            Recorded::Skipped(_, Skip::Mulligan) | Recorded::Game(_) => {}
        }
    }
    for (kind, count) in kinds {
        let _ = write!(text, "\n読み替えない判断：{kind}：{count} 対戦");
    }
    text
}

fn describe(args: &GameArgs, game: &GameRecord, divergence: &Divergence) -> String {
    let line = |l: &Option<String>| l.clone().unwrap_or_else(|| "（行が無い）".to_owned());
    let mut text = format!(
        "ずれ：{} 番（--seed {} --start {} --games 1）\n  Rust：{}\n  C++ ：{}\n",
        game.index,
        args.seed,
        game.index,
        line(&divergence.expected),
        line(&divergence.actual),
    );
    let (label, decision) = if divergence.driver_error {
        ("C++ 版で進められなかった選択", divergence.decision)
    } else {
        (
            "直前の選択",
            divergence.decision.and_then(|n| n.checked_sub(1)),
        )
    };
    if let Some(event) = decision.and_then(|n| nth_decision(game, n)) {
        let _ = writeln!(text, "  {label}：{}", event.line());
    }
    text
}

/// ずれを再現する最小の記録と、そこまでの Rust 版の行。
fn repro(game: &GameRecord, divergence: &Divergence) -> String {
    let mut text = String::from("# 記録\n");
    let events = match divergence.decision {
        Some(n) => prefix(game, n),
        None => game.events.iter().collect(),
    };
    for event in events {
        text.push_str(&event.line());
        text.push('\n');
    }
    text.push_str("# Rust 版の行（ずれた行まで）\n");
    for line in game.expected.iter().take(divergence.line + 1) {
        text.push_str(line);
        text.push('\n');
    }
    let _ = writeln!(
        text,
        "# C++ 版の行：{}",
        divergence.actual.as_deref().unwrap_or("（行が無い）")
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_lists_official_ids_in_the_second_column() {
        let dir = std::env::temp_dir().join(format!("diff-harness-map-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.tsv");
        fs::write(&path, "# コメント\n1\t42956\n\n89\t46667\n").unwrap();
        assert_eq!(
            read_map(&path).unwrap(),
            [CardId(42956), CardId(46667)].into()
        );
        fs::write(&path, "1\n").unwrap();
        assert!(read_map(&path).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn game_numbers_beyond_u64_are_rejected() {
        let cli = Cli::try_parse_from([
            "diff-harness",
            "gen",
            "--cards",
            "無い.json",
            "--map",
            "無い.tsv",
            "--start",
            &u64::MAX.to_string(),
            "--games",
            "1",
            "--out",
            "o",
        ])
        .unwrap();
        let Mode::Gen { games, .. } = cli.command else {
            panic!("gen ではない");
        };
        let error = record_all(&games).unwrap_err().to_string();
        assert!(error.contains("u64"), "{error}");
    }

    #[test]
    fn cli_parses_run_arguments() {
        let cli = Cli::try_parse_from([
            "diff-harness",
            "run",
            "--cards",
            "c.json",
            "--map",
            "m.tsv",
            "--driver",
            "d",
            "--games",
            "5",
        ])
        .unwrap();
        let Mode::Run { games, driver, out } = cli.command else {
            panic!("run ではない");
        };
        assert_eq!((games.games, games.seed), (5, 0));
        assert_eq!(games.rules, RuleSet::Official);
        assert!(games.decks.is_empty());
        assert_eq!(driver, PathBuf::from("d"));
        assert!(out.is_none());
    }

    #[test]
    fn cli_reads_deck_files_and_rule_names() {
        let cli = Cli::try_parse_from([
            "diff-harness",
            "gen",
            "--cards",
            "c.json",
            "--map",
            "m.tsv",
            "--decks",
            "a.txt",
            "b.txt",
            "--rules",
            "official",
            "--out",
            "o",
        ])
        .unwrap();
        let Mode::Gen { games, .. } = cli.command else {
            panic!("gen ではない");
        };
        assert_eq!(
            games.decks,
            [PathBuf::from("a.txt"), PathBuf::from("b.txt")]
        );
        assert_eq!(games.rules, RuleSet::Official);
        assert_eq!(parse_rules("cabt_compatible"), Ok(RuleSet::CabtCompatible));
        assert!(parse_rules("無い").is_err());
    }
}
