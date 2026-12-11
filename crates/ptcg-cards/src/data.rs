//! 基本データのファイルの形。tools/carddata が書き、[`crate::CardDb`] が読む。
//!
//! ここの型はファイルに書かれたとおりの値で、ID の重複や進化元の解決は確かめていない。
//! 確かめるのは [`crate::CardDb::new`]。

use ptcg_engine::CardId;
use serde::{Deserialize, Serialize};

/// ファイルの形の版。形を変えたら上げる。
pub const FORMAT_VERSION: u32 = 1;

/// ファイル全体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDataFile {
    /// 形の版。[`FORMAT_VERSION`] だけを読める。
    pub v: u32,
    /// carddata は ID の昇順に書く。
    pub cards: Vec<CardData>,
}

/// 1 枚の基本データ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CardData {
    /// ポケモン
    Pokemon(Pokemon),
    /// 基本エネルギー
    BasicEnergy(BasicEnergy),
}

impl CardData {
    /// 公式のカード ID。
    #[must_use]
    pub fn id(&self) -> CardId {
        match self {
            CardData::Pokemon(p) => p.id,
            CardData::BasicEnergy(e) => e.id,
        }
    }

    /// カードの表記の名前。
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            CardData::Pokemon(p) => &p.name,
            CardData::BasicEnergy(e) => &e.name,
        }
    }
}

/// ポケモン。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pokemon {
    /// 公式のカード ID。
    pub id: CardId,
    /// カードの表記の名前。空白の並びは半角 1 つにそろえてある。
    pub name: String,
    /// 進化段階。
    pub stage: Stage,
    /// 最大 HP。
    pub hp: Hp,
    /// ポケモンのタイプ。
    #[serde(rename = "type")]
    pub pokemon_type: EnergyType,
    /// 弱点。無ければ `None`。
    pub weakness: Option<Weakness>,
    /// 抵抗力。無ければ `None`。
    pub resistance: Option<Resistance>,
    /// にげるためのエネルギーの数。
    pub retreat: RetreatCost,
    /// ワザ。
    pub attacks: Vec<Attack>,
    /// 進化元の名前。たねは `None`。
    pub evolves_from: Option<String>,
}

/// 基本エネルギー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasicEnergy {
    /// 公式のカード ID。
    pub id: CardId,
    /// カードの表記の名前。
    pub name: String,
    /// 出すエネルギーのタイプ。
    #[serde(rename = "type")]
    pub energy_type: EnergyType,
}

/// 進化段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// たね
    Basic,
    /// 1 進化
    Stage1,
    /// 2 進化
    Stage2,
}

/// ポケモンとエネルギーのタイプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnergyType {
    /// 草
    Grass,
    /// 炎
    Fire,
    /// 水
    Water,
    /// 雷
    Lightning,
    /// 超
    Psychic,
    /// 闘
    Fighting,
    /// 悪
    Darkness,
    /// 鋼
    Metal,
    /// ドラゴン
    Dragon,
    /// フェアリー
    Fairy,
    /// 無色
    Colorless,
}

/// 最大 HP。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hp(pub u16);

/// にげるためのエネルギーの数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RetreatCost(pub u8);

/// 弱点。カードの表記は `×2` か `＋20`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawWeakness")]
pub struct Weakness {
    /// 弱点のタイプ。
    #[serde(rename = "type")]
    pub energy_type: EnergyType,
    /// ダメージの変わり方。
    #[serde(flatten)]
    pub modifier: WeaknessModifier,
}

/// 弱点で受けるダメージの変わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaknessModifier {
    /// `×2` なら 2
    Times(u16),
    /// `＋20` なら 20
    Plus(u16),
}

/// 弱点を読むときの形。flatten した enum では、`times` と `plus` の両方があっても
/// 片方が黙って捨てられるため、ここでちょうど一方だけを受け付ける。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWeakness {
    #[serde(rename = "type")]
    energy_type: EnergyType,
    times: Option<u16>,
    plus: Option<u16>,
}

impl TryFrom<RawWeakness> for Weakness {
    type Error = &'static str;

    fn try_from(raw: RawWeakness) -> Result<Self, Self::Error> {
        let modifier = match (raw.times, raw.plus) {
            (Some(n), None) => WeaknessModifier::Times(n),
            (None, Some(n)) => WeaknessModifier::Plus(n),
            (Some(_), Some(_)) | (None, None) => {
                return Err("弱点には times と plus のちょうど一方が要る");
            }
        };
        Ok(Self {
            energy_type: raw.energy_type,
            modifier,
        })
    }
}

/// 抵抗力。カードの表記 `－30` を、減らす量 30 として持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resistance {
    /// 抵抗力のタイプ。
    #[serde(rename = "type")]
    pub energy_type: EnergyType,
    /// 減らすダメージの量。
    pub minus: u16,
}

/// ワザ。並び順はカードの表記どおり。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attack {
    /// ワザの名前。
    pub name: String,
    /// 空ならエネルギーなしで使える。
    pub cost: Vec<EnergyType>,
    /// ダメージの表記が無いワザは `None`。
    pub damage: Option<Damage>,
}

/// ワザのダメージの表記。`30＋` なら `base` が 30、`mark` が `Plus`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Damage {
    /// 記号の前の数。
    pub base: u16,
    /// 数の後の記号。無ければ `None`。
    pub mark: Option<DamageMark>,
}

/// ダメージの後の記号。増やし方や減らし方は効果文が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageMark {
    /// ＋
    Plus,
    /// ×
    Times,
    /// －
    Minus,
}
