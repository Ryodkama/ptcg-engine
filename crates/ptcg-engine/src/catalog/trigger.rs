//! 「〜したとき」「〜するたび」に働く効果と、宣言して使う「〜したとき、1 回使える」特性の定義
//! （docs/design-effects.md 6 章）。
//!
//! 照合と順番は `trigger` が持つ。ここはカードの定義が持つ形だけを決める。

use serde::{Deserialize, Serialize};

use super::{CardTag, EnergyType, KnockOutCondition, Position, Whose};
use crate::effect::{Cond, Effect, Var};
use crate::ids::{CardId, NamePartId, Skill};

/// 出来事に合わせて働く効果 1 つ。特性が持つほか、期限付きのリスナーとして場のポケモンにかける。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trigger {
    /// 働く出来事。
    pub when: TriggerWhen,
    /// 働いたときに行う効果。「このポケモン」は、特性ならその特性を持つポケモン。
    pub effect: Effect,
}

/// 効果が働く出来事。「自分」「相手」は、効果の持ち主（特性を持つポケモンの持ち主か、
/// リスナーをかけた効果を使ったプレイヤー）から見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerWhen {
    /// このポケモンがワザのダメージを受けたとき。10 以上のダメージを受けたときだけ（上級ガイド p.51）。
    Damaged,
    /// このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき。バトル場にいたかは、
    /// ダメージを受けた時点で見る。10 以上のダメージを受けたときだけなのは同じ（p.51）。
    DamagedInActiveByOpponent,
    /// このポケモンが、相手のポケモンからワザのダメージを受けたとき。ベンチでもよい。
    DamagedByOpponent,
    /// 自分のバトル場のこのタイプのポケモンが、相手のポケモンからワザのダメージを受けたとき。場所は、
    /// [`TriggerWhen::DamagedInActiveByOpponent`] と同じく、ダメージを受けた時点で見る。
    OwnDamagedInActiveByOpponent(EnergyType),
    /// [`TriggerWhen::OwnDamagedInActiveByOpponent`] と同じで、タイプの代わりに、どちらかのカードと同じ名前の
    /// ポケモン（「「●●（『ポケモンex』をふくむ）」」）。名前が 1 つなら、同じカードを 2 つ並べる。
    OwnNamedDamagedInActiveByOpponent([CardId; 2]),
    /// 相手の番に、相手のバトルポケモンがベンチにもどるたび。入れ替えでも、にげるでも働き、場を離れたときは
    /// 働かない（公式 Q&A のムウマージex「うずまくことだま」とフトゥー博士のシナリオ）。値は、もどったときに
    /// このポケモンがいた場所。そのあとで入れ替わっても変わらない（同じカードの Q&A のパルキア「ワームホール」と、
    /// ロケット団のサカキ）。
    OpponentsActiveBenched(Position),
    /// 相手の番に、相手のバトルポケモンがにげるたび。出来事のポケモンは、新しいバトルポケモン。入れ替えでは働かない
    /// （公式 Q&A のドヒドイデ「どくびし」）。
    OpponentRetreated,
    /// 手札からエネルギーをポケモンにつけるたび。効果で手札からつけたときも働く。
    EnergyAttachedFromHand(TriggerPokemon),
    /// 自分の手札から、このエネルギーをこのポケモンにつけるたび。効果で手札からつけたときも働く。
    EnergyOfAttachedFromHand(EnergyType),
    /// 手札からポケモンを出して進化させるたび。効果で手札から進化させたときも働く。進化したあとの場で照合する。
    EvolvedFromHand(TriggerPokemon),
    /// 番のプレイヤーが、たねポケモン（このタイプをのぞく）をベンチに出すたび。手札からでも、効果でほかの
    /// 領域からでも働く。スタジアムだけが持つ。
    BasicPutOnBench {
        /// のぞくタイプ。
        except: Option<EnergyType>,
    },
    /// プレイヤーが、手札からたねポケモンをベンチに出すたび。効果で手札から出したときも、相手の番に相手の効果で
    /// 出されたときも働く（公式 Q&A の大口の沼とベロリンガ「ベロでひきこむ」）。スタジアムだけが持つ。
    BasicPlayedToBench,
    /// 番のプレイヤーのバトルポケモンがベンチにもどるたび。入れ替えでも、にげるでも働く。スタジアムだけが持つ。
    OwnActiveBenched,
    /// ポケモンにエネルギーをつけるたび。効果でつけたときも働き、つけた枚数ぶん働く（p.29、54）。
    EnergyAttached(TriggerPokemon),
    /// この特殊エネルギーを、手札からポケモンにつけたとき。特殊エネルギーだけが持つ。効果で手札からつけた
    /// ときも働く（公式 Q&A のイーブイ「おうえん」とジェットエネルギー）。
    AttachedFromHand(AttachedTo),
    /// この特殊エネルギーをつけているポケモンが使うワザの効果で、この特殊エネルギーがトラッシュされた
    /// とき。ワザのダメージと効果のあとに働く。特殊エネルギーだけが持つ。値があれば、つけているポケモンが
    /// このタイプのときだけ。
    DiscardedByHoldersAttack(Option<EnergyType>),
    /// 相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュされたとき。トラッシュで
    /// 働く。自分の番の効果や、自分のワザの効果では働かない（公式 Q&A のナットレイ）。ポケモンの特性だけが持つ。
    DiscardedFromDeckByOpponent,
    /// [`TriggerWhen::DiscardedFromDeckByOpponent`] と同じで、山札ではなく手札からトラッシュされたとき。
    DiscardedFromHandByOpponent,
    /// 自分の番に、このカードが、自分が使ったこの名前のトレーナーズの効果で、手札か場からトラッシュされたとき。
    /// その効果のあとに働く。ワザか別のカードの効果として使ったときは働かない（公式 Q&A のドガース「ぶっとびボム」と
    /// ミミッキュ「なりすます」、ディグダ「ちかこうさく」とナツメの暗示）。
    DiscardedByOwnTrainer(CardId),
    /// `Whose` の番の終わり（p.62）。
    EndOfTurn(Whose),
    /// ポケモンチェックのたび。特殊状態を確かめる前か後に行う（p.14）。
    Checkup,
    /// ポケモンチェックで、このポケモンがねむりから回復しなかったとき。特殊状態の確認のあとに、ほかのポケモンチェックの
    /// 効果と同じく順番を選んで行う。
    StayedAsleep,
    /// ポケモンがきぜつしたとき。トラッシュする前に働く（きぜつの処理の手順 2、p.12、52）。
    KnockedOut {
        /// きぜつしたポケモン。
        pokemon: TriggerPokemon,
        /// 働く条件。
        when: KnockOutCondition,
    },
}

/// [`TriggerWhen::AttachedFromHand`] で、つけたポケモンの条件。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttachedTo {
    /// どのポケモンでも。
    Any,
    /// ベンチポケモン。
    Bench,
    /// バトルポケモン。つけたあとでバトル場に出たポケモンには働かない（公式 Q&A のメテノとワープエネルギー）。
    Active,
    /// このタイプのポケモン。
    OfType(EnergyType),
}

/// 出来事が起きたポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerPokemon {
    /// このポケモン。
    This,
    /// `Whose` の場のポケモンのどれか。
    Field(Whose),
    /// `Whose` のバトルポケモン。
    Active(Whose),
    /// `Whose` の場の、このタイプのポケモンのどれか。
    OfType(Whose, EnergyType),
    /// `Whose` の場の、このタイプではないポケモンのどれか。
    ExceptType(Whose, EnergyType),
    /// `Whose` の場の、このタグを持つポケモンのどれか。
    WithTag(Whose, CardTag),
}

/// 宣言して使う「〜したとき、1 回使える」特性（p.53〜54）。
///
/// トリガーではなく、その行動の直後に使うかを選ぶ行動。ほかの行動を選ぶと使えなくなる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Declared {
    /// 使えるようになる行動。
    pub when: DeclaredWhen,
    /// 使える条件。満たさなければ使えない（「この番、名前に『おくのて』とつく特性を使っていたなら、
    /// この特性は使えない」）。前の版の保存データには無いので、無ければいつも使える。
    #[serde(default = "always")]
    pub condition: Cond,
    /// 使ったときに行う効果。
    pub effect: Effect,
}

impl Declared {
    /// `when` の行動のあと、いつも使える特性。
    #[must_use]
    pub fn new(when: DeclaredWhen, effect: Effect) -> Self {
        Self {
            when,
            condition: always(),
            effect,
        }
    }

    /// 使える条件を `condition` にする。
    #[must_use]
    pub fn when(self, condition: Cond) -> Self {
        Self { condition, ..self }
    }
}

fn always() -> Cond {
    Cond::And(Vec::new())
}

/// 宣言して使う特性を使えるようになる出来事。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeclaredWhen {
    /// 手札から出して、このポケモンに進化させたとき。
    Evolved,
    /// 手札からベンチに出したとき。
    PlayedToBench,
    /// 手札からこのポケモンにエネルギーをつけるたび。2 枚を同時につけたなら、2 回使える。
    EnergyAttached,
    /// 手札からこのポケモンに、名前に「●●」とつくエネルギーをつけるたび。ワザの効果でつけたときも使える
    /// （公式 Q&A のゲノセクトEX「レッドシグナル」）。
    EnergyAttachedNamed(NamePartId),
    /// 手札からこのポケモンに基本エネルギーをつけたとき。つけたカードを、効果の変数に入れておく。ワザの効果で 2 枚以上
    /// つけたなら、すべて入れる（公式 Q&A のイーブイ「エナジーしんか」とフライゴン「レインボーシャワー」）。
    BasicEnergyAttached(Var),
    /// 手札からこのポケモンに、このタイプとして働くエネルギーをつけるたび（公式 Q&A のフシギバナ&ツタージャGX
    /// 「かがやくつる」とユニットエネルギー草炎水）。
    EnergyOfAttached(EnergyType),
    /// 手札からこのポケモンに、名前に「●●」とつく「ポケモンのどうぐ」をつけるたび。
    ToolAttachedNamed(NamePartId),
    /// 手札から、このワザ（[`Skill::Attack`]）が書かれているポケモンを場に出すたび。進化させたときもふくむ（公式 Q&A の
    /// モロバレル「ぼうはつほうし」とキノガッサ）。
    PlayedWithAttack(Skill),
    /// 自分の番に、ポケモンがベンチからバトル場に出たとき。にげる、入れ替え、きぜつのあとに出したときの
    /// どれでも。番に 1 回だけ使える（公式 Q&A のテツノブジンex「タキオンビット」）。
    MovedToActive(MovedPokemon),
    /// 自分の番に、このポケモンがバトル場からベンチにもどったとき。番に 1 回だけ使える。
    MovedToBench,
}

/// [`DeclaredWhen::MovedToActive`] の、バトル場に出たポケモン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovedPokemon {
    /// このポケモン。
    This,
    /// このカードと同じ名前の、自分のポケモン。
    OwnNamed(CardId),
}
