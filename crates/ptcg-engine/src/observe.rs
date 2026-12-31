//! プレイヤーごとの観測。そのプレイヤーに見せてよいものだけを並べて、一から組み立てる。
//!
//! 状態から見えないものを消す方式は消し漏れが起きるので使わない（docs/design.md 4 章）。
//! 見えない領域は、枚数と、そのプレイヤーが知っているカードだけで表す
//! （docs/design-decisions.md 7.2）。探索用の状態は、観測ではなく状態から作り直す（`determinize`）。

mod limits;
mod now;

use std::num::NonZeroU8;

use serde::{Deserialize, Serialize};

use crate::applied::{AppliedKind, EffectPeriod, Origin};
use crate::catalog::{ContinuousEffect, EnergyType, Passive, Provides, Trigger};
use crate::condition::SpecialConditions;
use crate::damage::DamageCounters;
use crate::decision::PendingDecision;
use crate::derived::{HandLimit, LimitReceiver};
use crate::effect::{ChoicePurpose, field_pokemon};
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::setup::SetupReport;
use crate::state::GameState;
use crate::turn::TurnInfo;
use crate::zones::FieldPokemon;

pub use limits::HandLimitView;
pub use now::{
    LastAttackView, PickedView, PokemonStatsView, ResolvingView, ThisTurnView, UsedAbilityView,
};

/// 1 人のプレイヤーから見える対戦の様子。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Observation {
    me: PlayerId,
    turn: Option<TurnInfo>,
    tiebreaks: u16,
    players: [PlayerView; 2],
    decision: Option<PendingDecision>,
    purpose: Option<ChoicePurpose>,
    resolving: Vec<ResolvingView>,
    picked: Option<PickedView>,
    first_attack: bool,
}

impl Observation {
    /// 観測するプレイヤー。
    #[must_use]
    pub fn me(&self) -> PlayerId {
        self.me
    }

    /// 今の番。準備の間は `None`。番の情報は両者に公開する。
    #[must_use]
    pub fn turn(&self) -> Option<TurnInfo> {
        self.turn
    }

    /// これまでに始めたタイブレークの数。1 以上なら、相手よりサイドが少なくなれば勝つ
    /// （上級ガイド p.13、docs/design-effects.md 7.3）。両者に公開する。
    #[must_use]
    pub fn tiebreaks(&self) -> u16 {
        self.tiebreaks
    }

    /// `player` の領域の見え方。
    #[must_use]
    pub fn player(&self, player: PlayerId) -> &PlayerView {
        match player {
            PlayerId::P0 => &self.players[0],
            PlayerId::P1 => &self.players[1],
        }
    }

    /// 自分が答える判断。判断待ちでないときと、相手の判断を待っているときは `None`。
    #[must_use]
    pub fn decision(&self) -> Option<&PendingDecision> {
        self.decision.as_ref()
    }

    /// 自分が答える判断の、選んだものの使いみち。ほかのときは `None`。
    ///
    /// 効果の中でカードかポケモンかワザを選ぶ判断、コストの手札を選ぶ判断、にげるためのエネルギーを選ぶ判断、
    /// サイドをとる判断、きぜつしたポケモンを手札にもどすかロストゾーンに置くかを選ぶ判断で出す。
    ///
    /// 相手が選んでいるときは出さない。伏せて選んだカードを何に使うかが、行う前に分かってしまうため。
    #[must_use]
    pub fn purpose(&self) -> Option<&ChoicePurpose> {
        self.purpose.as_ref()
    }

    /// 解決している途中のワザ、特性、トレーナーズ、どうぐの効果。いちばん内側（次に進むもの）が先。
    /// 相手の効果も含む。
    #[must_use]
    pub fn resolving(&self) -> &[ResolvingView] {
        &self.resolving
    }

    /// 効果の中で 1 つずつ選んでいる途中なら、もう選んだもの。相手が選んでいるときも出す。
    #[must_use]
    pub fn picked(&self) -> Option<&PickedView> {
        self.picked.as_ref()
    }

    /// この番の 1 回目のワザの途中か。サイドをとり終えるまでと、2 回目を使うかを選ぶところまで含む。ワザを
    /// 2 回連続で使えるポケモンなら、このあとにもう 1 回使える。
    #[must_use]
    pub fn first_attack(&self) -> bool {
        self.first_attack
    }
}

/// 1 人のプレイヤーの領域の見え方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayerView {
    active: Option<PokemonView>,
    bench: Vec<PokemonView>,
    bench_capacity: u8,
    discard: Vec<CardView>,
    hand: HiddenZone,
    deck: HiddenZone,
    prizes: HiddenZone,
    stadium: Option<CardView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stadium_partner: Option<CardView>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    stadium_turned: bool,
    playing: Vec<CardView>,
    lost_zone: Vec<CardView>,
    setup: SetupReport,
    effects: Vec<PlayerEffectView>,
    listeners: Vec<PlayerListenerView>,
    knock_outs: Vec<KnockOutView>,
    played: Vec<CardId>,
    once_per_game: Vec<CardId>,
    vstar_power_used: bool,
    gx_attack_used: bool,
    last_attack: Option<LastAttackView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    earlier_attacks: Vec<LastAttackView>,
    used_abilities: Vec<UsedAbilityView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hand_limits: Vec<HandLimitView>,
}

impl PlayerView {
    /// バトル場のポケモン。
    #[must_use]
    pub fn active(&self) -> Option<&PokemonView> {
        self.active.as_ref()
    }

    /// ベンチのポケモン。並びは出した順。
    #[must_use]
    pub fn bench(&self) -> &[PokemonView] {
        &self.bench
    }

    /// 今のベンチの枠の数（通常は 5、スタジアムなどで変わる）。満杯かどうかは公開の情報。
    #[must_use]
    pub fn bench_capacity(&self) -> u8 {
        self.bench_capacity
    }

    /// トラッシュ。並びはトラッシュした順。
    #[must_use]
    pub fn discard(&self) -> &[CardView] {
        &self.discard
    }

    /// ロストゾーン。並びは置いた順。両者に見える。
    #[must_use]
    pub fn lost_zone(&self) -> &[CardView] {
        &self.lost_zone
    }

    /// 手札。自分の手札なら全部が見える。
    #[must_use]
    pub fn hand(&self) -> &HiddenZone {
        &self.hand
    }

    /// 山札。
    #[must_use]
    pub fn deck(&self) -> &HiddenZone {
        &self.deck
    }

    /// サイド。
    #[must_use]
    pub fn prizes(&self) -> &HiddenZone {
        &self.prizes
    }

    /// このプレイヤーが出した、場のスタジアム。公開の情報。
    #[must_use]
    pub fn stadium(&self) -> Option<CardView> {
        self.stadium
    }

    /// 場のスタジアムと組み合わせて、1 枚のスタジアムになっているカード。1 枚のスタジアムなら `None`。公開の情報。
    #[must_use]
    pub fn stadium_partner(&self) -> Option<CardView> {
        self.stadium_partner
    }

    /// 場のスタジアムを、上側に書かれた効果を相手に向けて出したか。公開の情報。
    #[must_use]
    pub fn stadium_turned(&self) -> bool {
        self.stadium_turned
    }

    /// 使っている途中のグッズとサポート。公開の情報。
    #[must_use]
    pub fn playing(&self) -> &[CardView] {
        &self.playing
    }

    /// 準備の中で相手に伝えたこと（たねポケモンがあるか、引き直した回数）。公開の情報。
    #[must_use]
    pub fn setup(&self) -> SetupReport {
        self.setup
    }

    /// このプレイヤーが受けている、期間つきの効果。受けた順。公開の情報。
    #[must_use]
    pub fn effects(&self) -> &[PlayerEffectView] {
        &self.effects
    }

    /// このプレイヤーが使った効果のうち、このあと出来事に合わせて働くもの（「このカードを使った番の終わりに、
    /// 〜する」）。使った順。公開の情報。
    #[must_use]
    pub fn listeners(&self) -> &[PlayerListenerView] {
        &self.listeners
    }

    /// 今の番と 1 つ前の番にきぜつした、このプレイヤーのポケモン。きぜつした順。番の後のポケモンチェックでの
    /// きぜつは、どの番にも数えないので含まない。公開の情報で、「前の相手の番に、自分のポケモンが
    /// きぜつしていたなら」の判定に使われる。
    #[must_use]
    pub fn knock_outs(&self) -> &[KnockOutView] {
        &self.knock_outs
    }

    /// 今の番に、このプレイヤーが手札から出して使ったグッズ、サポート、スタジアム。使った順。公開の情報で、
    /// 「この番、手札からサポートを出して使っていたなら」の判定に使われる。使ったあとに山札や手札へ動く
    /// ことがあるので、添字は出さない。
    #[must_use]
    pub fn played(&self) -> &[CardId] {
        &self.played
    }

    /// このプレイヤーの、「対戦中、1回しかはたらかない」効果がもう働いたカードと、組み合わせてもう場に出した
    /// ポケモン。名前が同じカードは、最初の 1 枚だけを出す。公開の情報。
    #[must_use]
    pub fn once_per_game(&self) -> &[CardId] {
        &self.once_per_game
    }

    /// この対戦で VSTAR パワーを使ったか。ワザ、特性、どうぐのものを合わせて、対戦中に 1 回だけ使える。
    /// 両者に公開する。
    #[must_use]
    pub fn vstar_power_used(&self) -> bool {
        self.vstar_power_used
    }

    /// この対戦で GX ワザを使ったか。対戦中に 1 回だけ使える。VSTAR パワーとは別に数える。
    #[must_use]
    pub fn gx_attack_used(&self) -> bool {
        self.gx_attack_used
    }

    /// 最後に使ったワザ。前の番のものも含む。公開の情報。
    #[must_use]
    pub fn last_attack(&self) -> Option<LastAttackView> {
        self.last_attack
    }

    /// ワザを 2 回連続で使ったとき、[`PlayerView::last_attack`] と同じ番に先に使ったワザ。使った順。公開の情報。
    #[must_use]
    pub fn earlier_attacks(&self) -> &[LastAttackView] {
        &self.earlier_attacks
    }

    /// この番に使った特性。使った順。公開の情報。
    #[must_use]
    pub fn used_abilities(&self) -> &[UsedAbilityView] {
        &self.used_abilities
    }

    /// 場のカードの特性、スタジアム、どうぐなどのために、今このプレイヤーが手札から出せないもの。ワザなどで受けた
    /// 効果は [`PlayerView::effects`] にあるので含まない。準備の間は空。公開の情報。
    #[must_use]
    pub fn hand_limits(&self) -> &[HandLimitView] {
        &self.hand_limits
    }
}

/// きぜつしたポケモン 1 匹の見え方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KnockOutView {
    turn: u32,
    card: CardId,
    types: Vec<EnergyType>,
    by_attack_damage: bool,
}

impl KnockOutView {
    /// きぜつした番の数（[`TurnInfo::number`]）。
    #[must_use]
    pub fn turn(&self) -> u32 {
        self.turn
    }

    /// きぜつしたときの、いちばん上のカード。きぜつしたあとに動くことがあるので、添字は出さない。
    #[must_use]
    pub fn card(&self) -> CardId {
        self.card
    }

    /// きぜつしたときのタイプ。タイプを足す効果を反映したもの。
    #[must_use]
    pub fn types(&self) -> &[EnergyType] {
        &self.types
    }

    /// ワザのダメージを受けてきぜつしたか。ワザや特性の効果、ダメカンによるきぜつなら `false`。
    #[must_use]
    pub fn by_attack_damage(&self) -> bool {
        self.by_attack_damage
    }
}

/// 場のポケモンの見え方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PokemonView {
    card: Option<CardView>,
    evolved_from: Vec<CardView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    united_with: Vec<CardView>,
    energies: Vec<CardView>,
    provided: Vec<ProvidedEnergy>,
    tools: Vec<CardView>,
    damage_counters: DamageCounters,
    entered_turn: Option<u32>,
    conditions: SpecialConditions,
    effects: Vec<PokemonEffectView>,
    knocked_out: bool,
    this_turn: ThisTurnView,
    stats: Option<PokemonStatsView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hand_limits: Vec<HandLimitView>,
}

/// 付いているエネルギー 1 枚が働くタイプと個数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ProvidedEnergy {
    provides: Provides,
    units: u8,
}

impl ProvidedEnergy {
    /// 働くタイプ。
    #[must_use]
    pub fn provides(self) -> Provides {
        self.provides
    }

    /// 何個ぶんとして働くか。
    #[must_use]
    pub fn units(self) -> u8 {
        self.units
    }
}

impl PokemonView {
    /// ポケモンのカード。裏向きで知らないとき（準備で相手が置いたポケモン）は `None` で、
    /// いることだけが分かる。
    #[must_use]
    pub fn card(&self) -> Option<CardView> {
        self.card
    }

    /// 下に重なっている進化前のカード。下から順。
    #[must_use]
    pub fn evolved_from(&self) -> &[CardView] {
        &self.evolved_from
    }

    /// いちばん上のカードと組み合わせて、1 匹のポケモンになっているカード（ポケモン V-UNION）。種類の順で、いちばん上の
    /// カードが 1 番目の種類。1 枚で 1 匹のポケモンなら空。
    #[must_use]
    pub fn united_with(&self) -> &[CardView] {
        &self.united_with
    }

    /// 付いているエネルギー。並びはつけた順。
    #[must_use]
    pub fn energies(&self) -> &[CardView] {
        &self.energies
    }

    /// 付いているエネルギーが、今どのタイプの何個ぶんとして働くか。並びは [`PokemonView::energies`] と
    /// 同じ。特殊エネルギーは、ついているポケモンや場の様子で変わる。
    #[must_use]
    pub fn provided(&self) -> &[ProvidedEnergy] {
        &self.provided
    }

    /// 付いているポケモンのどうぐ。並びはつけた順。
    #[must_use]
    pub fn tools(&self) -> &[CardView] {
        &self.tools
    }

    /// のっているダメカン。裏向きのポケモンにも公開する（準備の間は 0 個）。
    #[must_use]
    pub fn damage_counters(&self) -> DamageCounters {
        self.damage_counters
    }

    /// 場に出した番か、進化した番。準備で置いたポケモンは `None`。どちらも両者が見ている。
    #[must_use]
    pub fn entered_turn(&self) -> Option<u32> {
        self.entered_turn
    }

    /// 特殊状態。両者に公開する。
    #[must_use]
    pub fn conditions(&self) -> SpecialConditions {
        self.conditions
    }

    /// 受けている効果。まだ働く番が来ていないものも含み、受けた順。両者に公開する。
    /// 特性、どうぐ、スタジアムが場にあるかぎり働く効果は、カードから分かるので含まない。
    #[must_use]
    pub fn effects(&self) -> &[PokemonEffectView] {
        &self.effects
    }

    /// 効果できぜつさせられ、きぜつの処理を待っているか。きぜつさせた効果の中の判断で `true` になる
    /// （「使ったなら、このポケモンをきぜつさせる」特性で、エネルギーをつけるポケモンを選ぶときなど）。
    /// 両者に公開する。
    #[must_use]
    pub fn knocked_out(&self) -> bool {
        self.knocked_out
    }

    /// この番に起きたこと。両者に公開する。
    #[must_use]
    pub fn this_turn(&self) -> ThisTurnView {
        self.this_turn
    }

    /// 継続効果を反映した今の値。準備の間は `None`。
    #[must_use]
    pub fn stats(&self) -> Option<&PokemonStatsView> {
        self.stats.as_ref()
    }

    /// 場のカードの特性、スタジアム、どうぐなどのために、今このポケモンに手札からつけられないもの。ワザなどで
    /// 受けた効果は [`PokemonView::effects`] にあるので含まない。準備の間は空。両者に公開する。
    #[must_use]
    pub fn hand_limits(&self) -> &[HandLimitView] {
        &self.hand_limits
    }
}

/// 場のポケモンが受けている効果 1 つの見え方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PokemonEffectView {
    effect: PokemonEffect,
    period: EffectPeriod,
    source: Option<EffectSource>,
    user: Option<PlayerId>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    while_user_active: bool,
}

/// 受けている効果を出したカード。種類で、防ぐ効果（「ワザの効果を受けない」）が働くかが変わる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EffectSource {
    /// ワザ。使ったポケモンのカード。
    Attack(CardId),
    /// 特性。持つポケモンのカード。
    Ability(CardId),
    /// トレーナーズ。
    Trainer(CardId),
    /// ポケモンのどうぐ。
    Tool(CardId),
    /// 特殊エネルギー。
    Energy(CardId),
}

/// 場のポケモンが受けている効果の中身。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PokemonEffect {
    /// 期間のあいだ働く継続効果（「にげられない」「ワザのダメージは「-20」される」）。
    Continuous(ContinuousEffect),
    /// 期間のあいだに出来事が起きると働く効果。
    Listener(Box<Trigger>),
    /// 場をはなれるまで持つ特性。
    Ability(Box<Passive>),
}

impl PokemonEffectView {
    /// 効果の中身。
    #[must_use]
    pub fn effect(&self) -> &PokemonEffect {
        &self.effect
    }

    /// 働く期間。
    #[must_use]
    pub fn period(&self) -> EffectPeriod {
        self.period
    }

    /// 効果を出したカード。使ったときに両者が見ている。今どこにあるかは見えないことがあるので、
    /// 添字は出さない。対戦の中では `None` にならない。
    #[must_use]
    pub fn source(&self) -> Option<EffectSource> {
        self.source
    }

    /// 効果を使ったポケモンが、バトル場をはなれたら消えるか。
    #[must_use]
    pub fn while_user_active(&self) -> bool {
        self.while_user_active
    }

    /// 効果を使ったプレイヤー。リスナーの「自分」。対戦の中では `None` にならない。
    #[must_use]
    pub fn user(&self) -> Option<PlayerId> {
        self.user
    }
}

/// プレイヤーが受けている効果 1 つの見え方（「次の相手の番、相手は手札からグッズを出して使えない」）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayerEffectView {
    effect: Passive,
    period: EffectPeriod,
    source: Option<EffectSource>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    except: Vec<CardIdx>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    sheltered: Vec<CardIdx>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    by_gx_attack: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    while_user_active: bool,
}

impl PlayerEffectView {
    /// 効果を使ったポケモンが、バトル場をはなれたら消えるか。
    #[must_use]
    pub fn while_user_active(&self) -> bool {
        self.while_user_active
    }

    /// 受けたときに場にいて、効果を受けなかったポケモンの、いちばん上のカード。もう場にいないものは出さない。
    #[must_use]
    pub fn except(&self) -> &[CardIdx] {
        &self.except
    }

    /// [`Self::except`] のうち、場のポケモンに広く働く効果に守られているだけで、守られなくなったら効果を受けるもの。
    #[must_use]
    pub fn sheltered(&self) -> &[CardIdx] {
        &self.sheltered
    }

    /// GX ワザの効果か。GX ワザだけを防ぐ効果に守られるポケモンが、効果を受けるかが決まる。
    #[must_use]
    pub fn by_gx_attack(&self) -> bool {
        self.by_gx_attack
    }

    /// 受けるものと効果。「自分」は、効果を受けているプレイヤー。
    #[must_use]
    pub fn effect(&self) -> &Passive {
        &self.effect
    }

    /// 働く期間。
    #[must_use]
    pub fn period(&self) -> EffectPeriod {
        self.period
    }

    /// 効果を出したカード。[`PokemonEffectView::source`] と同じく、添字は出さない。
    #[must_use]
    pub fn source(&self) -> Option<EffectSource> {
        self.source
    }
}

/// プレイヤーが使った効果のうち、このあと出来事に合わせて働くもの 1 つの見え方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayerListenerView {
    trigger: Trigger,
    period: EffectPeriod,
    source: Option<EffectSource>,
}

impl PlayerListenerView {
    /// 働く出来事と効果。「自分」は、効果を使ったプレイヤー。
    #[must_use]
    pub fn trigger(&self) -> &Trigger {
        &self.trigger
    }

    /// 働く期間。
    #[must_use]
    pub fn period(&self) -> EffectPeriod {
        self.period
    }

    /// 効果を出したカード。[`PokemonEffectView::source`] と同じく、添字は出さない。
    #[must_use]
    pub fn source(&self) -> Option<EffectSource> {
        self.source
    }
}

/// 見えないことがある領域（手札、山札、サイド）の見え方。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HiddenZone {
    count: u32,
    known: Vec<CardView>,
    positions: Vec<DeckPosition>,
    groups: Vec<DeckGroup>,
    face_up: Vec<u32>,
}

impl HiddenZone {
    /// 領域の枚数。
    #[must_use]
    pub fn count(&self) -> u32 {
        self.count
    }

    /// 領域のカードのうち、観測するプレイヤーが知っているもの。
    ///
    /// 自分のサイドは、自分の山札をすべて見たときに分かる。どの位置にどれがあるかは、[`HiddenZone::positions`]
    /// にあるカードのほかは分からない。
    ///
    /// 自分の手札は並びのまま全部が入る。ほかは [`CardIdx`] の順に並べる。
    /// 領域の中の並びは記録していない知識なので、並びから位置を推測させないため。
    #[must_use]
    pub fn known(&self) -> &[CardView] {
        &self.known
    }

    /// [`HiddenZone::known`] のうち、山札かサイドの何枚目にあるかも知っているもの。上から順。手札では空。
    ///
    /// 山札では、上か下から見たカードと、上か下に置いたカードの位置で、山札を切ると分からなくなる。サイドでは、
    /// 効果でオモテを見たか、オモテになっているカードの位置。
    #[must_use]
    pub fn positions(&self) -> &[DeckPosition] {
        &self.positions
    }

    /// [`HiddenZone::known`] のうち、山札のこの位置のどこかにあると分かっている、2 枚以上の組。切って山札の
    /// 下にもどしたカードなど。いちばん上の位置の順に並べる。山札のほかでは空。
    #[must_use]
    pub fn groups(&self) -> &[DeckGroup] {
        &self.groups
    }

    /// サイドのうち、対戦が終わるまでオモテになっているものの位置。[`Choice::PrizeSlot`](crate::Choice::PrizeSlot)
    /// と同じ数え方で、小さい順。サイドのほかでは空。
    #[must_use]
    pub fn face_up(&self) -> &[u32] {
        &self.face_up
    }
}

/// 位置の組だけを知っている、山札のカードの組。どれがどの位置にあるかは分からない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeckGroup {
    from_top: Vec<u32>,
    cards: Vec<CardView>,
}

impl DeckGroup {
    /// 上から何枚目か。いちばん上が 0。小さい順で、[`DeckGroup::cards`] と同じ数。
    #[must_use]
    pub fn from_top(&self) -> &[u32] {
        &self.from_top
    }

    /// そこにあるカード。[`CardIdx`] の順。
    #[must_use]
    pub fn cards(&self) -> &[CardView] {
        &self.cards
    }
}

/// 位置を知っている、山札かサイドのカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DeckPosition {
    from_top: u32,
    card: CardView,
}

impl DeckPosition {
    /// 上から何枚目か。いちばん上が 0。サイドなら、[`Choice::PrizeSlot`](crate::Choice::PrizeSlot) の番号。
    #[must_use]
    pub fn from_top(self) -> u32 {
        self.from_top
    }

    /// そこにあるカード。
    #[must_use]
    pub fn card(self) -> CardView {
        self.card
    }
}

/// 見えている 1 枚のカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardView {
    idx: CardIdx,
    id: CardId,
}

impl CardView {
    /// 状態の中のどのカードか。
    #[must_use]
    pub fn idx(self) -> CardIdx {
        self.idx
    }

    /// どのカードか（公式のカード ID）。
    #[must_use]
    pub fn id(self) -> CardId {
        self.id
    }
}

impl GameState {
    /// `me` から見える対戦の様子を作る。
    ///
    /// 知らないカードは、添字も ID も含めない。
    #[must_use]
    pub fn observe(&self, me: PlayerId) -> Observation {
        let decision = self
            .pending_decision()
            .filter(|decision| decision.player() == me);
        let purpose = decision.as_ref().and_then(|_| self.choice_purpose());
        let limits = self.hand_limit_sources();
        Observation {
            me,
            turn: self.turn(),
            tiebreaks: self.tiebreaks(),
            players: PlayerId::ALL.map(|owner| self.player_view(me, owner, &limits)),
            decision,
            purpose,
            resolving: self.resolving_views(me),
            picked: self.picked_view(me),
            first_attack: self.in_first_attack(),
        }
    }

    fn player_view(&self, me: PlayerId, owner: PlayerId, limits: &[HandLimit]) -> PlayerView {
        let zones = self.zones(owner);
        // 下に重なるカードと付いているカードは公開だが、見せるのは知っているカードだけにする。
        let known = |cards: &[CardIdx]| {
            cards
                .iter()
                .filter(|&&card| self.is_known(card, me))
                .filter_map(|&card| self.card_view(card))
                .collect()
        };
        let pokemon = |pokemon: &FieldPokemon| PokemonView {
            card: self
                .is_known(pokemon.card(), me)
                .then(|| self.card_view(pokemon.card()))
                .flatten(),
            evolved_from: known(pokemon.evolved_from()),
            united_with: known(pokemon.united_with()),
            energies: known(pokemon.energies()),
            provided: self.provided_energies(pokemon, me),
            tools: known(pokemon.tools()),
            damage_counters: pokemon.damage_counters(),
            entered_turn: pokemon.entered_turn(),
            conditions: *pokemon.conditions(),
            effects: self.pokemon_effect_views(pokemon),
            knocked_out: pokemon.is_knocked_out_by_effect(),
            this_turn: self.this_turn_view(owner, pokemon.id()),
            stats: self.stats_view(pokemon.card()),
            hand_limits: self.limit_views(limits, LimitReceiver::Pokemon(pokemon.card())),
        };
        let hand = if me == owner {
            // 自分の手札は必ず知っている。
            HiddenZone {
                count: zone_count(zones.hand()),
                known: self.card_views(zones.hand()),
                positions: Vec::new(),
                groups: Vec::new(),
                face_up: Vec::new(),
            }
        } else {
            self.hidden_zone(zones.hand(), me)
        };
        PlayerView {
            active: zones.active().map(pokemon),
            bench: zones.bench().iter().map(pokemon).collect(),
            bench_capacity: zones.bench_capacity(),
            discard: self.card_views(zones.discard()),
            hand,
            deck: self.deck_view(zones.deck(), me),
            prizes: self.prizes_view(zones.prizes(), me),
            stadium: zones.stadium().and_then(|card| self.card_view(card)),
            stadium_partner: zones
                .stadium_partner()
                .and_then(|card| self.card_view(card)),
            stadium_turned: zones.stadium_turned(),
            playing: self.card_views(zones.playing()),
            lost_zone: self.card_views(zones.lost_zone()),
            setup: self.setup_report(owner),
            effects: self
                .recorded_player_effects(owner)
                .map(|recorded| PlayerEffectView {
                    effect: recorded.effect.clone(),
                    period: recorded.period,
                    source: self.effect_source(recorded.origin),
                    while_user_active: recorded.while_user_active,
                    by_gx_attack: recorded.by_gx_attack,
                    except: recorded
                        .except
                        .iter()
                        .filter_map(|&id| Some(field_pokemon(self, id)?.card()))
                        .collect(),
                    sheltered: recorded
                        .sheltered
                        .iter()
                        .filter_map(|&id| Some(field_pokemon(self, id)?.card()))
                        .collect(),
                })
                .collect(),
            listeners: self
                .recorded_listeners(owner)
                .map(|(trigger, period, source)| PlayerListenerView {
                    trigger: trigger.clone(),
                    period,
                    source: self.effect_source(source),
                })
                .collect(),
            knock_outs: self.knock_out_views(owner),
            played: self
                .history()
                .played_this_turn(self.turn(), owner)
                .filter_map(|card| Some(self.card(card)?.id()))
                .collect(),
            once_per_game: self.history().once_per_game(owner).to_vec(),
            vstar_power_used: self.history().vstar_power_used(owner),
            gx_attack_used: self.history().gx_attack_used(owner),
            last_attack: self.last_attack_view(owner),
            earlier_attacks: self.earlier_attack_views(owner),
            used_abilities: self.used_ability_views(owner),
            hand_limits: self.limit_views(limits, LimitReceiver::Player(owner)),
        }
    }

    fn provided_energies(&self, pokemon: &FieldPokemon, me: PlayerId) -> Vec<ProvidedEnergy> {
        let mut provided = Vec::with_capacity(pokemon.energies().len());
        for &card in pokemon.energies() {
            let derived = self.derived().pokemon(pokemon.card());
            let Some(unit) = derived.and_then(|values| values.energy().unit(card)) else {
                continue;
            };
            if self.is_known(card, me) {
                provided.push(ProvidedEnergy {
                    provides: unit.provides,
                    units: unit.count,
                });
            }
        }
        provided
    }

    fn knock_out_views(&self, owner: PlayerId) -> Vec<KnockOutView> {
        let records = self.history().recent_knock_outs(self.turn(), owner);
        records
            .filter_map(|record| {
                Some(KnockOutView {
                    turn: record.turn.get(),
                    card: self.card(record.card)?.id(),
                    types: record.types.clone(),
                    by_attack_damage: record.attack.is_some(),
                })
            })
            .collect()
    }

    fn effect_source(&self, origin: Origin) -> Option<EffectSource> {
        let card = self.card(origin.card())?.id();
        Some(match origin {
            Origin::Attack(_) => EffectSource::Attack(card),
            Origin::Ability(_) => EffectSource::Ability(card),
            Origin::Trainer(_) => EffectSource::Trainer(card),
            Origin::Tool(_) => EffectSource::Tool(card),
            Origin::Energy(_) => EffectSource::Energy(card),
        })
    }

    fn pokemon_effect_views(&self, pokemon: &FieldPokemon) -> Vec<PokemonEffectView> {
        let mut views = Vec::new();
        for recorded in self.recorded_effects(pokemon.id()) {
            let effect = match recorded.kind {
                AppliedKind::Continuous(effect) => PokemonEffect::Continuous(*effect),
                AppliedKind::Listener(trigger) => PokemonEffect::Listener(trigger.clone()),
                AppliedKind::Ability(ability) => PokemonEffect::Ability(ability.clone()),
                #[cfg(test)]
                AppliedKind::Test(_) => continue,
            };
            views.push(PokemonEffectView {
                effect,
                period: recorded.period,
                source: self.effect_source(recorded.origin),
                user: recorded.user,
                while_user_active: recorded.while_active.is_some(),
            });
        }
        views
    }

    /// `cards` のうち `me` が知っているものを、`CardIdx` の順に並べる。
    fn hidden_zone(&self, cards: &[CardIdx], me: PlayerId) -> HiddenZone {
        let mut known: Vec<CardIdx> = cards
            .iter()
            .copied()
            .filter(|&card| self.is_known(card, me))
            .collect();
        known.sort_unstable();
        HiddenZone {
            count: zone_count(cards),
            known: self.card_views(&known),
            positions: Vec::new(),
            groups: Vec::new(),
            face_up: Vec::new(),
        }
    }

    fn prizes_view(&self, prizes: &[CardIdx], me: PlayerId) -> HiddenZone {
        let zone = self.hidden_zone(prizes, me);
        // 位置は、知っているカードにだけある。
        if zone.known.is_empty() {
            return zone;
        }
        let slots = || (0..).zip(prizes);
        let is_placed = |card| self.card(card).is_some_and(|card| card.is_placed_by(me));
        HiddenZone {
            positions: slots()
                .filter(|&(_, &card)| is_placed(card))
                .filter_map(|(from_top, &card)| {
                    let card = self.card_view(card)?;
                    Some(DeckPosition { from_top, card })
                })
                .collect(),
            face_up: slots()
                .filter(|&(_, &card)| self.is_face_up_prize(card))
                .map(|(slot, _)| slot)
                .collect(),
            ..zone
        }
    }

    /// 山札 `deck` の見え方。
    fn deck_view(&self, deck: &[CardIdx], me: PlayerId) -> HiddenZone {
        let zone = self.hidden_zone(deck, me);
        // 位置は、知っているカードにだけある。
        if zone.known.is_empty() {
            return zone;
        }
        let (alone, groups): (Vec<_>, Vec<_>) = self
            .position_groups(deck, me)
            .into_iter()
            .partition(|(_, cards)| cards.len() == 1);
        // 組の最後の 1 枚は、位置が分かる。
        let alone: Vec<CardIdx> = alone.into_iter().flat_map(|(_, cards)| cards).collect();
        let positions = (0..)
            .zip(deck.iter().rev())
            .filter(|&(_, card)| {
                self.card(*card).is_some_and(|card| card.is_placed_by(me)) || alone.contains(card)
            })
            .filter_map(|(from_top, &card)| {
                let card = self.card_view(card)?;
                Some(DeckPosition { from_top, card })
            })
            .collect();
        let groups = groups
            .into_iter()
            .map(|(from_top, mut cards)| {
                cards.sort_unstable();
                DeckGroup {
                    from_top,
                    cards: self.card_views(&cards),
                }
            })
            .collect();
        HiddenZone {
            positions,
            groups,
            ..zone
        }
    }

    /// `me` が位置の組を知っているカードを、組ごとに上から順に集める。上から何枚目かと、カード。
    fn position_groups(&self, deck: &[CardIdx], me: PlayerId) -> Vec<(Vec<u32>, Vec<CardIdx>)> {
        let mut found: Vec<(NonZeroU8, Vec<u32>, Vec<CardIdx>)> = Vec::new();
        for (from_top, &card) in (0..).zip(deck.iter().rev()) {
            let Some(group) = self.card(card).and_then(|card| card.group_of(me)) else {
                continue;
            };
            if let Some((_, slots, cards)) = found.iter_mut().find(|(other, ..)| *other == group) {
                slots.push(from_top);
                cards.push(card);
            } else {
                found.push((group, vec![from_top], vec![card]));
            }
        }
        found
            .into_iter()
            .map(|(_, slots, cards)| (slots, cards))
            .collect()
    }

    pub(crate) fn is_known(&self, card: CardIdx, player: PlayerId) -> bool {
        self.card(card)
            .is_some_and(|instance| instance.is_known_by(player))
    }

    fn card_views(&self, cards: &[CardIdx]) -> Vec<CardView> {
        // 枚数が分かっているので、確保は 1 回で済ませる。
        let mut views = Vec::with_capacity(cards.len());
        views.extend(cards.iter().filter_map(|&card| self.card_view(card)));
        views
    }

    /// `idx` のカード。見えるかどうかに関わらないので、そのままプレイヤーに見せない。アリーナに無い添字なら `None` で、
    /// 領域の添字ではならない（不変条件）。
    #[must_use]
    pub fn card_view(&self, idx: CardIdx) -> Option<CardView> {
        self.card(idx).map(|card| CardView { idx, id: card.id() })
    }
}

/// 領域の枚数はアリーナの枚数（`CardIdx` で指せる 65536 枚）以下なので、`u32` に収まる。
fn zone_count(cards: &[CardIdx]) -> u32 {
    u32::try_from(cards.len()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::catalog::testing::all_basic;
    use crate::state::Watchers;
    use crate::zones::{DeckEnd, Location, Zone};

    const P0: PlayerId = PlayerId::P0;
    const P1: PlayerId = PlayerId::P1;

    fn loc(player: PlayerId, zone: Zone) -> Location {
        Location::new(player, zone)
    }

    /// 対戦の途中の状態と、プレイヤー 1 の見えない領域のうちプレイヤー 0 が知っているカード。
    ///
    /// JSON の中で ID を探せるように、どのカードにも 6 桁の別々の ID を付ける。
    struct Scenario {
        state: GameState,
        /// プレイヤー 1 の手札で、ベンチから戻したカード。
        returned_to_hand: CardIdx,
        /// プレイヤー 1 の手札で、プレイヤー 0 に見せたカード。
        revealed_in_hand: CardIdx,
        /// プレイヤー 1 の山札で、トラッシュから戻したカード。
        returned_to_deck: CardIdx,
    }

    fn scenario() -> Scenario {
        let deck = |base: u32| (1..=20).map(|i| CardId(base + i)).collect();
        let mut state =
            GameState::with_decks(all_basic(), [deck(100_000), deck(200_000)], [7; 32]).unwrap();
        for player in PlayerId::ALL {
            state.shuffle_deck(player);
            for _ in 0..7 {
                state
                    .move_deck_top(player, loc(player, Zone::Hand))
                    .unwrap();
            }
            for _ in 0..6 {
                state
                    .move_deck_top(player, loc(player, Zone::Prizes))
                    .unwrap();
            }
            for zone in [Zone::Active, Zone::Bench, Zone::Bench, Zone::Discard] {
                let card = state.zones(player).hand()[0];
                state
                    .move_card(card, loc(player, Zone::Hand), loc(player, zone))
                    .unwrap();
            }
        }
        let returned_to_hand = state.zones(P1).bench()[0].card();
        state
            .move_card(returned_to_hand, loc(P1, Zone::Bench), loc(P1, Zone::Hand))
            .unwrap();
        let revealed_in_hand = state.zones(P1).hand()[0];
        state.reveal(revealed_in_hand, P0).unwrap();
        let returned_to_deck = state.zones(P1).discard()[0];
        state
            .move_card(
                returned_to_deck,
                loc(P1, Zone::Discard),
                loc(P1, Zone::Deck),
            )
            .unwrap();
        // プレイヤー 0 の山札から 1 枚を引き、山札に戻す。持ち主は知っているが、相手は知らない。
        let drawn = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
        state
            .move_card(drawn, loc(P0, Zone::Hand), loc(P0, Zone::Deck))
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        Scenario {
            state,
            returned_to_hand,
            revealed_in_hand,
            returned_to_deck,
        }
    }

    /// JSON の中の、カードを表すすべての `{"idx", "id"}`。
    fn cards_in_json(value: &serde_json::Value, found: &mut BTreeSet<(u64, u64)>) {
        match value {
            serde_json::Value::Object(map) => {
                if let (Some(idx), Some(id)) = (map.get("idx"), map.get("id")) {
                    found.insert((idx.as_u64().unwrap(), id.as_u64().unwrap()));
                }
                for child in map.values() {
                    cards_in_json(child, found);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    cards_in_json(item, found);
                }
            }
            serde_json::Value::Null
            | serde_json::Value::Bool(_)
            | serde_json::Value::Number(_)
            | serde_json::Value::String(_) => {}
        }
    }

    fn as_json_pair(state: &GameState, card: CardIdx) -> (u64, u64) {
        (
            u64::from(card.0),
            u64::from(state.card(card).unwrap().id().0),
        )
    }

    #[test]
    fn json_has_no_ids_of_hidden_cards_the_viewer_does_not_know() {
        // docs/design-decisions.md 7.2：知らないカードは、添字も ID も出さない。
        let Scenario {
            state,
            returned_to_hand,
            revealed_in_hand,
            returned_to_deck,
        } = scenario();
        for me in PlayerId::ALL {
            let opponent = me.opponent();
            let json = serde_json::to_string(&state.observe(me)).unwrap();

            // 見えてよいのは、公開の領域、自分の手札、知っているカードだけ。
            let mut visible = BTreeSet::new();
            for player in PlayerId::ALL {
                let zones = state.zones(player);
                for zone in [Zone::Active, Zone::Bench, Zone::Discard] {
                    visible.extend(zones.cards(zone).map(|c| as_json_pair(&state, c)));
                }
            }
            visible.extend(
                state
                    .zones(me)
                    .hand()
                    .iter()
                    .map(|&c| as_json_pair(&state, c)),
            );
            // 自分の手札を除く、見えない領域で知っているカード。
            let known_hidden: Vec<CardIdx> = match me {
                PlayerId::P0 => vec![
                    returned_to_hand,
                    revealed_in_hand,
                    returned_to_deck,
                    *state.zones(P0).deck().last().unwrap(),
                ],
                PlayerId::P1 => vec![returned_to_deck],
            };
            visible.extend(known_hidden.iter().map(|&c| as_json_pair(&state, c)));

            let mut found = BTreeSet::new();
            cards_in_json(&serde_json::from_str(&json).unwrap(), &mut found);
            assert_eq!(found, visible, "{me:?} の観測");

            // 相手の手札、山札、サイドの、知らないカードの ID は JSON のどこにも無い。
            let theirs = state.zones(opponent);
            let unknown = theirs
                .hand()
                .iter()
                .chain(theirs.deck())
                .chain(theirs.prizes())
                .filter(|card| !known_hidden.contains(card));
            let mut checked = 0;
            for &card in unknown {
                let id = state.card(card).unwrap().id().0;
                assert!(!json.contains(&id.to_string()), "{me:?} の観測に {id}");
                checked += 1;
            }
            // 相手の手札、山札、サイドのうち、知っている分を除いた残りをすべて確かめた。
            let expected = match me {
                PlayerId::P0 => 2 + 7 + 6,
                PlayerId::P1 => 3 + 7 + 6,
            };
            assert_eq!(checked, expected);
            // 自分の山札とサイドも、見ていないカードは出さない。
            let mine = state.zones(me);
            for &card in mine.deck().iter().chain(mine.prizes()) {
                if !known_hidden.contains(&card) {
                    let id = state.card(card).unwrap().id().0;
                    assert!(!json.contains(&id.to_string()), "{me:?} の観測に {id}");
                }
            }
        }
    }

    #[test]
    fn hidden_zones_show_counts_and_known_cards() {
        let Scenario {
            state,
            returned_to_hand,
            revealed_in_hand,
            returned_to_deck,
        } = scenario();
        let view = |card| CardView {
            idx: card,
            id: state.card(card).unwrap().id(),
        };
        let observation = state.observe(P0);
        assert_eq!(observation.me(), P0);

        // 自分の手札は、並びのまま全部が見える。
        let mine = observation.player(P0);
        let hand: Vec<CardView> = state.zones(P0).hand().iter().map(|&c| view(c)).collect();
        assert_eq!(mine.hand().known(), hand);
        assert_eq!(mine.hand().count(), 3);
        assert_eq!(mine.prizes().count(), 6);
        assert_eq!(mine.prizes().known(), []);

        // 相手の見えない領域は、枚数と知っているカードだけ。
        let theirs = observation.player(P1);
        assert_eq!(theirs.hand().count(), 4);
        let mut known_hand = vec![view(returned_to_hand), view(revealed_in_hand)];
        known_hand.sort_unstable_by_key(|card| card.idx());
        assert_eq!(theirs.hand().known(), known_hand);
        assert_eq!(theirs.deck().count(), 8);
        assert_eq!(theirs.deck().known(), [view(returned_to_deck)]);
        assert_eq!(theirs.prizes().count(), 6);
        assert_eq!(theirs.prizes().known(), []);

        // 公開の領域は全部が見える。
        let zones = state.zones(P1);
        assert_eq!(
            theirs.active().map(PokemonView::card),
            Some(zones.active().map(|p| view(p.card())))
        );
        let bench: Vec<Option<CardView>> = theirs.bench().iter().map(PokemonView::card).collect();
        assert_eq!(
            bench,
            zones
                .bench()
                .iter()
                .map(|p| Some(view(p.card())))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            theirs.discard(),
            zones.discard().iter().map(|&c| view(c)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn known_cards_are_listed_in_index_order_not_zone_order() {
        // 山札の中の位置は記録しない知識なので、並びから位置を推測させない。
        let mut state = GameState::with_decks(
            all_basic(),
            [Vec::new(), (1..=4).map(CardId).collect()],
            [0; 32],
        )
        .unwrap();
        for _ in 0..2 {
            state.move_deck_top(P1, loc(P1, Zone::Discard)).unwrap();
        }
        // 添字の大きい方から山札に戻し、山札の並びと添字の順を逆にする。
        let mut discard = state.zones(P1).discard().to_vec();
        discard.sort_unstable();
        for &card in discard.iter().rev() {
            state
                .move_card(card, loc(P1, Zone::Discard), loc(P1, Zone::Deck))
                .unwrap();
        }
        let deck = state.zones(P1).deck();
        assert_eq!(deck[deck.len() - 2..], [discard[1], discard[0]]);

        let observation = state.observe(P0);
        let known: Vec<CardIdx> = observation
            .player(P1)
            .deck()
            .known()
            .iter()
            .map(|card| card.idx())
            .collect();
        assert_eq!(known, discard);
    }

    #[test]
    fn shuffling_hides_returned_cards_from_the_opponent() {
        let Scenario {
            mut state,
            returned_to_deck,
            ..
        } = scenario();
        let known = |state: &GameState| state.observe(P0).player(P1).deck().known().to_vec();
        assert_eq!(known(&state).len(), 1);
        state.shuffle_deck(P1);
        assert_eq!(known(&state), []);
        // 持ち主も、切ったあとは山札のどのカードも知らない（デッキリストから中身は分かる）。
        assert_eq!(state.observe(P1).player(P1).deck().known(), []);
        assert!(state.zones(P1).deck().contains(&returned_to_deck));
    }

    #[test]
    fn face_down_pokemon_are_shown_only_as_present() {
        // 準備では、両者がポケモンを裏向きに置き、サイドを置いてから表にする（上級ガイド「対戦の準備」）。
        let mut state = GameState::with_decks(
            all_basic(),
            [
                vec![CardId(100_001)],
                vec![CardId(200_001), CardId(200_002)],
            ],
            [0; 32],
        )
        .unwrap();
        let active = state.move_deck_top(P1, loc(P1, Zone::Hand)).unwrap();
        let bench = state.move_deck_top(P1, loc(P1, Zone::Hand)).unwrap();
        state
            .move_card_face_down(active, loc(P1, Zone::Hand), loc(P1, Zone::Active))
            .unwrap();
        state
            .move_card_face_down(bench, loc(P1, Zone::Hand), loc(P1, Zone::Bench))
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));

        let theirs = state.observe(P0);
        let view = theirs.player(P1);
        assert_eq!(view.active().map(PokemonView::card), Some(None));
        assert_eq!(view.bench().len(), 1);
        assert_eq!(view.bench()[0].card(), None);
        let json = serde_json::to_string(&theirs).unwrap();
        assert!(
            !json.contains("200001") && !json.contains("200002"),
            "{json}"
        );

        // 持ち主には見える。
        let mine = state.observe(P1);
        assert_eq!(
            mine.player(P1)
                .active()
                .and_then(PokemonView::card)
                .map(CardView::idx),
            Some(active)
        );

        // 表にすると、相手にも見える。
        for card in [active, bench] {
            state.turn_face_up(card).unwrap();
        }
        let theirs = state.observe(P0);
        let view = theirs.player(P1);
        assert_eq!(
            view.active().and_then(PokemonView::card).map(CardView::id),
            Some(CardId(200_002))
        );
        assert_eq!(
            view.bench()[0].card().map(CardView::id),
            Some(CardId(200_001))
        );
    }

    /// プレイヤー 0 の山札に、プレイヤー 1 が知っているカード A がある状態。A が何枚目かは知らない。
    /// `a_on_top` なら A が山札の上、そうでなければ上は相手の知らないカード。
    /// 返すのは状態と A。
    fn deck_with_known_card(a_on_top: bool) -> (GameState, CardIdx) {
        let deck = (1..=5).map(|i| CardId(100_000 + i)).collect();
        let mut state = GameState::with_decks(all_basic(), [deck, Vec::new()], [0; 32]).unwrap();
        let a = state.move_deck_top(P0, loc(P0, Zone::Discard)).unwrap();
        let hidden = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
        let mut returns = [(a, loc(P0, Zone::Discard)), (hidden, loc(P0, Zone::Hand))];
        if a_on_top {
            returns.reverse();
        }
        for (card, from) in returns {
            state.move_card(card, from, loc(P0, Zone::Deck)).unwrap();
        }
        forget_positions(&mut state, P1);
        assert_eq!(
            state
                .observe(P1)
                .player(P0)
                .deck()
                .known()
                .iter()
                .map(|c| c.idx())
                .collect::<Vec<_>>(),
            [a]
        );
        assert_eq!(*state.zones(P0).deck().last().unwrap() == a, a_on_top);
        (state, a)
    }

    /// `viewer` に、山札のカードが何枚目かを忘れさせる。どのカードがあるかは忘れない。
    fn forget_positions(state: &mut GameState, viewer: PlayerId) {
        let (cards, _) = state.cards_and_zones_mut();
        for card in cards {
            card.set_placed(viewer, false);
        }
    }

    /// 山札の上から引くとき、何枚目かを知っているカードについては、引いたかどうかが分かる（#184）。
    #[test]
    fn a_draw_moves_only_the_top_card_for_those_who_know_positions() {
        let deck: Vec<CardId> = [1, 2, 3, 3, 4].map(CardId).to_vec();
        let mut state = GameState::with_decks(all_basic(), [Vec::new(), deck], [7; 32]).unwrap();
        let [bottom, second, low, high, top] = *state.zones(P1).deck() else {
            panic!("山札は 5 枚")
        };
        for card in [top, low, bottom] {
            state.reveal_in_place(card, P0).unwrap();
        }
        // 山札にあることだけを知っている。
        state.reveal(second, P0).unwrap();
        let hand = loc(P1, Zone::Hand);
        // いちばん上のカードを知っていたので、手札に入ったと分かる。ほかの知識は変わらない。
        state.take_events();
        state.move_deck_top(P1, hand).unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        let seen = state.observe(P0);
        let idx = |zone: &HiddenZone| -> Vec<CardIdx> {
            zone.known().iter().map(|card| card.idx()).collect()
        };
        assert_eq!(idx(seen.player(P1).hand()), [top]);
        assert_eq!(idx(seen.player(P1).deck()), [bottom, second, low]);
        assert_eq!(positions(&state, P0), [(1, low), (3, bottom)]);
        let events = state.take_events().view(P0);
        assert!(matches!(
            events[..],
            [crate::event::Event::CardMoved { .. }]
        ));
        // 次は知らないカードなので、何枚目か分からない 1 枚だけは、引かれたかもしれない。位置を
        // 知っているカードと同じ ID（`low` と `high`）でも、取り違えない。
        state.move_deck_top(P1, hand).unwrap();
        let seen = state.observe(P0);
        assert_eq!(idx(seen.player(P1).hand()), [top]);
        assert_eq!(idx(seen.player(P1).deck()), [bottom, low]);
        assert_eq!(positions(&state, P0), [(0, low), (2, bottom)]);
        assert!(!state.card(high).unwrap().is_known_by(P0));
        // 引いた側にも、位置を知っている同じ ID のカードの知識は残る。
        assert_eq!(state.zones(P1).deck(), [bottom, second, low]);
    }

    /// 引く側が、引いたカードと同じ ID のカードの位置を知っていれば、その知識は残る。
    #[test]
    fn drawing_a_copy_keeps_the_known_position_of_the_other_copy() {
        let deck: Vec<CardId> = [1, 1, 2, 1].map(CardId).to_vec();
        for unplaced in [false, true] {
            let mut state =
                GameState::with_decks(all_basic(), [Vec::new(), deck.clone()], [7; 32]).unwrap();
            let [bottom, second, ..] = *state.zones(P1).deck() else {
                panic!("山札は 4 枚")
            };
            state.reveal_in_place(bottom, P1).unwrap();
            if unplaced {
                state.reveal(second, P1).unwrap();
            }
            state.move_deck_top(P1, loc(P1, Zone::Hand)).unwrap();
            assert_eq!(positions(&state, P1), [(2, bottom)]);
            // 何枚目か分からない方は、引いたカードだったかもしれない。
            assert!(!state.card(second).unwrap().is_known_by(P1));
        }
    }

    /// 相手が山札の上の 3 枚を見て、好きな順でもどす。順を知らない側に見えるものは、順によらない。
    /// もどした側は、位置を知っている（#184）。
    #[test]
    fn a_private_reorder_of_the_deck_looks_the_same_in_any_order() {
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut views = Vec::new();
        for order in orders {
            let deck = (1..=5).map(CardId).collect();
            let mut state =
                GameState::with_decks(all_basic(), [Vec::new(), deck], [7; 32]).unwrap();
            let looked: Vec<CardIdx> = state.zones(P1).deck()[2..].to_vec();
            state.reveal_in_place(looked[2], P0).unwrap();
            for &card in &looked {
                state.reveal_in_place(card, P1).unwrap();
            }
            state.take_events();
            let pile = loc(P1, Zone::Deck);
            for i in order {
                let watchers = Watchers::only(P1);
                state
                    .move_to_deck(looked[i], pile, DeckEnd::Top, watchers)
                    .unwrap();
            }
            assert_eq!(state.check_invariants(), Ok(()));
            let theirs = [2, 1, 0].map(|i| looked[order[i]]);
            assert_eq!(
                positions(&state, P1),
                [0, 1, 2].map(|i| (i, theirs[i as usize]))
            );
            assert_eq!(positions(&state, P0), []);
            // 山札にあることは、分かったまま。
            assert!(state.card(looked[2]).unwrap().is_known_by(P0));
            views.push((state.observe(P0), state.take_events().view(P0)));
        }
        assert!(views.iter().all(|view| *view == views[0]));
    }

    /// 切ってから山札の下にもどすカードは、どれがどこへ行ったか、だれにも分からない。
    #[test]
    fn hiding_cards_at_the_bottom_forgets_only_what_is_no_longer_certain() {
        let deck: Vec<CardId> = (1..=6).map(CardId).collect();
        let mut state = GameState::with_decks(all_basic(), [Vec::new(), deck], [7; 32]).unwrap();
        for _ in 0..2 {
            state.move_deck_top(P1, loc(P1, Zone::Hand)).unwrap();
        }
        let [hidden, kept] = *state.zones(P1).hand() else {
            panic!("手札は 2 枚")
        };
        let [bottom, _, _, top] = *state.zones(P1).deck() else {
            panic!("山札は 4 枚")
        };
        // プレイヤー 0 は、手札 1 枚と、山札の上と下の位置を知っている。どの手札がもどるかは見えない。
        state.reveal(kept, P0).unwrap();
        for card in [bottom, top] {
            state.reveal_in_place(card, P0).unwrap();
        }
        assert_eq!(state.hide_at_deck_bottom(&[hidden], Watchers::NOBODY), 1);
        assert_eq!(state.check_invariants(), Ok(()));
        assert_eq!(positions(&state, P0), [(0, top), (3, bottom)]);
        assert_eq!(state.observe(P0).player(P1).hand().known(), []);
        // 1 枚だけなので、もどした持ち主には、いちばん下だと分かる。
        assert_eq!(positions(&state, P1), [(4, hidden)]);
        // 持ち主が見て抜き取り、もどす。持ち主のほかには、どれがもどったか分からない。
        state.reveal_in_place(top, P1).unwrap();
        assert_eq!(state.hide_at_deck_bottom(&[top], Watchers::only(P1)), 1);
        assert_eq!(state.check_invariants(), Ok(()));
        assert_eq!(positions(&state, P1), [(3, hidden), (4, top)]);
        assert_eq!(positions(&state, P0), []);
        assert!(state.card(top).unwrap().is_known_by(P0));
    }

    #[test]
    fn drawing_does_not_tell_the_opponent_what_was_drawn() {
        // 相手が山札にあると知っているカードを引いたかどうかが、相手の観測から分からない。
        let mut observations = Vec::new();
        for a_on_top in [true, false] {
            let (mut state, _) = deck_with_known_card(a_on_top);
            state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
            assert_eq!(state.check_invariants(), Ok(()));
            observations.push(state.observe(P1));
        }
        assert_eq!(observations[0], observations[1]);
        assert_eq!(observations[0].player(P0).deck().known(), []);
        assert_eq!(observations[0].player(P0).hand().known(), []);
    }

    #[test]
    fn placing_face_down_does_not_tell_the_opponent_which_card() {
        // 相手に見せたことのある手札と、見せていない手札の、どちらを裏向きに出しても同じに見える。
        let mut observations = Vec::new();
        for play_revealed in [true, false] {
            let deck = vec![CardId(100_001), CardId(100_002)];
            let mut state =
                GameState::with_decks(all_basic(), [deck, Vec::new()], [0; 32]).unwrap();
            let revealed = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
            let other = state.move_deck_top(P0, loc(P0, Zone::Hand)).unwrap();
            state.reveal(revealed, P1).unwrap();
            let card = if play_revealed { revealed } else { other };
            state
                .move_card_face_down(card, loc(P0, Zone::Hand), loc(P0, Zone::Active))
                .unwrap();
            assert_eq!(state.check_invariants(), Ok(()));
            observations.push(state.observe(P1));
        }
        assert_eq!(observations[0], observations[1]);
        let theirs = observations[0].player(P0);
        assert_eq!(theirs.active().map(PokemonView::card), Some(None));
        assert_eq!(theirs.hand().known(), []);
    }

    #[test]
    fn bench_capacity_is_observed_by_both_players() {
        let mut state =
            GameState::with_decks(all_basic(), [Vec::new(), Vec::new()], [0; 32]).unwrap();
        state.set_bench_capacity(P1, 8).unwrap();
        for me in PlayerId::ALL {
            let observation = state.observe(me);
            assert_eq!(observation.player(P0).bench_capacity(), 5);
            assert_eq!(observation.player(P1).bench_capacity(), 8);
        }
    }

    /// 受けている効果は、まだ働く番が来ていないものも両者に見え、期間が過ぎると消える。
    #[test]
    fn applied_effects_are_public_until_they_end() {
        use crate::applied::Duration;
        use crate::catalog::{
            EnergyType, PokemonAction, Recipients, TrainerKind, TriggerWhen, UseEffect, Whose,
        };
        use crate::effect::{Effect, PlayerSpec, Target};
        use crate::testing::{OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU};

        const MON: CardId = CardId(100_001);
        const ITEM: CardId = CardId(100_002);
        const ENERGY: CardId = CardId(100_003);
        let cannot_retreat = ContinuousEffect::Cannot(PokemonAction::Retreat);
        let cannot_play = ContinuousEffect::CannotPlay(TrainerKind::Item);
        let trigger = Trigger {
            when: TriggerWhen::Damaged,
            effect: Effect::seq([]),
        };
        let target = Target::Active(PlayerSpec::Opponent);
        let usage = UseEffect::new(Effect::seq([
            Effect::ApplyContinuous {
                target,
                effect: cannot_retreat,
                duration: Duration::OpponentsNextTurn,
            },
            Effect::Listen {
                target,
                trigger: Box::new(trigger.clone()),
                duration: Duration::UntilEndOfOwnNextTurn,
            },
            Effect::ApplyContinuous {
                target: Target::Bench(PlayerSpec::Opponent),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OpponentsNextTurn,
            },
            Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: cannot_play,
                duration: Duration::OpponentsNextTurn,
                per: None,
            },
        ]));
        let cards = TestCatalog::new()
            .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
            .add_energy(ENERGY, EnergyType::Fire)
            .add_item(ITEM, usage)
            .build();
        let side = || Side::new().active(MON).deck([ENERGY; 5]).prizes([ENERGY]);
        let mut game = Scenario::new(cards)
            .you(side().hand([ITEM]))
            .opponent(side().bench(MON))
            .build();
        // 相手のバトルポケモンが受けている効果と、相手が受けている効果。両者の観測で同じ。
        let seen = |game: &mut crate::testing::Game| {
            let _ = game.waiting();
            let [mine, theirs] = [YOU, OPPONENT].map(|me| {
                let view = game.state().observe(me);
                let own = view.player(YOU);
                assert!(own.active().unwrap().effects().is_empty());
                assert!(own.effects().is_empty());
                let player = view.player(OPPONENT);
                let benched = player.bench()[0].effects().iter();
                let benched: Vec<_> = benched.map(|e| e.effect().clone()).collect();
                let cannot_attack = ContinuousEffect::Cannot(PokemonAction::Attack);
                let expected = !player.effects().is_empty();
                let expected = expected.then_some(PokemonEffect::Continuous(cannot_attack));
                assert_eq!(benched, Vec::from_iter(expected));
                let pokemon = player.active().unwrap().effects().to_vec();
                (pokemon, player.effects().to_vec())
            });
            assert_eq!(mine, theirs);
            mine
        };
        assert_eq!(seen(&mut game), (vec![], vec![]));

        let turn = game.state().turn().unwrap().number();
        game.play(ITEM);
        let on_pokemon = |effect, period| PokemonEffectView {
            effect,
            period,
            source: Some(EffectSource::Trainer(ITEM)),
            user: Some(YOU),
            while_user_active: false,
        };
        let retreat = on_pokemon(
            PokemonEffect::Continuous(cannot_retreat),
            EffectPeriod::DuringTurn(turn + 1),
        );
        let listener = on_pokemon(
            PokemonEffect::Listener(Box::new(trigger)),
            EffectPeriod::ThroughTurn(turn + 2),
        );
        let on_player = PlayerEffectView {
            effect: Passive::new(Recipients::Players(Whose::Own), cannot_play),
            period: EffectPeriod::DuringTurn(turn + 1),
            source: Some(EffectSource::Trainer(ITEM)),
            except: Vec::new(),
            sheltered: Vec::new(),
            by_gx_attack: false,
            while_user_active: false,
        };
        let all = (vec![retreat, listener.clone()], vec![on_player]);
        assert_eq!(seen(&mut game), all);
        // 出どころのカードは山札などへ動くことがあるので、どのカードかを追える添字は出さない。
        assert_eq!(
            serde_json::to_value(&all.1).unwrap()[0]["source"],
            serde_json::json!({ "Trainer": ITEM.0 })
        );
        game.end_turn();
        assert_eq!(seen(&mut game), all);
        game.end_turn();
        assert_eq!(seen(&mut game), (vec![listener], vec![]));
        game.end_turn();
        assert_eq!(seen(&mut game), (vec![], vec![]));
    }

    /// `viewer` が位置を知っている、プレイヤー 1 の山札のカード。上から何枚目かと、カード。
    fn positions(state: &GameState, viewer: PlayerId) -> Vec<(u32, CardIdx)> {
        let view = state.observe(viewer);
        let positions = view.player(P1).deck().positions().iter();
        positions
            .map(|position| (position.from_top(), position.card().idx()))
            .collect()
    }

    /// 山札の上か下から見たカードと、上か下に置いたカードは、位置も分かる（7.1）。
    #[test]
    fn positions_in_the_deck_are_known_until_an_unseen_card_leaves_the_middle() {
        let deck: Vec<CardId> = (1..=6).map(CardId).collect();
        let mut state = GameState::with_decks(all_basic(), [Vec::new(), deck], [7; 32]).unwrap();
        let (hand, pile) = (loc(P1, Zone::Hand), loc(P1, Zone::Deck));
        let top_first: Vec<CardIdx> = state.zones(P1).deck().iter().rev().copied().collect();
        let [a, b, c, d, e, f] = top_first[..] else {
            panic!("山札は 6 枚")
        };
        // 持ち主が、上から 2 枚といちばん下を見る。
        for card in [a, b, f] {
            state.reveal_in_place(card, P1).unwrap();
        }
        assert_eq!(positions(&state, P1), [(0, a), (1, b), (5, f)]);
        assert_eq!(positions(&state, P0), []);
        // 上から引くと、残りの位置は 1 つずつ上がる。
        state.move_deck_top(P1, hand).unwrap();
        assert_eq!(positions(&state, P1), [(0, b), (4, f)]);
        // 位置を知っているカードを抜いて下に置いても、残りの位置は分かる。
        state
            .move_to_deck(b, pile, DeckEnd::Bottom, Watchers::only(P1))
            .unwrap();
        assert_eq!(positions(&state, P1), [(3, f), (4, b)]);
        // 公開のカードを上に置くと、両者が位置を知る。
        state.move_card(a, hand, loc(P1, Zone::Discard)).unwrap();
        state.move_card(a, loc(P1, Zone::Discard), pile).unwrap();
        assert_eq!(positions(&state, P1), [(0, a), (4, f), (5, b)]);
        assert_eq!(positions(&state, P0), [(0, a)]);
        // 何枚目かを知らないカードが中から抜けると、残りの位置は分からない。
        state.reveal(d, P1).unwrap();
        state
            .move_card_watched(d, pile, hand, DeckEnd::Top, Watchers::EVERYONE)
            .unwrap();
        assert_eq!(positions(&state, P1), []);
        assert_eq!(positions(&state, P0), []);
        assert_eq!(state.zones(P1).deck(), [b, f, e, c, a]);
        // 切ると分からなくなる。
        state.reveal_in_place(a, P1).unwrap();
        assert_eq!(positions(&state, P1), [(0, a)]);
        state.shuffle_deck(P1);
        assert_eq!(positions(&state, P1), []);
    }
}
