//! 公式のカードデータから、カードの基本データを生成するコマンド。
//!
//! ```text
//! carddata <ptcg-ai-toolkit の data ディレクトリ> [--add <足すカードのディレクトリ>] [--out <出力>] [--skip-invalid]
//! ```
//!
//! `pkhof-cards.json`、`card-texts.json`、`evolutions.json`、`regulations.json` を読み、基本データを
//! JSON で書く（既定は `data/cards.json`）。エラーになったカードがあれば、一覧を出して
//! 何も書かずに失敗する。`--skip-invalid` を付けると、そのカードを除いて書く。
//!
//! `--add` には、ptcg-ai-toolkit の索引に無いカード（BREAK進化ポケモンなど）を `fetch_unlisted.py` が書いた
//! ディレクトリを渡す。

mod corrections;
mod generate;
mod groups;
mod input;

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ptcg_cards::{CardData, CardDataFile, FORMAT_VERSION, OWNERS, owner_id, owner_of};
use serde::de::DeserializeOwned;

use crate::generate::{InputError, Report, generate};
use crate::input::{Evolutions, Index, Regulations, Texts, add_records};

const USAGE: &str = "使い方: carddata <ptcg-ai-toolkit の data ディレクトリ> [--add <足すカードのディレクトリ>] [--out <出力>] [--skip-invalid]";
const DEFAULT_OUT: &str = "data/cards.json";

/// コマンドの失敗。
#[derive(Debug)]
enum RunError {
    Usage(String),
    Read(PathBuf, std::io::Error),
    Parse(PathBuf, serde_json::Error),
    Input(InputError),
    InvalidCards(usize),
    Serialize(serde_json::Error),
    Write(PathBuf, std::io::Error),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Usage(message) => write!(f, "{message}\n{USAGE}"),
            RunError::Read(path, e) => write!(f, "{} が読めない: {e}", path.display()),
            RunError::Parse(path, e) => write!(f, "{} の形が違う: {e}", path.display()),
            RunError::Input(e) => write!(f, "{e}"),
            RunError::InvalidCards(n) => write!(
                f,
                "{n} 枚がエラーのため、書き出さなかった（除いて書くには --skip-invalid）"
            ),
            RunError::Serialize(e) => write!(f, "JSON にできない: {e}"),
            RunError::Write(path, e) => write!(f, "{} に書けない: {e}", path.display()),
        }
    }
}

struct Args {
    input_dir: PathBuf,
    add: Option<PathBuf>,
    out: PathBuf,
    skip_invalid: bool,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("carddata: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), RunError> {
    let args = parse_args(std::env::args().skip(1))?;
    let mut index: Index = read_json(&args.input_dir.join("pkhof-cards.json"))?;
    let mut texts: Texts = read_json(&args.input_dir.join("card-texts.json"))?;
    let mut evolutions: Evolutions = read_json(&args.input_dir.join("evolutions.json"))?;
    let regulations: Regulations = read_json(&args.input_dir.join("regulations.json"))?;

    if let Some(add) = &args.add {
        index.add(read_json(&add.join("pkhof-cards.json"))?);
        let more: Texts = read_json(&add.join("card-texts.json"))?;
        add_records(&mut texts.cards, more.cards);
        let more: Evolutions = read_json(&add.join("evolutions.json"))?;
        add_records(&mut evolutions.cards, more.cards);
    }

    let report = generate(&index, &texts, &evolutions, &regulations).map_err(RunError::Input)?;
    print_report(&report);
    if !report.errors.is_empty() && !args.skip_invalid {
        return Err(RunError::InvalidCards(report.errors.len()));
    }
    write_cards(&args.out, report.cards)?;
    eprintln!("{} に書き出した", args.out.display());
    Ok(())
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Args, RunError> {
    let mut input_dir = None;
    let mut add = None;
    let mut out = PathBuf::from(DEFAULT_OUT);
    let mut skip_invalid = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => {
                let path = args
                    .next()
                    .ok_or_else(|| RunError::Usage("--out の後に出力先が無い".to_owned()))?;
                out = PathBuf::from(path);
            }
            "--add" => {
                let path = args
                    .next()
                    .ok_or_else(|| RunError::Usage("--add の後にディレクトリが無い".to_owned()))?;
                add = Some(PathBuf::from(path));
            }
            "--skip-invalid" => skip_invalid = true,
            _ if arg.starts_with("--") => {
                return Err(RunError::Usage(format!("分からない引数 {arg}")));
            }
            _ if input_dir.is_none() => input_dir = Some(PathBuf::from(arg)),
            _ => return Err(RunError::Usage(format!("余分な引数 {arg}"))),
        }
    }
    let input_dir =
        input_dir.ok_or_else(|| RunError::Usage("入力のディレクトリが無い".to_owned()))?;
    Ok(Args {
        input_dir,
        add,
        out,
        skip_invalid,
    })
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, RunError> {
    let text = fs::read_to_string(path).map_err(|e| RunError::Read(path.to_owned(), e))?;
    serde_json::from_str(&text).map_err(|e| RunError::Parse(path.to_owned(), e))
}

fn print_report(report: &Report) {
    let (mut pokemon, mut energy, mut special, mut trainers) = (0_usize, 0_usize, 0_usize, 0_usize);
    for card in &report.cards {
        match card {
            CardData::Pokemon(_) => pokemon += 1,
            CardData::BasicEnergy(_) => energy += 1,
            CardData::SpecialEnergy(_) => special += 1,
            CardData::Trainer(_) => trainers += 1,
        }
    }
    eprintln!(
        "生成: {} 枚（ポケモン {pokemon}、基本エネルギー {energy}、特殊エネルギー {special}、トレーナーズ {trainers}）",
        report.cards.len()
    );
    let mut prizes = std::collections::BTreeMap::new();
    for card in &report.cards {
        if let CardData::Pokemon(p) = card {
            *prizes.entry(p.prizes.0).or_insert(0_usize) += 1;
        }
    }
    for (count, cards) in &prizes {
        eprintln!("とられるサイド {count} 枚: {cards} 枚");
    }
    let mut tags = std::collections::BTreeMap::new();
    for card in &report.cards {
        for tag in card.tags().iter() {
            let (pokemon, trainers, energies) =
                tags.entry(tag).or_insert((0_usize, 0_usize, 0_usize));
            match card {
                CardData::Pokemon(_) => *pokemon += 1,
                CardData::Trainer(_) => *trainers += 1,
                CardData::SpecialEnergy(_) => *energies += 1,
                CardData::BasicEnergy(_) => {}
            }
        }
    }
    for (tag, (pokemon, trainers, energies)) in &tags {
        eprintln!(
            "タグ {tag:?}: ポケモン {pokemon} 枚、トレーナーズ {trainers} 枚、特殊エネルギー {energies} 枚"
        );
    }
    for owner in OWNERS {
        let id = owner_id(owner);
        let owned = |card: &&CardData| match card {
            CardData::Pokemon(p) => owner_of(&p.name) == id,
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) | CardData::Trainer(_) => false,
        };
        let cards = report.cards.iter().filter(owned).count();
        eprintln!("{owner}のポケモン: {cards} 枚");
    }
    eprintln!(
        "別の刷りからレギュレーションを写した: {} 枚",
        report.inherited_regulations
    );
    let no_regulation = report
        .cards
        .iter()
        .filter(|c| c.regulations().is_empty())
        .count();
    eprintln!("どのレギュレーションにも無い: {no_regulation} 枚");
    for (reason, count) in &report.skipped {
        eprintln!("対象外: {reason} {count} 枚");
    }
    eprintln!(
        "名前、HP、ワザが同じ刷りとの違い: {} 件（画像で確かめて corrections に足す）",
        report.differing_prints.len()
    );
    for print in &report.differing_prints {
        eprintln!("  {print}");
    }
    eprintln!("エラー: {} 枚", report.errors.len());
    for error in &report.errors {
        eprintln!("  {error}");
    }
}

/// 途中で止まっても前の出力が壊れないように、一時ファイルに書いてから置き換える。
fn write_cards(out: &Path, cards: Vec<CardData>) -> Result<(), RunError> {
    let file = CardDataFile {
        v: FORMAT_VERSION,
        cards,
    };
    let mut json = serde_json::to_string_pretty(&file).map_err(RunError::Serialize)?;
    json.push('\n');
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| RunError::Write(parent.to_owned(), e))?;
    }
    let tmp = out.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| RunError::Write(tmp.clone(), e))?;
    fs::rename(&tmp, out).map_err(|e| RunError::Write(out.to_owned(), e))
}
