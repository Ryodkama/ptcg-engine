//! 基本データのファイルの形。tools/carddata が書き、[`crate::CardDb`] が読む。
//!
//! ここの型はファイルに書かれたとおりの値で、ID の重複や進化元の解決は確かめていない。
//! 確かめるのは [`crate::CardDb::new`]。
//! ルールが使う定義の型（弱点、抵抗力など）は `ptcg-engine` にあり、ここではそれを使う。

use ptcg_engine::{
    Attack, CardId, CardTags, Damage, EnergyType, Hp, PrizeCount, Resistance, RetreatCost, Stage,
    TrainerKind, Weakness,
};
use serde::{Deserialize, Serialize};

/// ファイルの形の版。形を変えたら上げる。
pub const FORMAT_VERSION: u32 = 16;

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
    /// 特殊エネルギー
    SpecialEnergy(SpecialEnergy),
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
            CardData::SpecialEnergy(e) => e.id,
            CardData::Trainer(t) => t.id,
        }
    }

    /// カードの表記の名前。
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            CardData::Pokemon(p) => &p.name,
            CardData::BasicEnergy(e) => &e.name,
            CardData::SpecialEnergy(e) => &e.name,
            CardData::Trainer(t) => &t.name,
        }
    }

    /// エキスパンションの記号。
    #[must_use]
    pub fn expansion(&self) -> &str {
        match self {
            CardData::Pokemon(p) => &p.expansion,
            CardData::BasicEnergy(e) => &e.expansion,
            CardData::SpecialEnergy(e) => &e.expansion,
            CardData::Trainer(t) => &t.expansion,
        }
    }

    /// 使えるレギュレーション。
    #[must_use]
    pub fn regulations(&self) -> &[Regulation] {
        match self {
            CardData::Pokemon(p) => &p.regulations,
            CardData::BasicEnergy(e) => &e.regulations,
            CardData::SpecialEnergy(e) => &e.regulations,
            CardData::Trainer(t) => &t.regulations,
        }
    }

    /// 書かれているワザ。並びはカードの表記どおり。ポケモンか、ワザを持つどうぐのもの。
    #[must_use]
    pub fn attacks(&self) -> &[PokemonAttack] {
        match self {
            CardData::Pokemon(p) => &p.attacks,
            CardData::Trainer(t) => &t.attacks,
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => &[],
        }
    }

    /// 書かれている特性。並びはカードの表記どおり。ポケモンか化石か、特性を持つどうぐのもの。
    #[must_use]
    pub fn abilities(&self) -> &[PokemonAbility] {
        match self {
            CardData::Pokemon(p) => &p.abilities,
            CardData::Trainer(t) => (t.fossil.as_ref()).map_or(&t.abilities, |f| &f.abilities),
            CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => &[],
        }
    }

    /// 書かれている古代能力。ポケモンだけが持つ。
    #[must_use]
    pub fn ancient_trait(&self) -> Option<&AncientTrait> {
        match self {
            CardData::Pokemon(p) => p.ancient_trait.as_ref(),
            CardData::Trainer(_) | CardData::BasicEnergy(_) | CardData::SpecialEnergy(_) => None,
        }
    }

    /// 印刷された区分のタグ。基本エネルギーに付く区分は無い。
    #[must_use]
    pub fn tags(&self) -> CardTags {
        match self {
            CardData::Pokemon(p) => p.tags,
            CardData::BasicEnergy(_) => CardTags::default(),
            CardData::SpecialEnergy(e) => e.tags,
            CardData::Trainer(t) => t.tags,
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
    /// 2 つのタイプを持つポケモンの、2 つ目のタイプ。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second_type: Option<EnergyType>,
    /// 弱点。無ければ `None`。
    pub weakness: Option<Weakness>,
    /// 抵抗力。無ければ `None`。
    pub resistance: Option<Resistance>,
    /// にげるためのエネルギーの数。
    pub retreat: RetreatCost,
    /// 古代能力。特性ではないので、特性をなくす効果は受けず、特性を持つポケモンにも数えない。無ければ `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ancient_trait: Option<AncientTrait>,
    /// 特性。並びはカードの表記どおり。
    #[serde(default)]
    pub abilities: Vec<PokemonAbility>,
    /// ワザ。並びはカードの表記どおり。
    pub attacks: Vec<PokemonAttack>,
    /// 進化元の名前。たねは `None`。
    pub evolves_from: Option<String>,
    /// きぜつしたときに相手がとるサイドの枚数。
    pub prizes: PrizeCount,
    /// 何枚かを組み合わせて 1 匹になるカードなら、同じ刷りのすべての種類の ID（このカードも含む）。はじめの 1 枚が、場の
    /// ポケモンを表す。1 枚で 1 匹になるカードは空。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub union_parts: Vec<CardId>,
    /// ポケモンex、テラスタルなどの、印刷された区分のタグ。持ち主は名前から決まるので書かない
    /// （[`crate::owner_of`]）。
    #[serde(default)]
    pub tags: CardTags,
}

/// ポケモンのワザ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PokemonAttack {
    /// ワザの名前。
    pub name: String,
    /// 空ならエネルギーなしで使える。`extra_cost` の「＋」は含まない。
    pub cost: Vec<EnergyType>,
    /// コストの終わりに「＋」があるか。TAG TEAM の GX ワザの、「追加で雷エネルギーが3個ついているなら、」の
    /// ような文の印。無くてもワザは使える。追加に要るエネルギーのタイプと個数は `text` が決める。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub extra_cost: bool,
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

/// 古代能力（「Ωバリア」など）。1 匹が持つのは 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AncientTrait {
    /// 名前。ギリシャ文字の読みがなは含まない。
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

/// 特殊エネルギー。働くタイプと個数、つけられるポケモン、ついているあいだの効果は、どれも効果文から決まる
/// ので、効果文だけを持つ（docs/design-cards.md 4 章）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialEnergy {
    /// 公式のカード ID。
    pub id: CardId,
    /// カードの表記の名前。
    pub name: String,
    /// エキスパンションの記号（`SV1S`、`M1L` など）。
    pub expansion: String,
    /// 使えるレギュレーション。昇順で重複は無い。
    pub regulations: Vec<Regulation>,
    /// ACE SPEC などの、印刷された区分のタグ。
    #[serde(default)]
    pub tags: CardTags,
    /// 効果文。公式の表記のまま。
    pub text: String,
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
    /// ACE SPEC、「古代」などの、印刷された区分のタグ。
    #[serde(default)]
    pub tags: CardTags,
    /// 効果文。公式の表記のまま。種類ごとのルールの文（「グッズは、自分の番に何枚でも使える。」など）は含まない。
    pub text: String,
    /// 化石が、場に出ているときの値。化石でなければ `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fossil: Option<Fossil>,
    /// 「このカードに書かれているワザ」。無ければ空。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attacks: Vec<PokemonAttack>,
    /// どうぐを付けたポケモンが使える特性（「このVSTARパワーを使える」）。無ければ空。化石の特性は [`Fossil`] が持つ。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<PokemonAbility>,
    /// 「2種類を組み合わせて、1枚のスタジアムとして場に出す」スタジアムの、組み合わせるもう 1 種類のカード。
    /// 1 枚で出せるなら `None`。
    ///
    /// 公式のデータでは 2 種類が 1 つの ID なので、ID の小さい方が公式のカード ID、大きい方が、公式に無い ID に
    /// なる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stadium_partner: Option<CardId>,
}

/// たねポケモンとして場に出せるトレーナーズ（「古びたねっこの化石」など）の、場に出ているときの値。弱点、
/// 抵抗力、ワザ、にげるためのエネルギーは無く、とられるサイドは 1 枚。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fossil {
    /// 最大 HP。
    pub hp: Hp,
    /// ポケモンのタイプ。
    #[serde(rename = "type")]
    pub pokemon_type: EnergyType,
    /// 特性。並びはカードの表記どおり。
    pub abilities: Vec<PokemonAbility>,
}
