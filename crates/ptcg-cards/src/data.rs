//! 基本データのファイルの形。tools/carddata が書き、[`crate::CardDb`] が読む。
//!
//! ここの型はファイルに書かれたとおりの値で、ID の重複や進化元の解決は確かめていない。
//! 確かめるのは [`crate::CardDb::new`]。
//! ルールが使う定義の型（弱点、抵抗力など）は `ptcg-engine` にあり、ここではそれを使う。

use ptcg_engine::{
    Attack, CardId, Damage, EnergyType, Hp, PrizeCount, Resistance, RetreatCost, Stage,
    TrainerKind, Weakness,
};
use serde::{Deserialize, Serialize};

use crate::db::EffectSlot;

/// ファイルの形の版。形を変えたら上げる。
pub const FORMAT_VERSION: u32 = 4;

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
    /// トレーナーズ
    Trainer(Trainer),
}

impl CardData {
    /// 公式のカード ID。
    #[must_use]
    pub fn id(&self) -> CardId {
        match self {
            CardData::Pokemon(p) => p.id,
            CardData::BasicEnergy(e) => e.id,
            CardData::Trainer(t) => t.id,
        }
    }

    /// カードの表記の名前。
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            CardData::Pokemon(p) => &p.name,
            CardData::BasicEnergy(e) => &e.name,
            CardData::Trainer(t) => &t.name,
        }
    }

    /// カードの中の位置の効果文。位置が無ければ `None`。
    #[must_use]
    pub fn effect_text(&self, slot: EffectSlot) -> Option<&str> {
        match (self, slot) {
            (CardData::Pokemon(p), EffectSlot::Attack(i)) => {
                Some(&p.attacks.get(usize::from(i.0))?.text)
            }
            (CardData::Pokemon(p), EffectSlot::Ability(i)) => {
                Some(&p.abilities.get(usize::from(i.0))?.text)
            }
            (CardData::Trainer(t), EffectSlot::Trainer) => Some(&t.text),
            (CardData::Pokemon(_), EffectSlot::Trainer)
            | (CardData::BasicEnergy(_), _)
            | (CardData::Trainer(_), EffectSlot::Attack(_) | EffectSlot::Ability(_)) => None,
        }
    }

    /// エキスパンションの記号。
    #[must_use]
    pub fn expansion(&self) -> &str {
        match self {
            CardData::Pokemon(p) => &p.expansion,
            CardData::BasicEnergy(e) => &e.expansion,
            CardData::Trainer(t) => &t.expansion,
        }
    }

    /// 使えるレギュレーション。
    #[must_use]
    pub fn regulations(&self) -> &[Regulation] {
        match self {
            CardData::Pokemon(p) => &p.regulations,
            CardData::BasicEnergy(e) => &e.regulations,
            CardData::Trainer(t) => &t.regulations,
        }
    }
}

/// 公式のレギュレーション。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Regulation {
    /// スタンダード
    Standard,
    /// エクストラ
    Extra,
    /// 殿堂
    HallOfFame,
}

/// ポケモン。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pokemon {
    /// 公式のカード ID。
    pub id: CardId,
    /// カードの表記の名前。空白の並びは半角 1 つにそろえてある。
    pub name: String,
    /// エキスパンションの記号（`SV1S`、`M1L` など）。
    pub expansion: String,
    /// 使えるレギュレーション。昇順で重複は無い。
    pub regulations: Vec<Regulation>,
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
    /// 特性。並びはカードの表記どおり。
    #[serde(default)]
    pub abilities: Vec<PokemonAbility>,
    /// ワザ。並びはカードの表記どおり。
    pub attacks: Vec<PokemonAttack>,
    /// 進化元の名前。たねは `None`。
    pub evolves_from: Option<String>,
    /// きぜつしたときに相手がとるサイドの枚数。
    pub prizes: PrizeCount,
}

/// ポケモンのワザ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonAttack {
    /// ワザの名前。
    pub name: String,
    /// 空ならエネルギーなしで使える。
    pub cost: Vec<EnergyType>,
    /// ダメージの表記が無いワザは `None`。
    pub damage: Option<Damage>,
    /// 効果文。公式の表記のまま。効果文の無いワザは空。
    #[serde(default)]
    pub text: String,
}

impl PokemonAttack {
    /// ルールが使う形。効果文は効果の登録だけが使う。
    #[must_use]
    pub fn to_attack(&self) -> Attack {
        Attack {
            name: self.name.clone(),
            cost: self.cost.clone(),
            damage: self.damage,
        }
    }
}

/// ポケモンの特性。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonAbility {
    /// 特性の名前。
    pub name: String,
    /// 効果文。公式の表記のまま。
    pub text: String,
}

/// 基本エネルギー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BasicEnergy {
    /// 公式のカード ID。
    pub id: CardId,
    /// カードの表記の名前。
    pub name: String,
    /// エキスパンションの記号（`SV1S`、`M1L` など）。
    pub expansion: String,
    /// 使えるレギュレーション。昇順で重複は無い。
    pub regulations: Vec<Regulation>,
    /// 出すエネルギーのタイプ。
    #[serde(rename = "type")]
    pub energy_type: EnergyType,
}

/// トレーナーズ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trainer {
    /// 公式のカード ID。
    pub id: CardId,
    /// カードの表記の名前。
    pub name: String,
    /// エキスパンションの記号（`SV1S`、`M1L` など）。
    pub expansion: String,
    /// 使えるレギュレーション。昇順で重複は無い。
    pub regulations: Vec<Regulation>,
    /// グッズ、サポート、スタジアム、ポケモンのどうぐ。
    #[serde(rename = "trainer")]
    pub trainer_kind: TrainerKind,
    /// 効果文。公式の表記のまま。種類ごとのルールの文（「グッズは、自分の番に何枚でも使える。」など）は含まない。
    pub text: String,
}
