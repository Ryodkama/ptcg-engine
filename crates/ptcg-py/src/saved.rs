//! 対戦と、見えるものだけの情報の、保存の見出し。中身の JSON の前の 1 行に書く。

use serde::{Deserialize, Serialize};

use crate::error::GameError;
use crate::game::Cards;

/// 保存の形の版。形を変えたら上げる。
const SAVE_FORMAT: u32 = 1;

/// 何を保存したか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Saved {
    /// 対戦のすべて。見えない情報を含む。
    #[default]
    Game,
    /// 1 人のプレイヤーに見えるものだけ。
    InformationSet,
}

impl Saved {
    fn is_game(&self) -> bool {
        *self == Saved::Game
    }
}

#[derive(Serialize, Deserialize)]
struct Header {
    #[serde(default, skip_serializing_if = "Saved::is_game")]
    saved: Saved,
    format: u32,
    version: String,
    cards: u64,
}

pub(crate) fn save_error(error: serde_json::Error) -> GameError {
    GameError::Save(error.to_string())
}

/// 見出しと `body` を続けたもの。
pub(crate) fn write(
    saved: Saved,
    cards: &Cards,
    body: &impl Serialize,
) -> Result<Vec<u8>, GameError> {
    let header = Header {
        saved,
        format: SAVE_FORMAT,
        version: env!("CARGO_PKG_VERSION").to_owned(),
        cards: cards.fingerprint(),
    };
    let mut bytes = serde_json::to_vec(&header).map_err(save_error)?;
    bytes.push(b'\n');
    serde_json::to_writer(&mut bytes, body).map_err(save_error)?;
    Ok(bytes)
}

/// 見出しを確かめ、中身の JSON を返す。
pub(crate) fn read<'a>(
    saved: Saved,
    cards: &Cards,
    bytes: &'a [u8],
) -> Result<&'a [u8], GameError> {
    let what = match saved {
        Saved::Game => "対戦を保存したものでない",
        Saved::InformationSet => "見えるものだけを保存したものでない",
    };
    let split = bytes.iter().position(|&byte| byte == b'\n');
    let (header, body) = split
        .and_then(|at| bytes.split_at_checked(at))
        .ok_or_else(|| GameError::Save(what.to_owned()))?;
    let header: Header = serde_json::from_slice(header).map_err(save_error)?;
    if header.saved != saved {
        return Err(GameError::Save(what.to_owned()));
    }
    if header.format != SAVE_FORMAT || header.version != env!("CARGO_PKG_VERSION") {
        return Err(GameError::Save(format!(
            "版 {}（形 {}）で保存したものは読めない",
            header.version, header.format
        )));
    }
    if header.cards != cards.fingerprint() {
        return Err(GameError::Save(
            "保存したときとカードの定義が違う".to_owned(),
        ));
    }
    Ok(body)
}
