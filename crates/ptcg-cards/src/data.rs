//! 基本データのファイルの形。tools/carddata が書き、[`crate::CardDb`] が読む。
//!
//! ここの型はファイルに書かれたとおりの値で、ID の重複や進化元の解決は確かめていない。
//! 確かめるのは [`crate::CardDb::new`]。
//! ルールが使う定義の型（弱点、抵抗力、ワザなど）は `ptcg-engine` にあり、ここではそれを使う。

use ptcg_engine::{
    Attack, CardId, EnergyType, Hp, PrizeCount, Resistance, RetreatCost, Stage, Weakness,
};
use serde::{Deserialize, Serialize};

/// ファイルの形の版。形を変えたら上げる。
pub const FORMAT_VERSION: u32 = 2;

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
    /// きぜつしたときに相手がとるサイドの枚数。
    pub prizes: PrizeCount,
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
