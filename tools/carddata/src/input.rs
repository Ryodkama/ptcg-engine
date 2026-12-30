//! ptcg-ai-toolkit の公式データの形。読むだけで、使わない項目は読み飛ばす。
//!
//! 形は ptcg-ai-toolkit の docs/DESIGN.md 3 章（`pkhof-cards.json`、`card-texts.json`、
//! `evolutions.json`、`regulations.json`）。
//!
//! カード ID をキーにした記録は、ファイルを読むときは JSON の値のまま持ち、使うときに
//! 1 件ずつ型にする。1 件の形の誤りを、ファイル全体ではなくそのカードのエラーにするため。

use std::collections::BTreeMap;

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// カード ID の文字列をキーにした記録。
pub(crate) type Records = BTreeMap<String, Value>;

/// `key` の記録を型にする。記録が無ければ `None`。
pub(crate) fn record<T: DeserializeOwned>(
    records: &Records,
    key: &str,
) -> Option<Result<T, serde_json::Error>> {
    records.get(key).map(T::deserialize)
}

/// カードの索引（`pkhof-cards.json`）。
#[derive(Debug, Deserialize)]
pub(crate) struct Index {
    pub(crate) cards: Vec<IndexCard>,
    /// ポケモンの詳細（[`Detail`]）。
    #[serde(default)]
    pub(crate) det: Records,
    /// 種類のコード（`tr` グッズ、`sp` サポートなど）→ カード ID。
    #[serde(default)]
    pub(crate) tk: BTreeMap<String, Vec<u32>>,
    /// 公式のカード検索の区分のコード（`ancient`「古代」、`v` ポケモンV など）→ カード ID。種類とは別に付く。
    #[serde(default)]
    pub(crate) grp: BTreeMap<String, Vec<u32>>,
    /// 検索に出てこない別の刷りのカード ID（文字列）→ 代表のカード ID（`u32`）。
    #[serde(default)]
    pub(crate) alt: Records,
}

impl Index {
    /// 索引に無いカード `more` を足す。詳細は、もとのものを変えない。
    pub(crate) fn add(&mut self, more: Index) {
        self.cards.extend(more.cards);
        add_records(&mut self.det, more.det);
    }
}

/// `more` の記録を足す。もとにある記録は変えない。
pub(crate) fn add_records(records: &mut Records, more: Records) {
    for (key, value) in more {
        records.entry(key).or_insert(value);
    }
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
    /// [`CardText`]
    pub(crate) cards: Records,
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
    #[serde(default)]
    pub(crate) abilities: Vec<TextAbility>,
    /// 特別なルール（「ポケモンexがきぜつしたとき、相手はサイドを2枚とる。」など）。
    #[serde(default)]
    pub(crate) rules: Vec<String>,
    /// トレーナーズの効果文と、種類ごとのルールの文。
    #[serde(default)]
    pub(crate) texts: Vec<String>,
    /// 最初の見出しより前の注記（テラスタルの「ベンチにいるかぎり…」）。
    #[serde(default)]
    pub(crate) notes: Vec<String>,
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
    /// 効果文。効果文の無いワザは空。
    pub(crate) text: String,
    pub(crate) cost: Vec<String>,
    pub(crate) damage: String,
    /// GX ワザなど、見出しが「ワザ」でない節のときだけある。
    pub(crate) section: Option<String>,
}

/// 効果文のデータの特性。
#[derive(Debug, Deserialize)]
pub(crate) struct TextAbility {
    pub(crate) name: String,
    pub(crate) text: String,
    /// ポケパワー、ポケボディーなど、見出しが「特性」でない節のときだけある。
    pub(crate) section: Option<String>,
}

/// 進化の系統（`evolutions.json`）。
#[derive(Debug, Deserialize)]
pub(crate) struct Evolutions {
    pub(crate) v: u32,
    /// [`Evolution`]
    pub(crate) cards: Records,
}

/// 1 枚の進化の系統。名前はページの表記のまま。
#[derive(Debug, Deserialize)]
pub(crate) struct Evolution {
    pub(crate) from: Vec<String>,
    /// たねから順に、段ごとの名前。
    pub(crate) line: Vec<Vec<String>>,
}

/// レギュレーションごとの、使えるカードの ID（`regulations.json`）。
#[derive(Debug, Deserialize)]
pub(crate) struct Regulations {
    pub(crate) standard: Vec<u32>,
    pub(crate) extra: Vec<u32>,
    /// 殿堂レギュレーション
    pub(crate) hall: Vec<u32>,
}

/// キーがあれば、値が `null` でも `Some` にする。
fn present<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    T::deserialize(deserializer).map(Some)
}
