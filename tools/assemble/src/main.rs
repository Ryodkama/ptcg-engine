//! 効果文からの組み立てのコマンド（docs/design-cards.md 10 章）。
//!
//! 解析の仕組みを対戦に使うバイナリに入れないため、`ptcg-cli` ではなくここに置く（10.5）。

mod coverage;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail};
use assemble::{Assembler, AttackCases, CardContext, Generated, UsageCases, generate};
use clap::{Parser, Subcommand};
use ptcg_cards::parts::normalize;
use ptcg_cards::{CardData, CardDb, TrainerKind};

/// ワザ、特性、トレーナーズ、特殊エネルギーの効果文を組み立てる。
#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 組み立てられる割合を数える。
    Coverage(coverage::CoverageArgs),
    /// 組み立てた効果を、ptcg-cards の登録のファイルに書き出す。
    ///
    /// 定義が 2 か所にある効果文があれば失敗する。
    Generate(GenerateArgs),
    /// 効果文 1 つを組み立て、文ごとの句の型とつなぎの規則、できた部品を表示する。
    Explain(ExplainArgs),
}

#[derive(clap::Args)]
struct GenerateArgs {
    /// 基本データ（tools/carddata が書く）。
    #[arg(long, default_value = "data/cards.json")]
    cards: PathBuf,
    /// 書き出すフォルダ。
    #[arg(long, default_value = "crates/ptcg-cards/src/generated")]
    out: PathBuf,
}

#[derive(clap::Args)]
struct ExplainArgs {
    /// 効果文。
    text: String,
    /// 効果文を持つポケモンのワザの名前。並び順に繰り返す。「〜」が使えない、の名前を引くのに使う。
    #[arg(long = "attack")]
    attacks: Vec<String>,
    /// 特性の効果文として読む。値は特性の名前。
    #[arg(long, value_name = "名前", conflicts_with_all = ["attacks", "trainer", "energy"])]
    ability: Option<String>,
    /// 特殊エネルギーの効果文として読む。値はカードの名前。
    #[arg(long, value_name = "名前", conflicts_with_all = ["attacks", "trainer"])]
    energy: Option<String>,
    /// この種類のトレーナーズの効果文として読む。
    #[arg(long, value_enum)]
    trainer: Option<Trainer>,
    /// 「」のカードの名前を引く基本データ。省くと、名前で選ぶ効果文は組み立てられない。
    #[arg(long)]
    cards: Option<PathBuf>,
}

/// トレーナーズの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
enum Trainer {
    /// グッズ
    Item,
    /// サポート
    Supporter,
    /// スタジアム
    Stadium,
    /// ポケモンのどうぐ
    Tool,
}

impl From<Trainer> for TrainerKind {
    fn from(kind: Trainer) -> Self {
        match kind {
            Trainer::Item => TrainerKind::Item,
            Trainer::Supporter => TrainerKind::Supporter,
            Trainer::Stadium => TrainerKind::Stadium,
            Trainer::Tool => TrainerKind::Tool,
        }
    }
}

fn main() -> Result<()> {
    let assembler = Assembler::new()?;
    match Cli::parse().command {
        Commands::Coverage(args) => coverage::run(&args, &load(&args.cards)?, &assembler),
        Commands::Generate(args) => write_generated(&args, &assembler),
        Commands::Explain(args) => explain(&args, &assembler),
    }
}

/// 基本データを読む。前に生成した登録が今の基本データと合わなくても生成し直せるよう、登録は当てない。
fn load(path: &Path) -> Result<CardDb> {
    let json =
        fs::read_to_string(path).with_context(|| format!("{} を読めない", path.display()))?;
    CardDb::from_json_without_effects(&json).context("基本データを読めない")
}

fn write_generated(args: &GenerateArgs, assembler: &Assembler) -> Result<()> {
    let db = load(&args.cards)?;
    let generated = generate(&AttackCases::new(&db), &UsageCases::new(&db), assembler)?;
    // 途中で失敗して一部だけ書き換わらないよう、すべて整形してから書く
    let modules = generated.files.iter();
    let files = modules
        .map(|(module, source)| (module.file_name(), source))
        .chain([(Generated::WHOLES_FILE, &generated.wholes)])
        .map(|(name, source)| Ok((args.out.join(name), rustfmt(source)?)))
        .collect::<Result<Vec<_>>>()?;
    let mut out = io::stdout().lock();
    for (path, source) in files {
        fs::write(&path, &source).with_context(|| format!("{} に書けない", path.display()))?;
        writeln!(out, "{}：{} 行", path.display(), source.lines().count())?;
    }
    writeln!(out, "登録 {} 件", generated.entries)?;
    if !generated.skipped.is_empty() {
        writeln!(out, "書き出さなかった効果文 {} 件", generated.skipped.len())?;
    }
    for (text, reason) in &generated.skipped {
        writeln!(out, "  {text}\n    {reason}")?;
    }
    Ok(())
}

/// `cargo fmt` と同じ形に整える。
fn rustfmt(source: &str) -> Result<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("rustfmt を起動できない")?;
    // rustfmt は入力をすべて読んでから書くので、先に書ききってよい
    child
        .stdin
        .take()
        .context("rustfmt に渡せない")?
        .write_all(source.as_bytes())?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        bail!("rustfmt が失敗した");
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn explain(args: &ExplainArgs, assembler: &Assembler) -> Result<()> {
    let db = args.cards.as_deref().map(load).transpose()?;
    let card_of = |name: &str| {
        let cards = db.as_ref()?.cards();
        let named = cards.iter().filter(|card| normalize(card.name()) == name);
        named.map(CardData::id).min()
    };
    let context = CardContext {
        card_of: &card_of,
        attacks: &args.attacks,
    };
    let (steps, parts) = if let Some(name) = &args.ability {
        let made = assembler.ability(&args.text, name, context);
        made.map(|a| (a.steps, format!("{:#?}", a.definition)))
    } else if let Some(name) = &args.energy {
        let made = assembler.special_energy(&args.text, name, context);
        made.map(|a| (a.steps, format!("{:#?}", a.definition)))
    } else if let Some(kind) = args.trainer {
        let made = assembler.trainer(&args.text, kind.into(), context);
        made.map(|a| (a.steps, format!("{:#?}", a.definition)))
    } else {
        let made = assembler.attack(&args.text, context);
        made.map(|a| {
            let parts = format!("{:#?}", a.parts());
            (a.steps, parts)
        })
    }
    .map_err(|rejection| anyhow!("組み立てられない：{rejection}"))?;
    let mut out = io::stdout().lock();
    for step in &steps {
        writeln!(out, "{}\n  {}", step.text, step.describe())?;
    }
    writeln!(out, "部品：\n{parts}")?;
    Ok(())
}
