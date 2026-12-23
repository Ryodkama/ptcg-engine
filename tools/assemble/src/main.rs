//! 効果文からの組み立てのコマンド（docs/design-cards.md 10 章）。
//!
//! 解析の仕組みを対戦に使うバイナリに入れないため、`ptcg-cli` ではなくここに置く（10.5）。

mod coverage;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use assemble::{Assembler, AttackCases, CardContext, generate};
use clap::{Parser, Subcommand};
use ptcg_cards::CardDb;

/// ワザの効果文を組み立てる。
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
    /// 手で書いた登録のある効果文は書き出さない。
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
    /// ワザの効果文。
    text: String,
    /// 効果文を持つポケモンのワザの名前。並び順に繰り返す。「〜」が使えない、の名前を引くのに使う。
    #[arg(long = "attack")]
    attacks: Vec<String>,
}

fn main() -> Result<()> {
    let assembler = Assembler::new()?;
    match Cli::parse().command {
        Commands::Coverage(args) => coverage::run(&args, &load(&args.cards)?, &assembler),
        Commands::Generate(args) => write_generated(&args, &assembler),
        Commands::Explain(args) => explain(&args, &assembler),
    }
}

/// 基本データに、手で書いた登録だけを当てる。前に生成した登録が今の基本データや手で書いた登録と
/// 合わなくても、生成し直せるようにするため。
fn load(path: &Path) -> Result<CardDb> {
    let json =
        fs::read_to_string(path).with_context(|| format!("{} を読めない", path.display()))?;
    CardDb::from_json_hand_written(&json).context("基本データを読めない")
}

fn write_generated(args: &GenerateArgs, assembler: &Assembler) -> Result<()> {
    let generated = generate(&AttackCases::new(&load(&args.cards)?), assembler);
    // 途中で失敗して一部だけ書き換わらないよう、すべて整形してから書く
    let files = generated
        .files
        .iter()
        .map(|(module, source)| Ok((args.out.join(module.file_name()), rustfmt(source)?)))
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
    let context = CardContext {
        card_of: &|_| None,
        attacks: &args.attacks,
    };
    let assembly = match assembler.attack(&args.text, context) {
        Ok(assembly) => assembly,
        Err(rejection) => bail!("組み立てられない：{rejection}"),
    };
    let mut out = io::stdout().lock();
    for step in &assembly.steps {
        writeln!(out, "{}\n  {}", step.text, step.describe())?;
    }
    writeln!(out, "部品：\n{:#?}", assembly.parts())?;
    Ok(())
}
