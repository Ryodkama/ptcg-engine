//! `ptcg-cli replay`：対戦の記録を確かめ、1 手ずつ見るためのファイルにする（docs/design-runtime.md 2 章）。

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use clap::{ArgGroup, Subcommand};
use ptcg_api::{CardLabel, PlayerId, Replay};
use ptcg_cards::{CardData, CardDb};

#[derive(Subcommand)]
pub(crate) enum ReplayCommand {
    /// 記録を再生し、記録したときと同じ対戦になるかを確かめる。
    ///
    /// 違う対戦になる記録が 1 つでもあれば、失敗の終了コードで終わる。
    Check(CheckArgs),
    /// 1 つの対戦を、1 手ずつ見る HTML か JSON にする。
    View(ViewArgs),
}

#[derive(clap::Args)]
pub(crate) struct CheckArgs {
    /// carddata が書いた基本データ（例：data/cards.json）。省くと架空のカード。
    #[arg(long)]
    cards: Option<PathBuf>,
    /// 記録のファイル。1 行に 1 対戦。
    #[arg(required = true)]
    files: Vec<PathBuf>,
}

#[derive(clap::Args)]
#[command(group(ArgGroup::new("seen_by").required(true).args(["player", "full"])))]
pub(crate) struct ViewArgs {
    /// carddata が書いた基本データ（例：data/cards.json）。省くと架空のカード。
    #[arg(long)]
    cards: Option<PathBuf>,
    /// このプレイヤー（0 か 1）に見えるものだけを出す。
    #[arg(long, value_parser = clap::value_parser!(u8).range(..2))]
    player: Option<u8>,
    /// 両者の手札、山札の並び、サイドも出す。
    #[arg(long)]
    full: bool,
    /// ファイルの何行目の対戦か（1 から）。
    #[arg(long, default_value_t = 1)]
    line: usize,
    /// HTML の代わりに JSON を書く。
    #[arg(long)]
    json: bool,
    /// 書き出すファイル。
    #[arg(long, short)]
    out: PathBuf,
    /// 記録のファイル。1 行に 1 対戦。
    file: PathBuf,
}

pub(crate) fn run(command: &ReplayCommand) -> Result<ExitCode> {
    let out = &mut io::stdout().lock();
    match command {
        ReplayCommand::Check(args) => {
            let db = crate::load_db(args.cards.as_ref())?;
            let mut same = true;
            for file in &args.files {
                same &= check(out, &db, file)?;
            }
            Ok(if same {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        ReplayCommand::View(args) => {
            let db = crate::load_db(args.cards.as_ref())?;
            let page = view(&db, args)?;
            fs::write(&args.out, page)
                .with_context(|| format!("{} に書けない", args.out.display()))?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

/// `file` の記録をすべて再生し、同じ対戦になったかを返す。
fn check(out: &mut impl Write, db: &Arc<CardDb>, file: &Path) -> Result<bool> {
    let mut same = true;
    for (line, json) in (1..).zip(read(file)?.lines()) {
        let place = format!("{}:{line}", file.display());
        let replay = Replay::from_json(json).with_context(|| place.clone())?;
        let catalog: Arc<CardDb> = Arc::clone(db);
        let played = replay.play(catalog).with_context(|| place.clone())?;
        match played.mismatch {
            None => writeln!(
                out,
                "{place}：同じ対戦になった（{} 手）",
                replay.steps.len()
            )?,
            Some(mismatch) => {
                same = false;
                writeln!(out, "{place}：{mismatch}")?;
            }
        }
        if !played.changed_cards.is_empty() {
            let ids: Vec<String> = played
                .changed_cards
                .iter()
                .map(|id| id.0.to_string())
                .collect();
            writeln!(
                out,
                "  記録のあとで定義が変わったカード：{}",
                ids.join(", ")
            )?;
        }
    }
    Ok(same)
}

fn view(db: &Arc<CardDb>, args: &ViewArgs) -> Result<String> {
    let text = read(&args.file)?;
    let line = args
        .line
        .checked_sub(1)
        .and_then(|line| text.lines().nth(line));
    let Some(json) = line else {
        bail!("{} に {} 行目が無い", args.file.display(), args.line);
    };
    let replay = Replay::from_json(json)?;
    let catalog: Arc<CardDb> = Arc::clone(db);
    let label = |id| db.get(id).map(card_label);
    let player = match args.player {
        None => {
            let timeline = replay.full_timeline(catalog, label)?;
            return Ok(if args.json {
                serde_json::to_string(&timeline)?
            } else {
                timeline.to_html()?
            });
        }
        Some(0) => PlayerId::P0,
        Some(_) => PlayerId::P1,
    };
    let timeline = replay.player_timeline(catalog, player, label)?;
    Ok(if args.json {
        serde_json::to_string(&timeline)?
    } else {
        timeline.to_html()?
    })
}

fn read(file: &Path) -> Result<String> {
    fs::read_to_string(file).with_context(|| format!("{} を読めない", file.display()))
}

fn card_label(card: &CardData) -> CardLabel {
    let attacks = card.attacks().iter();
    let abilities = card.abilities().iter();
    CardLabel {
        name: card.name().to_owned(),
        attacks: attacks.map(|attack| attack.name.clone()).collect(),
        abilities: abilities.map(|ability| ability.name.clone()).collect(),
    }
}
