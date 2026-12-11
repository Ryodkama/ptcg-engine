//! 生成する基本データの形。ptcg-cards が serde で読む（#7）。

use ptcg_engine::CardId;
use serde::Serialize;

/// 出力の形の版。形を変えたら上げる。
pub(crate) const FORMAT_VERSION: u32 = 1;

/// 出力のファイル全体。カードは ID の昇順。
#[derive(Debug, Serialize)]
pub(crate) struct CardDataFile {
    pub(crate) v: u32,
    pub(crate) cards: Vec<CardData>,
}

/// 1 枚の基本データ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum CardData {
    Pokemon(Pokemon),
    BasicEnergy(BasicEnergy),
}

impl CardData {
    pub(crate) fn id(&self) -> CardId {
        match self {
            CardData::Pokemon(p) => p.id,
            CardData::BasicEnergy(e) => e.id,
        }
    }

    pub(crate) fn name(&self) -> &str {
        match self {
            CardData::Pokemon(p) => &p.name,
            CardData::BasicEnergy(e) => &e.name,
        }
    }
}

/// ポケモン。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Pokemon {
    pub(crate) id: CardId,
    pub(crate) name: String,
    pub(crate) stage: Stage,
    pub(crate) hp: Hp,
    #[serde(rename = "type")]
    pub(crate) pokemon_type: EnergyType,
    pub(crate) weakness: Option<Weakness>,
    pub(crate) resistance: Option<Resistance>,
    pub(crate) retreat: RetreatCost,
    pub(crate) attacks: Vec<Attack>,
    /// 進化元の名前。たねは `None`。同名グループへの解決は読み込むとき（#7）に行う。
    pub(crate) evolves_from: Option<String>,
}

/// 基本エネルギー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BasicEnergy {
    pub(crate) id: CardId,
    pub(crate) name: String,
    #[serde(rename = "type")]
    pub(crate) energy_type: EnergyType,
}

/// 進化段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    /// たね
    Basic,
    /// 1 進化
    Stage1,
    /// 2 進化
    Stage2,
}

/// ポケモンとエネルギーのタイプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EnergyType {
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct Hp(pub(crate) u16);

/// にげるためのエネルギーの数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct RetreatCost(pub(crate) u8);

/// 弱点。カードの表記は `×2` か `＋20`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Weakness {
    #[serde(rename = "type")]
    pub(crate) energy_type: EnergyType,
    #[serde(flatten)]
    pub(crate) modifier: WeaknessModifier,
}

/// 弱点で受けるダメージの変わり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum WeaknessModifier {
    /// `×2` なら 2
    Times(u16),
    /// `＋20` なら 20
    Plus(u16),
}

/// 抵抗力。カードの表記 `－30` を、減らす量 30 として持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Resistance {
    #[serde(rename = "type")]
    pub(crate) energy_type: EnergyType,
    pub(crate) minus: u16,
}

/// ワザ。並び順はカードの表記どおり。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Attack {
    pub(crate) name: String,
    /// 空ならエネルギーなしで使える。
    pub(crate) cost: Vec<EnergyType>,
    /// ダメージの表記が無いワザは `None`。
    pub(crate) damage: Option<Damage>,
}

/// ワザのダメージの表記。`30＋` なら `base` が 30、`mark` が `Plus`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Damage {
    pub(crate) base: u16,
    pub(crate) mark: Option<DamageMark>,
}

/// ダメージの後の記号。増やし方や減らし方は効果文が決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DamageMark {
    /// ＋
    Plus,
    /// ×
    Times,
    /// －
    Minus,
}
