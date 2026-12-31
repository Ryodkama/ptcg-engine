//! 対戦の外から組み立てられる、1 人のプレイヤーに分かっていることの形。
//!
//! 観測に見えるものと、これまでの出来事から分かることを、カード ID と場の並びだけで書く。状態の中の番号
//! （[`CardIdx`](crate::CardIdx) など）は使わないので、別のプログラムで進めている対戦からも書ける。
//! [`InformationSet::situation`](super::InformationSet::situation) が書き出し、[`Situation::information_set`] が組み立てる。
//!
//! カードの番号は組み立てるときに付け直す。選べる行動は元の対戦と同じだが、並びは番号によるので、違うことがある。
//!
//! 番の中の行動を選ぶ場面だけを扱う。処理の途中では、続きの手順と選び終えたものが、見えるものだけからは
//! 決まらない。

mod build;
mod export;

use std::fmt;
use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};

use super::{DeterminizeError, Excess};
use crate::applied::EffectPeriod;
use crate::catalog::{EnergyType, Passive, Trigger};
use crate::condition::{SpecialConditions, StrictConditions};
use crate::config::{GameConfig, StrictConfig};
use crate::damage::DamageCounters;
use crate::ids::{AbilityIndex, AttackIndex, CardId, PlayerId};
use crate::observe::PokemonEffect;
use crate::setup::{SetupReport, StrictSetupReport};
use crate::state::InvariantViolation;
use crate::turn::OncePerTurn;
use crate::zones::Zone;

/// 番の中の行動を選ぶ場面で、1 人のプレイヤーに分かっていること。
///
/// 場のポケモンは、0 をバトル場、1 からをベンチの並びの順とする番号で指す。番の数は
/// [`TurnInfo::number`](crate::TurnInfo::number) と同じく、先攻の最初の番を 1 とする。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Situation {
    /// 見ているプレイヤー。
    pub me: PlayerId,
    /// どの場面か。[`Scene::MainAction`] のほかは組み立てられない。
    pub scene: Scene,
    /// 今の番。相手の番でもよい。
    pub turn: TurnSituation,
    /// 自分のもの。
    pub own: OwnSide,
    /// 相手のもの。
    pub opponent: OpponentSide,
    /// 場で働いている、特性をなくす特性とスタジアム、スタジアムの効果を受けなくする特性、タイプを足す特性。働き始めた順。
    /// `pokemon` の無いものは、場のスタジアム。空なら、同時に働き始めたとする。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ability_order: Vec<SeenCard>,
    /// これまでに始めたタイブレークの数。
    #[serde(default)]
    pub tiebreaks: u16,
    /// 対戦の設定。
    #[serde(default, deserialize_with = "StrictConfig::deserialize")]
    pub config: GameConfig,
}

/// 場面の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scene {
    /// 番の中の行動を選ぶ。
    MainAction,
    /// 対戦の準備の途中。
    Setup,
    /// ワザ、効果、きぜつ、ポケモンチェックなど、処理の途中。
    Resolving,
    /// 対戦が終わっている。
    Finished,
}

/// 今の番の様子。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnSituation {
    /// 何番目の番か。
    pub number: u32,
    /// 先攻のプレイヤー。
    pub first: PlayerId,
    /// この番にもう使った、1 つの番に 1 回だけの行動。
    #[serde(default)]
    pub used: Vec<OncePerTurn>,
    /// この番に「自分の番ごとに1回」の効果を使ったスタジアム。
    #[serde(default)]
    pub stadium_effect: Option<SeenCard>,
    /// 直前の行動で使えるようになり、まだ使っていない「〜したとき、1回使える」特性。番のプレイヤーのもので、
    /// 選べる行動に出る順。ほかの行動を選ぶと使えなくなる。
    #[serde(default)]
    pub declarable_abilities: Vec<DeclarableAbility>,
}

/// 直前の行動で使えるようになった特性 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclarableAbility {
    /// 番のプレイヤーの場のポケモンの番号。
    pub pokemon: u8,
    /// 特性の並び順。
    pub ability: AbilityIndex,
    /// エネルギーをつけて使えるようになったなら、そのエネルギーの、そのポケモンについているエネルギーの中での番号。
    /// 2 枚なら、1 枚ずつ分けて並べる。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<u8>,
    /// BREAK進化ポケモンが引きついだ特性か。並び順は、引きつぐカードの中で数える。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub inherited: bool,
}

/// 前に見えたことのあるカード 1 枚。今は見えない領域にあってもよい。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenCard {
    /// カードの持ち主。
    pub owner: PlayerId,
    /// どのカードか。
    pub id: CardId,
    /// 今、持ち主の場のポケモンか、その下に重なるか付いているカードなら、そのポケモンの番号。
    #[serde(default)]
    pub pokemon: Option<u8>,
}

/// 自分のもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OwnSide {
    /// 自分のデッキのすべてのカード。順は問わない。
    pub deck_list: Vec<CardId>,
    /// 手札。並びの順。
    pub hand: Vec<HandCard>,
    /// 山札。
    pub deck: DeckSituation,
    /// サイド。
    pub prizes: PrizeSituation,
    /// 両者に見えるもの。
    pub public: PublicSide,
}

/// 相手のもの。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpponentSide {
    /// 手札。
    pub hand: HandSituation,
    /// 山札。
    pub deck: DeckSituation,
    /// サイド。
    pub prizes: PrizeSituation,
    /// 前に見えて、今は手札、山札、サイドのどこかにあるカード。どこかが分かっているカードは含まない。
    #[serde(default)]
    pub unlocated: Vec<CardId>,
    /// 両者に見えるもの。
    pub public: PublicSide,
}

/// 自分の手札の 1 枚。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandCard {
    /// どのカードか。
    pub id: CardId,
    /// 手札にあると、相手も知っているか。
    #[serde(default)]
    pub known_to_opponent: bool,
}

/// 相手の手札。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandSituation {
    /// 枚数。
    pub count: u32,
    /// あると分かっているカード。
    #[serde(default)]
    pub known: Vec<CardId>,
}

/// サイド。分かっているカードは、`known` か `places` のどちらかに書く。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizeSituation {
    /// 残りの枚数。
    pub count: u32,
    /// あると分かっているが、どの位置かは分からないカード。
    #[serde(default)]
    pub known: Vec<CardId>,
    /// 位置も分かっているカード。
    #[serde(default)]
    pub places: Vec<PrizePlace>,
}

/// 位置も分かっているサイド。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizePlace {
    /// [`Choice::PrizeSlot`](crate::Choice::PrizeSlot) の番号。
    pub slot: u32,
    /// どのカードか。
    pub id: CardId,
    /// だれが知っているか。
    #[serde(default)]
    pub known_to: PrizeKnowledge,
}

/// 自分が位置を知っているサイドを、ほかにだれが知っているか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrizeKnowledge {
    /// 相手も知っているかは分からない。
    #[default]
    OnlyMe,
    /// 相手も知っているが、ウラになっている。
    Both,
    /// オモテになっている。
    FaceUp,
}

/// 山札。分かっているカードは、`unplaced`、`places`、`groups` のどれか 1 つに書く。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckSituation {
    /// 枚数。
    pub count: u32,
    /// あると分かっているが、何枚目かは分からないカード。
    #[serde(default)]
    pub unplaced: Vec<DeckCard>,
    /// 何枚目かも分かっているカード。
    #[serde(default)]
    pub places: Vec<DeckPlace>,
    /// 位置の組だけが分かっているカード。
    #[serde(default)]
    pub groups: Vec<DeckCardGroup>,
}

/// 山札にあると分かっているカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckCard {
    /// どのカードか。
    pub id: CardId,
    /// 山札にあると、相手も知っているか。
    #[serde(default)]
    pub known_to_opponent: bool,
}

/// 山札の何枚目にあるかも分かっているカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckPlace {
    /// 上から何枚目か。いちばん上が 0。
    pub from_top: u32,
    /// どのカードか。
    pub id: CardId,
    /// 相手が、このカードについて知っていること。
    #[serde(default)]
    pub opponent: OpponentKnowledge,
}

/// 山札のこの位置のどこかにあると分かっているカードの組。どれがどの位置かは分からない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeckCardGroup {
    /// 上から何枚目か。`cards` と同じ数。
    pub from_top: Vec<u32>,
    /// そこにあるカード。
    pub cards: Vec<DeckCard>,
}

/// 自分が位置を知っている山札のカードについて、相手が知っていること。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpponentKnowledge {
    /// 何も知らない。
    #[default]
    Nothing,
    /// 山札にあることだけを知っている。
    Card,
    /// 何枚目かも知っている。
    Place,
    /// 同じ番号のカードの組が、それらの位置の組にあることだけを知っている。
    Group(NonZeroU8),
}

/// 1 人のプレイヤーのもののうち、両者に見えるものと、両者が見た出来事。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicSide {
    /// バトルポケモン。
    pub active: PokemonSituation,
    /// ベンチポケモン。並びの順。
    #[serde(default)]
    pub bench: Vec<PokemonSituation>,
    /// ベンチの枠の数。`None` なら、場のスタジアムと特性から決める。書くなら、それと同じ数にする。
    #[serde(default)]
    pub bench_capacity: Option<u8>,
    /// ベンチの枠の数を最後に変えたスタジアムを、このプレイヤーが出したか。おたがいのベンチを減らすときに、
    /// どちらから選ぶかが決まる。`None` なら、場のスタジアムが枠の数を変えていれば、その持ち主から決める。
    /// もう場に無いスタジアムのことは決められないので、`false` とする。
    #[serde(default)]
    pub trims_first: Option<bool>,
    /// トラッシュ。トラッシュした順。
    #[serde(default)]
    pub discard: Vec<CardId>,
    /// ロストゾーン。置いた順。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost_zone: Vec<CardId>,
    /// このプレイヤーが出した、場のスタジアム。2 枚を組み合わせたスタジアムは、どちらか 1 枚を書く。もう 1 枚も、
    /// 場にあるものとして数える。
    #[serde(default)]
    pub stadium: Option<CardId>,
    /// `stadium` を、上側に書かれた効果を相手に向けて出したか。上下の向きを選んで出すスタジアムだけ。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stadium_turned: bool,
    /// このプレイヤーが受けている、期間つきの効果。受けた順。
    #[serde(default)]
    pub effects: Vec<PlayerEffectSituation>,
    /// このプレイヤーが使った効果のうち、このあと出来事に合わせて働くもの。使った順。
    #[serde(default)]
    pub listeners: Vec<PlayerListenerSituation>,
    /// 前の番と今の番の中できぜつした、このプレイヤーのポケモン。きぜつした順。
    #[serde(default)]
    pub knock_outs: Vec<KnockOutSituation>,
    /// 前の番と今の番の中で、このプレイヤーがとったサイド。
    #[serde(default)]
    pub prizes_taken: Vec<PrizesTakenSituation>,
    /// 今の番に、このプレイヤーが手札から出して使ったトレーナーズ。使った順。
    #[serde(default)]
    pub played: Vec<CardId>,
    /// このプレイヤーの、もう働いた「対戦中、1回しかはたらかない」効果のカードと、もう場に出したポケモン V-UNION。
    /// 今、場にいる V-UNION は、省いても補う。
    #[serde(default)]
    pub once_per_game: Vec<CardId>,
    /// このプレイヤーが、この対戦で VSTAR パワーを使ったか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vstar_power_used: bool,
    /// このプレイヤーが、この対戦で GX ワザを使ったか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gx_attack_used: bool,
    /// 最後に使ったワザ。
    #[serde(default)]
    pub last_attack: Option<LastAttackSituation>,
    /// ワザを 2 回連続で使ったとき、`last_attack` と同じ番に先に使ったワザ。使った順。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier_attacks: Vec<LastAttackSituation>,
    /// 今の番に使った特性。使った順。
    #[serde(default)]
    pub used_abilities: Vec<UsedAbilitySituation>,
    /// 準備の中で相手に伝えたこと。
    #[serde(default, deserialize_with = "StrictSetupReport::deserialize")]
    pub setup: SetupReport,
}

impl PublicSide {
    /// 場にバトルポケモンだけがいて、ほかに何も無い様子。
    #[must_use]
    pub fn new(active: PokemonSituation) -> Self {
        Self {
            active,
            bench: Vec::new(),
            bench_capacity: None,
            trims_first: None,
            discard: Vec::new(),
            lost_zone: Vec::new(),
            stadium: None,
            stadium_turned: false,
            effects: Vec::new(),
            listeners: Vec::new(),
            knock_outs: Vec::new(),
            prizes_taken: Vec::new(),
            played: Vec::new(),
            once_per_game: Vec::new(),
            vstar_power_used: false,
            gx_attack_used: false,
            last_attack: None,
            earlier_attacks: Vec::new(),
            used_abilities: Vec::new(),
            setup: SetupReport::default(),
        }
    }

    /// バトル場、ベンチの順のポケモン。
    fn field(&self) -> impl Iterator<Item = &PokemonSituation> {
        std::iter::once(&self.active).chain(&self.bench)
    }
}

/// 場のポケモン 1 匹。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PokemonSituation {
    /// いちばん上のカード。
    pub card: CardId,
    /// 下に重なっているカード。下から順。
    #[serde(default)]
    pub evolved_from: Vec<CardId>,
    /// `card` と組み合わせて 1 匹になっているカード（ポケモン V-UNION）。種類の順。空なら、`card` と同じ刷りのカードと
    /// 組み合わせていると見る。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub united_with: Vec<CardId>,
    /// 付いているエネルギー。つけた順。
    #[serde(default)]
    pub energies: Vec<CardId>,
    /// 付いているポケモンのどうぐ。つけた順。
    #[serde(default)]
    pub tools: Vec<CardId>,
    /// のっているダメカンの数。
    #[serde(default)]
    pub damage_counters: DamageCounters,
    /// 場に出した番か、進化した番。準備で置いて、進化していなければ `None`。今の番に進化できるかが変わるので、
    /// 読み込むときは `None` も省けない。
    #[serde(deserialize_with = "Option::deserialize")]
    pub entered_turn: Option<u32>,
    /// 退化してから進化していないか。`entered_turn` は退化した番も指すので、その番に進化したのではないことを表す。
    #[serde(default)]
    pub devolved: bool,
    /// 特殊状態。
    #[serde(default, deserialize_with = "StrictConditions::deserialize")]
    pub conditions: SpecialConditions,
    /// 受けている、期間つきの効果。受けた順。カードから分かる、場にあるかぎり働く効果は含まない。
    #[serde(default)]
    pub effects: Vec<PokemonEffectSituation>,
    /// 今の番に、ベンチからバトル場に出たか。
    #[serde(default)]
    pub moved_from_bench: bool,
    /// 1 つ前の番に、ベンチからバトル場に出たか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub moved_from_bench_last_turn: bool,
    /// 持ち主の最後の番（今が持ち主の番なら今の番）に、バトル場からにげたか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retreated: bool,
    /// 今の番に、HP を回復したか。
    #[serde(default)]
    pub healed: bool,
    /// 今の番に、手札からポケモンのどうぐをつけたか。
    #[serde(default)]
    pub tool_attached_from_hand: bool,
    /// 最後の相手の番（今が相手の番なら今の番）に、相手のワザで受けたダメージぶんのダメカン。回復しても減らない。
    #[serde(default)]
    pub attack_damage_taken: DamageCounters,
    /// 最後の相手の番に、バトル場で相手のワザのダメージを受けたか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub damaged_in_active: bool,
}

impl PokemonSituation {
    /// 準備で置いてから何も起きていない `card`。
    #[must_use]
    pub fn new(card: CardId) -> Self {
        Self {
            card,
            evolved_from: Vec::new(),
            united_with: Vec::new(),
            energies: Vec::new(),
            tools: Vec::new(),
            damage_counters: DamageCounters::default(),
            entered_turn: None,
            devolved: false,
            conditions: SpecialConditions::default(),
            effects: Vec::new(),
            moved_from_bench: false,
            moved_from_bench_last_turn: false,
            retreated: false,
            healed: false,
            tool_attached_from_hand: false,
            attack_damage_taken: DamageCounters::default(),
            damaged_in_active: false,
        }
    }
}

/// 効果を出したカード。種類で、防ぐ効果が働くかが変わる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceCard {
    /// ワザを使ったポケモンのカード。
    Attack(SeenCard),
    /// 特性を持つポケモンのカード。
    Ability(SeenCard),
    /// トレーナーズ。
    Trainer(SeenCard),
    /// ポケモンのどうぐ。
    Tool(SeenCard),
    /// 特殊エネルギー。
    Energy(SeenCard),
}

/// 場のポケモンが受けている効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PokemonEffectSituation {
    /// 効果の中身。
    pub effect: PokemonEffect,
    /// 働く期間。
    pub period: EffectPeriod,
    /// 効果を出したカード。
    pub source: SourceCard,
    /// 効果を使ったプレイヤー。
    pub user: PlayerId,
    /// 効果を使ったポケモンが、バトル場をはなれたら消えるか。使ったポケモンは
    /// [`PlayerEffectSituation::while_user_active`] と同じ。
    #[serde(default)]
    pub while_user_active: bool,
}

/// プレイヤーが受けている効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerEffectSituation {
    /// 受けるものと効果。「自分」は、効果を受けているプレイヤー。
    pub effect: Passive,
    /// 働く期間。
    pub period: EffectPeriod,
    /// 効果を出したカード。
    pub source: SourceCard,
    /// 受けたときに場にいて、効果を受けなかったポケモンの番号。
    #[serde(default)]
    pub except: Vec<u8>,
    /// `except` のうち、場のポケモンに広く働く効果に守られているだけで、守られなくなったら効果を受けるポケモンの番号。
    #[serde(default)]
    pub sheltered: Vec<u8>,
    /// GX ワザの効果か。
    #[serde(default)]
    pub by_gx_attack: bool,
    /// 効果を使ったポケモンが、バトル場をはなれたら消えるか。使ったポケモンは、`source` の持ち主の今の
    /// バトルポケモン。退化などで、`source` のカードがそのポケモンに重なっていないこともある。
    #[serde(default)]
    pub while_user_active: bool,
}

/// プレイヤーが使った効果のうち、このあと出来事に合わせて働くもの 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerListenerSituation {
    /// 働く出来事と効果。「自分」は、効果を使ったプレイヤー。
    pub trigger: Trigger,
    /// 働く期間。
    pub period: EffectPeriod,
    /// 効果を出したカード。
    pub source: SourceCard,
}

/// 番の中できぜつしたポケモン 1 匹。番の後のポケモンチェックでのきぜつは含まない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnockOutSituation {
    /// きぜつした番の数。
    pub turn: u32,
    /// きぜつしたときの、いちばん上のカード。
    pub card: CardId,
    /// きぜつしたときのタイプ。
    pub types: Vec<EnergyType>,
    /// ワザのダメージを受けてきぜつしたなら、そのワザのこと。
    #[serde(default)]
    pub attack: Option<KnockOutAttack>,
}

/// きぜつさせたワザのダメージ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnockOutAttack {
    /// ワザを使ったプレイヤー。
    pub user: PlayerId,
    /// きぜつしたポケモンが、バトル場でダメージを受けたか。
    pub in_active: bool,
    /// ワザを使ったポケモンの効果で、多くとるサイドの枚数。
    #[serde(default)]
    pub more_prizes: u8,
    /// ワザを使ったポケモンの、いちばん上のカード。
    #[serde(default)]
    pub user_card: Option<CardId>,
    /// ダメージを受ける前は、HP がまんたんだったか。
    #[serde(default)]
    pub at_full_hp: bool,
}

/// ある番の中でとったサイド。番の後のポケモンチェックでとったものは含まない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizesTakenSituation {
    /// とった番の数。
    pub turn: u32,
    /// とった枚数。
    pub count: u8,
}

/// 最後に使ったワザ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LastAttackSituation {
    /// 使った番の数。
    pub turn: u32,
    /// 使ったときの、いちばん上のカード。
    pub card: CardId,
    /// 使ったワザの並び順。
    pub attack: AttackIndex,
    /// ほかのカードに書かれているワザなら、そのカード。
    #[serde(default)]
    pub of: Option<CardId>,
    /// その効果で、GX ワザを使ったか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_gx_effect: bool,
    /// 使ったポケモンの番号。もう場にいなければ `None`。同じポケモンが次に何をできるかが変わるので、
    /// 読み込むときは `None` も省けない。
    #[serde(deserialize_with = "Option::deserialize")]
    pub pokemon: Option<u8>,
}

/// 今の番に使った特性 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsedAbilitySituation {
    /// 使ったときの、いちばん上のカード。
    pub card: CardId,
    /// 特性の並び順。
    pub ability: AbilityIndex,
    /// 使ったポケモンの番号。もう場にいなければ `None`。同じポケモンが次に何をできるかが変わるので、
    /// 読み込むときは `None` も省けない。
    #[serde(deserialize_with = "Option::deserialize")]
    pub pokemon: Option<u8>,
}

/// [`Situation`] で表せないか、[`Situation`] から組み立てられない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SituationError {
    /// 番の中の行動を選ぶ場面でない。
    Scene(Scene),
    /// 番の数が 0 か、今の番より後。
    Turn(u32),
    /// カードの定義に無いカード ID がある。
    UndefinedCard(CardId),
    /// カードが足りない。自分のものなら、見えているカードがデッキに無い。相手のものなら、前に見えたカードの
    /// 入る場所が、見えない領域に残っていない。
    MissingCard {
        /// 持ち主。
        owner: PlayerId,
        /// 足りないカード。
        id: CardId,
    },
    /// 自分のデッキの枚数が、場と領域にあるカードの数と合わない。
    DeckSize {
        /// 場と領域にあるカードの数。
        placed: usize,
        /// デッキの枚数。
        listed: usize,
    },
    /// カードが多すぎる。
    TooManyCards,
    /// 分かっているカードが、領域の枚数より多い。
    TooManyKnown {
        /// 領域を持つプレイヤー。
        player: PlayerId,
        /// 領域。
        zone: Zone,
    },
    /// サイドのこの位置が、枚数の外か、2 回書いてある。
    PrizeSlot {
        /// サイドの持ち主。
        player: PlayerId,
        /// 位置。
        slot: u32,
    },
    /// 山札のこの位置（上から 0 で数える）が、枚数の外か、2 回書いてある。
    DeckPosition {
        /// 山札を持つプレイヤー。
        player: PlayerId,
        /// 位置。
        from_top: u32,
    },
    /// 山札の位置の組の、位置とカードの数が違うか、組が多すぎる。
    DeckGroups(PlayerId),
    /// 場に、この番号のポケモンがいないか、指したカードがそのポケモンに無い。
    NoSuchPokemon {
        /// 場を持つプレイヤー。
        player: PlayerId,
        /// 番号。
        pokemon: u8,
    },
    /// カードに、この並び順の、使う特性が無い。
    NoSuchAbility {
        /// 特性を持つとしたカード。
        id: CardId,
        /// 特性の並び順。
        ability: AbilityIndex,
    },
    /// カードに、この並び順のワザが無い。
    NoSuchAttack {
        /// ワザが書かれているとしたカード。
        id: CardId,
        /// ワザの並び順。
        attack: AttackIndex,
    },
    /// ワザを使ったとした番が、そのプレイヤーの番でない。
    AttackTurn {
        /// ワザを使ったとしたプレイヤー。
        player: PlayerId,
        /// 番の数。
        turn: u32,
    },
    /// 残りのサイドが無いので、対戦は終わっている。
    NoPrizes(PlayerId),
    /// 判断の数の上限が 0 で、1 つも答えられない。
    NoDecisions,
    /// 受け取る量の上限を超えている。
    TooLarge(Excess),
    /// ベンチのポケモンが多すぎる。
    BenchOverCapacity(PlayerId),
    /// [`PublicSide::bench_capacity`] が、場のスタジアムと特性から決まる枠の数と違う。
    BenchCapacity {
        /// ベンチを持つプレイヤー。
        player: PlayerId,
        /// 書いてある数。
        written: u8,
        /// 場から決まる数。
        actual: u8,
    },
    /// このプレイヤーの [`PublicSide::trims_first`] が、場のスタジアムか、もう 1 人のものと合わない。
    TrimsFirst(PlayerId),
    /// どちらのカードにも、たねポケモンが見当たらない。
    NoBasicPokemon,
    /// 対戦の途中の様子として成り立たない。
    Contradiction(Vec<InvariantViolation>),
    /// 見えないカードが関わっている。
    Hidden(DeterminizeError),
}

impl fmt::Display for SituationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SituationError::Scene(scene) => f.write_str(match scene {
                Scene::MainAction => "番の中の行動を選ぶ判断を待っていない",
                Scene::Setup => "準備の途中は扱わない。番の中の行動を選ぶ場面で作る",
                Scene::Resolving => {
                    "処理の途中は、続きの手順と選び終えたものが見えるものだけから決まらないので扱わない。\
                     番の中の行動を選ぶ場面で作る"
                }
                Scene::Finished => "対戦が終わっている",
            }),
            SituationError::Turn(turn) => write!(f, "番の数 {turn} は、1 以上で今の番まででない"),
            SituationError::UndefinedCard(id) => write!(f, "カード ID {} は定義に無い", id.0),
            SituationError::MissingCard { owner, id } => {
                write!(f, "{owner:?} のカード ID {} が足りない", id.0)
            }
            SituationError::DeckSize { placed, listed } => write!(
                f,
                "自分のデッキは {listed} 枚で、場と領域にある {placed} 枚と違う"
            ),
            SituationError::TooManyCards => f.write_str("カードが多すぎる"),
            SituationError::TooManyKnown { player, zone } => write!(
                f,
                "{player:?} の {zone:?} の分かっているカードが、枚数より多い"
            ),
            SituationError::PrizeSlot { player, slot } => write!(
                f,
                "{player:?} のサイドの {slot} 番目が、枚数の外か、2 回書いてある"
            ),
            SituationError::DeckPosition { player, from_top } => write!(
                f,
                "{player:?} の山札の、上から {from_top} 番目が枚数の外か、2 回書いてある"
            ),
            SituationError::DeckGroups(player) => write!(
                f,
                "{player:?} の山札の位置の組が多すぎるか、位置とカードの数が違う"
            ),
            SituationError::NoSuchPokemon { player, pokemon } => write!(
                f,
                "{player:?} の場の {pokemon} 番のポケモンがいないか、指したカードを持っていない"
            ),
            SituationError::NoSuchAbility { id, ability } => write!(
                f,
                "カード ID {} に、使う特性の {} 番は無い",
                id.0, ability.0
            ),
            SituationError::NoSuchAttack { id, attack } => {
                write!(f, "カード ID {} に、ワザの {} 番は無い", id.0, attack.0)
            }
            SituationError::AttackTurn { player, turn } => {
                write!(f, "{turn} 番目の番は {player:?} の番でないので、ワザを使えない")
            }
            SituationError::NoPrizes(player) => {
                write!(f, "{player:?} の残りのサイドが無いので、対戦は終わっている")
            }
            SituationError::NoDecisions => f.write_str("max_decisions は 1 以上にする"),
            SituationError::TooLarge(excess) => excess.fmt(f),
            SituationError::BenchOverCapacity(player) => {
                write!(f, "{player:?} のベンチのポケモンが多すぎる")
            }
            SituationError::BenchCapacity {
                player,
                written,
                actual,
            } => write!(
                f,
                "{player:?} の bench_capacity は {written} だが、場のスタジアムと特性からは {actual} になる"
            ),
            SituationError::TrimsFirst(player) => write!(
                f,
                "{player:?} の trims_first が、場のスタジアムの持ち主か、もう 1 人の trims_first と合わない"
            ),
            SituationError::NoBasicPokemon => f.write_str("たねポケモンが 1 枚も無い"),
            SituationError::Contradiction(violations) => {
                write!(f, "対戦の途中の様子として成り立たない：{violations:?}")
            }
            SituationError::Hidden(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SituationError {}

#[cfg(test)]
pub(in crate::determinize) mod tests;
