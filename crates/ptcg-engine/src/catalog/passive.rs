//! 場にあるかぎり働く効果（継続効果）の定義（docs/design-effects.md 8 章）。
//!
//! カードの定義が持つ形で、効果の木（#78）とカードの登録（#84 以降）がこの値を作る。
//! 派生値の計算（`derived`）が、場にある出どころからこの値を集めて適用する。

use serde::{Deserialize, Serialize};

use super::trigger::{Declared, Trigger};
use super::{Activated, CardTag, CardTags, EnergyType, Stage, TrainerKind};
use crate::condition::SpecialCondition;
use crate::ids::{AttackIndex, AttackRef, CardId, PlayerId};
use crate::knockout::AttackKnockOut;

/// ポケモンの特性 1 つ。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ability {
    /// 特性の名前。「別の『●●』を使った番は使えない」の判定に使う（上級ガイド p.57〜58）。
    pub name: String,
    /// 特性を持つポケモンが場にいるかぎり働く効果。
    pub passives: Vec<Passive>,
    /// 番の中の行動として使う効果。使えない特性なら `None`。
    pub activated: Option<Activated>,
    /// 出来事に合わせて働く効果。
    pub triggers: Vec<Trigger>,
    /// 宣言して使う「〜したとき、1 回使える」効果。
    pub declared: Option<Declared>,
    /// 「このカードは、〜の効果によってしか場に出せない」。[`Effect::ReplaceCard`](crate::Effect::ReplaceCard)
    /// でだけ場に出せ、進化でも、ベンチに出す効果でも場に出せない。
    #[serde(default)]
    pub enters_only_by_replacing: bool,
}

/// 出どころが場にあるかぎり働く効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passive {
    /// 効果を受けるポケモン。
    pub recipients: Recipients,
    /// 効果の中身。
    pub effect: ContinuousEffect,
    /// 同じ効果が重なるか。
    pub stacking: Stacking,
    /// 働く条件。前の版の保存データには無いので、無ければいつも働く。
    #[serde(default)]
    pub condition: PassiveCondition,
}

impl Passive {
    /// `recipients` が受ける、重なる効果。
    #[must_use]
    pub fn new(recipients: Recipients, effect: ContinuousEffect) -> Self {
        Self {
            recipients,
            effect,
            stacking: Stacking::Stacks,
            condition: PassiveCondition::Always,
        }
    }

    /// `condition` を満たすあいだだけ働くようにする。
    #[must_use]
    pub fn only_while(self, condition: PassiveCondition) -> Self {
        Self { condition, ..self }
    }

    /// 「この特性の効果は重ならない」にする。
    #[must_use]
    pub fn once(self) -> Self {
        Self {
            stacking: Stacking::Once,
            ..self
        }
    }
}

/// 場にある継続効果が働く条件。派生値を求めるたびに判定する。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassiveCondition {
    /// 出どころが場にあるかぎり。
    #[default]
    Always,
    /// 特性を持つポケモンか、どうぐが付いているポケモンが、条件を満たすあいだ（「このポケモンが
    /// バトル場にいるかぎり」「このカードをつけているたねポケモンの」）。スタジアムでは働かない。
    Holder(FieldFilter),
    /// 出どころの持ち主のサイドの残り枚数が、相手のサイドの残り枚数より多いあいだ。
    MorePrizesRemaining,
    /// 条件に合う場のポケモンが、`count` 匹より少ないあいだ（「自分の場の●●が4匹以上のときにしか、
    /// ワザが使えない」「相手の場に●●がいないなら」）。
    FewerThan {
        /// 数える場のポケモン。
        filter: FieldFilter,
        /// 匹数。
        count: u8,
    },
    /// 特性を持つポケモンに、このカードと同じ名前のどうぐがついているあいだ（「このポケモンに「●●」が
    /// ついているかぎり」）。どうぐの効果がなくなっていても、ついていれば満たす。
    ToolAttached(CardId),
    /// 後攻プレイヤーの最初の番のあいだ。
    SecondPlayersFirstTurn,
    /// 場に、このカードと同じ名前のスタジアムが出ているあいだ。
    StadiumInPlay(CardId),
    /// 特性を持つポケモンに、どうぐがついているあいだ（「このポケモンに「ポケモンのどうぐ」がついている
    /// なら」）。どうぐの効果がなくなっていても、ついていれば満たす。
    AnyToolAttached,
}

/// 継続効果を受けるもの。「自分」「相手」は出どころの持ち主から見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Recipients {
    /// 特性を持つポケモンか、どうぐが付いているポケモン。スタジアムでは誰も受けない。
    This,
    /// 条件に合う場のポケモン。
    Field(FieldFilter),
    /// プレイヤー。[`ContinuousEffect::CannotPlay`] のようにプレイヤーにかかる効果だけが働き、
    /// ポケモンを守る効果では防げない（上級ガイド p.37）。
    Players(Whose),
}

/// 場のポケモンの絞り込み。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldFilter {
    /// どちらのプレイヤーのポケモンか。
    pub whose: Whose,
    /// バトル場かベンチか。
    pub position: Position,
    /// 「特性を持つポケモン」に限るか。特性がなくなっているポケモンは含まない（上級ガイド p.47）。
    pub with_ability: bool,
    /// 出どころのポケモン自身を除くか。
    pub exclude_this: bool,
    /// 「闘ポケモン」のように、このタイプのポケモンに限るか。タイプは、タイプを足す効果を
    /// 反映したもの（層 2）で比べる。特性をなくす効果（層 1）では、カードのタイプで比べる。
    pub pokemon_type: Option<EnergyType>,
    /// 「2進化ポケモン」のように、この進化段階のポケモンに限るか。いちばん上のカードで比べる。
    pub stage: Option<Stage>,
    /// 「「ルールを持つポケモン」をのぞく」のように、タグで限るか。いちばん上のカードで比べる。
    #[serde(default)]
    pub tag: Option<TagFilter>,
    /// 「鋼エネルギーがついている」のように、ついているエネルギーで限るか。
    #[serde(default)]
    pub energy: Option<EnergyFilter>,
    /// 「（「●●」をのぞく）」のように、このカードと同じ名前のポケモンを除くか。いちばん上のカードで
    /// 比べる。
    #[serde(default)]
    pub except_name: Option<CardId>,
}

/// [`FieldFilter::tag`] の、タグの条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TagFilter {
    /// このタグを持つ。
    With(CardTag),
    /// このタグを持たない。
    Without(CardTag),
    /// `with` を持ち、`except` を持たない（「「ルールを持つポケモン」（「未来」のポケモンをのぞく）」）。
    WithExcept {
        /// 持つタグ。
        with: CardTag,
        /// 持たないタグ。
        except: CardTag,
    },
}

/// [`FieldFilter::energy`] の、ついているエネルギーの条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnergyFilter {
    /// エネルギーがついている。
    Attached,
    /// エネルギーがついていない。
    NotAttached,
    /// 特殊エネルギーがついている。
    Special,
    /// このタイプとして働くエネルギーが、`count` 個以上ついている。すべてのタイプとして働くものも
    /// 数える（上級ガイド p.43）。
    AtLeast {
        /// タイプ。
        energy_type: EnergyType,
        /// 個数。
        count: u8,
    },
}

impl FieldFilter {
    /// `whose` の、`position` のポケモンすべて。
    #[must_use]
    pub fn new(whose: Whose, position: Position) -> Self {
        Self {
            whose,
            position,
            with_ability: false,
            exclude_this: false,
            pokemon_type: None,
            stage: None,
            tag: None,
            energy: None,
            except_name: None,
        }
    }

    /// `tag` の条件を満たすポケモンに限る。
    #[must_use]
    pub fn tagged(self, tag: TagFilter) -> Self {
        Self {
            tag: Some(tag),
            ..self
        }
    }

    /// `energy` の条件を満たすポケモンに限る。
    #[must_use]
    pub fn with_energy(self, energy: EnergyFilter) -> Self {
        Self {
            energy: Some(energy),
            ..self
        }
    }

    /// `card` と同じ名前のポケモンを除く。
    #[must_use]
    pub fn except_named(self, card: CardId) -> Self {
        Self {
            except_name: Some(card),
            ..self
        }
    }

    /// `pokemon_type` のポケモンに限る。
    #[must_use]
    pub fn of_type(self, pokemon_type: EnergyType) -> Self {
        Self {
            pokemon_type: Some(pokemon_type),
            ..self
        }
    }

    /// `stage` のポケモンに限る。
    #[must_use]
    pub fn of_stage(self, stage: Stage) -> Self {
        Self {
            stage: Some(stage),
            ..self
        }
    }
}

/// どちらのプレイヤーのポケモンか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Whose {
    /// 出どころの持ち主。
    Own,
    /// 出どころの持ち主の相手。
    Opponent,
    /// おたがい。
    Both,
}

/// 場の位置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Position {
    /// バトル場とベンチ。
    Any,
    /// バトル場。
    Active,
    /// ベンチ。
    Bench,
}

/// 同じ効果が重なるか（上級ガイド p.58）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stacking {
    /// 出どころの数だけ重なる。
    Stacks,
    /// 「この特性の効果は重ならない」。同じカードの同じ効果は、場に何匹いても 1 つぶんだけ働く。
    Once,
}

/// 継続効果の中身。層（docs/design-effects.md 8.2）ごとに並べる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContinuousEffect {
    /// 層 1：特性がすべてなくなる。
    NegateAbilities,
    /// 層 1：自身をきぜつさせる効果の特性（[`UseCost::KnockOutThis`](super::UseCost::KnockOutThis)）が
    /// なくなる。そのポケモンの特性は、ほかにあっても一緒になくなる。今のカードには、2 つ持つものが無い。
    NegateSelfKnockOutAbilities,
    /// 層 1：付いているどうぐの効果がなくなる。
    NegateTools,
    /// 層 1：ついている特殊エネルギーの効果がなくなり、無色エネルギーこの個数ぶんとして働く。スタジアムだけが
    /// 持つ。つけられるポケモンの制限は残る（公式の資料に記述なし）。
    NegateSpecialEnergy(u8),
    /// 層 2：タイプに `EnergyType` を足す。
    AddType(EnergyType),
    /// 層 2：最大 HP を増減する。
    MaxHp(i16),
    /// 層 2：弱点がなくなる。
    NoWeakness,
    /// 層 2：抵抗力がなくなる。
    NoResistance,
    /// 層 3：ワザに必要な【無】エネルギーを増減する。
    AttackCost(i8),
    /// 層 3：ワザに必要なエネルギーがなくなる。
    NoAttackCost,
    /// 層 3：にげるためのエネルギーを増減する。
    RetreatCost(i8),
    /// 層 3：にげるためのエネルギーがなくなる。
    NoRetreatCost,
    /// 層 4：できなくなる。
    Cannot(PokemonAction),
    /// 層 4：ルールでできないときでもできる。「できない」効果には負ける（上級ガイド p.17）。
    Can(PokemonAction),
    /// 層 4：場に出したか進化したその番でも、このタイプのポケモンに進化できる（「出したばかりの番
    /// でも草ポケモンに進化できる」）。進化先のタイプはカードのタイプで比べる。おたがいの最初の番の
    /// 制限は外さない（上級ガイド p.8）。
    EvolveOnEnteredTurn(EnergyType),
    /// 層 4：場に出したか進化したその番でも、おたがいの最初の番でも、進化できる（「このポケモンは、後攻
    /// プレイヤーの最初の番なら、出したばかりでも進化できる」）。
    EvolveAnyTurn,
    /// 層 4：先攻プレイヤーの最初の番でも、ワザが使える。ねむりとマヒの制限は外さない。
    AttackOnFirstTurn,
    /// 層 4：この並び順のワザが使えない（「【ワザ名】が使えない」、上級ガイド p.33）。ほかのワザは使える。
    CannotUseAttack(AttackIndex),
    /// 層 4：このワザと同じ名前のワザが使えない。ほかのカードに書かれているワザの
    /// [`ContinuousEffect::CannotUseAttack`] は、かけるときにこの形にする。
    CannotUseAttackOf(AttackRef),
    /// 層 4：ほかのカードに書かれているワザも使える（「進化前に持っていたワザを、すべて使える」）。必要な
    /// エネルギーは、そのワザのもの。
    UseAttacksOf(AttackLender),
    /// 層 4：ワザを 2 回連続で使える。
    AttackTwice {
        /// 自分のカードに書かれているワザだけか（「持っているワザを2回連続で使える」、公式 Q&A の
        /// カミッチュ「おまつりおんど」）。
        own_only: bool,
    },
    /// 層 4：ワザを使うとき、コインを 1 回投げ、ウラならそのワザは失敗（上級ガイド p.4〜5）。
    AttackNeedsHeads,
    /// 層 4：ワザのダメージを受けない（ダメージ計算の手順 6、上級ガイド p.6、34）。
    NoAttackDamage(DamageCondition),
    /// 層 4：この種類のポケモンからワザのダメージを受けない（「たねポケモンからワザのダメージを
    /// 受けない」）。判定の時期は [`ContinuousEffect::NoAttackDamage`] と同じ。
    NoAttackDamageFrom(AttackerKind),
    /// 層 4：相手のこの種類のポケモンからワザのダメージを受けない（「相手の「ポケモンex」からワザの
    /// ダメージを受けない」）。自分のワザのダメージは受ける。
    NoAttackDamageFromOpponents(AttackerKind),
    /// 層 4：ワザの効果を受けない（ワザの手順の段階 3 と 5 の命令ごと、上級ガイド p.34〜35）。
    NoAttackEffects(DamageCondition),
    /// 層 4：相手が手札から出して使ったこの種類のトレーナーズの効果を受けない。カードは使え、
    /// ほかのポケモンやプレイヤーへの部分は行う（上級ガイド p.65〜66）。
    NoTrainerEffects(TrainerKind),
    /// 層 4：特殊状態にならない。すでになっている特殊状態は回復しない。
    NoCondition(ConditionImmunity),
    /// 層 4：受けている特殊状態は、すべて回復する。[`ContinuousEffect::NoCondition`] と組み合わせる。
    /// きぜつを確かめるのと同じ時点で回復する。
    RecoversFrom(ConditionImmunity),
    /// 層 5：与えるワザのダメージを増減する（ダメージ計算の手順 2）。
    DamageDealt {
        /// 増減する量。
        amount: i16,
        /// 働く条件。
        when: DamageCondition,
    },
    /// 層 5：与えるワザのダメージのうち、相手のバトルポケモンへのものを増減する（ダメージ計算の
    /// 手順 2。「相手のバトルポケモンへのダメージは「+30」される」）。ベンチへのダメージには働かない。
    DamageToOpponentsActive(i16),
    /// 層 5：[`ContinuousEffect::DamageToOpponentsActive`] のうち、受けるポケモンがこのタグを持つ
    /// ときだけのもの（「相手のバトル場の「ポケモンex」へのダメージは「+30」される」）。
    DamageToOpponentsActiveWithTag {
        /// 増減する量。
        amount: i16,
        /// 受けるポケモンのタグ。いちばん上のカードで判定する。
        tag: CardTag,
    },
    /// 層 5：使うワザのダメージで、相手のバトルポケモンにかかっている効果を計算しない（ダメージ計算の
    /// 手順 5 と 6、上級ガイド p.20〜21）。ベンチへのダメージには働かない。
    IgnoresOpponentsActiveEffects,
    /// 層 5：受けるワザのダメージを増減する（ダメージ計算の手順 5）。
    DamageTaken {
        /// 増減する量。
        amount: i16,
        /// 働く条件。
        when: DamageCondition,
    },
    /// 層 4：プレイヤーが、手札からこの種類のトレーナーズを出して使えない。
    /// [`Recipients::Players`] と組み合わせる。
    CannotPlay(TrainerKind),
    /// 層 4：プレイヤーが、手札からこのタグのカードを出して使えない（「「ACE SPEC」のカードを出して
    /// 使えない」）。トレーナーズと、手札からつけるエネルギーに働く。効果でつけるときも同じ（公式 Q&A の
    /// ポリゴンZ「クレイジーコード」とレガシーエネルギー）。[`Recipients::Players`] と組み合わせる。
    CannotPlayWithTag(CardTag),
    /// 層 4：プレイヤーが、手札から特殊エネルギーを出してつけられない。効果で手札からつけることもできない
    /// （公式 Q&A のルリリ「ぴょんぴょんチャージ」とメガアブソルZex「ブラッディフィアー」は、山札からなら
    /// つけられるとする）。[`Recipients::Players`] と組み合わせる。
    CannotAttachSpecialEnergy,
    /// 層 5：ポケモンチェックで、特殊状態 `condition` でのせるダメカンの数を変える（上級ガイド p.59〜60）。
    ConditionCounters {
        /// 数を変える特殊状態。
        condition: CounterCondition,
        /// 変え方。
        change: CounterChange,
    },
    /// 置き換え：ワザのダメージを受けてきぜつするとき、きぜつせず、残り HP が 10 で残る
    /// （docs/design-effects.md 5 章）。ダメカンをのせるときに判定する。
    SurviveAttack {
        /// HP がまんたんの状態のときだけか。
        full_hp: bool,
        /// 働く条件。
        when: DamageCondition,
    },
    /// 置き換え：きぜつしたとき、トラッシュせず、ポケモンのカードを手札にもどす。ポケモン以外の
    /// カードはトラッシュする（きぜつの処理の手順 3）。
    KnockedOutToHand(KnockOutCondition),
    /// とられるサイドの枚数を増減する（きぜつの処理の手順 4）。
    PrizesTaken {
        /// 増減する枚数。
        amount: i8,
        /// 働く条件。
        when: KnockOutCondition,
    },
    /// [`ContinuousEffect::PrizesTaken`] と同じだが、対戦中、受けるポケモンの持ち主につき 1 回だけ働く
    /// （「対戦中、自分の「レガシーエネルギー」のこの効果は、1回しかはたらかない」）。特殊エネルギーだけが
    /// 持ち、名前が同じカードは合わせて 1 回と数える。
    PrizesTakenOncePerGame {
        /// 増減する枚数。
        amount: i8,
        /// 働く条件。
        when: KnockOutCondition,
    },
    /// 使うワザのダメージで相手のポケモンがきぜつしたなら、サイドを多くとる。サイドをとれないポケモンからは
    /// とれない（公式 Q&A のテツノカイナex「ごっつあんプリファイ」とヌケニン）。
    MorePrizes {
        /// 多くとる枚数。
        count: u8,
        /// きぜつしたポケモン。
        from: PrizeSource,
    },
    /// きぜつしても、相手はサイドをとれない。増減より優先する（きぜつの処理の手順 4）。
    NoPrizesTaken(KnockOutCondition),
    /// 置き換え：にげるためのエネルギーを、トラッシュせず手札にもどす。
    RetreatEnergyToHand,
}

/// [`ContinuousEffect::MorePrizes`] で、サイドを多くとる、きぜつした相手のポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrizeSource {
    /// バトルポケモン。ダメージを受けたときの場所で決める。
    Active,
    /// この進化段階のポケモン（「相手のたねポケモン」）。
    OfStage(Stage),
}

/// [`ContinuousEffect::UseAttacksOf`] で、ワザを使えるようになるカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AttackLender {
    /// このポケモンの進化前のカード。
    EvolvedFrom,
    /// 自分のベンチポケモン。
    OwnBench,
}

/// [`ContinuousEffect::NoCondition`] でならない特殊状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConditionImmunity {
    /// すべての特殊状態（「特殊状態にならない」）。
    All,
    /// この特殊状態だけ（「マヒにならない」など）。
    Only(SpecialCondition),
}

impl ConditionImmunity {
    /// `condition` にならないか。
    pub(crate) fn covers(self, condition: SpecialCondition) -> bool {
        match self {
            ConditionImmunity::All => true,
            ConditionImmunity::Only(only) => only == condition,
        }
    }
}

/// きぜつしたときの効果が働く条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnockOutCondition {
    /// どうきぜつしても。
    Any,
    /// ワザのダメージを受けてきぜつしたときだけ。
    AttackDamage(DamageCondition),
    /// バトル場で、ワザのダメージを受けてきぜつしたときだけ。ダメージを受けたときの場所で決め、ワザの
    /// 効果でベンチにもどっていてもよい（公式 Q&A のマタドガス「もろともボム」と「マジックウィップ」）。
    AttackDamageInActive(DamageCondition),
}

impl KnockOutCondition {
    /// `owner` のポケモンのきぜつに働くか。`attack` は、ワザのダメージを受けてきぜつしたときの記録。
    pub(crate) fn holds(self, attack: Option<AttackKnockOut>, owner: PlayerId) -> bool {
        match self {
            KnockOutCondition::Any => true,
            KnockOutCondition::AttackDamage(when) => {
                attack.is_some_and(|attack| when.holds(attack.user, owner))
            }
            KnockOutCondition::AttackDamageInActive(when) => {
                attack.is_some_and(|attack| attack.in_active && when.holds(attack.user, owner))
            }
        }
    }
}

/// ポケモンチェックでダメカンをのせる特殊状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterCondition {
    /// どく。通常は 1 個。
    Poisoned,
    /// やけど。通常は 2 個。
    Burned,
}

impl CounterCondition {
    /// 数を変える効果が無いときに、のせるダメカンの数（あそびかた「特殊状態」）。
    pub(crate) fn default_counters(self) -> u8 {
        match self {
            CounterCondition::Poisoned => 1,
            CounterCondition::Burned => 2,
        }
    }
}

/// 特殊状態でのせるダメカンの数の変え方。「個になる」のうち最も大きい数を 1 回使ってから、
/// 「個多くなる」を合計する（上級ガイド p.59〜60）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CounterChange {
    /// 「●個になる」。
    Become(u8),
    /// 「●個多くなる」。
    More(u8),
}

/// 継続効果で、できる・できないが変わる行動。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PokemonAction {
    /// ワザを使う。
    Attack,
    /// にげる。
    Retreat,
}

/// [`ContinuousEffect::NoAttackDamageFrom`] などで、ダメージを受けない相手の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackerKind {
    /// たねポケモン。
    Basic,
    /// たねポケモン（無色ポケモンをのぞく）。
    BasicExceptColorless,
    /// 進化ポケモン。
    Evolved,
    /// このタイプのポケモン。タイプを足す効果を反映したタイプで比べる。
    OfType(EnergyType),
    /// このタグを持つポケモン（「ポケモンex」）。
    WithTag(CardTag),
    /// 特性を持つポケモン。特性がなくなっているポケモンは含まない（上級ガイド p.47）。
    WithAbility,
}

/// ワザを使ったポケモンの、[`AttackerKind`] の判定に使う値。
#[derive(Debug, Clone, Copy)]
pub(crate) struct AttackerTraits<'a> {
    pub(crate) stage: Option<Stage>,
    pub(crate) types: &'a [EnergyType],
    pub(crate) tags: CardTags,
    pub(crate) has_ability: bool,
}

impl AttackerKind {
    /// `attacker` のポケモンを含むか。
    pub(crate) fn matches(self, attacker: AttackerTraits<'_>) -> bool {
        let basic = attacker.stage == Some(Stage::Basic);
        match self {
            AttackerKind::Basic => basic,
            AttackerKind::BasicExceptColorless => {
                basic && !attacker.types.contains(&EnergyType::Colorless)
            }
            AttackerKind::Evolved => attacker.stage.is_some() && !basic,
            AttackerKind::OfType(wanted) => attacker.types.contains(&wanted),
            AttackerKind::WithTag(tag) => attacker.tags.contains(tag),
            AttackerKind::WithAbility => attacker.has_ability,
        }
    }
}

/// ダメージの修正と、ワザのダメージや効果を受けない効果が働く条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageCondition {
    /// いつも。
    Always,
    /// 相手のポケモンとの間のワザだけ。自分のワザで自分のポケモンにダメージを与えるときは働かない（上級ガイド p.23）。
    OpponentsPokemon,
}

impl DamageCondition {
    /// `user` のワザを、`receiver` のポケモンが受けるときに働くか。
    pub(crate) fn holds(self, user: PlayerId, receiver: PlayerId) -> bool {
        match self {
            DamageCondition::Always => true,
            DamageCondition::OpponentsPokemon => user != receiver,
        }
    }
}
