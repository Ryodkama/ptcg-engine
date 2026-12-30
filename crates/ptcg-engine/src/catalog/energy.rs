//! 特殊エネルギーの定義：ついているあいだに働くタイプと個数、つけられるポケモン、ついているあいだの効果。
//!
//! どれもポケモンについているあいだだけ働く（「ポケモンについているかぎり」）。場の外にある特殊エネルギーは、
//! どのタイプのエネルギーでもない（公式 Q&A のビリジオンEX「エメラルドスラッシュ」とプリズムエネルギー）。

use serde::{Deserialize, Serialize};

use super::{CardTag, EnergyType, Passive, Trigger};

/// 特殊エネルギー 1 枚の定義。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialEnergyDef {
    /// 働くタイプと個数。条件を満たすもののうち、最後のものが働く。
    pub provisions: Vec<Provision>,
    /// つけられるポケモン。`None` ならどのポケモンにもつけられる。ほかのポケモンについているなら、
    /// トラッシュする。
    pub attach_to: Option<AttachTo>,
    /// ついているあいだ働く効果。「このカードをつけているポケモン」が [`super::Recipients::This`]。
    pub passives: Vec<Passive>,
    /// 出来事に合わせて働く効果。「このポケモン」は、ついているポケモン。
    pub triggers: Vec<Trigger>,
    /// 番の終わりにトラッシュするなら、どの番か。
    pub discarded_at_end_of_turn: Option<DiscardTurn>,
    /// 手札からポケモンにつけるときに、手札からトラッシュするほかのカードの枚数。足りなければ、つけられない。
    pub hand_cost: u8,
    /// 「自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に、このカードを自分の
    /// ポケモンにつけてよい」か。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attachable_as_prize: bool,
    /// 「場からトラッシュされるとき、トラッシュせず、手札にもどす」か。必ずもどす（公式 Q&A のリサイクルエネルギー）。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub returned_when_discarded: bool,
}

impl SpecialEnergyDef {
    /// いつも `provides` の `units` 個ぶんとして働くだけの特殊エネルギー。
    #[must_use]
    pub fn new(provides: Provides, units: u8) -> Self {
        Self {
            provisions: vec![Provision::new(provides, units)],
            ..Self::default()
        }
    }
}

/// 特殊エネルギーを、終わりにトラッシュする番。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiscardTurn {
    /// 「自分の番の終わりに」。相手がつけたときは、ついているポケモンの持ち主の、次の番（公式 Q&A のネイティオ
    /// 「エナジーリープ」と「イグニッションエネルギー」）。
    Own,
    /// 「つけた番の終わりに」。相手がつけたときは、相手の番（公式 Q&A のブルンゲル「おせっかい」と
    /// 「ダブルアクアエネルギー」、イオルブ「ジャミングアタッチ」と「トリプル加速エネルギー」）。
    Attached,
}

/// 働くタイプと個数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provision {
    /// 働くタイプ。
    pub provides: Provides,
    /// 何個ぶんとして働くか（上級ガイド p.24、30）。
    pub units: u8,
    /// 働く条件。すべて満たすときに働く。空なら、いつも働く。
    pub when: Vec<ProvidesWhen>,
}

impl Provision {
    /// いつも働くもの。
    #[must_use]
    pub fn new(provides: Provides, units: u8) -> Self {
        Self {
            provides,
            units,
            when: Vec::new(),
        }
    }

    /// `when` をすべて満たすときだけ働くようにする。
    #[must_use]
    pub fn only_when(self, when: impl IntoIterator<Item = ProvidesWhen>) -> Self {
        Self {
            when: when.into_iter().collect(),
            ..self
        }
    }
}

/// エネルギーが働くタイプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provides {
    /// 1 つのタイプ。
    Type(EnergyType),
    /// すべてのタイプ。一部のタイプだけを働かせることはできない（上級ガイド p.43）。
    AllTypes,
    /// 2 つのタイプ（「超悪の2つのタイプのエネルギー」）。どちらのタイプのエネルギーとしても数え、ワザを使う
    /// ときは、1 個ごとにどちらかとして使う。
    TwoTypes(EnergyType, EnergyType),
    /// 並べたタイプのどれか（「草炎水の3つのタイプのエネルギー」）。数え方と使い方は [`Provides::TwoTypes`] と同じ。
    OfAnyType([Option<EnergyType>; 4]),
}

impl Provides {
    /// `energy_type` のエネルギーとして働くか。
    #[must_use]
    pub fn includes(self, energy_type: EnergyType) -> bool {
        match self {
            Provides::Type(own) => own == energy_type,
            Provides::AllTypes => true,
            Provides::TwoTypes(a, b) => a == energy_type || b == energy_type,
            Provides::OfAnyType(types) => types.contains(&Some(energy_type)),
        }
    }
}

/// [`Provision`] が働く条件。ついているポケモンは、いちばん上のカードで見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProvidesWhen {
    /// たねポケモンについている。
    OnBasic,
    /// 進化ポケモンについている。
    OnEvolved,
    /// 2 進化ポケモンについている。
    OnStage2,
    /// このタグを持たないポケモンについている（「「ルールを持つポケモン」をのぞく」）。
    OnPokemonWithout(CardTag),
    /// このタグを持つポケモンについている（「「ポケモンV・GX」についているなら」）。
    OnPokemonWith(CardTag),
    /// ついているポケモンの持ち主のサイドの残り枚数が、相手のサイドの残り枚数より多い。
    MorePrizesRemaining,
    /// ついているポケモンに、このカード以外の特殊エネルギーもついている。
    WithOtherSpecialEnergy,
    /// ついているポケモンの持ち主の場に、2 進化ポケモンがこの数以上いる。
    Stage2InPlay(u8),
}

/// 特殊エネルギーをつけられるポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachTo {
    /// このタグを持つポケモン（「「ロケット団のポケモン」にしかつけられず」）。
    Tagged(CardTag),
    /// このタイプを持つポケモン（「ドラゴンポケモンにしかつけられず」）。効果で足されたタイプも数える。
    OfType(EnergyType),
    /// 進化ポケモン。いちばん上のカードで判定する。
    Evolved,
}
