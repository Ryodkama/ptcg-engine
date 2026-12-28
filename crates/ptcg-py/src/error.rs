//! 呼ぶ側に返すエラー。Python では、種類ごとに別の例外にする。

use std::fmt;
use std::io;

use ptcg_api::ReplayError;
use ptcg_engine::{DeterminizeError, NewGameError, PlayerId, SituationError};

/// 対戦を作る、進める、保存するときのエラー。
#[derive(Debug)]
pub enum GameError {
    /// 選べる行動の番号でない。状態は変わらない。
    InvalidAction {
        /// たくさんの対戦を進めるときの、何番目の対戦か。
        slot: Option<usize>,
        /// 渡された番号。
        action: i64,
        /// 選べる行動の数。
        len: usize,
    },
    /// 渡した行動の数が、対戦の数と違う。状態は変わらない。
    WrongActionCount {
        /// 渡された数。
        actions: usize,
        /// 対戦の数。
        games: usize,
    },
    /// 終わった対戦を進めようとした。
    Finished,
    /// コインの結果を待っているので、判断が無い。
    WaitingForChance,
    /// コインの結果を待っていないのに、結果を与えようとした。
    NoChance,
    /// 見えないカードを仮定で埋めた対戦を作れない。
    Determinize(DeterminizeError),
    /// 分かっていることの書き出しか、そこからの組み立てができない。
    Situation(SituationError),
    /// たくさんの仮定のうちに、対戦を作れないものがある。
    Worlds {
        /// 作れない仮定の番号。小さい順で、1 つ以上ある。
        worlds: Vec<usize>,
        /// 先頭の仮定で作れない理由。
        first: Box<GameError>,
    },
    /// デッキが検証を通らない。
    Deck {
        /// どのデッキか（「プレイヤー 0 のデッキ」など）。
        deck: String,
        /// 問題の説明。1 つ以上ある。
        problems: Vec<String>,
    },
    /// 対戦を始められない。
    NewGame(NewGameError),
    /// 設定の値が使えない。
    Settings(&'static str),
    /// 並列に進めるスレッドを作れない。
    Threads(String),
    /// 保存できないか、保存したものを読めない。
    Save(String),
    /// 記録を作れないか、使えない。
    Replay(ReplayError),
    /// engine の不具合（panic を含む）。
    Engine(String),
}

impl fmt::Display for GameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GameError::InvalidAction { slot, action, len } => {
                if let Some(slot) = slot {
                    write!(f, "{slot} 番目の対戦：")?;
                }
                write!(f, "行動 {action} は選べない（0 以上 {len} 未満）")
            }
            GameError::WrongActionCount { actions, games } => {
                write!(f, "行動が {actions} 個（対戦の数の {games} 個にする）")
            }
            GameError::Finished => f.write_str("対戦はもう終わっている"),
            GameError::WaitingForChance => {
                f.write_str("コインの結果を待っている（apply_chance で与える）")
            }
            GameError::NoChance => f.write_str("コインの結果を待っていない"),
            GameError::Determinize(error) => error.fmt(f),
            GameError::Situation(error) => error.fmt(f),
            GameError::Worlds { worlds, first } => {
                if let Some(world) = worlds.first() {
                    write!(f, "{world} 番目の仮定")?;
                }
                if worlds.len() > 1 {
                    write!(f, "（ほかに {} 個）", worlds.len().saturating_sub(1))?;
                }
                write!(f, "：{first}")
            }
            GameError::Deck { deck, problems } => {
                write!(f, "{deck}を受け付けない: {}", problems.join("、"))
            }
            GameError::NewGame(error) => write!(f, "対戦を始められない: {error}"),
            GameError::Settings(message) => f.write_str(message),
            GameError::Threads(message) => write!(f, "スレッドを作れない: {message}"),
            GameError::Save(message) => write!(f, "保存と読み込みに失敗した: {message}"),
            GameError::Replay(error) => error.fmt(f),
            GameError::Engine(message) => write!(f, "engine の不具合: {message}"),
        }
    }
}

impl std::error::Error for GameError {}

impl From<ReplayError> for GameError {
    fn from(error: ReplayError) -> Self {
        GameError::Replay(error)
    }
}

/// デッキのファイルを読めない理由。
#[derive(Debug)]
pub enum DeckFileError {
    /// ファイルを読めない。
    Io(io::Error),
    /// 行の形が違う。
    Line {
        /// 1 から数えた行の番号。
        number: usize,
        /// 何が違うか。
        reason: &'static str,
    },
    /// カードが 1 枚も書いていない。
    Empty,
}

impl fmt::Display for DeckFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeckFileError::Io(error) => write!(f, "読めない: {error}"),
            DeckFileError::Line { number, reason } => write!(f, "{number} 行目：{reason}"),
            DeckFileError::Empty => f.write_str("デッキにカードが無い"),
        }
    }
}

impl std::error::Error for DeckFileError {}

/// エラーの文に使う、プレイヤーのデッキの呼び方。
pub(crate) fn deck_owner(player: PlayerId) -> &'static str {
    match player {
        PlayerId::P0 => "プレイヤー 0 のデッキ",
        PlayerId::P1 => "プレイヤー 1 のデッキ",
    }
}
