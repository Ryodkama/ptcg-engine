//! ptcg-ai-toolkit の公式データの形。読むだけで、使わない項目は読み飛ばす。
//!
//! 形は ptcg-ai-toolkit の docs/DESIGN.md 3 章（`pkhof-cards.json`、`card-texts.json`、
//! `evolutions.json`）。

use std::collections::BTreeMap;

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer};

/// カードの索引（`pkhof-cards.json`）。
#[derive(Debug, Deserialize)]
pub(crate) struct Index {
    pub(crate) cards: Vec<IndexCard>,
    /// ポケモンの詳細。キーはカード ID の文字列。
    #[serde(default)]
    pub(crate) det: BTreeMap<String, Detail>,
}

/// 索引の 1 枚：`[カード ID, 名前, エキスパンション記号, 画像ファイル名]`。
#[derive(Debug, Deserialize)]
pub(crate) struct IndexCard(
    pub(crate) u32,
    pub(crate) String,
    pub(crate) String,
    pub(crate) String,
);

/// ポケモンの詳細：
/// `[タイプ, 進化段階, HP, 図鑑番号, カード番号, [特性名], [[ワザ名, ダメージ]]]`。
#[derive(Debug, Deserialize)]
pub(crate) struct Detail(
    pub(crate) String,
    pub(crate) String,
    pub(crate) u32,
    IgnoredAny,
    IgnoredAny,
    pub(crate) Vec<String>,
    pub(crate) Vec<(String, String)>,
);

impl Detail {
    pub(crate) fn pokemon_type(&self) -> &str {
        &self.0
    }

    pub(crate) fn stage(&self) -> &str {
        &self.1
    }

    pub(crate) fn hp(&self) -> u32 {
        self.2
    }

    pub(crate) fn ability_names(&self) -> &[String] {
        &self.5
    }

    pub(crate) fn attacks(&self) -> &[(String, String)] {
        &self.6
    }

    /// 画像ファイル名が `_P_` の基本エネルギーは、タイプが空で HP が 0 の詳細を持つ。
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty() && self.2 == 0
    }
}

/// 効果文のデータ（`card-texts.json`）。
#[derive(Debug, Deserialize)]
pub(crate) struct Texts {
    pub(crate) cards: BTreeMap<String, CardText>,
}

/// 1 枚の効果文のデータ。
///
/// 弱点・抵抗力は、表があれば `null` でもキーが書かれる。キーが無いことと `null` を
/// 区別するため `Option<Option<_>>` で受ける。
#[derive(Debug, Deserialize)]
pub(crate) struct CardText {
    #[serde(default, deserialize_with = "present")]
    pub(crate) weakness: Option<Option<TypeValue>>,
    #[serde(default, deserialize_with = "present")]
    pub(crate) resistance: Option<Option<TypeValue>>,
    pub(crate) retreat: Option<u8>,
    #[serde(default)]
    pub(crate) attacks: Vec<TextAttack>,
}

/// 弱点・抵抗力：`{"type": タイプのコード, "value": "×2" など}`。
#[derive(Debug, Deserialize)]
pub(crate) struct TypeValue {
    #[serde(rename = "type")]
    pub(crate) energy_type: String,
    pub(crate) value: String,
}

/// 効果文のデータのワザ。
#[derive(Debug, Deserialize)]
pub(crate) struct TextAttack {
    pub(crate) name: String,
    pub(crate) cost: Vec<String>,
    pub(crate) damage: String,
    /// GX ワザなど、見出しが「ワザ」でない節のときだけある。
    pub(crate) section: Option<String>,
}

/// 進化の系統（`evolutions.json`）。
#[derive(Debug, Deserialize)]
pub(crate) struct Evolutions {
    pub(crate) v: u32,
    pub(crate) cards: BTreeMap<String, Evolution>,
}

/// 1 枚の進化の系統。名前はページの表記のまま。
#[derive(Debug, Deserialize)]
pub(crate) struct Evolution {
    pub(crate) from: Vec<String>,
    /// たねから順に、段ごとの名前。
    pub(crate) line: Vec<Vec<String>>,
}

/// キーがあれば、値が `null` でも `Some` にする。
fn present<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}
