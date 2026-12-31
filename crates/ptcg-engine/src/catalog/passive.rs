//! 場にあるかぎり働く効果（継続効果）の定義（docs/design-effects.md 8 章）。
//!
//! カードの定義が持つ形で、効果の木（#78）とカードの登録（#84 以降）がこの値を作る。
//! 派生値の計算（`derived`）が、場にある出どころからこの値を集めて適用する。

use serde::{Deserialize, Serialize};

use super::trigger::{Declared, Trigger};
use super::{
    Activated, CardTag, CardTags, Catalog, EnergyType, Hp, SpecialEnergyDef, Stage, TrainerKind,
    UseEffect, UseFrom,
};
use crate::condition::{SpecialCondition, SpecialConditions};
use crate::effect::{Cond, Effect};
use crate::ids::{AttackIndex, AttackRef, CardId, NamePartId, PlayerId, Skill, SkillNameId};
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
    /// [`Ability::enters_only_by_replacing`] のカードを、この名前の特性の効果でなら、ベンチに出せる（公式 Q&A の
    /// テッカニン「からぬけ」とヌケニン）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benched_by_ability: Option<String>,
    /// 「対戦準備でポケモンをバトル場に出すとき、このカードが手札にあるなら、ウラにしてバトル場に出してよい」。
    /// たねポケモンでなくてもよいが、「手札にたねポケモンがある」ことにはならない。
    #[serde(default)]
    pub active_in_setup: bool,
    /// 「自分が後攻プレイヤーなら、対戦準備でポケモンを場に出すとき、このカードを手札からウラにして出してよい」。
    /// [`Ability::active_in_setup`] と違い、ベンチにも出せる。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub placed_in_setup_going_second: bool,
    /// 「自分の番に、このカードが手札にあり、〜なら、1回使える。このカードをベンチに出す」の、使える条件。
    /// 進化ポケモンでも、そのままベンチに出す。手札にあるので、場の特性をなくす効果ではなくならない
    /// （公式 Q&A のファイアローex「エキサイトダイブ」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benched_from_hand: Option<Cond>,
    /// 「このカードが手札にあるなら、自分の番に1回使えて」の効果。コストが
    /// [`UseCost::DiscardThis`](super::UseCost::DiscardThis) なら、使ったカードは手札を離れるので、回数は数えない。
    /// ほかは、同じ番に引き直しても使えないように、必ず [`AbilityLimit::OncePerTurnByName`]。
    /// [`Ability::benched_from_hand`] と同じく、場の特性をなくす効果ではなくならない（公式 Q&A のビブラーバ
    /// 「ふるえるはね」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activated_in_hand: Option<Activated>,
    /// 「自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使える」の効果。場に
    /// 無いので、場の特性をなくす効果ではなくならない（公式 Q&A のラッキー「ラッキーボーナス」とサイレントラボ）。
    /// 使わなければ手札に加える。使っても場に出るなどして動いていなければ、手札に加える。
    /// コストは付けられない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activated_as_prize: Option<UseEffect>,
    /// 「このカードがトラッシュにあるなら、自分の番に1回使えて」の効果。使ったカードはトラッシュを離れるので、回数は
    /// 数えず、もう一度トラッシュされたら同じ番に使える（公式 Q&A のタマタマ「ぞうしょく」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activated_in_discard: Option<UseEffect>,
    /// 「自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に1回使える」の効果。場にも手札にも
    /// 無いので、特性をなくす効果ではなくならない（公式 Q&A のメタグロス「きんきゅうエントリー」とダストダス
    /// 「ダストオキシン」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activated_when_drawn: Option<UseEffect>,
    /// 「手札から「●●」を出して、このポケモンが進化するとき、1回使える。進化する前に、〜」の効果。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_evolving: Option<BeforeEvolving>,
    /// 「この効果は、この特性を持つポケモンが何匹いても、重ならない」。同じ出来事に合わせて働く
    /// [`Ability::triggers`] は、持ち主ごとに 1 匹ぶんだけ働く。
    #[serde(default)]
    pub triggers_once: bool,
    /// 「このポケモンを「ポケモンのどうぐ」として、自分のポケモンにつける」の、ポケモンについているあいだの働き。
    /// つけるのは [`Effect::AttachThisCard`](crate::Effect::AttachThisCard)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attached: Option<AttachedForm>,
}

/// ポケモンのカードが、場のポケモンについているあいだに、ポケモンとしてではなく働くときの種類と効果。
/// ついているあいだはポケモンとして数えず、場を離れるとポケモンのカードにもどる（公式 Q&A のクレッフィ
/// 「ワンダーロック」とマルマイン「エネエネサンダー」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachedForm {
    /// 「ポケモンのどうぐ」。効果はどうぐの効果で、特性ではない（公式 Q&A のクレッフィとダストダス
    /// 「ダストオキシン」）。
    Tool {
        /// ついているかぎり働く効果。
        passives: Vec<Passive>,
        /// 出来事に合わせて働く効果。
        triggers: Vec<Trigger>,
    },
    /// 特殊エネルギー。
    Energy(SpecialEnergyDef),
}

impl Ability {
    /// このカードがポケモンについているあいだ、`form` として働くようにする。
    #[must_use]
    pub fn attached_as(self, form: AttachedForm) -> Self {
        Self {
            attached: Some(form),
            ..self
        }
    }

    /// 場にも手札にも無いとき、`from` から使う効果。
    pub(crate) fn used_from(&self, from: UseFrom) -> Option<&UseEffect> {
        match from {
            UseFrom::Discard => self.activated_in_discard.as_ref(),
            UseFrom::Drawn => self.activated_when_drawn.as_ref(),
            UseFrom::Prize => self.activated_as_prize.as_ref(),
        }
    }
}

/// 手札から出すカードで進化する前に使う効果。使ったあとで進化し、きぜつは進化のあとに確かめる（公式 Q&A の
/// フーディンEX「スプーンまげ」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BeforeEvolving {
    /// この名前のポケモンに進化するとき。
    pub into: CardId,
    /// 進化する前の効果。
    pub effect: Effect,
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
    /// 「〜1つにつき」「〜の数ぶん」。あれば、効果の量にこの数を掛ける。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub per: Option<PassiveCount>,
}

/// 継続効果が、場のカードのほかに読むもの。無ければ、それが変わっても派生値を使い直せる。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Reads {
    /// 場のポケモンのダメカンと特殊状態。
    pub(crate) field_state: bool,
    /// サイドの残り枚数。
    pub(crate) prizes: bool,
    /// 手札の枚数。
    pub(crate) hands: bool,
    /// ロストゾーンの枚数。
    pub(crate) lost_zones: bool,
    /// トラッシュにある、この名前のカードの枚数。
    pub(crate) discarded: Option<CardId>,
    /// 自分のトラッシュにある、この種類のトレーナーズの枚数。
    pub(crate) discarded_trainers: Option<TrainerKind>,
    /// 自分がこの番に手札から使った、この名前のトレーナーズがあるか。
    pub(crate) played: Option<CardId>,
    /// このプレイヤーのトラッシュに、名前にこの言葉がつくカードがあるか。
    pub(crate) discarded_part: Option<(Whose, NamePartId)>,
    /// 今がどちらの番か。
    pub(crate) turn_player: bool,
}

impl ContinuousEffect {
    /// 場のポケモンの特性をなくす効果か。
    pub(crate) fn negates_abilities(self) -> bool {
        matches!(
            self,
            ContinuousEffect::NegateAbilities | ContinuousEffect::NegateSelfKnockOutAbilities
        )
    }
}

impl Passive {
    /// 場のカードのほかに、ダメカン、特殊状態、サイドの残り枚数、手札やトラッシュの枚数を読むか。
    #[must_use]
    pub fn reads_counts(&self) -> bool {
        self.reads() != Reads::default()
    }

    pub(crate) fn reads(&self) -> Reads {
        let mut reads = Reads::default();
        let mut filter = |filter: FieldFilter| reads.field_state |= filter.state.is_some();
        if let Recipients::Field(recipients) = self.recipients {
            filter(recipients);
        }
        match self.condition {
            PassiveCondition::Holder(wanted)
            | PassiveCondition::FewerThan { filter: wanted, .. }
            | PassiveCondition::AtLeast { filter: wanted, .. } => filter(wanted),
            PassiveCondition::Hand(_) => reads.hands = true,
            PassiveCondition::OwnLostZoneAtLeast(_) => reads.lost_zones = true,
            PassiveCondition::Discarded(whose, part) => reads.discarded_part = Some((whose, part)),
            PassiveCondition::OwnDiscardedAtLeast(kind, _) => reads.discarded_trainers = Some(kind),
            PassiveCondition::PlayedThisTurn(card) => reads.played = Some(card),
            PassiveCondition::Prizes(_) => reads.prizes = true,
            PassiveCondition::ActiveInOpponentsTurn => reads.turn_player = true,
            PassiveCondition::HolderWhilePrizes(wanted, _) => {
                filter(wanted);
                reads.prizes = true;
            }
            PassiveCondition::HolderRetreatCost { .. }
            | PassiveCondition::Always
            | PassiveCondition::MorePrizesRemaining
            | PassiveCondition::StadiumInPlay(_)
            | PassiveCondition::ToolAttached(_)
            | PassiveCondition::SecondPlayersFirstTurn
            | PassiveCondition::AnyToolAttached
            | PassiveCondition::HolderWithoutAbility
            | PassiveCondition::AnyStadiumInPlay(_)
            | PassiveCondition::EnergiesMatchOpponentsActive
            | PassiveCondition::EnergyNamed(_)
            | PassiveCondition::OwnFirstTurn
            | PassiveCondition::OwnFieldNotLarger
            | PassiveCondition::OwnFieldSmaller
            | PassiveCondition::AllInPlay(_) => {}
        }
        match self.per {
            Some(PassiveCount::Pokemon(wanted)) => reads.field_state |= wanted.state.is_some(),
            Some(PassiveCount::PrizesTaken(_)) => reads.prizes = true,
            Some(PassiveCount::Discarded(named)) => reads.discarded = Some(named),
            Some(PassiveCount::EnergiesOnThis(_) | PassiveCount::OpponentsActiveRetreatCost)
            | None => {}
        }
        reads
    }

    /// `recipients` が受ける、重なる効果。
    #[must_use]
    pub fn new(recipients: Recipients, effect: ContinuousEffect) -> Self {
        Self {
            recipients,
            effect,
            stacking: Stacking::Stacks,
            condition: PassiveCondition::Always,
            per: None,
        }
    }

    /// 効果の量に `count` の数を掛ける。
    #[must_use]
    pub fn per(self, count: PassiveCount) -> Self {
        Self {
            per: Some(count),
            ..self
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

/// [`Passive::per`] で数えるもの。「自分」「相手」は出どころの持ち主から見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassiveCount {
    /// このプレイヤーがすでにとったサイド。
    PrizesTaken(Whose),
    /// 条件に合う場のポケモン。
    Pokemon(FieldFilter),
    /// 特性を持つポケモンについている、このタイプとして働くエネルギー。
    EnergiesOnThis(EnergyType),
    /// 自分のトラッシュにある、このカードと同じ名前のカード。
    Discarded(CardId),
    /// 相手のバトルポケモンの、増減したあとの、にげるためのエネルギー。
    OpponentsActiveRetreatCost,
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
    /// 条件に合う場のポケモンが、`count` 匹以上いるあいだ（「自分の別の「●●」がいるかぎり」）。
    AtLeast {
        /// 数える場のポケモン。
        filter: FieldFilter,
        /// 匹数。
        count: u8,
    },
    /// 出どころの持ち主の場に、これらのカードと同じ名前のポケモンがすべているあいだ（「自分の場に「●●」
    /// 「●●」がいるなら」）。
    AllInPlay([Option<CardId>; 4]),
    /// 手札の枚数の条件を満たすあいだ。
    Hand(HandCondition),
    /// トラッシュに、名前にこの言葉がつくカードがあるあいだ（「相手のトラッシュに、名前に「●●」とつく
    /// カードがあるなら」）。
    Discarded(Whose, NamePartId),
    /// 自分のロストゾーンに、カードがこの枚数以上あるあいだ。
    OwnLostZoneAtLeast(u8),
    /// 自分のトラッシュに、この種類のトレーナーズがこの枚数以上あるあいだ。
    OwnDiscardedAtLeast(TrainerKind, u8),
    /// この番、自分が手札からこのカードと同じ名前のトレーナーズを使っていたあいだ。
    PlayedThisTurn(CardId),
    /// サイドの残り枚数の条件を満たすあいだ。
    Prizes(PrizeCondition),
    /// 場に、このプレイヤーが出したスタジアムが出ているあいだ。
    AnyStadiumInPlay(Whose),
    /// どうぐが付いているポケモンが、特性を持たないあいだ（「このカードをつけているポケモン（特性を持つポケモンを
    /// のぞく）」）。特性がなくなっているポケモンも、特性を持たない（公式 Q&A のフルフェイスガード）。
    HolderWithoutAbility,
    /// 特性を持つポケモンと、相手のバトルポケモンについているエネルギーの個数が同じあいだ。どちらもついていないときも
    /// 満たす（公式 Q&A のバリヤード「ものまねバリア」）。
    EnergiesMatchOpponentsActive,
    /// 特性を持つポケモンに、このカードと同じ名前のエネルギーがついているあいだ（「このポケモンに「●●」が
    /// ついているかぎり」）。特殊エネルギーの効果がなくなっていても、ついていれば満たす。
    EnergyNamed(CardId),
    /// 出どころの持ち主の、最初の番のあいだ（「最初の自分の番」）。
    OwnFirstTurn,
    /// 出どころの持ち主の場のポケモンの数が、相手と同じか少ないあいだ。
    OwnFieldNotLarger,
    /// 出どころの持ち主の場のポケモンの数が、相手より少ないあいだ。
    OwnFieldSmaller,
    /// どうぐが付いているポケモンが条件に合い、サイドの残り枚数の条件も満たすあいだ。
    HolderWhilePrizes(FieldFilter, PrizeCondition),
    /// 相手の番に、特性を持つポケモンがバトル場にいるあいだ。番のあとのポケモンチェックは含まない（公式 Q&A の
    /// カラマネロ「あまのじゃく」）。
    ActiveInOpponentsTurn,
    /// 特性を持つポケモンか、どうぐが付いているポケモンの、にげるためのエネルギーが、この範囲の個数のあいだ。増減した
    /// あとの数で見る（公式 Q&A の「ムキムキパッド」と「ヘビーブーツ」）。にげるためのエネルギーを増減する効果には
    /// 使えない。
    HolderRetreatCost {
        /// 最も少ない個数。
        at_least: u8,
        /// 最も多い個数。
        at_most: u8,
    },
}

/// [`PassiveCondition::Prizes`] の、サイドの残り枚数の条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrizeCondition {
    /// 自分のサイドが、ちょうどこの枚数。
    OwnExactly(u8),
    /// 相手のサイドが、この枚数以下。
    OpponentsAtMost(u8),
    /// 相手のサイドが、この枚数以上（「相手のサイドの残り枚数が2枚以下でなければ」）。
    OpponentsAtLeast(u8),
    /// 相手のサイドが、自分のサイドより多い。
    OpponentsMore,
}

/// [`PassiveCondition::Hand`] の、手札の枚数の条件。枚数は両者に見える。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HandCondition {
    /// 自分の手札が、この枚数より少ない（「自分の手札が10枚以上のときにしか、〜使えない」）。
    OwnFewerThan(u8),
    /// 自分の手札が、ちょうどこの枚数。
    OwnExactly(u8),
    /// 相手の手札が、ちょうどこの枚数。
    OpponentsExactly(u8),
    /// 自分の手札と相手の手札が同じ枚数。
    Same,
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
    /// 場にこのタグのポケモンがいるプレイヤー（「自分の場に「テラスタル」のポケモンがいるプレイヤー」）。
    /// タグはいちばん上のカードで判定する。
    PlayersWith(Whose, CardTag),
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
    /// 反映したもの（層 2）で比べる。特性をなくす効果（層 1）では、特性がなくなる前のタイプで比べ、先に働き始めて
    /// いれば、カードのタイプでも比べる。
    pub pokemon_type: Option<EnergyType>,
    /// 「草または炎ポケモン」のように、[`FieldFilter::pokemon_type`] の代わりにこのタイプでもよいか。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub or_type: Option<EnergyType>,
    /// 「（悪ポケモンをのぞく）」のように、このタイプのポケモンを除くか。比べ方は
    /// [`FieldFilter::pokemon_type`] と同じ。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except_type: Option<EnergyType>,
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
    /// 「自分の「●●」」のように、このカードと同じ名前のポケモンに限るか。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<CardId>,
    /// 「特性（「●●」をのぞく）は、すべてなくなる」のように、このワザか特性が書かれたポケモンを除くか。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except_skill: Option<Skill>,
    /// 「ダメカンがのっている」「どくの」のように、ポケモンの状態で限るか。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<FieldState>,
    /// 「「ポケモンのどうぐ」がついている」ポケモンに限るか。どうぐの効果がなくなっていても、ついていれば
    /// 満たす。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub with_tool: bool,
    /// 「名前に「●●」とつく」ポケモンに限るか。いちばん上のカードで比べる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_contains: Option<NamePartId>,
    /// 「ワザ「●●」を持つ」ポケモンに限るか。いちばん上のカードで比べる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<Skill>,
    /// 「「●●」から進化する」ポケモンに限るか。いちばん上のカードに書かれた進化元の名前で比べ、実際に何から進化したかは
    /// 見ない（公式 Q&A のサンダース「サンダーエール」）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evolves_from: Option<CardId>,
}

/// [`FieldFilter::state`] の、ポケモンの状態の条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldState {
    /// HP がまんたん。ダメカンが 1 個ものっていない。
    Undamaged,
    /// ダメカンが、この数以上のっている。
    CountersAtLeast(u8),
    /// 残り HP がこの値以下。最大 HP（層 2）を増減する効果には使わない。
    RemainingHpAtMost(Hp),
    /// ダメカンがのっていて、残り HP がこの値以下。最大 HP を増減する効果には使わない。使うワザのダメージを変える効果の
    /// 条件なら、ワザを使い始めたときで見る（公式 Q&A のハッスルベルト）。
    DamagedWithHpAtMost(Hp),
    /// この特殊状態になっている。
    InCondition(SpecialCondition),
    /// どれかの特殊状態になっている。2 つ以上でも、1 回だけ働く。
    InAnyCondition,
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
    /// ついているエネルギーが、この個数以下。1 枚で複数個ぶんのエネルギーは個数で数える。
    AtMost(u8),
    /// ついているエネルギーが、タイプによらず、この個数以上。1 枚で複数個ぶんのエネルギーは個数で数える。
    TotalAtLeast(u8),
    /// このタイプの基本エネルギーがついている。
    BasicOf(EnergyType),
    /// 基本エネルギーがついている。
    Basic,
    /// このカードと同じ名前のエネルギーがついている（「「プラズマエネルギー」がついている」）。
    Named(CardId),
    /// どちらかのタイプとして働くエネルギーがついている（「水または闘エネルギーがついている」）。
    OfEither(EnergyType, EnergyType),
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
            or_type: None,
            except_type: None,
            stage: None,
            tag: None,
            energy: None,
            except_name: None,
            name: None,
            except_skill: None,
            state: None,
            with_tool: false,
            name_contains: None,
            skill: None,
            evolves_from: None,
        }
    }

    /// `card` の名前のポケモンから進化するポケモンに限る。
    #[must_use]
    pub fn evolving_from(self, card: CardId) -> Self {
        Self {
            evolves_from: Some(card),
            ..self
        }
    }

    /// `skill` が書かれたポケモンに限る。
    #[must_use]
    pub fn with_skill(self, skill: Skill) -> Self {
        Self {
            skill: Some(skill),
            ..self
        }
    }

    /// 名前に `part` とつくポケモンに限る。
    #[must_use]
    pub fn name_contains(self, part: NamePartId) -> Self {
        Self {
            name_contains: Some(part),
            ..self
        }
    }

    /// `card` と同じ名前のポケモンに限る。
    #[must_use]
    pub fn named(self, card: CardId) -> Self {
        Self {
            name: Some(card),
            ..self
        }
    }

    /// 出どころのポケモン自身を除く。
    #[must_use]
    pub fn except_this(self) -> Self {
        Self {
            exclude_this: true,
            ..self
        }
    }

    /// `skill` が書かれたポケモンを除く。
    #[must_use]
    pub fn except_skill(self, skill: Skill) -> Self {
        Self {
            except_skill: Some(skill),
            ..self
        }
    }

    /// `state` のポケモンに限る。
    #[must_use]
    pub fn in_state(self, state: FieldState) -> Self {
        Self {
            state: Some(state),
            ..self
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

    /// `first` か `second` のポケモンに限る。
    #[must_use]
    pub fn of_either_type(self, first: EnergyType, second: EnergyType) -> Self {
        Self {
            pokemon_type: Some(first),
            or_type: Some(second),
            ..self
        }
    }

    /// `except` のポケモンを除く。
    #[must_use]
    pub fn except_type(self, except: EnergyType) -> Self {
        Self {
            except_type: Some(except),
            ..self
        }
    }

    /// 「ポケモンのどうぐ」がついているポケモンに限る。
    #[must_use]
    pub fn with_tool(self) -> Self {
        Self {
            with_tool: true,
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
    /// 層 1：受けるプレイヤーの手札とトラッシュにあるポケモンの特性がなくなる（「おたがいの場・手札・
    /// トラッシュにある」のうち、場のほか）。サイドと山札のポケモンの特性は、なくならない（公式 Q&A のラッキー
    /// 「ラッキーボーナス」とサイレントラボ、メタグロス「エントリー」とダストオキシン）。
    NegateAbilitiesOutOfPlay(AbilityHolder),
    /// 層 1：付いているどうぐの効果がなくなる。
    NegateTools,
    /// 層 1：付いているどうぐのうち、このカードと同じ名前ではないものの効果がなくなる。どうぐだけが持つ。
    NegateToolsExcept(CardId),
    /// 層 1：ついている特殊エネルギーの効果がなくなり、無色エネルギーこの個数ぶんとして働く。スタジアムだけが
    /// 持つ。つけられるポケモンの制限は残る（公式の資料に記述なし）。
    NegateSpecialEnergy(u8),
    /// 層 1：ついているエネルギーが、すべてこのタイプになる。個数と、特殊エネルギーのほかの効果は変わらない
    /// （公式 Q&A のリザードン「エナジーバーン」）。
    EnergiesAre(EnergyType),
    /// 層 1：このタグのポケモンになる（「「プラズマ団」のポケモンになる」）。もう持っていても、1 匹と数える
    /// （公式 Q&A のプラズマ団バッジとフワライド）。どうぐだけが持つ。
    AddTag(CardTag),
    /// 層 2：タイプに `EnergyType` を足す。
    AddType(EnergyType),
    /// 層 2：カードのタイプの代わりに、このタイプになる。タイプを足す効果は、そのあとに働く。
    TypeIs(EnergyType),
    /// 層 2：もとのタイプに加え、持ち主のベンチポケモン全員のタイプを持つ。ベンチポケモンのタイプは
    /// [`ContinuousEffect::AddType`] を反映したもので、この効果どうしは参照しない（ベンチ全員ぶんを足すので、
    /// 参照しても増えない）。
    AddTypesOfOwnBench,
    /// 層 2：カードのタイプの代わりに、ついている基本エネルギーのタイプすべてになる。基本エネルギーがついていなければ、
    /// カードのタイプのまま（公式 Q&A のカクレオン「いろいろへんげ」）。
    TypesOfOwnBasicEnergy,
    /// 層 2：最大 HP を増減する。
    MaxHp(i16),
    /// 層 2：最大 HP がこの値になる。増減は、そのあとに足す（公式 Q&A のパンプジン「ビッグぼっちゃ」と
    /// トレーニングセンター）。
    MaxHpIs(u16),
    /// 層 2：弱点がなくなる。
    NoWeakness,
    /// 層 2：弱点がこのタイプだけになる。弱点の計算のしかたはカードのまま（公式 Q&A のポリゴン
    /// 「テクスチャー4」：「+30」なら「+30」）。弱点の無いポケモンは「×2」で計算する。2 つ以上あれば、
    /// 受けている効果が特性より優先する（公式 Q&A のポリゴンとリーリエのピッピex）。
    WeaknessType(EnergyType),
    /// 層 2：弱点の計算を、この数の掛け算にする（「弱点は「×4」としてダメージ計算をする」）。
    /// 弱点が無いポケモンには働かない。
    WeaknessTimes(u16),
    /// 層 2：抵抗力がなくなる。
    NoResistance,
    /// 層 2：抵抗力で減らすダメージが、この量になる。抵抗力の無いポケモンには働かない。
    ResistanceMinus(u16),
    /// 層 3：ワザに必要な【無】エネルギーを増減する。
    AttackCost(i8),
    /// 層 3：この並び順のワザに必要な【無】エネルギーを増減する。
    AttackCostOf {
        /// ワザの並び順。
        attack: AttackIndex,
        /// 増減する個数。
        amount: i8,
    },
    /// 層 3：この名前のワザに必要な【無】エネルギーを増減する。効果で使えるほかのカードのワザにも働く（公式 Q&A の
    /// ルチャブル「みなぎるおうえん」とミュウex「きおくのらせん」）。
    AttackCostNamed {
        /// ワザの名前。
        attack: SkillNameId,
        /// 増減する個数。
        amount: i8,
    },
    /// 層 3：この並び順のワザに必要なエネルギーが、このタイプのエネルギーこの個数になる。条件で必要なエネルギーが
    /// 決まるワザ（上級ガイド p.68）と同じく、増減する効果は受けない（ガイドに記述なし）。
    AttackCostBecomes {
        /// ワザの並び順。
        attack: AttackIndex,
        /// 必要なエネルギーのタイプ。
        energy_type: EnergyType,
        /// 必要な個数。
        count: u8,
    },
    /// 層 3：ワザに必要なエネルギーが、この個数ぶん少なくなる。どのタイプのエネルギーを減らしてもよい。
    AttackCostLess(u8),
    /// 層 3：ワザに必要な、このタイプのエネルギーがこの個数ぶん少なくなる。ほかのタイプと【無】の指定は減らない
    /// （公式 Q&A のフラージェス「やすらぐかおり」、サンダーマウンテン）。
    AttackCostLessOf {
        /// 減らすタイプ。
        energy_type: EnergyType,
        /// 減らす個数。
        count: u8,
    },
    /// 層 3：ワザに必要なエネルギーがなくなる。
    NoAttackCost,
    /// 層 3：ワザに必要な【無】エネルギーがなくなる。
    NoColorlessAttackCost,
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
    /// 手札のこのポケモンは、おたがいの最初の番でも、場に出したか進化したその番のポケモンからでも、進化できる
    /// （「Δ進化」）。効果での進化には働かない（公式 Q&A のトゲキッスとふしぎなアメ）。場では何もしない。
    EvolvesFromHandAnyTurn,
    /// このポケモンに進化したとき、HP をすべて回復する（「Θマックス」）。
    HealsOnEvolving,
    /// 層 4：番の中の行動で手札からエネルギーをつけるとき、同時に 2 枚までつけられる（「αグロウ」）。
    TwoEnergiesFromHand,
    /// 層 4：場に出したか進化したその番でも、進化できる（「出したばかりでも進化できる」）。おたがいの最初の番の制限は
    /// 外さない。
    EvolveOnEnteredTurnToAny,
    /// 層 4：先攻プレイヤーの最初の番でも、ワザが使える。ねむりとマヒの制限は外さない。
    AttackOnFirstTurn,
    /// 層 4：ねむりまたはマヒでも、ワザが使える。ほかの制限は外さない（公式 Q&A のからくりアーム）。
    AttackAsleepOrParalyzed,
    /// 層 4：この並び順のワザが使えない（「【ワザ名】が使えない」、上級ガイド p.33）。ほかのワザは使える。
    CannotUseAttack(AttackIndex),
    /// 層 4：このワザと同じ名前のワザが使えない。[`ContinuousEffect::CannotUseAttack`] は、ほかのカードに
    /// 書かれているワザならかけるときに、受けたポケモンのカードが入れ替わるならそのときに、この形にする。
    CannotUseAttackOf(AttackRef),
    /// 層 4：GX ワザが使えない。ほかのワザの効果で選んで使うこともできない（公式 Q&A のラティオスGX
    /// 「クリアビジョンGX」）。
    CannotUseGxAttacks,
    /// 層 4：自分がすでに GX ワザを使っていても、GX ワザが使える。使えないときの効果は外さない（公式 Q&A の
    /// ユリーカと「クリアビジョンGX」）。
    GxAttackAgain,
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
    /// 層 4：この大きさのワザのダメージを受けない（「「200」以上のワザのダメージを受けない」）。弱点・抵抗力と、
    /// 受けている効果を計算したあとのダメージで比べる（公式 Q&A のカジリガメ「てっぺきシェル」）。
    NoAttackDamageOf {
        /// 受けないダメージの大きさ。
        size: DamageSize,
        /// 働く条件。
        when: DamageCondition,
    },
    /// 層 4：ワザの効果を受けない（ワザの手順の段階 3 と 5 の命令ごと、上級ガイド p.34〜35）。
    NoAttackEffects(DamageCondition),
    /// 層 4：相手のこの種類のポケモンが使うワザの効果を受けない（「相手の「ポケモンex」からワザのダメージや
    /// 効果を受けない」）。
    NoAttackEffectsFromOpponents(AttackerKind),
    /// 層 4：この種類のポケモンが使うワザの効果を受けない（「「ポケモンEX」からワザのダメージや効果を受けない」）。
    /// 自分のポケモンのワザも含む（公式 Q&A のスイクン「しんぴのまもり」とライボルトEX）。
    NoAttackEffectsFrom(AttackerKind),
    /// 層 4：にげるとき、コインを 1 回投げ、ウラなら、エネルギーをトラッシュせず、入れ替えもしない。
    /// にげる権利は使う（公式 Q&A のヌメルゴン「ぬめぬめスリップ」）。
    RetreatNeedsHeads,
    /// 層 4：プレイヤーが、手札からトレーナーズを出して使うたび、使う前にコインを 1 回投げ、ウラなら、使ったことに
    /// ならず、トラッシュする。コストは、オモテが出てから払う（公式 Q&A のガマゲロゲ「ゆさぶるこぶし」）。
    /// [`Recipients::Players`] と組み合わせる。
    TrainersNeedHeads,
    /// 層 4：プレイヤーが、手札からエネルギーをポケモンにつけるたび、つける前にコインを 1 回投げ、ウラなら、つけた
    /// ことにならず、トラッシュする。効果でつけるときも同じ（公式 Q&A のヌメルゴン「ぬるぬるルーム」）。
    /// [`Recipients::Players`] と組み合わせる。
    EnergyFromHandNeedsHeads,
    /// 層 4：プレイヤーが、このカードと同じ名前の自分のカードを使っても、自分の番が終わらない。
    /// [`Recipients::Players`] と組み合わせる。
    TurnContinuesAfter(CardId),
    /// 層 4：このポケモンが、このカードと同じ名前のポケモンに進化しても、M進化のルールで自分の番が終わらない
    /// （ソウルリンク）。進化したあとのポケモンが受けているかで決まる（公式 Q&A のドータクン「はがねのようさい」と
    /// ハガネールソウルリンク）。
    TurnContinuesOnEvolvingInto(CardId),
    /// 層 4：手札から出すエネルギーをつけられない。効果でつけようとした手札のエネルギーは、トラッシュする
    /// （公式 Q&A のオーロット「のろいのねっこ」とサクラビス「クレシェンドウェーブ」）。
    NoEnergyFromHand,
    /// 層 4：このポケモンと、ついているカードを、手札にもどせない。はがしたカードを手札にもどす退化もしない
    /// （公式 Q&A のミロカロス「なぎのきょうち」とクエスパトラ「ミスティックアイ」）。
    CannotReturnToHand,
    /// 層 4：ポケモンチェックのコインがオモテでも、この特殊状態から回復しない。
    KeepsConditionOnHeads(SpecialCondition),
    /// 層 4：進化・退化しても、この特殊状態から回復しない。
    KeepsCondition(SpecialCondition),
    /// 層 4：`name` のポケモンとしても、手札の `into` のポケモンに進化できる（「「イーブイ」から進化する
    /// 「ポケモンex」を手札から出して、このポケモンにのせて進化できる」）。進化の時期の制限は同じ。効果での
    /// 進化には働かない（公式 Q&A のイーブイex「にじいろDNA」と、偉大な大樹、エヴォリューション）。
    EvolvesFromHandAs {
        /// 進化するときの名前。
        name: CardId,
        /// 進化先のタグ。
        into: CardTag,
    },
    /// 層 4：この名前のポケモンとしても、手札のポケモンに進化できる。その前に、HP をすべて回復する。進化の時期の制限と、
    /// 効果での進化に働かないことは、[`ContinuousEffect::EvolvesFromHandAs`] と同じ（公式 Q&A のイーブイGX
    /// 「かくせいDNA」とレッド&グリーン、ポータウン）。
    EvolvesFromHandHealingAs(CardId),
    /// 層 4：手札のこの進化段階のポケモンなら、どれにも進化できる（「1進化ポケモンを手札から出して、このポケモンに
    /// 重ねて進化できる」）。進化の時期の制限と、効果での進化に働かないことは、
    /// [`ContinuousEffect::EvolvesFromHandAs`] と同じ（公式 Q&A のメタモン◇とやみのいし、メガニウム）。
    EvolvesFromHandInto(Stage),
    /// 層 4：HP が回復しない。
    NoHeal,
    /// 層 4：回復する HP が 2 倍になる。ダメカンをのせ替えることは回復ではないので、変わらない（公式 Q&A の
    /// 伝説の海溝とマシマシラ「アドレナブレイン」）。
    HealsDouble,
    /// 層 4：相手が手札から出して使ったこの種類のトレーナーズの効果を受けない。カードは使え、
    /// ほかのポケモンやプレイヤーへの部分は行う（上級ガイド p.65〜66）。[`Recipients::Players`] と組み合わせると、
    /// そのプレイヤーと手札が受けない（公式 Q&A のミロカロス「しずくのまもり」）。
    NoTrainerEffects(TrainerKind),
    /// 層 4：[`ContinuousEffect::NoTrainerEffects`] の逆で、このポケモンの持ち主が手札から出して使ったこの種類の
    /// トレーナーズの効果を受けない（公式 Q&A のアリアドス「トラップスレッド」）。
    NoOwnersTrainerEffects(TrainerKind),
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
    /// 層 5：与えるワザのダメージのうち、バトルポケモンへのものを増減する（「バトルポケモンへのダメージは「+10」される」）。
    /// 自分のバトルポケモンへのダメージも含む（公式 Q&A のプラスパワーとプクリン「すてみタックル」）。
    DamageToActive(i16),
    /// 層 5：与えるワザのダメージのうち、このタイプのポケモンへのものを増減する（「悪ポケモンへのダメージは「+50」
    /// される」）。自分のポケモンと、ベンチポケモンへのダメージも含む。
    DamageToType {
        /// 増減する量。
        amount: i16,
        /// 受けるポケモンのタイプ。タイプを足す効果を反映したタイプで比べる。
        energy_type: EnergyType,
    },
    /// 層 5：[`ContinuousEffect::DamageToOpponentsActive`] のうち、受けるポケモンがこのタグを持つ
    /// ときだけのもの（「相手のバトル場の「ポケモンex」へのダメージは「+30」される」）。
    DamageToOpponentsActiveWithTag {
        /// 増減する量。
        amount: i16,
        /// 受けるポケモンのタグ。いちばん上のカードで判定する。
        tag: CardTag,
    },
    /// 層 5：[`ContinuousEffect::DamageToOpponentsActive`] のうち、受けるポケモンが進化ポケモンの
    /// ときだけのもの（「相手のバトル場の進化ポケモンへのダメージは「+30」される」）。
    DamageToOpponentsActiveEvolved(i16),
    /// 層 5：[`ContinuousEffect::DamageToOpponentsActive`] のうち、受けるポケモンが特性を持つときだけのもの
    /// （「相手のバトル場の特性を持つポケモンへのダメージは「+50」される」）。
    DamageToOpponentsActiveWithAbility(i16),
    /// 層 5：与えるワザのダメージのうち、相手のベンチポケモンへのものを増減する（ダメージ計算の手順 2）。
    DamageToOpponentsBench(i16),
    /// 層 5：与えるワザのダメージのうち、相手の `to` の `receiver` のポケモンへのものを増減する（ダメージ計算の
    /// 手順 2。「相手のバトル場の悪ポケモンへのダメージは「+30」される」）。
    DamageToOpponents {
        /// 増減する量。
        amount: i16,
        /// 受けるポケモンの場所。
        to: Position,
        /// 受けるポケモン。
        receiver: DamageReceiver,
    },
    /// 層 5：使うワザのダメージで、抵抗力を計算しない（ダメージ計算の手順 4）。
    IgnoresResistance,
    /// 層 3：このポケモンが使うワザのダメージは、弱点の計算をしない。
    IgnoresWeakness,
    /// このタイプの弱点を持つなら、ワザのダメージを受けるとき、弱点を計算しない。弱点は、なくならない（公式 Q&A の
    /// ジラーチGX「サイキックゾーン」）。
    WeaknessNotCalculated(EnergyType),
    /// どうぐの「このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす」。必ずもどす（公式 Q&A の
    /// Uターンボード）。
    DiscardedToHand,
    /// 層 4：自身が使うワザのダメージを受けない。ダメカンをのせる効果は受ける（公式 Q&A のプロテクトキューブ）。
    NoDamageFromOwnAttacks,
    /// 層 4：ついている基本エネルギーが、相手のワザ、特性、グッズ、サポートのトラッシュする効果を受けない。
    /// ロストゾーンには置かれる（公式 Q&A のメレシー「エナジーキーパー」）。
    KeepsBasicEnergies,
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
    /// 層 5：[`ContinuousEffect::DamageTaken`] のうち、相手のこの種類のポケモンから受けるときだけのもの。
    DamageTakenFromOpponents {
        /// 増減する量。
        amount: i16,
        /// ワザを使うポケモン。
        from: AttackerKind,
    },
    /// 層 5：[`ContinuousEffect::DamageTakenFromOpponents`] と同じだが、働いたなら、このカードをトラッシュする
    /// （「そのダメージは「-60」され、このカードをトラッシュする」）。どうぐだけが持つ。増減する前のダメージが
    /// 0 なら働かない。かかっている効果を計算しないワザなら、減らないがトラッシュする（公式 Q&A のウタンのみ）。
    DamageTakenThenDiscard {
        /// 増減する量。
        amount: i16,
        /// ワザを使うポケモン。
        from: AttackerKind,
    },
    /// 層 5：この並び順のワザの、相手のバトルポケモンへのダメージの素点を変える（「このポケモンの「●●」の
    /// ダメージは「+50」される」）。
    AttackDamage {
        /// ワザの並び順。
        attack: AttackIndex,
        /// 変え方。
        change: BaseDamageChange,
    },
    /// 段階 4：ほかのカードに書かれているワザで受けたか、受けたあとでカードが入れ替わった
    /// [`ContinuousEffect::AttackDamage`]。同じ名前のワザに働く。
    AttackDamageOf {
        /// そのワザ。
        attack: AttackRef,
        /// 変え方。
        change: BaseDamageChange,
    },
    /// 層 4：プレイヤーが、手札からこの種類のトレーナーズを出して使えない。
    /// [`Recipients::Players`] と組み合わせる。
    CannotPlay(TrainerKind),
    /// 層 4：プレイヤーが、手札からこのタグのカードを出して使えない（「「ACE SPEC」のカードを出して
    /// 使えない」）。トレーナーズと、手札からつけるエネルギーに働く。効果でつけるときも同じ（公式 Q&A の
    /// ポリゴンZ「クレイジーコード」とレガシーエネルギー）。[`Recipients::Players`] と組み合わせる。
    CannotPlayWithTag(CardTag),
    /// 層 4：プレイヤーが、手札からどのカードも出して使えない。トレーナーズ、エネルギー、ポケモンのどれも出せず、効果で
    /// 手札から場に出すことも、手札にあるときに使う特性も使えない。場のスタジアムを使うことと、コストで手札をトラッシュ
    /// することはできる（公式 Q&A のゲンガー&ミミッキュGX「ホラーハウスGX」）。[`Recipients::Players`] と組み合わせる。
    CannotPlayFromHand,
    /// 層 4：プレイヤーが、自分の番に、手札からエネルギーを何枚でもポケモンにつけられる。[`Recipients::Players`] と
    /// 組み合わせる。
    AnyNumberOfEnergiesFromHand,
    /// 層 4：プレイヤーが、手札から特殊エネルギーを出してつけられない。効果で手札からつけることもできない
    /// （公式 Q&A のルリリ「ぴょんぴょんチャージ」とメガアブソルZex「ブラッディフィアー」は、山札からなら
    /// つけられるとする）。[`Recipients::Players`] と組み合わせる。
    CannotAttachSpecialEnergy,
    /// 層 4：プレイヤーが、手札からポケモンを出して進化させられない。効果での進化も同じ（公式 Q&A のジュペッタ
    /// 「しんかジャマー」とふしぎなアメ）。[`Recipients::Players`] と組み合わせる。
    CannotEvolveFromHand,
    /// 層 4：このポケモンは、手札から出すポケモンに進化できない。効果での進化も同じで、山札から出すポケモンには
    /// 進化できる（公式 Q&A のアマージョ「じょおうのかかと」）。
    CannotEvolveByHand,
    /// 層 4：プレイヤーが投げるコインを、すべてウラとしてあつかう。[`Recipients::Players`] と組み合わせる。
    CoinsAreTails,
    /// 層 4：プレイヤーが、手札から特性を持つポケモンを場に出せない。値があれば、このタグのポケモンは出せる。
    /// 化石は、手札ではポケモンではないので出せる（公式 Q&A のロケット団のアーボック「にらみをきかす」）。
    /// [`Recipients::Players`] と組み合わせる。
    CannotPlayPokemonWithAbility {
        /// 出せるポケモンのタグ。
        except: Option<CardTag>,
    },
    /// 層 4：プレイヤーが、このタイプのほかのポケモンを場に出せない（「別のタイプは場に出せない」）。進化、山札や
    /// トラッシュから出す効果、相手の効果でも同じ。退化ではほかのタイプになれる（公式 Q&A のムゲンダイナVMAX）。
    /// [`Recipients::Players`] と組み合わせる。
    OnlyTypeInPlay(EnergyType),
    /// 層 4：相手のワザと特性の効果で、ダメカンがのらない。ワザのダメージは受け、特殊状態、トレーナーズ、自分の
    /// 効果のダメカンはのる。のせ替えるダメカンは、取り除いたままなくなる。
    NoCountersFromOpponents,
    /// 層 4：相手のワザと特性の効果を受けない。ワザのダメージは受ける。相手の場のポケモンの特性による継続効果も
    /// 受けない。
    NoOpponentsEffects,
    /// 層 4：相手の特性の効果を受けない。ワザの効果は受ける。
    NoOpponentsAbilityEffects,
    /// 層 4：スタジアムの効果を受けない。スタジアムによる継続効果も、スタジアムを使った効果も受けない。プレイヤーが
    /// 受ける効果は防がない（公式 Q&A のルナトーン「しんげつ」とゼロの大空洞）。
    NoStadiumEffects,
    /// 層 4：相手のこの種類のポケモンが使うワザの効果で、ダメカンがのらない。ワザのダメージとほかの効果は受ける。
    /// のせ替えるダメカンは、取り除いたままなくなる（公式 Q&A のジラーチ「ステラヴェール」）。
    NoCountersFromOpponentsAttacks(AttackerKind),
    /// 層 4：プレイヤーの山札が、相手のワザ・特性・グッズ・「ポケモンのどうぐ」・サポートの効果でトラッシュされない。
    /// スタジアムの効果ではトラッシュされる。[`Recipients::Players`] と組み合わせる。
    KeepsDeck,
    /// 層 4：プレイヤーが手札から次に出すスタジアムは、効果がはたらく前にトラッシュする（「別の名前のスタジアムを場に
    /// 出したとき、このスタジアムをトラッシュしたあと、そのスタジアムもトラッシュする」）。
    DiscardsNextStadium,
    /// 層 4：プレイヤーが、ワザ・特性・トレーナーズの効果で次に投げるコインを、オモテかウラか選ぶ。1 回選ぶとなくなる
    /// （イツキ）。[`Recipients::Players`] と組み合わせる。
    ChoosesNextCoin,
    /// 層 4：プレイヤーが、自分のどくのバトルポケモンを自分のトレーナーズの効果で入れ替えたとき、新しいバトルポケモンが
    /// どくを引きつぐ。
    PoisonFollowsTrainerSwitch,
    /// 場に出したトレーナーズが、自分の番に、バトル場から山札の下にもどせる。化石のように、いつでもトラッシュすることは
    /// できない。カードに書かれているとおりに読み、なくなることはない。
    ReturnsFromActiveToDeck,
    /// 層 4：プレイヤーのトラッシュにあるカードが、そのプレイヤーの特性とトレーナーズの効果で手札に加えられない。効果は
    /// 使え、ほかの部分は行う（公式 Q&A のリククラゲ「ねんきんコロニー」とスーパーエネルギー回収）。
    /// [`Recipients::Players`] と組み合わせる。
    CannotTakeFromDiscard,
    /// 層 4：プレイヤーのトラッシュにあるトレーナーズが、そのプレイヤーのグッズとサポートの効果で山札にもどせない。
    /// 効果は使え、ほかの部分は行う（公式 Q&A のサンド「すなでかくす」とシマボシ）。
    /// [`Recipients::Players`] と組み合わせる。
    KeepsTrainersInDiscard,
    /// 層 4：付いているエネルギーが、相手のグッズとサポートの効果でトラッシュされない。効果は使え、エネルギーも
    /// 選べる（公式 Q&A のホーホー「みはりばん」とクラッシュハンマー）。
    KeepsEnergies {
        /// 基本エネルギーだけか。
        basic_only: bool,
        /// 手札と山札にもどす効果も防ぐか。
        returning: bool,
    },
    /// 層 4：プレイヤーの手札にあるサポートの効果が、すべて「自分の山札をこの枚数引く。」になる。使う条件とコストも
    /// なくなる（公式 Q&A のダーテング「てんぐのかえだま」）。[`Recipients::Players`] と組み合わせる。
    SupportersOnlyDraw(u8),
    /// 層 4：プレイヤーとその手札が、相手が手札から使ったサポートの効果を受けない。場のポケモンは受け、サポートは
    /// 使える（公式 Q&A のミロカロス「しずくのまもり」）。[`Recipients::Players`] と組み合わせる。
    NoSupporterEffectsOnPlayer,
    /// 層 4：プレイヤーとその手札が、相手のポケモンが使うワザの効果を受けない。すでに受けている効果は、すべてなくなる
    /// （ガラガラ「ようじんぼう」）。場のポケモンが受ける効果、山札とトラッシュを動かす効果、勝敗、番の追加は防がない
    /// （公式 Q&A）。[`Recipients::Players`] と組み合わせる。
    NoAttackEffectsOnPlayer,
    /// 層 4：のっているダメカンを、別のポケモンにのせ替えられない。
    CountersCannotMove,
    /// 層 1：付いているこのタイプの基本エネルギーが、1 枚でこの個数ぶんとして働く。2 つ以上受けても、いちばん
    /// 多い個数。
    BasicEnergyUnits {
        /// 基本エネルギーのタイプ。
        energy_type: EnergyType,
        /// 個数。
        units: u8,
    },
    /// 「このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない」。場では何もしない。
    StaysInDiscard,
    /// 「このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その
    /// 効果を受けない」。場から動かない。使うことと選ぶことはできる（公式 Q&A のさぎょういん）。ワザの効果は受ける。
    StadiumIgnoresTrainers,
    /// 「対戦準備でポケモンを場に出すとき、〜ウラにして場に出してよい。（このカードは、対戦準備以外では場に出せない。）」。
    /// 化石と同じくたねポケモンとして場に出るトレーナーズが持つ。場では何もしない。
    OnlyInSetup,
    /// 層 4：プレイヤーがベンチに出せるポケモンの数が、この数になる。2 つ以上なら、少ない数を優先する。今の
    /// ベンチのほうが多ければ、減るまで持ち主がトラッシュする。[`Recipients::Players`] か
    /// [`Recipients::PlayersWith`] と組み合わせる。
    BenchCapacity(u8),
    /// 層 4：「ポケモンのどうぐ」を、この枚数までつけられる。2 つ以上なら、多い枚数にする（公式 Q&A の
    /// 「マルチアダプタ」）。働かなくなって枚数を超えたら、減るまで持ち主がトラッシュする。
    ToolCapacity(u8),
    /// 自分の番に、このポケモンのワザの効果でコインを投げたとき、その結果をすべてなくし、はじめから投げなおしてよい。
    /// こんらんや特性のコインは投げなおせない（公式 Q&A のリトライバッジ）。同じコインを投げなおせるのは、ほかの
    /// カードの効果でも 1 回だけ（公式 Q&A のルミナスメイズの森とビクティニ）。
    ReflipAttackCoins {
        /// 使える回数の数え方。
        limit: ReflipLimit,
        /// 相手が投げたコインも投げなおせるか。
        any_player: bool,
    },
    /// 層 5：ポケモンチェックで、特殊状態 `condition` でのせるダメカンの数を変える（上級ガイド p.59〜60）。
    ConditionCounters {
        /// 数を変える特殊状態。
        condition: CounterCondition,
        /// 変え方。
        change: CounterChange,
    },
    /// 層 5：ポケモンチェックで、ねむりの回復を確かめるコインの数が、この数になる。すべてオモテなら回復する。
    /// ねむりにした効果が決めた数より優先する（ガイドに記述なし）。
    SleepCoins(u8),
    /// 置き換え：ワザのダメージを受けてきぜつするとき、きぜつせず、残り HP が 10 で残る
    /// （docs/design-effects.md 5 章）。ダメカンをのせるときに判定する。
    SurviveAttack {
        /// HP がまんたんの状態のときだけか。
        full_hp: bool,
        /// 働く条件。
        when: DamageCondition,
    },
    /// 置き換え：HP がまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつするとき、きぜつせず、
    /// 残り HP が 10 で残り、このカードをトラッシュする。どうぐだけが持つ。ほかの効果で残るなら働かない。
    SurviveAttackThenDiscard,
    /// 層 4：ワザのダメージを受けるとき、持ち主がコインを 1 回投げ、オモテなら、そのダメージを受けない。
    /// ダメージ計算のあと、ダメカンをのせる前に投げる。もう受けないと決まっていれば投げず、「相手のバトル
    /// ポケモンにかかっている効果を計算しない」ワザでも投げない。
    AvoidAttackDamageOnHeads,
    /// 層 5：ワザのダメージを受けるとき、持ち主がコインを 1 回投げ、オモテなら、受けるダメージをこの大きさだけ
    /// 減らす。弱点・抵抗力を計算したあとで減らす（公式 Q&A のアバゴーラ「ハードロック」）。投げる時期は
    /// [`ContinuousEffect::AvoidAttackDamageOnHeads`] と同じ。
    LessAttackDamageOnHeads(u16),
    /// 置き換え：ワザのダメージを受けてきぜつするとき、持ち主がコインを 1 回投げ、オモテなら、きぜつせず、
    /// 残り HP が 10 で残る。
    SurviveAttackOnHeads,
    /// 置き換え：きぜつしたとき、トラッシュせず、ポケモンのカードを手札にもどす。ポケモン以外の
    /// カードはトラッシュする（きぜつの処理の手順 3）。
    KnockedOutToHand(KnockOutCondition),
    /// きぜつしたとき、付いている基本エネルギーを、トラッシュせずに持ち主の手札にもどす。きぜつしたときに働く効果の
    /// あと、トラッシュするときに行う（公式 Q&A のエネルギーポーチとセレビィ「ときをかける」）。
    KnockedOutEnergiesToHand(KnockOutCondition),
    /// 置き換え：きぜつしたとき、トラッシュせず、ポケモンのカードをロストゾーンに置く。ポケモン以外のカードは
    /// トラッシュする。手札にもどす効果も受けていれば、どちらを先に行うかを持ち主が選ぶ（公式 Q&A のランクルスと
    /// ロストシティ）。
    KnockedOutToLostZone,
    /// このポケモンのワザのダメージできぜつした相手のポケモンと、ついているすべてのカードを、トラッシュせずロストゾーンに置く。
    /// ダメージを与えるときに決まり、そのあとワザの効果で進化しても変わらない（公式 Q&A のサナギラスと
    /// バンギラスGX「ロストアウト」）。
    KnocksOutToLostZone,
    /// 層 4：プレイヤーがサイドをとるとき、手札に加えず、オモテにしてロストゾーンに置く。とるときに働いているかを
    /// 見る（公式 Q&A のガメノデス「ロストブロック」）。[`Recipients::Players`] と組み合わせる。
    PrizesToLostZone,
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
    /// きぜつしたことで相手がとるサイドを、手札に加えず、トラッシュする。サイドをとったことには数える（公式 Q&A の
    /// もくもくスモークとドラゴンカウンター）。
    PrizesTakenDiscarded(KnockOutCondition),
    /// 置き換え：にげるためのエネルギーを、トラッシュせず手札にもどす。
    RetreatEnergyToHand,
    /// 置き換え：にげるためにトラッシュする基本エネルギーを、トラッシュせず手札にもどす。
    BasicRetreatEnergyToHand,
    /// 自分の番に使えるサポートの枚数が、この枚数になる。プレイヤーが受ける。
    SupporterLimit(u8),
    /// 層 4：ワザを使えるなら、このワザ（同じ名前のワザを含む）だけ（「選ばれたワザしか使えない」）。
    OnlyAttackOf(AttackRef),
    /// 層 4：この名前のワザの効果で、使ったプレイヤーが決まった回数投げるコインが、この回数になる。
    CoinsOfAttack {
        /// ワザの名前。
        attack: SkillNameId,
        /// 投げる回数。
        count: u8,
    },
    /// 層 4：プレイヤーが、自分の番のはじめに引く山札の枚数が、この枚数になる。2 つ以上なら、多い枚数にする（公式 Q&A の
    /// 「殿堂ベルト」）。0 枚（「山札を引けない」）なら、ほかより優先する。[`Recipients::Players`] と組み合わせる。
    TurnDraw(u8),
    /// 層 5：このポケモンが使うワザの、相手のベンチポケモンへのダメージも、弱点・抵抗力の計算をする。
    CalculatesWeaknessOnBench,
    /// 層 2：相手のバトルポケモンと同じタイプになる。
    TypesOfOpponentsActive,
    /// 層 1：場のスタジアムの効果が、すべてなくなる。[`Recipients::Players`] と組み合わせ、プレイヤーにかけて使う。
    NegateStadiums,
}

impl ContinuousEffect {
    /// 並び順だけで表したワザを、カード `card` のワザとして表した形にする。ほかの効果はそのまま。
    #[must_use]
    pub(crate) fn with_attacks_of(self, card: CardId) -> Self {
        if let ContinuousEffect::CannotUseAttack(attack) = self {
            return ContinuousEffect::CannotUseAttackOf(AttackRef { card, attack });
        }
        if let ContinuousEffect::AttackDamage { attack, change } = self {
            let attack = AttackRef { card, attack };
            return ContinuousEffect::AttackDamageOf { attack, change };
        }
        self
    }

    /// 引きついだカード `card` の特性の効果の、並び順で表したワザを、BREAK進化ポケモンでの形にする。引きついだワザの
    /// 並び順は、自分のカードに書かれている `own` 個のワザの続き。
    #[must_use]
    pub(crate) fn with_attacks_inherited(self, card: CardId, own: usize) -> Self {
        let own = u8::try_from(own).unwrap_or(u8::MAX);
        let shifted = |attack: AttackIndex| AttackIndex(attack.0.saturating_add(own));
        if let ContinuousEffect::AttackCostOf { attack, amount } = self {
            let attack = shifted(attack);
            return ContinuousEffect::AttackCostOf { attack, amount };
        }
        if let ContinuousEffect::AttackCostBecomes {
            attack,
            energy_type,
            count,
        } = self
        {
            return ContinuousEffect::AttackCostBecomes {
                attack: shifted(attack),
                energy_type,
                count,
            };
        }
        self.with_attacks_of(card)
    }
}

/// [`ContinuousEffect::ReflipAttackCoins`] を、自分の番に使える回数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ReflipLimit {
    /// 効果の書かれたカードごとに 1 回。
    EachCard,
    /// 同じ名前のカードを合わせて 1 回（「何匹いても、「しょうりのほし」は自分の番に1回しか使えない」）。
    EachName,
    /// 投げなおす効果のどれかを使っていれば使えず、使うと、その番はどれも使えない（「コインを投げなおす効果は、
    /// ほかのカードの効果もふくめ、自分の番ごとに1回だけ」）。
    OnceInAll,
}

/// [`ContinuousEffect::DamageToOpponents`] の、ワザのダメージを受けるポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageReceiver {
    /// このタグを持つポケモン。いちばん上のカードで判定する。
    WithTag(CardTag),
    /// このタイプのポケモン。タイプを足す効果を反映したタイプで比べる。
    OfType(EnergyType),
    /// ワザを使うポケモンの弱点と、同じタイプのポケモン。
    OfAttackersWeakness,
}

/// [`ContinuousEffect::NegateAbilitiesOutOfPlay`] で、特性がなくなるポケモン。カードに書かれたことだけで決める。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityHolder {
    /// この進化段階のポケモン（「たねポケモンの特性」）。
    OfStage(Stage),
    /// このタイプを除くポケモン（「（超ポケモンをのぞく）」）。
    ExceptType(EnergyType),
    /// このワザか特性が書かれたポケモンを除くポケモン（「特性（「●●」をのぞく）」）。
    ExceptSkill(Skill),
    /// このタグのポケモン（「「ポケモンGX・EX」の特性（「●●」をのぞく）」）。このワザか特性が書かれたポケモンを除く。
    TaggedExceptSkill {
        /// 特性がなくなるポケモンのタグ。
        tag: CardTag,
        /// 除くポケモンに書かれたワザか特性。
        except: Skill,
    },
    /// どのポケモンも。
    Any,
    /// トラッシュにあるポケモンだけ。[`AbilityHolder::Any`] のワザの効果を受けたあと、かかっている効果を
    /// なくしたときに残る（公式 Q&A のゲッコウガ「かげぬい」と「ポケモンレンジャー」）。
    AnyInDiscard,
}

/// [`ContinuousEffect::NoAttackDamageOf`] の、ダメージの大きさ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageSize {
    /// この値以上。
    AtLeast(u16),
    /// この値以下。
    AtMost(u16),
    /// `from` から `to` までの、`step` おきの値のどれか（「「20・40・60・…・260」のワザのダメージ」）。
    Stepped {
        /// 最も小さい値。
        from: u16,
        /// 最も大きい値。
        to: u16,
        /// 値の間隔。
        step: u16,
    },
}

impl DamageSize {
    /// `damage` のダメージが当てはまるか。
    pub(crate) fn covers(self, damage: u32) -> bool {
        match self {
            DamageSize::AtLeast(least) => damage >= u32::from(least),
            DamageSize::AtMost(most) => damage <= u32::from(most),
            DamageSize::Stepped { from, to, step } => {
                let above = damage.checked_sub(from.into());
                damage <= u32::from(to)
                    && above.and_then(|above| above.checked_rem(step.into())) == Some(0)
            }
        }
    }
}

/// [`ContinuousEffect::AttackDamage`] の変え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BaseDamageChange {
    /// 「「●●」になる」。
    Become(u16),
    /// 「「+●●」される」。
    More(u16),
}

/// [`ContinuousEffect::MorePrizes`] で、サイドを多くとる、きぜつした相手のポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrizeSource {
    /// どのポケモンでも。
    Any,
    /// バトルポケモン。ダメージを受けたときの場所で決める。
    Active,
    /// バトルポケモンで、どちらかのタグを持つもの（「相手のバトル場の「ポケモンVSTAR・VMAX」」）。
    ActiveWithEitherTag(CardTag, CardTag),
    /// この進化段階のポケモン（「相手のたねポケモン」）。
    OfStage(Stage),
    /// ダメージを受けたときも、きぜつしたときもバトルポケモン。ワザの効果でベンチにもどったポケモンは数えない（公式 Q&A の
    /// アルセウス&ディアルガ&パルキアGX「オルタージェネシスGX」と「ふきとばし」）。
    ActiveUntilKnockedOut,
}

/// [`ContinuousEffect::UseAttacksOf`] で、ワザを使えるようになるカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AttackLender {
    /// このポケモンの進化前のカード。
    EvolvedFrom,
    /// 自分のベンチポケモン。
    OwnBench,
    /// この効果を持つどうぐ（「このカードに書かれているワザを使える」「このVSTARパワーを使える」）。どうぐの
    /// 特性も使える。
    ThisTool,
    /// 自分のトラッシュのたねポケモン（「ルールを持つポケモン」をのぞく）。
    OwnDiscardedBasics,
    /// 自分のトラッシュのたねポケモン。「ルールを持つポケモン」も含む。
    OwnDiscardedBasicsOfAnyKind,
    /// 自分のベンチかトラッシュの「ポケモンGX・EX」。どの進化段階でもよい。
    OwnBenchedOrDiscardedGxOrEx,
    /// 自分の場のたねポケモン。
    OwnBasics,
    /// おたがいの場のポケモン。
    BothFields,
    /// 相手のバトルポケモン。
    OpponentsActive,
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
    /// 相手の、このタグを持つポケモンから、ワザのダメージを受けてきぜつしたときだけ（「相手の「ポケモンex」
    /// から」）。
    AttackDamageFromOpponentsWithTag(CardTag),
    /// HP がまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたときだけ。
    AttackDamageFromOpponentsAtFullHp,
}

impl KnockOutCondition {
    /// `owner` のポケモンのきぜつに働くか。`attack` は、ワザのダメージを受けてきぜつしたときの記録。
    pub(crate) fn holds(
        self,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> bool {
        match self {
            KnockOutCondition::Any => true,
            KnockOutCondition::AttackDamage(when) => {
                attack.is_some_and(|attack| when.holds(attack.user, owner))
            }
            KnockOutCondition::AttackDamageInActive(when) => {
                attack.is_some_and(|attack| attack.in_active && when.holds(attack.user, owner))
            }
            KnockOutCondition::AttackDamageFromOpponentsWithTag(tag) => {
                let from = attack.filter(|attack| attack.user != owner);
                from.and_then(|attack| catalog.pokemon(attack.user_card?))
                    .is_some_and(|stats| stats.tags.contains(tag))
            }
            KnockOutCondition::AttackDamageFromOpponentsAtFullHp => {
                attack.is_some_and(|attack| attack.at_full_hp && attack.user != owner)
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
    /// これらのどれかのタイプのポケモン（「草炎水雷ポケモン」）。2 つに当てはまっても、1 回だけ働く。
    OfAnyType([Option<EnergyType>; 4]),
    /// このタグを持つポケモン（「ポケモンex」）。
    WithTag(CardTag),
    /// このタグを持つポケモンで、このカードと同じ名前のものを除く（「「ポケモンVMAX」（「●●」をのぞく）」）。
    WithTagExcept(CardTag, CardId),
    /// たねポケモンの、このタグを持つポケモン（「たねポケモンの「ポケモンex」」）。
    BasicWithTag(CardTag),
    /// この特殊状態のポケモン（「やけどのポケモン」）。
    InCondition(SpecialCondition),
    /// 特性を持つポケモン。特性がなくなっているポケモンは含まない（上級ガイド p.47）。
    WithAbility,
    /// [`AttackerKind::WithAbility`] のうち、このカードと同じ名前のポケモンを除いたもの（「特性を持つポケモン
    /// （「●●」をのぞく）」）。
    WithAbilityExcept(CardId),
    /// 特殊エネルギーがついているポケモン。
    WithSpecialEnergy,
    /// ついているエネルギーがこの個数以下のポケモン。働く個数で数える（公式 Q&A のトリデプス）。
    EnergiesAtMost(u8),
    /// 残り HP がこの値以下のポケモン。ダメージを計算するときの残り HP で比べる（公式 Q&A のパニックマスク）。
    RemainingHpAtMost(Hp),
    /// このタイプを除くポケモン（「相手のポケモン（炎ポケモンをのぞく）」）。
    ExceptType(EnergyType),
    /// この進化段階のポケモン。
    OfStage(Stage),
    /// このタイプで、このタグを持つポケモン（「草タイプの「ポケモンGX・EX」」）。
    OfTypeWithTag(EnergyType, CardTag),
    /// 両方のタグを持つポケモン（「「ウルトラビースト」の「ポケモンGX・EX」」）。
    WithBothTags(CardTag, CardTag),
    /// 特性を持つ、このタグのポケモン（「特性を持つ「ポケモンGX・EX」」）。
    WithAbilityAndTag(CardTag),
    /// GX ワザを使っているポケモン（「相手のポケモンが使うGXワザのダメージや効果」）。
    UsingGxAttack,
}

/// ワザを使ったポケモンの、[`AttackerKind`] の判定に使う値。
#[derive(Debug, Clone, Copy)]
pub(crate) struct AttackerTraits<'a> {
    pub(crate) catalog: &'a Catalog,
    /// いちばん上のカード。
    pub(crate) card: CardId,
    pub(crate) stage: Option<Stage>,
    pub(crate) types: &'a [EnergyType],
    pub(crate) tags: CardTags,
    pub(crate) has_ability: bool,
    pub(crate) has_special_energy: bool,
    pub(crate) energies: u32,
    /// 残り HP。
    pub(crate) remaining_hp: u32,
    pub(crate) conditions: &'a SpecialConditions,
    /// 使っているワザが GX ワザか。
    pub(crate) uses_gx_attack: bool,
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
            AttackerKind::Evolved => attacker.stage.is_some_and(Stage::is_evolved),
            AttackerKind::OfType(wanted) => attacker.types.contains(&wanted),
            AttackerKind::OfAnyType(wanted) => {
                let mut wanted = wanted.iter().flatten();
                wanted.any(|wanted| attacker.types.contains(wanted))
            }
            AttackerKind::WithTag(tag) => attacker.tags.contains(tag),
            AttackerKind::WithTagExcept(tag, except) => {
                let name = |id| attacker.catalog.name_id(id);
                attacker.tags.contains(tag) && name(attacker.card) != name(except)
            }
            AttackerKind::BasicWithTag(tag) => basic && attacker.tags.contains(tag),
            AttackerKind::InCondition(condition) => attacker.conditions.has(condition),
            AttackerKind::WithAbility => attacker.has_ability,
            AttackerKind::WithAbilityExcept(named) => {
                let name = |id| attacker.catalog.name_id(id);
                attacker.has_ability && name(attacker.card) != name(named)
            }
            AttackerKind::WithSpecialEnergy => attacker.has_special_energy,
            AttackerKind::EnergiesAtMost(most) => attacker.energies <= u32::from(most),
            AttackerKind::RemainingHpAtMost(most) => attacker.remaining_hp <= u32::from(most.0),
            AttackerKind::ExceptType(except) => !attacker.types.contains(&except),
            AttackerKind::OfStage(wanted) => attacker.stage == Some(wanted),
            AttackerKind::OfTypeWithTag(wanted, tag) => {
                attacker.types.contains(&wanted) && attacker.tags.contains(tag)
            }
            AttackerKind::WithBothTags(first, second) => {
                attacker.tags.contains(first) && attacker.tags.contains(second)
            }
            AttackerKind::WithAbilityAndTag(tag) => {
                attacker.has_ability && attacker.tags.contains(tag)
            }
            AttackerKind::UsingGxAttack => attacker.uses_gx_attack,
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
