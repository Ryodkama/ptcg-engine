//! ポケモンの、ワザ、ダメージ計算、きぜつに使う定義（最大 HP、タイプ、弱点、抵抗力、ワザ、
//! とられるサイドの枚数）。
//!
//! 形は基本データのファイルと同じで、`ptcg-cards` はこの型でファイルを読む（#15 の決まり）。

use serde::{Deserialize, Serialize};

use super::{CardTags, EnergyType, Hp, PrizeCount};

/// ポケモンの、ワザ、ダメージ計算、きぜつに使う定義。[`super::CardCatalog::pokemon`] が返す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PokemonStats<'a> {
    /// 最大 HP。
    pub hp: Hp,
    /// ポケモンのタイプ。
    pub types: PokemonTypes,
    /// 弱点。無ければ `None`。
    pub weakness: Option<Weakness>,
    /// 抵抗力。無ければ `None`。
    pub resistance: Option<Resistance>,
    /// ワザ。並び順はカードの表記どおりで、[`crate::AttackIndex`] はこの並びの位置。
    pub attacks: &'a [Attack],
    /// きぜつしたときに相手がとるサイドの枚数。
    pub prizes: PrizeCount,
    /// ポケモンex、テラスタル、持ち主などのタグ。
    pub tags: CardTags,
}

/// カードに書かれている、ポケモンの 1 つか 2 つのタイプ。
///
/// 2 つあるポケモンは、どちらのタイプのポケモンとしてもあつかう（公式 Q&A の、デュアルタイプのボルケニオンEX と
/// シャンデラ「ソウルバーナー」、ダーテングとロイヤルマスク）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PokemonTypes {
    first: EnergyType,
    second: Option<EnergyType>,
}

impl PokemonTypes {
    /// `first` と、あれば `second`。同じタイプなら 1 つにする。
    #[must_use]
    pub fn new(first: EnergyType, second: Option<EnergyType>) -> Self {
        Self {
            first,
            second: second.filter(|&second| second != first),
        }
    }

    /// `wanted` のタイプのポケモンか。
    #[must_use]
    pub fn contains(self, wanted: EnergyType) -> bool {
        self.first == wanted || self.second == Some(wanted)
    }

    /// カードに並んでいる順。
    pub fn iter(self) -> impl Iterator<Item = EnergyType> {
        std::iter::once(self.first).chain(self.second)
    }
}

impl From<EnergyType> for PokemonTypes {
    fn from(only: EnergyType) -> Self {
        Self::new(only, None)
    }
}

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

/// ワザ。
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
