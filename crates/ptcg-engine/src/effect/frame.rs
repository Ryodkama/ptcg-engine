//! 効果を解決するフレーム。効果の木を、これから行うことの列（[`Task`]）に分けて 1 つずつ行い、
//! 選択が要るところで判断を待つ。
//!
//! 判断は保存せず、待っている選択と盤面から作る。状態が変われば作り直す
//! （docs/design-decisions.md 2.4）。

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::applied::{AppliedKind, Duration, Exempt, Origin};
use crate::attachment::{can_attach, can_pay_hand_cost, hand_cost};
use crate::attack::{AttackPlace, attack_def, restore_gx_attack};
use crate::card::CardInstance;
use crate::catalog::{
    AttackerTraits, CardKind, Catalog, ContinuousEffect, CounterCondition, EnergyType, FieldState,
    Hp, Passive, Position, Recipients, ReflipLimit, TrainerKind, TriggerWhen, UseCost,
};
use crate::condition::SpecialCondition;
use crate::config::RuleSet;
use crate::damage::{
    self, AttackerEnergy, AttackerHp, Attacking, DamageCounters, DamageResult, DamageSpec,
    printed_types,
};
use crate::decision::{
    Choice, DecisionKind, EffectPrompt, HandSign, InternalError, Outcome, PendingDecision, Picks,
};
use crate::derived::{CoinReflip, Derived, EnergyUnits, PokemonDerived, Source, most_more_cards};
use crate::event::Event;
use crate::history::Happening;
use crate::ids::{AttackRef, CardId, CardIdx, CardName, PlayerId, PokemonId};
use crate::knockout::{self, AttackKnockOut, KnockOutFrame, Survivor};
use crate::play::{self, has_room_for_tool, replace_stadium, trainer_effect_usable, trainer_usage};
use crate::rng::CoinFace;
use crate::stack::{Frame, Progress};
use crate::state::{GameState, Sight, Watchers, ZoneError};
use crate::trigger::{self, EventFacts, TriggerEvent};
use crate::zones::{DeckEnd, FieldPokemon, Location, Pile, Zone};

use super::change::may_change;
use super::custom::{CustomCtx, CustomStage, CustomStep};
use super::eval::{
    Scope, UsedAttacks, Value, Vars, attached_unit, can_enter_bench, can_skip_stage1,
    enters_only_by_replacing, field_pokemon, may_leave_hand_to_evolve, opponent_ignores, same_name,
    takes_moved_tool,
};
use super::purpose::{ChoicePurpose, Purpose, Tracer};
use super::size::{MAX_WORK, repeated, work};
use super::tree::{
    AttackSource, CardFilter, CardSource, CardZone, CustomId, Destination, Effect, Expr, Flips,
    PlayerSpec, PokemonFilter, PokemonGroup, Recipient, Selection, SwitchReceiver, Target, Var,
};
use super::unread::{self, Use};

/// 効果を解決するフレーム。効果の出どころと、効果の中の変数、これから行うことを持つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EffectFrame {
    origin: Origin,
    /// 効果を使ったプレイヤー。スタジアムの効果のほかは、出どころのカードの持ち主。
    owner: PlayerId,
    /// 使ったプレイヤーに代わって選ぶ相手（「そのサポートの効果で選ぶカードやポケモンなどは、このワザを使った
    /// プレイヤーが決める」）。ふつうは `None`。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decider: Option<PlayerId>,
    /// 効果の出どころのポケモン。
    pokemon: Option<PokemonId>,
    /// 出来事に合わせて働く効果か。期限付きのリスナーでは、`pokemon` がもう受けている効果。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    listened: bool,
    vars: Vars,
    /// 変数に入れたカードがどれかを、置き場によらず知っているプレイヤー。無い変数は、だれも知らない。
    #[serde(default)]
    watchers: BTreeMap<Var, Watchers>,
    /// 山札の上か下から見て、まだ動かしていないカード。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    looked: Option<LookedCards>,
    /// 山札を守る効果に防がれ、見なかった山札。続く「山札を切る」も行わない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kept_deck: Option<KeptDeck>,
    /// これまでに行えた命令の数。「その後」の判定に使う（上級ガイド p.61）。カードやダメカンを
    /// 動かした、入れ替えた、リスナーをかけた命令だけを数え、コイン、見る、選ぶ、山札を切るは数えない。
    performed: u32,
    /// 選ぶ前に、まだ知らないカードを見たか。見ただけでも状況は変わる。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    saw_unseen: bool,
    /// 「それぞれ●枚まで」のように続けて選ぶ、次の選択と合わせて 1 枚以上にする選択の変数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chosen_together: Option<Var>,
    /// 相手が選んだ選択肢を行っているなら、それを始める前に残っていた `tasks` の数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opponents_option: Option<u16>,
    /// 「このワザは失敗」を行ったか。
    attack_failed: bool,
    /// ワザのダメージをのせて残り HP がなくなったポケモン。きぜつの確認で、ワザのダメージによる
    /// きぜつかを決める。
    knocked_out_by_damage: Vec<(PokemonId, AttackKnockOut)>,
    /// ワザが相手のバトルポケモンに与えたダメージの合計。
    #[serde(default)]
    damage_dealt: u32,
    /// ワザの効果なら、使っているワザ。ほとんどのフレームには無く、大きいので分けて持つ。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    using: Option<Box<AttackChain>>,
    /// 出来事に合わせて働く効果なら、働いた出来事。
    #[serde(default)]
    event: EventFacts,
    /// これから行うこと。末尾から行う。
    tasks: Vec<Task>,
}

/// 山札の上か下から見たカード。見た位置は両者に分かるので、この中から 1 枚を伏せて動かしても、ほかの位置の
/// カードは動いていないと分かる。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct LookedCards {
    /// 見たプレイヤー。
    by: PlayerId,
    cards: Vec<CardIdx>,
}

/// 山札を守る効果に防がれて、見なかった山札。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct KeptDeck {
    player: PlayerId,
    /// 防がれたときの枚数。増えていれば、ほかの部分でもどしたカードがあるので切る。
    cards: u16,
}

/// 宣言したワザと、その効果で使ったワザ（「このワザとして使う」）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct AttackChain {
    /// 使った順。最後が、今解決しているワザ。
    used: Vec<AttackRef>,
    /// `used` のうち、最後に盤面が変わるか、コインを投げるより前に使ったワザの数。
    before_change: usize,
    /// 続けて、このワザとして使うワザ。ワザの手順がすぐに取り出す。
    next: Option<AttackRef>,
    /// ダメージを計算するときの、ワザを使うポケモンのエネルギー。前の版の保存データには無い。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    energy: Option<AttackerEnergy>,
    /// ワザのダメージできぜつせず、残り HP が 10 で残ったポケモン。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    survivors: Vec<Survivor>,
    /// ダメージを与える前にトラッシュしようとして、ロストゾーンに置いたカード。ダメージのあとの効果では動かせない。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lost: Vec<CardIdx>,
    /// 投げなおすときにもどる所。もどすと食い違うものが起きたら無くす。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_coins: Option<Box<FirstCoins>>,
    /// 「このワザとして使う」で次のワザに移ったときの、ワザの手順の中の位置。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    passed: Vec<AttackPlace>,
    /// 前のワザのコインから投げなおすので、もどる位置。ワザの手順がすぐに取り出す。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    restart: Option<AttackPlace>,
    /// 今のワザの、ダメージのあとの効果で初めに投げるコインを、ダメージの前に投げたか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    flipped_early: bool,
    /// コインを投げなおしたか。投げなおしたコインは、もう投げなおせない。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    reflipped: bool,
    /// ワザを使い始めたときの、使うポケモンの HP。見る効果が対戦に無ければ覚えない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hp_at_start: Option<AttackerHp>,
}

/// ワザの最初のコインを投げる直前。投げなおすときは、ここからやり直す（公式 Q&A のレパルダス「ねこのて」と
/// ナックラー「くだく」）。変数がまだ無いときだけ覚えるので、変数は持たない。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FirstCoins {
    flip: FlipOrder,
    /// 投げたあとに行うこと。
    tasks: Vec<Task>,
    /// 使っていたワザの数。
    used: usize,
    energy: Option<AttackerEnergy>,
    /// これまでに投げたコインの、オモテとウラの数。
    counts: [u32; 2],
    /// そのうち、まだ記録していない、自分のウラの数。
    own_tails: u32,
}

/// 効果を進めた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Advance {
    /// 選択を待っている。
    Waiting,
    /// コインの結果が外から与えられるのを待っている。
    Flipping,
    /// `first` の、続けて `then` のプレイヤーが、サイドをその枚数とってから、続きを行う。
    TakingPrizes {
        first: (PlayerId, u8),
        then: Option<(PlayerId, u8)>,
    },
    /// `player` が、手札のエネルギー `energy` をつけるために手札からトラッシュしてから、続きを行う。
    PayingToAttach { player: PlayerId, energy: CardIdx },
    /// `player` が手札のサポート `card` を使い、相手が代わりに選んでから、続きを行う。
    UsingSupporter { player: PlayerId, card: CardIdx },
    /// 効果で、このプレイヤーが勝った。
    Won(PlayerId),
    /// 解決し終えた。
    Done,
}

impl Advance {
    /// 続きのフレームの上に、サイドをとるか、つけるエネルギーのコストを払うか、サポートを使うフレームを積む。
    pub(crate) fn push_frames(self, state: &mut GameState) -> Result<(), InternalError> {
        match self {
            Advance::TakingPrizes { first, then } => knockout::take_prizes(state, first, then),
            Advance::PayingToAttach { player, energy } => {
                state.push_frame(play::attachment_cost(state, player, energy));
            }
            Advance::UsingSupporter { player, card } => {
                play::use_supporter(state, player, card)?;
            }
            Advance::Waiting | Advance::Flipping | Advance::Won(_) | Advance::Done => {}
        }
        Ok(())
    }
}

/// これから行うこと 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Task {
    /// 効果の木を行う。
    Run(Effect),
    /// `body` をあと `remaining` 回行う。
    Repeat { remaining: u32, body: Effect },
    /// `remaining` のポケモンそれぞれを `each` に入れて `body` を行う。
    ForEach {
        remaining: Vec<PokemonId>,
        each: Var,
        body: Effect,
    },
    /// 行えた命令の数が `since` から増えていれば `then` を行う。
    AndThen { since: u32, then: Effect },
    /// 選択を待つ。
    Ask(Ask),
    /// カード固有の処理を `stage` から続ける。
    Custom { id: CustomId, stage: CustomStage },
    /// `player` がコインを、あと `left` 回か、`None` ならウラが出るまで投げ、結果を `store` に入れる。
    Flip {
        player: PlayerSpec,
        left: Option<u32>,
        heads: u32,
        tails: u32,
        store: Var,
    },
    /// コインを投げた命令 `flip` を、`source` の効果で投げなおす。`agreed` でなければ、投げなおすかを聞く。
    Reflip {
        flip: FlipOrder,
        source: CardIdx,
        agreed: bool,
    },
    /// ワザのダメージを与える。`coins` は、受けるポケモンの持ち主がもう投げたコイン。
    Damage {
        spec: DamageSpec,
        coins: Vec<DamageCoin>,
    },
    /// `player` がサイドを `count` 枚とる。
    TakePrizes { player: PlayerId, count: u8 },
    /// 手札からトラッシュするコストのあるエネルギー `card` を、手札から `pokemon` につける。`refused` は、
    /// `pokemon` がこの効果を受けないこと。
    AttachAtCost {
        card: CardIdx,
        pokemon: CardIdx,
        refused: bool,
        paid: bool,
    },
    /// `player` が、手札のサポート `card` を使う。選ぶのは相手。
    UseSupporter { player: PlayerId, card: CardIdx },
    /// `player` が対戦に勝つ。
    Win { player: PlayerId },
    /// `waiting` のポケモン 1 匹ずつにコインを投げ、オモテのポケモンを `store` に入れる。
    FlipForEach {
        /// まだ投げていないポケモン。末尾から投げる。
        waiting: Vec<PokemonId>,
        landed: Vec<PokemonId>,
        store: Var,
    },
    /// 手札の `waiting` のエネルギーをつける前に、1 枚ずつコインを投げ、ウラならトラッシュする。そのあとで
    /// `effect` を行い、`failed` のほかをつける。
    FlipToAttach {
        /// まだ投げていないエネルギー。末尾から投げる。
        waiting: Vec<CardIdx>,
        failed: Vec<CardIdx>,
        effect: Effect,
    },
}

/// 盤面も、だれかが知っていることも変えない効果か。前のコインまでもどせる。
fn changes_nothing(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Seq(_)
            | Effect::If { .. }
            | Effect::AndThen { .. }
            | Effect::ChooseOne { .. }
            | Effect::Optional { .. }
            | Effect::FlipCoins { .. }
            | Effect::FlipCoinForEach { .. }
            | Effect::ChoosePokemon { .. }
            | Effect::OrderForCoins { .. }
            | Effect::ChooseAttack { .. }
            | Effect::UseAttack(_)
            | Effect::UseRecordedAttack { .. }
    )
}

/// これから行う `tasks` をたどり、選んだものの使いみちを `tracer` に集める。
fn trace_tasks(tracer: &mut Tracer<'_>, tasks: &[Task]) {
    for task in tasks.iter().rev() {
        match task {
            Task::Run(effect) | Task::FlipToAttach { effect, .. } => tracer.run(effect),
            Task::Repeat { body, .. } => tracer.maybe(body),
            Task::ForEach {
                remaining,
                each,
                body,
            } => {
                if !remaining.is_empty() {
                    tracer.each(false, *each, body);
                }
            }
            Task::AndThen { then, .. } => tracer.maybe(then),
            Task::Reflip { flip, .. } => tracer.maybe(&flip.effect()),
            Task::Custom { .. } => tracer.unknown(),
            Task::Flip { store, .. } | Task::FlipForEach { store, .. } => {
                tracer.store(*store, false);
            }
            // 選択を待つのは、いつも末尾の 1 つだけ。
            // 与えるダメージととるサイドは、もう決まっている。
            Task::Ask(_)
            | Task::Damage { .. }
            | Task::TakePrizes { .. }
            | Task::AttachAtCost { .. }
            | Task::UseSupporter { .. }
            | Task::Win { .. } => {}
        }
    }
}

/// 効果でコインを投げる命令。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum FlipOrder {
    /// [`Effect::FlipCoins`]。回数は決まっている。
    Coins {
        #[serde(default = "you")]
        player: PlayerSpec,
        flips: Flips,
        store: Var,
    },
    /// [`Effect::FlipCoinForEach`]。
    ForEach { pokemon: Var, heads: Var },
}

/// 相手が投げるコインを投げなおせなかった版の保存では、投げたのは自分。
fn you() -> PlayerSpec {
    PlayerSpec::You
}

impl FlipOrder {
    /// 自分が投げるか。
    fn is_own(&self) -> bool {
        match self {
            FlipOrder::Coins { player, .. } => *player == PlayerSpec::You,
            FlipOrder::ForEach { .. } => true,
        }
    }

    fn effect(&self) -> Effect {
        match self.clone() {
            FlipOrder::Coins {
                player,
                flips,
                store,
            } => Effect::FlipCoins {
                player,
                flips,
                store,
            },
            FlipOrder::ForEach { pokemon, heads } => Effect::FlipCoinForEach { pokemon, heads },
        }
    }
}

/// ワザのダメージを受けるときに投げたコイン。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct DamageCoin {
    /// ダメージを受けるポケモン。
    pokemon: PokemonId,
    /// きぜつせずに残るかを決めるコインか。そうでなければ、受けないかを決めるコイン。
    survive: bool,
    /// 受けるダメージを減らすかを決めるコインか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    less: bool,
    heads: bool,
}

/// 待っている選択。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Ask {
    chooser: PlayerId,
    /// 効果を使ったプレイヤーに代わって選ぶか。
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    for_user: bool,
    kind: AskKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum AskKind {
    /// カードを 1 つずつ選ぶ。
    Cards {
        from: CardSource,
        filter: CardFilter,
        picks: Picks,
        picked: Vec<CardIdx>,
        store: Var,
        /// すべてを選んで順番を決めるか。前の版の保存データには無いので、無ければ `false`。
        #[serde(default)]
        order: bool,
        /// 枚数ではなく個数で選ぶなら、その個数。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        units: Option<Units>,
        /// タイプごとに 1 個ずつ選ぶなら、そのタイプ。
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        one_of_each: Vec<EnergyType>,
    },
    /// 場のポケモンを 1 匹ずつ選ぶ。
    Pokemon {
        from: PokemonGroup,
        filter: PokemonFilter,
        picks: Picks,
        picked: Vec<PokemonId>,
        store: Var,
        /// すべてを選んで順番を決めるか。前の版の保存データには無いので、無ければ `false`。
        #[serde(default)]
        order: bool,
        /// 同じポケモンを何度選んでもよいか。
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        repeated: bool,
        /// エネルギーをつける先を選ぶなら、つけるカードを入れた変数。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        energy: Option<Var>,
    },
    /// ワザを 1 つ選ぶ。
    Attack {
        from: AttackSource,
        optional: bool,
        store: Var,
    },
    /// `player` の、ウラになっているサイドを 1 枚選ぶ。
    Prize { player: PlayerId, store: Var },
    /// 効果を使ったプレイヤーのサイドを、位置で選ぶ。選び終えるまで動かないので、`picked` は位置のまま持つ。
    Prizes {
        picks: Picks,
        picked: Vec<u8>,
        store: Var,
    },
    /// 「のぞむなら」の部分を行うか。
    YesNo { effect: Effect },
    /// `source` の効果で、`flip` のコインを投げなおすか。`coins` はオモテとウラの数。
    Reflip {
        flip: FlipOrder,
        source: CardIdx,
        coins: [u32; 2],
    },
    /// 1 つを選んで行う。
    Option { options: Vec<Effect> },
    /// 名前 `name` を伝えた `card` のポケモンの HP を答える。答えるプレイヤーから見て作り直した状態では、
    /// 仮定で埋めるまで、`card` は空。
    Hp {
        card: Var,
        name: CardName,
        store: Var,
    },
    /// ウラにして置いた `card` のポケモンのタイプを答える。`card` は、[`AskKind::Hp`] と同じに空のことがある。
    PokemonType { card: Var, store: Var },
    /// ジャンケンの手を選ぶ。効果を使ったプレイヤー、相手の順に聞く。`first` は、先に選んだ手。
    HandSign {
        first: FirstSign,
        round: u32,
        store: Var,
    },
}

/// 効果が持つ、中身を知らない相手が答えるカードについて、その相手に分かっていること。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ToldCard {
    /// この名前のポケモン。
    Named(CardName),
    /// ポケモン。
    Pokemon,
}

impl ToldCard {
    /// `id` のカードが、分かっていることに合うか。
    pub(crate) fn fits(self, catalog: &Catalog, id: CardId) -> bool {
        match self {
            ToldCard::Named(name) => catalog.is_named(id, name),
            ToldCard::Pokemon => matches!(catalog.kind(id), Some(CardKind::Pokemon { .. })),
        }
    }
}

/// ジャンケンで、先に聞いたプレイヤーの手。後のプレイヤーには見えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum FirstSign {
    /// まだ選んでいない。
    NotChosen,
    Chosen(HandSign),
    /// 選んだが、後のプレイヤーから見て作り直した状態なので、分からない。仮定で埋めるまでのあいだだけある。
    Unknown,
}

/// ついているエネルギーを、合わせて `count` 個選ぶ（上級ガイド p.24、30）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Units {
    count: u32,
    /// 「{n}個まで」。途中でやめてよい。
    up_to: bool,
}

impl Units {
    /// もう選んだ個数。
    fn paid(state: &GameState, picked: &[CardIdx]) -> u32 {
        picked
            .iter()
            .map(|&card| attached_unit(state, card).map_or(1, |unit| u32::from(unit.count)))
            .fold(0, u32::saturating_add)
    }

    /// `picked` を選んだあとに続けて選べる `remaining` の中のカードと、進み具合。`picks` は、枚数で
    /// 数えた選ぶ数。
    fn narrow(
        self,
        state: &GameState,
        picks: Picks,
        picked: &[CardIdx],
        remaining: &[CardIdx],
    ) -> (Vec<CardIdx>, Picks) {
        let paid = Self::paid(state, picked);
        let rest: EnergyUnits = remaining
            .iter()
            .filter_map(|&card| attached_unit(state, card))
            .collect();
        let cards = u32::from(picks.picked());
        let most = most_more_cards(state.config().rules, self.count, cards, paid);
        let most = usize::try_from(most)
            .unwrap_or(usize::MAX)
            .min(remaining.len());
        let candidates = if most == 0 {
            Vec::new()
        } else {
            remaining.to_vec()
        };
        let max = picks.picked().saturating_add(len_u8(most));
        let min = if self.up_to {
            picks.min().min(max)
        } else {
            let need = self.count.saturating_sub(paid);
            picks
                .picked()
                .saturating_add(len_u8(rest.fewest_cards(need)))
        };
        let narrowed = Picks::new(min, max).and_then(|new| new.with_picked(picks.picked()));
        (candidates, narrowed.unwrap_or(picks))
    }
}

impl Task {
    /// これを行うとき、変数 `var` の今の値をどうするか。
    fn usage(&self, var: Var) -> Use {
        match self {
            Task::Run(effect) | Task::FlipToAttach { effect, .. } => unread::of_effect(effect, var),
            Task::Repeat { body, .. } => unread::of_effect(body, var).maybe(),
            Task::ForEach {
                remaining,
                each,
                body,
            } => {
                if remaining.is_empty() {
                    Use::Leaves
                } else {
                    unread::of_each(*each, body, var)
                }
            }
            Task::AndThen { then, .. } => unread::of_effect(then, var).maybe(),
            Task::Ask(ask) => match &ask.kind {
                AskKind::Cards {
                    from,
                    filter,
                    store,
                    ..
                } => {
                    let reads =
                        unread::in_source(*from, var) || unread::in_card_filter(filter, var);
                    Use::storing(reads, *store, var)
                }
                AskKind::Pokemon {
                    filter,
                    store,
                    energy,
                    ..
                } => Use::storing(
                    unread::in_pokemon_filter(*filter, var) || *energy == Some(var),
                    *store,
                    var,
                ),
                AskKind::Attack {
                    from,
                    optional,
                    store,
                } => {
                    let choose = Effect::ChooseAttack {
                        chooser: PlayerSpec::You,
                        from: from.clone(),
                        optional: *optional,
                        store: *store,
                    };
                    unread::of_effect(&choose, var)
                }
                AskKind::Prize { store, .. } | AskKind::Prizes { store, .. } => {
                    Use::storing(false, *store, var)
                }
                AskKind::YesNo { effect } => unread::of_effect(effect, var).maybe(),
                AskKind::Reflip { flip, .. } => unread::of_effect(&flip.effect(), var).maybe(),
                AskKind::Option { options } => {
                    let options = options.clone();
                    let chooser = PlayerSpec::You;
                    unread::of_effect(&Effect::ChooseOne { chooser, options }, var)
                }
                AskKind::Hp { card, store, .. } | AskKind::PokemonType { card, store } => {
                    Use::storing(*card == var, *store, var)
                }
                AskKind::HandSign { store, .. } => Use::storing(false, *store, var),
            },
            Task::Reflip { flip, .. } => unread::of_effect(&flip.effect(), var).maybe(),
            Task::Custom { .. } => Use::Reads,
            Task::Damage { spec, .. } => unread::of_effect(&Effect::Damage(spec.clone()), var),
            Task::TakePrizes { .. }
            | Task::AttachAtCost { .. }
            | Task::UseSupporter { .. }
            | Task::Win { .. } => Use::Leaves,
            Task::Flip { store, .. } | Task::FlipForEach { store, .. } => {
                Use::storing(false, *store, var)
            }
        }
    }
}

impl EffectFrame {
    /// これから行うことの手間の見積もり。大きすぎれば `None`（[`size::work`](super::size::work)）。
    pub(crate) fn work(&self) -> Option<u64> {
        if !self.vars.are_small() {
            return None;
        }
        let first = self.first_coins();
        let restarted = first.into_iter().flat_map(|first| &first.tasks);
        self.tasks
            .iter()
            .chain(restarted)
            .try_fold(0_u64, |sum, task| {
                let added = match task {
                    Task::Run(effect)
                    | Task::FlipToAttach { effect, .. }
                    | Task::AndThen { then: effect, .. } => work(effect)?,
                    Task::Reflip { flip, .. } => work(&flip.effect())?,
                    Task::Repeat { remaining, body } => {
                        repeated(u64::from(*remaining), work(body)?)?
                    }
                    Task::ForEach {
                        remaining, body, ..
                    } => repeated(u64::try_from(remaining.len()).ok()?, work(body)?)?,
                    Task::Flip { left, .. } => u64::from(left.unwrap_or(1)),
                    Task::Ask(ask) => match &ask.kind {
                        AskKind::YesNo { effect } => work(effect)?,
                        AskKind::Reflip { flip, .. } => work(&flip.effect())?,
                        AskKind::Option { options } => {
                            options.iter().try_fold(1_u64, |sum, effect| {
                                Some(sum.saturating_add(work(effect)?))
                            })?
                        }
                        AskKind::Cards { .. }
                        | AskKind::Pokemon { .. }
                        | AskKind::Attack { .. }
                        | AskKind::Prize { .. }
                        | AskKind::Prizes { .. }
                        | AskKind::Hp { .. }
                        | AskKind::PokemonType { .. }
                        | AskKind::HandSign { .. } => 1,
                    },
                    Task::Damage { spec, .. } => work(&Effect::Damage(spec.clone()))?,
                    Task::TakePrizes { count, .. } => u64::from(*count),
                    Task::Custom { .. }
                    | Task::FlipForEach { .. }
                    | Task::AttachAtCost { .. }
                    | Task::UseSupporter { .. }
                    | Task::Win { .. } => 1,
                };
                Some(sum.saturating_add(added)).filter(|&sum| sum <= MAX_WORK)
            })
    }

    /// `origin` のカードの効果 `effect` を解決し始めるフレーム。ワザと特性の効果では、
    /// 出どころのカードを上にもつ場のポケモンを「このポケモン」とする。
    ///
    /// # Errors
    ///
    /// `origin` のカードがアリーナに無い：[`ZoneError::UnknownCard`]
    pub(crate) fn new(
        state: &GameState,
        effect: Effect,
        origin: Origin,
    ) -> Result<Self, ZoneError> {
        let card = origin.card();
        let owner = state
            .card(card)
            .ok_or(ZoneError::UnknownCard(card))?
            .owner();
        let pokemon = match origin {
            Origin::Attack(card) | Origin::Ability(card) => state.pokemon_id(card),
            Origin::Trainer(_) | Origin::Tool(_) | Origin::Energy(_) => None,
        };
        Ok(Self {
            origin,
            owner,
            decider: None,
            pokemon,
            listened: false,
            vars: Vars::default(),
            saw_unseen: false,
            chosen_together: None,
            opponents_option: None,
            watchers: BTreeMap::new(),
            looked: None,
            kept_deck: None,
            performed: 0,
            attack_failed: false,
            knocked_out_by_damage: Vec::new(),
            damage_dealt: 0,
            using: None,
            event: EventFacts::default(),
            tasks: vec![Task::Run(effect)],
        })
    }

    /// 効果を使う人を `player` にする。「自分」はこのプレイヤーを指す。ふつうは出どころのカードの
    /// 持ち主で、スタジアムの効果と、それがかけたリスナーの効果だけは、スタジアムを使ったプレイヤー。
    pub(crate) fn used_by(self, player: PlayerId) -> Self {
        Self {
            owner: player,
            ..self
        }
    }

    /// 使ったプレイヤーに代わって、`decider` が選ぶ。
    pub(crate) fn decided_by(self, decider: Option<PlayerId>) -> Self {
        Self { decider, ..self }
    }

    /// 誰もが知っている `cards` を、始めから変数 `store` に入れておく。
    pub(crate) fn with_known_cards(mut self, store: Var, cards: Vec<CardIdx>) -> Self {
        self.set_cards(store, cards, Watchers::EVERYONE);
        self
    }

    /// 続けて `effect` を解決する。変数と、それまでの結果は引き継ぐ。ワザの手順が、段階ごとの
    /// 効果を 1 つのフレームで解決するのに使う。
    pub(crate) fn start(&mut self, effect: Effect) {
        // 段階の間に、ほかの効果が山札を動かしていることがある。
        self.looked = None;
        self.tasks.push(Task::Run(effect));
    }

    /// ワザ `attack` の解決を始める。ワザの効果で使うワザなら、それまでの変数を捨てる。
    pub(crate) fn use_attack(&mut self, attack: AttackRef) {
        let using = self.using.get_or_insert_default();
        using.used.push(attack);
        using.energy = None;
        using.lost.clear();
        using.flipped_early = false;
        self.vars = Vars::default();
        self.watchers.clear();
        self.looked = None;
        self.kept_deck = None;
    }

    /// ダメージのあとの効果に進む。
    ///
    /// トラッシュに行けないカードがロストゾーンに置かれるのは、ダメージを与えたあとなので、「その後、トラッシュした
    /// エネルギーをつける」で、つけられない（公式 Q&A のふんかだん）。同じ効果の中なら、つけられる（サイトウ）。
    pub(crate) fn pass_damage(&mut self, state: &GameState) {
        let vars = self.vars.card_vars().into_iter();
        let lost = vars
            .flat_map(|var| self.vars.cards(var))
            .copied()
            .filter(|&card| replaces_discard(state, card))
            .collect();
        self.using.get_or_insert_default().lost = lost;
    }

    /// 変数に入っていても、[`EffectFrame::pass_damage`] でもう動かせないか。
    fn out_of_reach(&self, card: CardIdx) -> bool {
        (self.using.as_ref()).is_some_and(|using| using.lost.contains(&card))
    }

    /// ワザを使い始めたときの、使うポケモンの HP を覚える。
    pub(crate) fn remember_start(&mut self, hp: Option<AttackerHp>) {
        self.using.get_or_insert_default().hp_at_start = hp;
    }

    /// ワザを使うポケモンの、ダメージを計算するときのエネルギーを覚える。
    pub(crate) fn remember_energy(&mut self, energy: Option<AttackerEnergy>) {
        self.using.get_or_insert_default().energy = energy;
    }

    /// 今のワザで、エネルギーを覚えているか。
    pub(crate) fn remembers_energy(&self) -> bool {
        self.attacker_energy().is_some()
    }

    fn attacker_energy(&self) -> Option<AttackerEnergy> {
        self.using.as_ref()?.energy
    }

    /// 今解決しているワザ。
    pub(crate) fn attack(&self) -> Option<AttackRef> {
        self.using.as_ref()?.used.last().copied()
    }

    /// `place` で、今のワザから次のワザに移る。
    pub(crate) fn pass(&mut self, place: AttackPlace) {
        self.using.get_or_insert_default().passed.push(place);
    }

    /// 前のワザのコインから投げなおすなら、もどる位置を取り出す。
    pub(crate) fn take_restart(&mut self) -> Option<AttackPlace> {
        self.using.as_mut()?.restart.take()
    }

    /// 今のワザのダメージのあとのコインを、ダメージの前に投げると記録する。
    pub(crate) fn set_flipped_early(&mut self) {
        self.using.get_or_insert_default().flipped_early = true;
    }

    pub(crate) fn flipped_early(&self) -> bool {
        self.using.as_ref().is_some_and(|using| using.flipped_early)
    }

    fn first_coins(&self) -> Option<&FirstCoins> {
        self.using.as_ref()?.first_coins.as_deref()
    }

    /// 投げなおすとき、もう投げたコインまでもどるか。
    pub(crate) fn may_restart(&self) -> bool {
        self.first_coins().is_some()
    }

    /// 前のコインまでもどせないことが起きた。
    pub(crate) fn forget_first_coins(&mut self) {
        if let Some(using) = &mut self.using {
            using.first_coins = None;
        }
    }

    /// 続けて使うワザを選んでいれば、取り出す。
    pub(crate) fn take_next_attack(&mut self) -> Option<AttackRef> {
        self.using.as_mut()?.next.take()
    }

    /// 効果の出どころ。
    pub(crate) fn origin(&self) -> Origin {
        self.origin
    }

    /// 効果を使ったプレイヤー。
    pub(crate) fn user(&self) -> PlayerId {
        self.owner
    }

    /// 使ったプレイヤーに代わって選ぶ相手。
    pub(crate) fn decider(&self) -> Option<PlayerId> {
        self.decider
    }

    /// 変数に入っているカードとポケモン（いちばん上のカード）のうち、`viewer` に分かるもの。
    pub(crate) fn held_cards(&self, state: &GameState, viewer: PlayerId) -> Vec<CardIdx> {
        let vars = self.vars.card_vars().into_iter();
        let mut held: Vec<CardIdx> = vars
            .filter(|&var| !self.hides_var_from(state, viewer, var))
            .flat_map(|var| self.vars.cards(var).iter().copied())
            .collect();
        let pokemon = self.vars.all_pokemon();
        held.extend(pokemon.filter_map(|id| field_pokemon(state, id).map(FieldPokemon::card)));
        held
    }

    /// 1 つずつ選んでいる途中なら、選ぶプレイヤーと、もう選んだ数と、そのうち `viewer` に分かるもの。
    /// 伏せて選んでいれば、相手には数だけが分かる。
    pub(crate) fn picked_so_far(
        &self,
        state: &GameState,
        viewer: PlayerId,
    ) -> Option<(PlayerId, usize, Vec<CardIdx>)> {
        let Task::Ask(ask) = self.tasks.last()? else {
            return None;
        };
        let (count, cards) = match &ask.kind {
            AskKind::Cards { picked, from, .. } => {
                let seen = ask.chooser == viewer || ask.for_user || from.is_public();
                (picked.len(), if seen { picked.clone() } else { Vec::new() })
            }
            AskKind::Pokemon { picked, .. } => {
                let tops = picked.iter().filter_map(|&id| field_pokemon(state, id));
                (picked.len(), tops.map(FieldPokemon::card).collect())
            }
            AskKind::Attack { .. }
            | AskKind::Prize { .. }
            | AskKind::Prizes { .. }
            | AskKind::YesNo { .. }
            | AskKind::Reflip { .. }
            | AskKind::Option { .. }
            | AskKind::Hp { .. }
            | AskKind::PokemonType { .. }
            | AskKind::HandSign { .. } => return None,
        };
        Some((ask.chooser, count, cards))
    }

    /// 待っている選択の目的。`later` は、このあとワザの手順で行う効果。カードかポケモンかワザを選ぶ
    /// 判断でなければ `None`。
    ///
    /// これから行う効果からは、まだ聞かれていない相手の選択も分かる。選ぶプレイヤーだけに見せる。
    pub(crate) fn choice_purpose(
        &self,
        state: &GameState,
        later: &[Effect],
    ) -> Option<ChoicePurpose> {
        let (last, tasks) = self.tasks.split_last()?;
        let Task::Ask(ask) = last else { return None };
        let (store, attached) = match &ask.kind {
            AskKind::Cards { store, from, .. } => {
                let attached = match from {
                    CardSource::Attached(_) => true,
                    CardSource::Chosen(var) | CardSource::Looked(var) => {
                        let mut cards = self.vars.cards(*var).iter();
                        cards.any(|&card| attached_unit(state, card).is_some())
                    }
                    CardSource::Zone { .. }
                    | CardSource::Tools(_)
                    | CardSource::WholeDiscard(_)
                    | CardSource::ThisCard
                    | CardSource::Playing
                    | CardSource::Stadium
                    | CardSource::StadiumOf(_) => false,
                };
                (*store, attached)
            }
            AskKind::Pokemon { store, .. }
            | AskKind::Attack { store, .. }
            | AskKind::Prizes { store, .. } => (*store, false),
            // どのサイドも、選ぶときには見分けがつかない。
            AskKind::Prize { .. }
            | AskKind::YesNo { .. }
            | AskKind::Reflip { .. }
            | AskKind::Option { .. }
            | AskKind::Hp { .. }
            | AskKind::PokemonType { .. }
            | AskKind::HandSign { .. } => return None,
        };
        let scope = self.scope(state);
        let eval = |expr: &Expr| scope.eval(expr);
        let mut tracer = Tracer::new(store, attached, &eval);
        trace_tasks(&mut tracer, tasks);
        tracer.run_all(later);
        let uses = tracer.finish();
        let counters = uses.first().and_then(|first| {
            let places = first.purpose() == Purpose::PlaceDamageCounters;
            first.amount().filter(|_| places)
        });
        let remaining = match &ask.kind {
            AskKind::Cards { units, picked, .. } => {
                units.map(|units| units.count.saturating_sub(Units::paid(state, picked)))
            }
            AskKind::Pokemon { picks, .. } => counters.map(|each| {
                // 「好きなようにのせる」は、1 個ずつ選ぶことをくり返す。
                let again = tasks.iter().rev().find_map(|task| match task {
                    Task::Repeat { remaining, .. } => Some(*remaining),
                    Task::Run(_)
                    | Task::ForEach { .. }
                    | Task::AndThen { .. }
                    | Task::Ask(_)
                    | Task::Custom { .. }
                    | Task::Flip { .. }
                    | Task::FlipForEach { .. }
                    | Task::FlipToAttach { .. }
                    | Task::Reflip { .. }
                    | Task::Damage { .. }
                    | Task::TakePrizes { .. }
                    | Task::AttachAtCost { .. }
                    | Task::UseSupporter { .. }
                    | Task::Win { .. } => None,
                });
                let max = u32::from(picks.max());
                let left = max.saturating_sub(u32::from(picks.picked()));
                let again = again.unwrap_or(0).saturating_mul(max);
                each.saturating_mul(left.saturating_add(again))
            }),
            AskKind::Attack { .. }
            | AskKind::Prize { .. }
            | AskKind::Prizes { .. }
            | AskKind::YesNo { .. }
            | AskKind::Reflip { .. }
            | AskKind::Option { .. }
            | AskKind::Hp { .. }
            | AskKind::PokemonType { .. }
            | AskKind::HandSign { .. } => None,
        };
        Some(ChoicePurpose::new(uses, remaining))
    }

    /// 効果の出どころのポケモン（「このポケモン」）。
    pub(crate) fn pokemon(&self) -> Option<PokemonId> {
        self.pokemon
    }

    /// 「このワザは失敗」を行ったか。
    pub(crate) fn attack_failed(&self) -> bool {
        self.attack_failed
    }

    /// ワザのダメージをのせて残り HP がなくなったポケモン。
    pub(crate) fn knocked_out_by_damage(&self) -> &[(PokemonId, AttackKnockOut)] {
        &self.knocked_out_by_damage
    }

    /// ワザのダメージできぜつせず、残り HP が 10 で残ったポケモン。
    pub(crate) fn survivors(&self) -> &[Survivor] {
        self.using.as_ref().map_or(&[], |using| &using.survivors)
    }

    /// 出来事に合わせて働く効果として、「このポケモン」を `pokemon` にする。期限付きのリスナーでは、
    /// かけた先のポケモンで、プレイヤーのリスナーなら `None`。
    pub(crate) fn listened_by(self, pokemon: Option<PokemonId>) -> Self {
        Self {
            pokemon,
            listened: true,
            ..self
        }
    }

    /// 出来事 `event` に合わせて働く効果として解決する。
    pub(crate) fn about(self, event: EventFacts) -> Self {
        Self { event, ..self }
    }

    fn scope<'a>(&'a self, state: &'a GameState) -> Scope<'a> {
        Scope {
            state,
            owner: self.owner,
            pokemon: self.pokemon,
            vars: &self.vars,
            playing: None,
            source: Some(self.origin),
            knocked_out: &self.knocked_out_by_damage,
            damage_dealt: self.damage_dealt,
            out_of_reach: self.using.as_ref().map_or(&[], |using| &using.lost),
            attacks: match &self.using {
                Some(using) => UsedAttacks {
                    used: &using.used,
                    before_change: using.before_change,
                },
                None => UsedAttacks::default(),
            },
            event: self.event,
        }
    }

    /// 今の盤面で出す判断。選択を待っていないか、選択が自動で終わるときは `None`。
    pub(crate) fn decision(&self, state: &GameState) -> Option<PendingDecision> {
        match self.tasks.last()? {
            Task::Ask(ask) => self.ask_decision(state, ask),
            Task::Run(_)
            | Task::Repeat { .. }
            | Task::ForEach { .. }
            | Task::AndThen { .. }
            | Task::Custom { .. }
            | Task::Damage { .. }
            | Task::TakePrizes { .. }
            | Task::AttachAtCost { .. }
            | Task::UseSupporter { .. }
            | Task::Win { .. }
            | Task::Flip { .. }
            | Task::FlipForEach { .. }
            | Task::FlipToAttach { .. }
            | Task::Reflip { .. } => None,
        }
    }

    /// 選択を待つまで、または終わるまで行う。選択を待つときは、自分をスタックにもどす。
    pub(crate) fn run(mut self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self.advance(state)? {
            Advance::Waiting => state.push_frame(Frame::Effect(self)),
            Advance::Flipping => {
                state.push_frame(Frame::Effect(self));
                return Ok(Progress::Flipping);
            }
            first @ (Advance::TakingPrizes { .. }
            | Advance::PayingToAttach { .. }
            | Advance::UsingSupporter { .. }) => {
                state.push_frame(Frame::Effect(self));
                first.push_frames(state)?;
            }
            Advance::Won(player) => return Ok(Progress::Finished(Outcome::Win(player))),
            // 効果でつけたエネルギーのぶんの「エネルギーをつけるたび」は、効果のあとに行う（上級ガイド p.54）。
            Advance::Done => trigger::queue_moves(state),
        }
        Ok(Progress::Running)
    }

    /// 選択を待つまで、または終わるまで行う。スタックには積まない。
    ///
    /// [`EffectFrame::decision`] が `None` を返したあとに呼ぶ。初めから待っていた選択は、自動で
    /// 終わったとみなす。途中で来た選択は、選択肢があるかを確かめずに [`Advance::Waiting`] を返す。
    /// 選択肢は、呼ぶ側が続けて `decision` を呼ぶときに 1 回だけ作る。
    pub(crate) fn advance(&mut self, state: &mut GameState) -> Result<Advance, InternalError> {
        if let Some(Task::Ask(ask)) = self.tasks.pop_if(|task| matches!(task, Task::Ask(_))) {
            self.finish(state, ask);
        }
        loop {
            // 前の段までに働き始めた特性は、この段で働き始めるものより先とする（公式 Q&A のグズマとソーナンス）。
            state.update_sheltered();
            state.update_ability_order();
            let Some(task) = self.tasks.pop() else {
                return Ok(Advance::Done);
            };
            if self
                .opponents_option
                .is_some_and(|rest| self.tasks.len() < usize::from(rest))
            {
                self.opponents_option = None;
            }
            match task {
                Task::Ask(_) => {
                    self.tasks.push(task);
                    return Ok(Advance::Waiting);
                }
                Task::Run(effect) => self.execute(state, effect)?,
                Task::Repeat { remaining, body } => {
                    if remaining > 1 {
                        self.tasks.push(Task::Repeat {
                            remaining: remaining - 1,
                            body: body.clone(),
                        });
                    }
                    self.tasks.push(Task::Run(body));
                }
                Task::ForEach {
                    mut remaining,
                    each,
                    body,
                } => {
                    if remaining.is_empty() {
                        continue;
                    }
                    let id = remaining.remove(0);
                    self.tasks.push(Task::ForEach {
                        remaining,
                        each,
                        body: body.clone(),
                    });
                    if field_pokemon(state, id).is_some() {
                        self.vars.set(each, Value::Pokemon(vec![id]));
                        self.tasks.push(Task::Run(body));
                    }
                }
                Task::AndThen { since, then } => {
                    if self.performed > since {
                        self.tasks.push(Task::Run(then));
                    }
                }
                Task::Custom { id, stage } => self.custom(state, id, stage)?,
                Task::Damage { spec, coins } => {
                    if !self.damage(state, spec, coins)? {
                        return Ok(Advance::Flipping);
                    }
                }
                Task::TakePrizes { player, count } => {
                    let first = prizes_to_take(state, player, count);
                    // おたがいがとるなら、勝敗は、どちらもとったあとで判定する（公式 Q&A のマチスの取引）。
                    let then = match self.tasks.last() {
                        Some(&Task::Run(Effect::TakePrizes {
                            player: next,
                            count,
                        })) if self.player(next) != player && !self.shields(state, next) => {
                            self.tasks.pop();
                            prizes_to_take(state, self.player(next), count)
                        }
                        _ => None,
                    };
                    let mut takers = first.into_iter().chain(then);
                    if let Some(first) = takers.next() {
                        let then = takers.next();
                        self.mark_performed();
                        return Ok(Advance::TakingPrizes { first, then });
                    }
                }
                Task::AttachAtCost {
                    card,
                    pokemon,
                    refused,
                    paid,
                } => {
                    if paid {
                        let shielded = refused.then_some(pokemon);
                        if self.attach_energy(state, card, pokemon, shielded.as_slice())? {
                            self.mark_performed();
                        }
                    } else if let Some(player) = pays_to_attach(state, card) {
                        self.tasks.push(Task::AttachAtCost {
                            card,
                            pokemon,
                            refused,
                            paid: true,
                        });
                        state.reveal(card, player.opponent())?;
                        return Ok(Advance::PayingToAttach {
                            player,
                            energy: card,
                        });
                    }
                }
                Task::UseSupporter { player, card } => {
                    if play::supporter_usable(state, player, card) {
                        self.mark_performed();
                        return Ok(Advance::UsingSupporter { player, card });
                    }
                }
                Task::Win { player } => return Ok(Advance::Won(player)),
                Task::Reflip {
                    flip,
                    source,
                    agreed,
                } => self.reflip(state, flip, source, agreed)?,
                Task::Flip {
                    player,
                    left,
                    heads,
                    tails,
                    store,
                } => {
                    if !self.flip_coins(state, player, left, [heads, tails], store) {
                        return Ok(Advance::Flipping);
                    }
                }
                Task::FlipForEach {
                    waiting,
                    landed,
                    store,
                } => {
                    if !self.flip_for_each(state, waiting, landed, store) {
                        return Ok(Advance::Flipping);
                    }
                }
                Task::FlipToAttach {
                    waiting,
                    failed,
                    effect,
                } => {
                    if !self.flip_to_attach(state, waiting, failed, effect)? {
                        return Ok(Advance::Flipping);
                    }
                }
            }
        }
    }

    /// 出した判断に、検証済みの `choice` で答える。続きを行うため、自分をスタックにもどす。
    pub(crate) fn answer(
        mut self,
        state: &mut GameState,
        choice: Choice,
    ) -> Result<(), InternalError> {
        self.answer_in_place(state, choice)?;
        state.push_frame(Frame::Effect(self));
        Ok(())
    }

    /// 出した判断に、検証済みの `choice` で答える。スタックには積まない。
    pub(crate) fn answer_in_place(
        &mut self,
        state: &mut GameState,
        choice: Choice,
    ) -> Result<(), InternalError> {
        let Some(Task::Ask(mut ask)) = self.tasks.pop() else {
            return Err(InternalError::UnexpectedChoice(choice));
        };
        match (&mut ask.kind, choice) {
            (AskKind::Cards { picks, picked, .. }, Choice::Card(card)) => {
                picked.push(card);
                *picks = picks.after_pick();
                self.tasks.push(Task::Ask(ask));
            }
            (AskKind::Pokemon { picks, picked, .. }, Choice::Card(card)) => {
                let id = state.pokemon_id(card).ok_or(ZoneError::NotInPlay(card))?;
                picked.push(id);
                *picks = picks.after_pick();
                self.tasks.push(Task::Ask(ask));
            }
            (AskKind::Cards { .. } | AskKind::Pokemon { .. }, Choice::Done) => {
                self.finish(state, ask)
            }
            (AskKind::Attack { store, .. }, Choice::AttackOf { card, attack }) => {
                let card = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
                let attack = AttackRef { card, attack };
                self.vars.set(*store, Value::Attack(attack));
            }
            (AskKind::Attack { .. }, Choice::Done) => self.finish(state, ask),
            (AskKind::Prizes { picks, picked, .. }, Choice::PrizeSlot(slot)) => {
                picked.push(slot);
                *picks = picks.after_pick();
                self.tasks.push(Task::Ask(ask));
            }
            (AskKind::Prizes { .. }, Choice::Done) => self.finish(state, ask),
            (AskKind::Prize { player, store }, Choice::PrizeSlot(slot)) => {
                let prizes = state.zones(*player).prizes();
                let prize = *prizes
                    .get(usize::from(slot))
                    .ok_or(InternalError::UnexpectedChoice(choice))?;
                let store = *store;
                self.set_cards(store, vec![prize], watchers_of_prizes(state, &[prize]));
            }
            (AskKind::YesNo { effect }, Choice::Yes) => {
                let effect = effect.clone();
                self.tasks.push(Task::Run(effect));
            }
            (AskKind::Reflip { flip, source, .. }, Choice::Yes) => {
                self.tasks.push(Task::Reflip {
                    flip: flip.clone(),
                    source: *source,
                    agreed: true,
                });
            }
            (AskKind::YesNo { .. }, Choice::No) => {}
            (AskKind::Reflip { flip, coins, .. }, Choice::No) => {
                let own = if flip.is_own() {
                    self.coins_of(flip)[1]
                } else {
                    0
                };
                let first = self.using.as_mut().and_then(|u| u.first_coins.as_mut());
                let before = first.map_or(0, |first| {
                    first.counts = *coins;
                    std::mem::take(&mut first.own_tails)
                });
                self.keep_coins(state, own.saturating_add(before));
            }
            (AskKind::Option { options }, Choice::Option(index)) => {
                let effect = options
                    .get(usize::from(index))
                    .cloned()
                    .ok_or(InternalError::UnexpectedChoice(choice))?;
                let chooser = if ask.for_user {
                    self.owner
                } else {
                    ask.chooser
                };
                self.run_option(chooser, effect);
            }
            (&mut AskKind::Hp { card, store, .. }, Choice::Number(hp)) => {
                self.answer_hp(state, ask.chooser, card, Some(Hp(hp)), store);
            }
            (&mut AskKind::Hp { card, store, .. }, Choice::OtherNumber) => {
                self.answer_hp(state, ask.chooser, card, None, store);
            }
            (&mut AskKind::PokemonType { card, store }, Choice::Option(index)) => {
                let answer = EnergyType::ALL.get(usize::from(index)).copied();
                let answer = answer.ok_or(InternalError::UnexpectedChoice(choice))?;
                self.answer_type(state, ask.chooser, card, answer, store);
            }
            (
                &mut AskKind::HandSign {
                    first,
                    round,
                    store,
                },
                Choice::HandSign(sign),
            ) => match first {
                FirstSign::NotChosen => self.ask_sign(FirstSign::Chosen(sign), round, store),
                FirstSign::Chosen(own) => self.show_signs(state, [own, sign], round, store),
                FirstSign::Unknown => return Err(InternalError::UnexpectedChoice(choice)),
            },
            (
                AskKind::Cards { .. }
                | AskKind::Pokemon { .. }
                | AskKind::Attack { .. }
                | AskKind::Prize { .. }
                | AskKind::Prizes { .. }
                | AskKind::YesNo { .. }
                | AskKind::Reflip { .. }
                | AskKind::Option { .. }
                | AskKind::Hp { .. }
                | AskKind::PokemonType { .. }
                | AskKind::HandSign { .. },
                _,
            ) => return Err(InternalError::UnexpectedChoice(choice)),
        }
        Ok(())
    }

    /// ジャンケンの手を、`first` がまだなら効果を使ったプレイヤーに、選んであれば相手に聞く。
    fn ask_sign(&mut self, first: FirstSign, round: u32, store: Var) {
        let chooser = match first {
            FirstSign::NotChosen => PlayerSpec::You,
            FirstSign::Chosen(_) | FirstSign::Unknown => PlayerSpec::Opponent,
        };
        let kind = AskKind::HandSign {
            first,
            round,
            store,
        };
        self.ask(chooser, kind);
    }

    /// 効果を使ったプレイヤーと相手の手 `signs` を見せる。あいこなら、もう一度聞く（公式 Q&A のダンペイ）。
    fn show_signs(&mut self, state: &mut GameState, signs: [HandSign; 2], round: u32, store: Var) {
        let [sign, opponents] = signs;
        state.emit(Event::HandSignsShown {
            player: self.owner,
            sign,
            opponents,
        });
        if sign == opponents {
            self.ask_sign(FirstSign::NotChosen, round.saturating_add(1), store);
        } else {
            let won = sign.beats(opponents);
            self.vars.set(store, Value::Counters(won.into()));
        }
    }

    /// 相手がジャンケンで先に選んだ手を、`sign` にする。分からないことにするなら `None`。後のプレイヤーが
    /// 選ぶのを待っていなければ、何もせず `false`。
    pub(crate) fn assume_first_sign(&mut self, viewer: PlayerId, sign: Option<HandSign>) -> bool {
        if let Some(Task::Ask(Ask {
            chooser,
            kind: AskKind::HandSign { first, .. },
            ..
        })) = self.tasks.last_mut()
            && *chooser == viewer
            && *first != FirstSign::NotChosen
        {
            *first = sign.map_or(FirstSign::Unknown, FirstSign::Chosen);
            true
        } else {
            false
        }
    }

    /// 答えた `hp` が、`card` のポケモンの HP かを `store` に入れる。
    fn answer_hp(
        &mut self,
        state: &mut GameState,
        player: PlayerId,
        card: Var,
        hp: Option<Hp>,
        store: Var,
    ) {
        state.emit(Event::HpAnswered { player, hp });
        let card = self.vars.cards(card).first();
        let id = card
            .and_then(|&card| state.card(card))
            .map(CardInstance::id);
        let printed = id
            .and_then(|id| state.catalog().pokemon(id))
            .map(|pokemon| pokemon.hp);
        let right = hp.is_some() && hp == printed;
        self.vars.set(store, Value::Counters(right.into()));
    }

    /// 答えた `answer` が、`card` のポケモンのタイプのどれかかを `store` に入れる。
    fn answer_type(
        &mut self,
        state: &mut GameState,
        player: PlayerId,
        card: Var,
        answer: EnergyType,
        store: Var,
    ) {
        state.emit(Event::TypeAnswered {
            player,
            pokemon_type: answer,
        });
        // 2 つのタイプを持つポケモンは、どちらを答えても正解（公式 Q&A のボルケニオンEX）。
        let types = (self.vars.cards(card).first()).and_then(|&card| printed_types(state, card));
        let right = types.is_some_and(|types| types.contains(&answer));
        self.vars.set(store, Value::Counters(right.into()));
    }

    /// 中身を知らない相手が答えるのを待っているなら、そのカードについて分かること、カードの変数、選んだプレイヤー。
    fn told(&self) -> Option<(ToldCard, Var, PlayerId)> {
        match self.tasks.last()? {
            Task::Ask(Ask {
                chooser,
                kind: AskKind::Hp { card, name, .. },
                ..
            }) => Some((ToldCard::Named(*name), *card, chooser.opponent())),
            Task::Ask(Ask {
                chooser,
                kind: AskKind::PokemonType { card, .. },
                ..
            }) => Some((ToldCard::Pokemon, *card, chooser.opponent())),
            Task::Ask(_)
            | Task::Run(_)
            | Task::Repeat { .. }
            | Task::ForEach { .. }
            | Task::AndThen { .. }
            | Task::Custom { .. }
            | Task::Damage { .. }
            | Task::TakePrizes { .. }
            | Task::AttachAtCost { .. }
            | Task::UseSupporter { .. }
            | Task::Win { .. }
            | Task::Flip { .. }
            | Task::FlipForEach { .. }
            | Task::FlipToAttach { .. }
            | Task::Reflip { .. } => None,
        }
    }

    /// HP を答えるのを待っているなら、伝えられた名前。
    pub(crate) fn told_name(&self) -> Option<CardName> {
        match self.told()? {
            (ToldCard::Named(name), ..) => Some(name),
            (ToldCard::Pokemon, ..) => None,
        }
    }

    /// 中身を知らない相手が答えるのを待っているなら、そのカードについて分かること。
    pub(crate) fn told_kind(&self) -> Option<ToldCard> {
        self.told().map(|(kind, ..)| kind)
    }

    /// 相手が答えるカード。どのカードかを消してあれば `None`。
    pub(crate) fn told_card(&self) -> Option<CardIdx> {
        let (_, var, _) = self.told()?;
        self.vars.cards(var).first().copied()
    }

    /// 相手が答えるカードがどれかを、`viewer` が知っているか。代わりに選んで答えるときは知っている。
    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn told_card_is_seen_by(&self, viewer: PlayerId) -> bool {
        self.told()
            .is_some_and(|(_, var, _)| self.watchers_of(var).contains(viewer))
    }

    /// 相手が答えるカードを `card` にする。選んだプレイヤーだけが、どのカードかを知っている。
    pub(crate) fn set_told_card(&mut self, card: CardIdx) {
        if let Some((_, var, teller)) = self.told() {
            self.set_cards(var, vec![card], Watchers::only(teller));
        }
    }

    /// 盤面と食い違っていないか。出どころのカードがアリーナにあり、持ち主が効果を使ったプレイヤー。
    /// スタジアムの効果は、どちらのプレイヤーも使える。かけたリスナーが働くときには、もう場に無いことも
    /// ある。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        state.card(self.origin.card()).is_some_and(|card| {
            let stadium = CardKind::Trainer(TrainerKind::Stadium);
            card.owner() == self.owner || state.catalog().kind(card.id()) == Some(stadium)
        })
    }

    /// 中身が `viewer` に分からず、もう読まない変数を、カードの無い変数にする。`later` は、
    /// この効果のあとに同じ変数で行う効果。
    ///
    /// 使い終わった変数には、山札にもどして切ったカードなどが残っている。名前だけを伝えたカードは、
    /// これから読むが、名前が残るので消せる。
    pub(crate) fn drop_unread_cards(
        &mut self,
        state: &GameState,
        viewer: PlayerId,
        later: &[Effect],
    ) {
        let told = self.told().map(|(_, var, _)| var);
        for var in self.vars.card_vars() {
            if !self.hides_var_from(state, viewer, var) {
                continue;
            }
            let tasks = self.tasks.iter().rev();
            let used = tasks
                .fold(Use::Leaves, |used, task| used.then(|| task.usage(var)))
                .then(|| unread::of_effect(&Effect::Seq(later.to_vec()), var));
            if used != Use::Reads || told == Some(var) {
                // 変数があることは残す。まだ何も選んでいないかの判定に使う。
                self.set_cards(var, Vec::new(), Watchers::EVERYONE);
            }
        }
        // どのカードかは、見た人だけが知っている。
        self.looked.take_if(|looked| looked.by != viewer);
    }

    /// 変数 `var` のカードの中身が、`viewer` に分からないか。カードを知っていても、選ばれたことを
    /// 知らなければ分からない（見せたことのある手札から、相手に伏せて選んだときなど）。
    fn hides_var_from(&self, state: &GameState, viewer: PlayerId, var: Var) -> bool {
        let mut cards = self.vars.cards(var).iter();
        !self.watchers_of(var).contains(viewer) || cards.any(|&card| !state.is_known(card, viewer))
    }

    /// 変数か、選んでいる途中の列に、`viewer` に分からないカードがあるか。
    pub(crate) fn holds_card_hidden_from(&self, state: &GameState, viewer: PlayerId) -> bool {
        let mut vars = self.vars.card_vars().into_iter();
        vars.any(|var| self.hides_var_from(state, viewer, var))
            || self
                .looked
                .as_ref()
                .is_some_and(|looked| looked.by != viewer)
            || self.tasks.iter().any(|task| match task {
                Task::Ask(Ask {
                    chooser,
                    for_user,
                    kind: AskKind::Cards { picked, from, .. },
                }) => {
                    let private = *chooser != viewer && !for_user && !from.is_public();
                    let mut picked = picked.iter();
                    picked.any(|&card| private || !state.is_known(card, viewer))
                }
                Task::Ask(_)
                | Task::Run(_)
                | Task::Repeat { .. }
                | Task::ForEach { .. }
                | Task::AndThen { .. }
                | Task::Custom { .. }
                | Task::Damage { .. }
                | Task::TakePrizes { .. }
                | Task::AttachAtCost { .. }
                | Task::UseSupporter { .. }
                | Task::Win { .. }
                | Task::Flip { .. }
                | Task::FlipForEach { .. }
                | Task::FlipToAttach { .. }
                | Task::Reflip { .. } => false,
            })
    }

    /// `viewer` に見えないカードから選んでいる途中か。選べる数を、見えないカードから決めている。
    pub(crate) fn hides_choice_from(&self, state: &GameState, viewer: PlayerId) -> bool {
        let Some(Task::Ask(ask)) = self.tasks.last() else {
            return false;
        };
        match &ask.kind {
            // 選ぶ元の変数に何が入っているかを知らなければ、中のカードを知っていても、それが分からない。
            AskKind::Cards {
                from: CardSource::Looked(var) | CardSource::Chosen(var),
                ..
            } if ask.chooser != viewer && !self.watchers_of(*var).contains(viewer) => true,
            AskKind::Cards { from, .. } => self
                .scope(state)
                .source_cards(*from, &CardFilter::Any)
                .into_iter()
                .any(|card| !state.is_known(card, viewer)),
            // 場のポケモンと、効果の中の選択肢は、両者に見えている。HP の候補は、伝えた名前だけで決まる。
            // ワザを選ぶ元のカードは、公開されているか、先に両者に見せたもの。
            AskKind::Pokemon { .. }
            | AskKind::Attack { .. }
            | AskKind::Prize { .. }
            | AskKind::Prizes { .. }
            | AskKind::YesNo { .. }
            | AskKind::Reflip { .. }
            | AskKind::Option { .. }
            | AskKind::Hp { .. }
            | AskKind::PokemonType { .. }
            | AskKind::HandSign { .. } => false,
        }
    }

    /// 待っている選択で選べるカード。同じカードをまとめる前のもので、まとめない選択では空。
    pub(crate) fn merged_cards(&self, state: &GameState) -> Vec<CardIdx> {
        let Some(Task::Ask(Ask {
            kind:
                AskKind::Cards {
                    from,
                    filter,
                    picks,
                    picked,
                    units,
                    one_of_each,
                    ..
                },
            ..
        })) = self.tasks.last()
        else {
            return Vec::new();
        };
        if !merges_copies(*from) {
            return Vec::new();
        }
        let scope = self.scope(state);
        remaining_cards(&scope, *from, filter, *picks, picked, *units, one_of_each).0
    }

    /// 待っている選択の判断。
    fn ask_decision(&self, state: &GameState, ask: &Ask) -> Option<PendingDecision> {
        let scope = self.scope(state);
        let mut source = self.origin.card();
        let (prompt, choices, picks) = match &ask.kind {
            AskKind::Cards {
                from,
                filter,
                picks,
                picked,
                order,
                units,
                one_of_each,
                ..
            } => {
                let (remaining, picks) =
                    remaining_cards(&scope, *from, filter, *picks, picked, *units, one_of_each);
                let distinct = distinct(state, *from, &remaining);
                let choices = picks.choices(distinct.into_iter().map(Choice::Card).collect())?;
                let prompt = if *order {
                    EffectPrompt::Order
                } else {
                    EffectPrompt::Cards
                };
                (prompt, choices, picks)
            }
            AskKind::Pokemon {
                from,
                filter,
                picks,
                picked,
                order,
                repeated,
                energy,
                ..
            } => {
                let remaining: Vec<Choice> = scope
                    .receivers(*from, *filter, *energy)
                    .into_iter()
                    .filter(|pokemon| *repeated || !picked.contains(&pokemon.id()))
                    .map(|pokemon| Choice::Card(pokemon.card()))
                    .collect();
                let picks = if *repeated {
                    *picks
                } else {
                    picks.capped(len_u8(remaining.len()))
                };
                let prompt = if *order {
                    EffectPrompt::Order
                } else {
                    EffectPrompt::Pokemon
                };
                (prompt, picks.choices(remaining)?, picks)
            }
            AskKind::Attack {
                from,
                optional,
                store,
            } => {
                let picks = if *optional {
                    Picks::up_to(1)
                } else {
                    Picks::ONE
                };
                // 「選んだワザが使えない」など、使わないワザを選ぶこともある。
                let to_use = self.tasks.iter().any(
                    |task| matches!(task, Task::Run(Effect::UseAttack(attack)) if attack == store),
                );
                let options = scope.attack_options(from, to_use).into_iter();
                let options = options.map(|(card, attack)| Choice::AttackOf {
                    card,
                    attack: attack.attack,
                });
                (
                    EffectPrompt::Attack,
                    picks.choices(options.collect())?,
                    picks,
                )
            }
            &AskKind::Prize { player, .. } => {
                let choices = (0..).zip(state.zones(player).prizes());
                let choices = choices.filter(|&(_, &card)| !state.is_face_up_prize(card));
                (
                    EffectPrompt::Prize { player },
                    choices.map(|(slot, _)| Choice::PrizeSlot(slot)).collect(),
                    Picks::ONE,
                )
            }
            AskKind::Prizes { picks, picked, .. } => {
                let slots = (0..).zip(state.zones(self.owner).prizes());
                let left = slots.filter(|(slot, _)| !picked.contains(slot));
                let choices = left.map(|(slot, _)| Choice::PrizeSlot(slot)).collect();
                let player = self.owner;
                (
                    EffectPrompt::Prize { player },
                    picks.choices(choices)?,
                    *picks,
                )
            }
            AskKind::YesNo { .. } => (
                EffectPrompt::YesNo,
                vec![Choice::Yes, Choice::No],
                Picks::ONE,
            ),
            &AskKind::Reflip {
                source: tool,
                coins: [heads, tails],
                ..
            } => {
                source = tool;
                (
                    EffectPrompt::Reflip { heads, tails },
                    vec![Choice::Yes, Choice::No],
                    Picks::ONE,
                )
            }
            AskKind::Option { options } => {
                let count = len_u8(options.len());
                let choices = (0..count).map(Choice::Option).collect();
                (EffectPrompt::Option { count }, choices, Picks::ONE)
            }
            &AskKind::Hp { name, .. } => {
                let hps = state.catalog().named_pokemon(name.0)?.hps.iter();
                let choices = hps.map(|hp| Choice::Number(hp.0));
                // HP が 1 つに決まる名前でも、わざと違う数を答えてよい。
                let choices = choices.chain([Choice::OtherNumber]).collect();
                (EffectPrompt::Hp { name }, choices, Picks::ONE)
            }
            AskKind::PokemonType { .. } => {
                let choices = (0..len_u8(EnergyType::ALL.len())).map(Choice::Option);
                (EffectPrompt::PokemonType, choices.collect(), Picks::ONE)
            }
            &AskKind::HandSign { round, .. } => (
                EffectPrompt::RockPaperScissors { round },
                HandSign::ALL.map(Choice::HandSign).to_vec(),
                Picks::ONE,
            ),
        };
        let kind = DecisionKind::EffectChoice { source, prompt };
        PendingDecision::new(ask.chooser, kind, choices, picks)
    }

    /// 選び終えた選択の結果を変数に入れる。答えを要しない選択（はい・いいえ、1 つを選ぶ）は、
    /// 判断を出せないときだけここに来て、何もしない。
    fn finish(&mut self, state: &GameState, ask: Ask) {
        match ask.kind {
            AskKind::Cards {
                picked,
                store,
                from,
                ..
            } => {
                // 代わりに選んだカードは、使ったプレイヤーが動かすので、両者に分かる。
                let watchers = if from.is_public() || ask.for_user {
                    Watchers::EVERYONE
                } else {
                    Watchers::only(ask.chooser)
                };
                self.set_cards(store, picked, watchers);
            }
            AskKind::Pokemon { picked, store, .. } => self.vars.set(store, Value::Pokemon(picked)),
            AskKind::Attack { store, .. } => self.vars.clear(store),
            AskKind::Prize { store, .. } => self.set_cards(store, Vec::new(), Watchers::EVERYONE),
            AskKind::Prizes { picked, store, .. } => {
                let prizes = state.zones(self.owner).prizes();
                let cards = picked
                    .iter()
                    .filter_map(|&slot| prizes.get(usize::from(slot)));
                let cards: Vec<CardIdx> = cards.copied().collect();
                let watchers = watchers_of_prizes(state, &cards);
                self.set_cards(store, cards, watchers);
            }
            AskKind::Hp { store, .. }
            | AskKind::PokemonType { store, .. }
            | AskKind::HandSign { store, .. } => self.vars.clear(store),
            AskKind::YesNo { .. } | AskKind::Reflip { .. } | AskKind::Option { .. } => {}
        }
    }

    /// カードを変数に入れる。`watchers` は、どのカードかを知っている。
    fn set_cards(&mut self, store: Var, cards: Vec<CardIdx>, watchers: Watchers) {
        self.vars.set(store, Value::Cards(cards));
        self.watchers.insert(store, watchers);
    }

    /// 変数 `var` のカードがどれかを知っているプレイヤー。
    fn watchers_of(&self, var: Var) -> Watchers {
        self.watchers.get(&var).copied().unwrap_or_default()
    }

    /// `from` のカードを選ばずにすべて集めたとき、どのカードかを知っているプレイヤー。だれが知っているかを
    /// 状態の知識から求めると、それが見えない側に漏れるので、領域だけで決める。
    fn watchers_of_all(&self, from: CardSource) -> Watchers {
        match from {
            CardSource::Looked(var) | CardSource::Chosen(var) => self.watchers_of(var),
            CardSource::Zone {
                player,
                zone: CardZone::Hand,
            } => Watchers::only(self.player(player)),
            CardSource::Zone {
                zone: CardZone::Deck,
                ..
            } => Watchers::NOBODY,
            CardSource::Zone {
                zone: CardZone::Discard | CardZone::LostZone,
                ..
            }
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => Watchers::EVERYONE,
        }
    }

    /// 盤面が変わったか、コインを投げたと記録する。前に使ったワザをもう一度選んでも、同じことのくり返しに
    /// ならない。
    fn mark_change(&mut self) {
        if let Some(using) = &mut self.using {
            using.before_change = using.used.len();
        }
    }

    /// 1 つ行えたと記録する。
    fn mark_performed(&mut self) {
        self.performed = self.performed.saturating_add(1);
        self.mark_change();
    }

    /// 効果の木を 1 段行う。中の効果は、これから行うことに積む。
    fn execute(&mut self, state: &mut GameState, effect: Effect) -> Result<(), InternalError> {
        if self.may_restart() && !changes_nothing(&effect) {
            self.forget_first_coins();
        }
        if self.shields_opponent(state) && self.kept_from_opponent(state, &effect) {
            return Ok(());
        }
        let shielded = self.shielded(state, &effect);
        match effect {
            Effect::Seq(effects) => {
                self.tasks.extend(effects.into_iter().rev().map(Task::Run));
            }
            Effect::If {
                cond,
                then,
                otherwise,
            } => {
                let branch = if self.scope(state).holds(&cond) {
                    Some(*then)
                } else {
                    otherwise.map(|effect| *effect)
                };
                self.tasks.extend(branch.map(Task::Run));
            }
            Effect::ChooseOne { chooser, options } => {
                let mut options = self.without_same_condition(state, options);
                // 選べる効果が無ければ、何もしない。
                if options.len() > 1 {
                    self.ask(chooser, AskKind::Option { options });
                } else if let Some(option) = options.pop() {
                    self.run_option(self.player(chooser), option);
                }
            }
            Effect::Optional { chooser, effect } => {
                self.ask(chooser, AskKind::YesNo { effect: *effect });
            }
            Effect::AndThen { first, then } => {
                self.tasks.push(Task::AndThen {
                    since: self.performed,
                    then: *then,
                });
                self.tasks.push(Task::Run(*first));
            }
            Effect::Repeat { times, body } => {
                let remaining = self.scope(state).eval(&times);
                if remaining > 0 {
                    self.tasks.push(Task::Repeat {
                        remaining,
                        body: *body,
                    });
                }
            }
            Effect::ForEachPokemon {
                pokemon,
                each,
                body,
            } => self.tasks.push(Task::ForEach {
                remaining: self.vars.pokemon(pokemon).to_vec(),
                each,
                body: *body,
            }),
            Effect::FlipCoins {
                player,
                flips,
                store,
            } => {
                let flips = match flips {
                    Flips::Times(times) => {
                        let changed = match player {
                            PlayerSpec::You => self.coins_of_attack(state),
                            PlayerSpec::Opponent => None,
                        };
                        let times = changed.unwrap_or_else(|| self.scope(state).eval(&times));
                        Flips::Times(Expr::Const(u16::try_from(times).unwrap_or(u16::MAX)))
                    }
                    Flips::UntilTails => Flips::UntilTails,
                };
                let flip = FlipOrder::Coins {
                    player,
                    flips,
                    store,
                };
                self.may_reflip(state, &flip);
                self.start_flip(state, flip);
            }
            Effect::FlipCoinForEach { pokemon, heads } => {
                let flip = FlipOrder::ForEach { pokemon, heads };
                self.may_reflip(state, &flip);
                self.start_flip(state, flip);
            }
            Effect::LookAtDeckTop {
                player,
                count,
                store,
            } => self.look_at_deck(state, player, DeckEnd::Top, &count, store)?,
            Effect::LookAtDeckBottom {
                player,
                count,
                store,
            } => self.look_at_deck(state, player, DeckEnd::Bottom, &count, store)?,
            Effect::ChooseCards {
                chooser,
                from,
                filter,
                selection,
                store,
            } => self.choose_cards(state, chooser, from, filter, &selection, store)?,
            Effect::CollectCards {
                from,
                filter,
                store,
            } => {
                let mut cards = self.scope(state).source_cards(from, &filter);
                // 続けて動かすので、見えない領域の並びを出来事とトラッシュの順に残さない。
                if !from.is_public() {
                    state.sort_for_showing(&mut cards);
                }
                let watchers = self.watchers_of_all(from);
                if matches!(
                    from,
                    CardSource::Zone {
                        zone: CardZone::Deck,
                        ..
                    }
                ) {
                    self.looked = None;
                }
                self.set_cards(store, cards, watchers);
            }
            Effect::ChoosePokemon {
                chooser,
                from,
                filter,
                selection,
                store,
            } => {
                let available = self.scope(state).pokemon_group(from, filter).len();
                let picks = self.picks(state, &selection, available, Strictness::Exact);
                let picks = if picks.min() == 0
                    && matches!(selection, Selection::UpTo(_))
                    && self.is_not_attack()
                    && !self.adds_to_chosen(filter)
                {
                    Picks::new(1, picks.max()).unwrap_or(picks)
                } else {
                    picks
                };
                self.ask(
                    chooser,
                    AskKind::Pokemon {
                        from,
                        filter,
                        picks,
                        picked: Vec::new(),
                        store,
                        order: matches!(selection, Selection::All),
                        repeated: matches!(selection, Selection::Repeated(_)),
                        energy: None,
                    },
                );
            }
            Effect::ChooseReceiver {
                energy,
                from,
                filter,
                store,
            } => {
                let energy = Some(energy);
                let available = self.scope(state).receivers(from, filter, energy).len();
                self.ask(
                    PlayerSpec::You,
                    AskKind::Pokemon {
                        from,
                        filter,
                        picks: Picks::ONE.capped(len_u8(available)),
                        picked: Vec::new(),
                        store,
                        order: false,
                        energy,
                        repeated: false,
                    },
                );
            }
            Effect::OrderForCoins {
                chooser,
                from,
                store,
            } => self.order_for_coins(state, chooser, from, store),
            Effect::MoveCards { cards, to } => {
                self.move_cards(state, cards, to, false, &shielded)?;
            }
            Effect::MoveCardsRevealed { cards, to } => {
                self.move_cards(state, cards, to, true, &shielded)?;
            }
            // 見せるだけなので、行えた命令には数えない。
            Effect::Reveal { cards } => {
                for card in self.vars.cards(cards).to_vec() {
                    let just_seen = self.looked.as_ref();
                    let just_seen = just_seen.filter(|looked| looked.cards.contains(&card));
                    state.show(card, just_seen.map(|looked| looked.by))?;
                }
                self.watchers.insert(cards, Watchers::EVERYONE);
            }
            Effect::TellName { card } => {
                if let Some(name) = self.name_of(state, card) {
                    let player = self.owner;
                    state.emit(Event::NameTold { player, name });
                }
            }
            Effect::AnswerHp {
                chooser,
                card,
                store,
            } => {
                self.vars.clear(store);
                if let Some(name) = self.name_of(state, card) {
                    self.ask(chooser, AskKind::Hp { card, name, store });
                }
            }
            Effect::AnswerType {
                chooser,
                card,
                store,
            } => {
                self.vars.clear(store);
                if !self.vars.cards(card).is_empty() {
                    self.ask(chooser, AskKind::PokemonType { card, store });
                }
            }
            Effect::PlayRockPaperScissors { store } => {
                self.vars.clear(store);
                self.mark_change();
                self.ask_sign(FirstSign::NotChosen, 1, store);
            }
            Effect::Draw { player, count } => {
                let player = self.player(player);
                let count = self.scope(state).eval(&count);
                let hand = Location::new(player, Zone::Hand);
                for _ in 0..count {
                    // 山札が無くなったら、引けたぶんで終える（上級ガイド p.17）。
                    if state.zones(player).deck().is_empty() {
                        break;
                    }
                    state.move_deck_top(player, hand)?;
                    self.mark_performed();
                }
            }
            Effect::DrawFromBottom { player, count } => {
                let player = self.player(player);
                let count = self.scope(state).eval(&count);
                for _ in 0..count {
                    if !state.draw_deck_bottom(player)? {
                        break;
                    }
                    self.mark_performed();
                }
            }
            Effect::DiscardDeckTop {
                player,
                count,
                store,
            } => {
                let player = self.player(player);
                let kept = self.keeps_deck(state, player);
                let count = if kept {
                    0
                } else {
                    self.scope(state).eval(&count)
                };
                let discard = Location::new(player, Zone::Discard);
                let mut discarded = Vec::new();
                for _ in 0..count {
                    if state.zones(player).deck().is_empty() {
                        break;
                    }
                    discarded.push(state.move_deck_top(player, discard)?);
                    self.mark_performed();
                }
                for &card in &discarded {
                    trigger::discarded_by_effect(state, card, Zone::Deck, self.owner, self.origin);
                }
                self.set_cards(store, discarded, Watchers::EVERYONE);
            }
            Effect::LoseDeckTop {
                player,
                count,
                store,
            } => {
                let player = self.player(player);
                let count = self.scope(state).eval(&count);
                let lost_zone = Location::new(player, Zone::LostZone);
                let mut lost = Vec::new();
                for _ in 0..count {
                    if state.zones(player).deck().is_empty() {
                        break;
                    }
                    lost.push(state.move_deck_top(player, lost_zone)?);
                    self.mark_performed();
                }
                self.set_cards(store, lost, Watchers::EVERYONE);
            }
            Effect::PickUnseen {
                player,
                count,
                store,
            } => {
                // 自分の手札からなら、見て選べる（公式 Q&A のハンドコントロールとバッドチームのジムとサブ）。
                if self.decider == Some(self.player(player)) {
                    let from = CardSource::Zone {
                        player,
                        zone: CardZone::Hand,
                    };
                    let selection = Selection::Exactly(count);
                    return self.choose_cards(
                        state,
                        player,
                        from,
                        CardFilter::Any,
                        &selection,
                        store,
                    );
                }
                let count = usize::try_from(self.scope(state).eval(&count)).unwrap_or(usize::MAX);
                let mut hand = state.zones(self.player(player)).hand().to_vec();
                state.rng_mut().shuffle(&mut hand);
                hand.truncate(count);
                state.sort_for_showing(&mut hand);
                self.set_cards(store, hand, Watchers::NOBODY);
            }
            Effect::ShuffleDeck { player } => {
                let player = self.player(player);
                let kept = self.kept_deck.is_some_and(|kept| {
                    kept.player == player
                        && state.zones(player).deck().len() <= usize::from(kept.cards)
                });
                if !kept {
                    self.looked = None;
                    self.mark_change();
                    state.shuffle_deck(player);
                }
            }
            Effect::ShuffleHandIntoDeck { player } => {
                let player = self.player(player);
                let hand = Location::new(player, Zone::Hand);
                for card in state.zones(player).hand().to_vec() {
                    state.move_to_deck(card, hand, DeckEnd::Top, Watchers::NOBODY)?;
                }
                self.looked = None;
                state.shuffle_deck(player);
                if !state.zones(player).deck().is_empty() {
                    self.mark_performed();
                }
            }
            Effect::ShuffleToDeckBottom { cards } => {
                let watchers = self.watchers_of(cards);
                let mut cards = self.vars.cards(cards).to_vec();
                state.rng_mut().shuffle(&mut cards);
                let among = self.range_of(&cards);
                let hidden = state.hide_at_deck_bottom(
                    &cards,
                    Sight {
                        watchers,
                        among: among.as_deref(),
                    },
                );
                for card in cards {
                    self.moved(card);
                }
                for _ in 0..hidden {
                    self.mark_performed();
                }
            }
            Effect::Exclude { cards, from } => {
                let pokemon = self.vars.pokemon(from);
                let left = if pokemon.is_empty() {
                    let excluded = self.vars.cards(cards);
                    let left = self.vars.cards(from).iter().copied();
                    Value::Cards(left.filter(|card| !excluded.contains(card)).collect())
                } else {
                    let excluded = self.vars.pokemon(cards);
                    let left = pokemon.iter().copied();
                    Value::Pokemon(left.filter(|pokemon| !excluded.contains(pokemon)).collect())
                };
                self.vars.set(from, left);
            }
            Effect::KeepMovable { cards, to } => {
                // 動かすカードがついているポケモンが受けるかは、どこに動かすかで変わらない。
                let moving = Effect::MoveCards {
                    cards,
                    to: to.unwrap_or(Destination::Discard),
                };
                let shielded = self.shielded(state, &moving);
                let movable = |card: CardIdx| !self.stays(state, card, to, &shielded);
                let pokemon = self.vars.pokemon(cards);
                let left = if pokemon.is_empty() {
                    let left = self.vars.cards(cards).iter().copied();
                    Value::Cards(left.filter(|&card| movable(card)).collect())
                } else {
                    let left = pokemon.iter().copied();
                    let top = |id| field_pokemon(state, id).map(FieldPokemon::card);
                    Value::Pokemon(left.filter(|&id| top(id).is_some_and(movable)).collect())
                };
                self.vars.set(cards, left);
            }
            Effect::Clear(var) => {
                self.vars.clear(var);
                self.watchers.remove(&var);
            }
            Effect::CollectPokemon { target, store } => {
                let pokemon = self
                    .scope(state)
                    .targets(target)
                    .into_iter()
                    .map(FieldPokemon::id)
                    .collect();
                self.vars.set(store, Value::Pokemon(pokemon));
            }
            Effect::CollectPokemonMatching {
                from,
                filter,
                store,
            } => {
                let pokemon = self.scope(state).pokemon_group(from, filter);
                let pokemon = pokemon.into_iter().map(FieldPokemon::id).collect();
                self.vars.set(store, Value::Pokemon(pokemon));
            }
            Effect::PlaceDamageCounters { target, count } => {
                let counters = counters(self.scope(state).eval(&count));
                let source = Some(self.origin.card());
                for card in self.target_cards(state, target) {
                    let blocked = shielded.contains(&card) || self.counters_blocked(state, card);
                    let placed = if blocked {
                        DamageCounters::default()
                    } else {
                        state.put_damage_counters(card, counters, source)?
                    };
                    if placed != DamageCounters::default() {
                        self.mark_performed();
                    }
                    if let &Expr::Count(var) = &count {
                        state.report_moved_counters(self.vars.removed(var), card, placed);
                    }
                }
            }
            Effect::RemoveDamageCounters {
                target,
                count,
                store,
            } => {
                let counters = counters(self.scope(state).eval(&count));
                let mut removed = Vec::new();
                let derived = Arc::clone(state.derived());
                for card in self.target_cards(state, target) {
                    let kept = derived.pokemon(card);
                    if kept.is_some_and(PokemonDerived::keeps_counters) || shielded.contains(&card)
                    {
                        continue;
                    }
                    let taken = state.remove_damage_counters(card, counters)?;
                    if taken != DamageCounters::default() {
                        removed.extend(state.pokemon_ref(card).map(|from| (from.id(), taken)));
                        self.mark_performed();
                    }
                }
                self.vars.set(store, Value::Removed(removed));
            }
            Effect::KnockOut { target } => {
                for card in self.target_cards(state, target) {
                    if !shielded.contains(&card) && state.knock_out(card)? {
                        self.mark_performed();
                    }
                }
            }
            Effect::Heal { target, amount } => {
                let counters = counters(self.scope(state).eval(&amount) / 10);
                let derived = Arc::clone(state.derived());
                for card in self.target_cards(state, target) {
                    let blocked = derived
                        .pokemon(card)
                        .is_some_and(PokemonDerived::cannot_heal);
                    if blocked || shielded.contains(&card) {
                        continue;
                    }
                    let doubled = derived
                        .pokemon(card)
                        .is_some_and(PokemonDerived::heals_double);
                    let times = if doubled { 2 } else { 1 };
                    let counters = DamageCounters(counters.0.saturating_mul(times));
                    if state.heal(card, counters)? != DamageCounters::default() {
                        self.mark_performed();
                    }
                }
            }
            // 効果を受けるポケモン（上級ガイド p.25〜26）が受けないなら、入れ替えない。
            Effect::Switch {
                player,
                with,
                receiver,
            } => {
                let player = self.player(player);
                if self.switch(state, player, with, receiver, &shielded)? {
                    self.mark_performed();
                }
            }
            effect @ (Effect::AttachEnergy { .. }
            | Effect::AttachEnergyToEach { .. }
            | Effect::AttachThisCard { .. }) => {
                let waiting = self.needing_coins(state, &effect);
                if waiting.is_empty() {
                    self.attach_energies(state, &effect, &shielded, &[])?;
                } else {
                    self.tasks.push(Task::FlipToAttach {
                        waiting,
                        failed: Vec::new(),
                        effect,
                    });
                }
            }
            Effect::Listen {
                target,
                trigger,
                duration,
            } => {
                for card in self.target_cards(state, target) {
                    if shielded.contains(&card) {
                        continue;
                    }
                    let kind = AppliedKind::Listener(trigger.clone());
                    state.apply_effect(card, kind, duration, self.origin, self.owner)?;
                    self.mark_performed();
                }
            }
            Effect::ListenForYou { trigger, duration } => {
                let (user, origin) = (self.owner, self.origin);
                if state.listen_for_player(user, self.decider, *trigger, duration, origin)? {
                    self.mark_performed();
                }
            }
            Effect::ApplyContinuous {
                target,
                effect,
                duration,
            } => {
                for card in self.target_cards(state, target) {
                    if shielded.contains(&card) {
                        continue;
                    }
                    let kind = AppliedKind::Continuous(self.for_receiver(state, effect, card));
                    state.apply_effect(card, kind, duration, self.origin, self.owner)?;
                    self.mark_performed();
                }
            }
            Effect::GrantAbility { target, ability } => {
                for card in self.target_cards(state, target) {
                    if shielded.contains(&card) {
                        continue;
                    }
                    let kind = AppliedKind::Ability(ability.clone());
                    let duration = Duration::WhileInPlay;
                    state.apply_effect(card, kind, duration, self.origin, self.owner)?;
                    self.mark_performed();
                }
            }
            Effect::ApplyContinuousToPlayer {
                player,
                recipients,
                effect,
                duration,
                per,
            } => {
                let player = self.player(player);
                let passive = Passive {
                    per,
                    ..Passive::new(recipients, effect)
                };
                let (origin, except) = (self.origin, self.exempt(state, &shielded));
                if state
                    .apply_player_effect(player, passive, duration, origin, self.owner, except)?
                {
                    self.mark_performed();
                }
            }
            Effect::EndAttackEffects { player } => {
                let player = self.player(player);
                if state.has_attack_effects(player) {
                    state.end_attack_effects(player, &shielded);
                    self.mark_performed();
                }
            }
            Effect::ApplyCondition {
                target,
                condition,
                counters,
            } => {
                let derived = Arc::clone(state.derived());
                for card in self.target_cards(state, target) {
                    let immune = derived
                        .pokemon(card)
                        .is_some_and(|values| values.immune_to(condition));
                    if shielded.contains(&card) || immune {
                        continue;
                    }
                    if state.apply_condition(card, condition, counters)? {
                        self.mark_performed();
                    }
                }
            }
            Effect::MorePoisonCounters { target, count } => {
                for card in self.target_cards(state, target) {
                    let conditions = state.pokemon_id(card);
                    let conditions = conditions.and_then(|id| field_pokemon(state, id));
                    let conditions = conditions.map(FieldPokemon::conditions);
                    let poisoned = conditions.filter(|own| own.has(SpecialCondition::Poisoned));
                    let Some(poisoned) = poisoned.filter(|_| !shielded.contains(&card)) else {
                        continue;
                    };
                    let kind = crate::catalog::CounterCondition::Poisoned;
                    let now = poisoned.inflicted_counters(kind);
                    let now = now.unwrap_or_else(|| kind.default_counters());
                    let more = Some(now.saturating_add(count));
                    if state.apply_condition(card, SpecialCondition::Poisoned, more)? {
                        self.mark_performed();
                    }
                }
            }
            Effect::RecoverConditions { target } => {
                for card in self.target_cards(state, target) {
                    if shielded.contains(&card) {
                        continue;
                    }
                    let conditions: Vec<SpecialCondition> = state
                        .find_pokemon(card)
                        .and_then(|at| state.zones(at.player).find_pokemon(card))
                        .map(|(_, pokemon)| pokemon.conditions().iter().collect())
                        .unwrap_or_default();
                    for condition in conditions {
                        state.recover_condition(card, condition);
                        self.mark_performed();
                    }
                }
            }
            Effect::RecoverCondition { target, condition } => {
                let Some(&card) = self.target_cards(state, target).first() else {
                    return Ok(());
                };
                let conditions: Vec<SpecialCondition> = state
                    .find_pokemon(card)
                    .and_then(|at| state.zones(at.player).find_pokemon(card))
                    .map(|(_, pokemon)| pokemon.conditions().iter())
                    .into_iter()
                    .flatten()
                    .filter(|&found| condition.is_none_or(|wanted| wanted == found))
                    .collect();
                if shielded.contains(&card) {
                    return Ok(());
                }
                match conditions[..] {
                    [] => {}
                    [condition] => {
                        state.recover_condition(card, condition);
                        self.mark_performed();
                    }
                    [_, _, ..] => {
                        let options = conditions.into_iter().map(|condition| {
                            let condition = Some(condition);
                            Effect::RecoverCondition { target, condition }
                        });
                        let options = options.collect();
                        self.ask(PlayerSpec::You, AskKind::Option { options });
                    }
                }
            }
            Effect::AttachTool { cards, to } => {
                let Some(&pokemon) = self.target_cards(state, to).first() else {
                    return Ok(());
                };
                for tool in self.vars.cards(cards).to_vec() {
                    let kept = shielded.contains(&pokemon)
                        || !shielded.is_empty()
                            && holder(state, tool).is_some_and(|from| shielded.contains(&from));
                    if kept || self.stuck_in_hand(state, tool) {
                        continue;
                    }
                    if attach_tool(state, tool, pokemon)? {
                        self.moved(tool);
                        self.mark_performed();
                    }
                }
            }
            Effect::SetNumber { value, store } => {
                let number = self.scope(state).eval(&value);
                self.vars.set(store, Value::Counters(number));
            }
            Effect::WinGame { player } => {
                let player = self.player(player);
                self.tasks.push(Task::Win { player });
            }
            Effect::Evolve { card, pokemon } => {
                let Some(&card) = self.vars.cards(card).first() else {
                    return Ok(());
                };
                let Some(&target) = self.target_cards(state, Target::Chosen(pokemon)).first()
                else {
                    return Ok(());
                };
                if shielded.contains(&target) {
                    self.discard_evolution(state, card)?;
                } else if self.evolve(state, card, target)? {
                    self.mark_performed();
                }
            }
            Effect::ChooseAttack {
                chooser,
                from,
                optional,
                store,
            } => self.ask(
                chooser,
                AskKind::Attack {
                    from,
                    optional,
                    store,
                },
            ),
            Effect::UseAttack(attack) => {
                if let Some(attack) = self.vars.attack(attack) {
                    self.using.get_or_insert_default().next = Some(attack);
                    self.tasks.clear();
                }
            }
            Effect::UseRecordedAttack {
                player,
                except_gx,
                order,
            } => {
                let attacks = self.scope(state).recorded_attacks(player, except_gx, order);
                match attacks.as_slice() {
                    [] => {}
                    &[(_, attack)] => {
                        self.using.get_or_insert_default().next = Some(attack);
                        self.tasks.clear();
                    }
                    several => {
                        let options = several.iter().map(|&(order, _)| Effect::UseRecordedAttack {
                            player,
                            except_gx,
                            order: Some(order),
                        });
                        let options = options.collect();
                        self.ask(PlayerSpec::You, AskKind::Option { options });
                    }
                }
            }
            Effect::UseTrainerEffect(card) => {
                let card = self.vars.cards(card).first().copied();
                self.vars = Vars::default();
                self.watchers.clear();
                self.looked = None;
                self.kept_deck = None;
                let effect = card.and_then(|card| usable_effect(state, self.owner, card));
                self.tasks.extend(effect.map(Task::Run));
            }
            Effect::LetOpponentUse(card) => {
                let card = self.vars.cards(card).first().copied();
                let player = self.owner.opponent();
                (self.tasks).extend(card.map(|card| Task::UseSupporter { player, card }));
            }
            Effect::ReplaceCard { card, pokemon } => {
                if let (Some(&card), Some(&pokemon)) = (
                    self.vars.cards(card).first(),
                    self.target_cards(state, pokemon).first(),
                ) && !shielded.contains(&pokemon)
                    && state.card(card).is_some_and(|instance| {
                        let (catalog, owner) = (state.catalog(), instance.owner());
                        (state.derived()).may_put_in_play(catalog, owner, instance.id())
                    })
                    && !(state.zones(self.owner).contains(Zone::Hand, card)
                        && stays_on_field(state, pokemon))
                    && state.replace_card(card, pokemon)?
                {
                    self.mark_performed();
                }
            }
            Effect::Cover { card, pokemon } => {
                if let (Some(&card), Some(&pokemon)) = (
                    self.vars.cards(card).first(),
                    self.target_cards(state, pokemon).first(),
                ) && !shielded.contains(&pokemon)
                    && !self.stuck_in_hand(state, card)
                    && state.cover(card, pokemon)?
                {
                    self.mark_performed();
                }
            }
            Effect::PutInPlaceOf { card, pokemon } => {
                if let (Some(&card), Some(&pokemon)) = (
                    self.vars.cards(card).first(),
                    self.target_cards(state, pokemon).first(),
                ) && !shielded.contains(&pokemon)
                    && !self.stuck_in_hand(state, card)
                    && put_in_place_of(state, card, pokemon, self.origin)?
                {
                    self.mark_performed();
                }
            }
            Effect::Damage(spec) => self.tasks.push(Task::Damage {
                spec,
                coins: Vec::new(),
            }),
            Effect::ChooseNextActive { player } => {
                let player = self.player(player);
                state.zones_mut(player).set_next_active_by_opponent(true);
                self.mark_performed();
            }
            Effect::ChangePrizes { target, change } => {
                for card in self.target_cards(state, target) {
                    if let Some(pokemon) = state.pokemon_id(card)
                        && knockout::change_prizes(state, pokemon, change)
                    {
                        self.mark_performed();
                    }
                }
            }
            Effect::ReplacePrizes { player } => {
                let player = self.player(player);
                self.looked = None;
                if state.replace_prizes(player)? {
                    self.mark_performed();
                }
            }
            Effect::ChooseFaceDownPrize { player, store } => {
                let player = self.player(player);
                self.ask(PlayerSpec::You, AskKind::Prize { player, store });
            }
            Effect::ChoosePrizes { up_to, store } => {
                let count = len_u8(state.zones(self.owner).prizes().len()).min(up_to);
                match Picks::new(count.min(1), count).filter(|_| count > 0) {
                    Some(picks) => {
                        let picked = Vec::new();
                        self.ask(
                            PlayerSpec::You,
                            AskKind::Prizes {
                                picks,
                                picked,
                                store,
                            },
                        );
                    }
                    None => self.set_cards(store, Vec::new(), Watchers::EVERYONE),
                }
            }
            Effect::CollectPrizes { player, store } => {
                let prizes = state.zones(self.player(player)).prizes().to_vec();
                let watchers = watchers_of_prizes(state, &prizes);
                self.set_cards(store, prizes, watchers);
            }
            Effect::PutDeckTopInPrizes { player, count } => {
                let (player, count) = (self.player(player), self.scope(state).eval(&count));
                self.looked = None;
                for _ in 0..count {
                    if state.zones(player).deck().is_empty() {
                        break;
                    }
                    state.move_deck_top(player, Location::new(player, Zone::Prizes))?;
                    self.mark_performed();
                }
            }
            Effect::PutDeckTopOnBottom { player } => {
                let player = self.player(player);
                self.looked = None;
                if let [_, .., top] = *state.zones(player).deck() {
                    // どの位置のカードが動くかは、両者に分かる。
                    let among = [top];
                    let sight = Sight {
                        among: Some(&among),
                        ..Sight::default()
                    };
                    let from = Location::new(player, Zone::Deck);
                    state.move_to_deck(top, from, DeckEnd::Bottom, sight)?;
                    self.mark_performed();
                }
            }
            Effect::PutInPrizes { cards } => {
                let watchers = self.watchers_of(cards);
                for card in self.vars.cards(cards).to_vec() {
                    if state.put_in_prizes(card, watchers)? {
                        self.mark_performed();
                    }
                }
            }
            Effect::LookAtPrizes { player, store } => {
                let mut prizes = state.zones(self.player(player)).prizes().to_vec();
                prizes.retain(|&card| !state.is_face_up_prize(card));
                for &card in &prizes {
                    state.reveal_in_place(card, self.owner)?;
                }
                if !prizes.is_empty() {
                    self.mark_performed();
                }
                self.set_cards(store, prizes, Watchers::only(self.owner));
            }
            Effect::ShufflePrizes { player } => state.shuffle_prizes(self.player(player)),
            Effect::ShowPrize { prize, face_up } => {
                let cards = self.vars.cards(prize).to_vec();
                for &card in &cards {
                    if face_up {
                        state.turn_prize_face_up(card);
                        self.mark_performed();
                    } else {
                        state.reveal_in_place(card, self.owner)?;
                    }
                }
                let watchers = if face_up || cards.is_empty() {
                    Watchers::EVERYONE
                } else {
                    self.watchers_of(prize).with(self.owner)
                };
                self.watchers.insert(prize, watchers);
            }
            Effect::PutStadiumInPlay { card, turned } => {
                let Some(&stadium) = self.vars.cards(card).first() else {
                    return Ok(());
                };
                let id = state.card(stadium).map(CardInstance::id);
                if turned.is_none() && id.is_some_and(|id| state.catalog().stadium_has_sides(id)) {
                    let options = [false, true].map(|turned| Effect::PutStadiumInPlay {
                        card,
                        turned: Some(turned),
                    });
                    let options = options.to_vec();
                    self.ask(PlayerSpec::You, AskKind::Option { options });
                } else if put_stadium_in_play(state, stadium, turned == Some(true))? {
                    self.moved(stadium);
                    self.mark_performed();
                }
            }
            Effect::SwapPrizeWithDeckTop { prize } => {
                let prize = self.vars.cards(prize).first().copied();
                if prize.is_some_and(|prize| state.swap_prize_with_deck_top(prize)) {
                    self.mark_performed();
                }
            }
            Effect::SwapPrize { prize, card } => {
                let watchers = self.watchers_of(card);
                let first = |var| self.vars.cards(var).first().copied();
                if let Some((prize, card)) = first(prize).zip(first(card))
                    && state.swap_prize(prize, card, watchers)
                {
                    self.mark_performed();
                }
            }
            Effect::ForbidAttack {
                target,
                attack,
                others,
                duration,
            } => {
                let Some(attack) = self.vars.attack(attack) else {
                    return Ok(());
                };
                for card in self.target_cards(state, target) {
                    if shielded.contains(&card) {
                        continue;
                    }
                    let kind = AppliedKind::Continuous(if others {
                        ContinuousEffect::OnlyAttackOf(attack)
                    } else {
                        ContinuousEffect::CannotUseAttackOf(attack)
                    });
                    state.apply_effect(card, kind, duration, self.origin, self.owner)?;
                    self.mark_performed();
                }
            }
            Effect::TakePrizes { player, count } => self.tasks.push(Task::TakePrizes {
                player: self.player(player),
                count,
            }),
            Effect::Devolve { target, to } => {
                for card in self.target_cards(state, target) {
                    let id = state.pokemon_id(card);
                    if !shielded.contains(&card) && devolve(state, card, to)? {
                        self.mark_performed();
                        if let Some(id) = id.filter(|_| state.config().rules == RuleSet::Official) {
                            // 退化してきぜつしても、ワザのダメージによるきぜつではない（公式 Q&A のディアルガ
                            // 「ときをけずる」とのろいのスコップ）。
                            self.knocked_out_by_damage.retain(|&(known, _)| known != id);
                            state.forget_damage(id);
                        }
                    }
                }
            }
            Effect::ReturnToHand { target } => {
                for card in self.target_cards(state, target) {
                    if !shielded.contains(&card) && !stays_on_field(state, card) {
                        state.return_pokemon_to_hand(card)?;
                        self.mark_performed();
                    }
                }
            }
            Effect::LosePokemon { target, card_only } => {
                for card in self.target_cards(state, target) {
                    if !shielded.contains(&card) {
                        if card_only {
                            state.lose_top_card(card)?;
                        } else {
                            state.lose_pokemon(card)?;
                        }
                        self.mark_performed();
                    }
                }
            }
            Effect::DiscardPokemon { player, pokemon } => {
                let from = Target::Field(player);
                let on_field = self.target_cards(state, from);
                for card in self.target_cards(state, Target::Chosen(pokemon)) {
                    let sight = Sight::default();
                    let to = Destination::Discard;
                    if on_field.contains(&card) && move_card(state, card, to, false, sight, None)? {
                        self.mark_performed();
                    }
                }
            }
            Effect::PutInActive { card } => {
                let card = self.scope(state).cards_to_move(card).first().copied();
                if let Some(card) = card
                    && !self.stuck_in_hand(state, card)
                    && put_in_active(state, card)?
                {
                    self.mark_performed();
                }
            }
            Effect::FailAttack => {
                self.attack_failed = true;
                self.tasks.clear();
            }
            // ワザのあとは、どのみち番が終わる。ワザでかけたリスナーは、相手の番に働くこともある。
            // 相手の番に使ったなら、終わる「自分の番」は無い（公式 Q&A のハンドコントロールとカキ）。
            Effect::EndTurn if self.decider.is_some() => {}
            Effect::EndTurn => match self.origin {
                Origin::Attack(_) if !self.listened => {}
                Origin::Trainer(card) if self.turn_continues_after(state, card) => {}
                Origin::Attack(_)
                | Origin::Ability(_)
                | Origin::Trainer(_)
                | Origin::Tool(_)
                | Origin::Energy(_) => state.end_turn_early()?,
            },
            Effect::ExtraTurn => state.grant_extra_turn()?,
            Effect::Custom(id) => self.tasks.push(Task::Custom {
                id,
                stage: CustomStage(0),
            }),
        }
        Ok(())
    }

    /// 使ったトレーナーズ `card` の「自分の番は終わる」を、自分のカードなら行わない効果があるか。
    fn turn_continues_after(&self, state: &GameState, card: CardIdx) -> bool {
        state
            .card(card)
            .filter(|instance| instance.owner() == self.owner)
            .is_some_and(|instance| {
                let (catalog, derived) = (state.catalog(), state.derived());
                derived.turn_continues_after(catalog, self.owner, instance.id())
            })
    }

    /// 特殊状態の中から 1 つを選ぶ `options` から、対象がもう受けていて、選んでも何も変わらないものを除く
    /// （公式 Q&A のモルフォン「ミラクルパウダー」）。C++ 版は除かないので、互換モードではそのまま。
    fn without_same_condition(&self, state: &GameState, mut options: Vec<Effect>) -> Vec<Effect> {
        match state.config().rules {
            RuleSet::Official => {}
            RuleSet::CabtCompatible => return options,
        }
        let only_conditions = options
            .iter()
            .all(|option| matches!(option, Effect::ApplyCondition { .. }));
        if only_conditions {
            options.retain(|option| {
                let &Effect::ApplyCondition {
                    target,
                    condition,
                    counters,
                } = option
                else {
                    return true;
                };
                let targets = self.scope(state).targets(target);
                let same = |pokemon: &&FieldPokemon| {
                    pokemon.conditions().is_inflicted(condition, counters)
                };
                targets.is_empty() || !targets.iter().all(same)
            });
        }
        options
    }

    /// `card` のポケモンにかける形の `effect`。「【ワザ名】が使えない」などの並び順は、ワザが書かれているカードの
    /// ものなので、ほかのカードに書かれているワザなら、どのカードのワザかを入れる。
    fn for_receiver(
        &self,
        state: &GameState,
        effect: ContinuousEffect,
        card: CardIdx,
    ) -> ContinuousEffect {
        let borrowed = self
            .attack()
            .filter(|resolving| state.card(card).map(CardInstance::id) != Some(resolving.card));
        let Some(resolving) = borrowed else {
            return effect;
        };
        effect.with_attacks_of(resolving.card)
    }

    /// [`opponent_ignores`]。
    fn shields_opponent(&self, state: &GameState) -> bool {
        opponent_ignores(state, self.origin, self.owner)
    }

    /// `player` が、この効果を受けないプレイヤーか。
    fn shields(&self, state: &GameState, player: PlayerSpec) -> bool {
        self.player(player) == self.owner.opponent() && self.shields_opponent(state)
    }

    /// `effect` が、相手プレイヤーかその手札が受けるものなら、行わずに、入れる変数を空にして `true`。相手プレイヤーが
    /// 答えるものも、答えられないので行わない（公式 Q&A のミロカロス「しずくのまもり」とダンペイ、カツラの
    /// クイズショー）。
    fn kept_from_opponent(&mut self, state: &mut GameState, effect: &Effect) -> bool {
        let opponents_hand = CardSource::Zone {
            player: PlayerSpec::Opponent,
            zone: CardZone::Hand,
        };
        let by_attack = matches!(self.origin, Origin::Attack(_));
        match effect {
            // ワザは、プレイヤーと手札が受けるものだけを防ぐ。山札とポケモンのトラッシュは行う（公式 Q&A のガラガラと
            // ノコッチ「ほるほる」）。
            Effect::DiscardDeckTop { .. }
            | Effect::LoseDeckTop { .. }
            | Effect::DiscardPokemon { .. }
                if by_attack =>
            {
                false
            }
            // 相手は選ばない（公式 Q&A のガラガラとマネネ）。相手が選ぶポケモンの入れ替えは、ポケモンが受けるので
            // 行う。相手が行う文は、[`Cond::OpponentIsAffected`] で分ける。
            Effect::ChooseAttack {
                chooser: PlayerSpec::Opponent,
                store,
                ..
            } => {
                self.vars.clear(*store);
                true
            }
            Effect::ChooseCards {
                chooser: PlayerSpec::Opponent,
                store,
                ..
            } if by_attack => {
                self.set_cards(*store, Vec::new(), Watchers::EVERYONE);
                true
            }
            Effect::ChooseCards { from, store, .. } | Effect::CollectCards { from, store, .. }
                if *from == opponents_hand =>
            {
                self.set_cards(*store, Vec::new(), Watchers::EVERYONE);
                true
            }
            Effect::PickUnseen {
                player: PlayerSpec::Opponent,
                store,
                ..
            }
            | Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                store,
                ..
            }
            | Effect::LoseDeckTop {
                player: PlayerSpec::Opponent,
                store,
                ..
            } => {
                self.set_cards(*store, Vec::new(), Watchers::EVERYONE);
                true
            }
            // 「インジェクションGX」も、相手のサイドを変えない（「スティンガーGX」からの類推）。
            Effect::PutInPrizes { cards } => {
                let mut cards = self.vars.cards(*cards).iter();
                let opponent = self.owner.opponent();
                cards.any(|&card| state.card(card).is_some_and(|c| c.owner() == opponent))
            }
            // 相手のサイドは、そのまま残る（公式 Q&A のガラガラとアーゴヨンGX「スティンガーGX」）。
            Effect::CollectPrizes {
                player: PlayerSpec::Opponent,
                store,
            } => {
                self.set_cards(*store, Vec::new(), Watchers::NOBODY);
                true
            }
            Effect::PlayRockPaperScissors { store }
            | Effect::FlipCoins {
                player: PlayerSpec::Opponent,
                store,
                ..
            } => {
                self.vars.clear(*store);
                true
            }
            // 選ぶカードが決まらないので、残りの文も行わない。山札から見せたカードは、見せた順のまま山札の上に残る。
            Effect::ChooseCards {
                chooser: PlayerSpec::Opponent,
                from,
                ..
            } => {
                if let CardSource::Looked(looked) = from {
                    for &card in self.vars.cards(*looked) {
                        state.learn_place(card, self.owner.opponent());
                    }
                }
                self.tasks.clear();
                true
            }
            // 正解も不正解も決まらないので、残りの文も行わない。
            Effect::AnswerHp {
                chooser: PlayerSpec::Opponent,
                ..
            }
            | Effect::AnswerType {
                chooser: PlayerSpec::Opponent,
                ..
            } => {
                self.tasks.clear();
                true
            }
            Effect::Optional {
                chooser: PlayerSpec::Opponent,
                ..
            }
            | Effect::ChooseOne {
                chooser: PlayerSpec::Opponent,
                ..
            } => true,
            // トラッシュしないポケモンは、選ばせない。
            Effect::ChoosePokemon {
                chooser: PlayerSpec::Opponent,
                store,
                ..
            } => {
                let discards = matches!(self.tasks.last(), Some(Task::Run(Effect::DiscardPokemon {
                    player: PlayerSpec::Opponent,
                    pokemon,
                })) if pokemon == store);
                if discards {
                    self.vars.set(*store, Value::Pokemon(Vec::new()));
                }
                discards
            }
            // ポケモンの効果で山札にもどしたカードも切る。
            Effect::ShuffleDeck { .. } => false,
            Effect::Seq(_)
            | Effect::If { .. }
            | Effect::ChooseOne { .. }
            | Effect::Optional { .. }
            | Effect::AndThen { .. }
            | Effect::Repeat { .. }
            | Effect::ForEachPokemon { .. }
            | Effect::FlipCoins { .. }
            | Effect::FlipCoinForEach { .. }
            | Effect::LookAtDeckTop { .. }
            | Effect::LookAtDeckBottom { .. }
            | Effect::ChooseCards { .. }
            | Effect::CollectCards { .. }
            | Effect::OrderForCoins { .. }
            | Effect::ChoosePokemon { .. }
            | Effect::MoveCards { .. }
            | Effect::MoveCardsRevealed { .. }
            | Effect::Reveal { .. }
            | Effect::TellName { .. }
            | Effect::AnswerHp { .. }
            | Effect::AnswerType { .. }
            | Effect::Draw { .. }
            | Effect::DrawFromBottom { .. }
            | Effect::DiscardDeckTop { .. }
            | Effect::LoseDeckTop { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::ShuffleToDeckBottom { .. }
            | Effect::ChooseAttack { .. }
            | Effect::UseAttack(_)
            | Effect::UseRecordedAttack { .. }
            | Effect::ReplaceCard { .. }
            | Effect::Cover { .. }
            | Effect::Devolve { .. }
            | Effect::ReturnToHand { .. }
            | Effect::LosePokemon { .. }
            | Effect::PutInActive { .. }
            | Effect::DiscardPokemon { .. }
            | Effect::Clear(_)
            | Effect::ChooseReceiver { .. }
            | Effect::Exclude { .. }
            | Effect::KeepMovable { .. }
            | Effect::PickUnseen { .. }
            | Effect::CollectPokemon { .. }
            | Effect::CollectPokemonMatching { .. }
            | Effect::PlaceDamageCounters { .. }
            | Effect::RemoveDamageCounters { .. }
            | Effect::KnockOut { .. }
            | Effect::ChangePrizes { .. }
            | Effect::ChooseNextActive { .. }
            | Effect::TakePrizes { .. }
            | Effect::Heal { .. }
            | Effect::Switch { .. }
            | Effect::Damage(_)
            | Effect::FailAttack
            | Effect::AttachEnergy { .. }
            | Effect::AttachEnergyToEach { .. }
            | Effect::Listen { .. }
            | Effect::ListenForYou { .. }
            | Effect::UseTrainerEffect(_)
            | Effect::LetOpponentUse(_)
            | Effect::ApplyContinuous { .. }
            | Effect::GrantAbility { .. }
            | Effect::EndAttackEffects { .. }
            | Effect::ApplyContinuousToPlayer { .. }
            | Effect::ApplyCondition { .. }
            | Effect::RecoverConditions { .. }
            | Effect::RecoverCondition { .. }
            | Effect::AttachTool { .. }
            | Effect::AttachThisCard { .. }
            | Effect::SetNumber { .. }
            | Effect::WinGame { .. }
            | Effect::Evolve { .. }
            | Effect::EndTurn
            | Effect::ExtraTurn
            | Effect::ReplacePrizes { .. }
            | Effect::ChooseFaceDownPrize { .. }
            | Effect::ChoosePrizes { .. }
            | Effect::CollectPrizes { .. }
            | Effect::PutDeckTopInPrizes { .. }
            | Effect::PutDeckTopOnBottom { .. }
            | Effect::LookAtPrizes { .. }
            | Effect::ShufflePrizes { .. }
            | Effect::ShowPrize { .. }
            | Effect::SwapPrize { .. }
            | Effect::SwapPrizeWithDeckTop { .. }
            | Effect::PutInPlaceOf { .. }
            | Effect::ForbidAttack { .. }
            | Effect::PutStadiumInPlay { .. }
            | Effect::MorePoisonCounters { .. }
            | Effect::Custom(_) => {
                effect.recipient() == Recipient::Player(PlayerSpec::Opponent)
                    && !reaches_field(effect)
            }
        }
    }

    /// 「ポケモン全員は」のワザの効果を受けないポケモン `shielded` を、守られなくなったら受けるものと分ける。自分だけに
    /// 働く効果でも防いだものは、このあとも受けない（公式 Q&A のトドゼルガと「ミストエネルギー」）。
    fn exempt(&self, state: &GameState, shielded: &[CardIdx]) -> Exempt {
        let derived = state.derived();
        let attacker = self.attacker(state, derived);
        let by_gx_attack = self.uses_gx_attack(state);
        let sheltered = shielded.iter().copied().filter(|&card| {
            let owner = state.find_pokemon(card).map(|at| at.player);
            let values = owner.zip(derived.pokemon(card));
            values.is_some_and(|(owner, values)| {
                values.sheltered_from_attacks(self.owner, owner, by_gx_attack)
                    && !values.guards_itself_from_attacks(self.owner, owner)
                    && !attacker.is_some_and(|attacker| {
                        values.guards_itself_from_attack_of(attacker, self.owner, owner)
                    })
            })
        });
        let id = |card| state.pokemon_id(card);
        Exempt {
            sheltered: sheltered.filter_map(id).collect(),
            all: shielded.iter().copied().filter_map(id).collect(),
            by_gx_attack,
        }
    }

    /// `effect` を受けるポケモンのうち、ワザか特性の効果、相手が手札から出したトレーナーズの効果、スタジアムの効果を
    /// 受けないもの（いちばん上のカード）。防ぐ効果は、効果を受ける瞬間に、受ける側について判定する
    /// （docs/design-effects.md 4 章、上級ガイド p.34〜36、65〜66）。プレイヤーが受ける効果は
    /// 防げない（p.37）。ワザのダメージはダメージ計算の手順 6 で判定するので、ここでは扱わない。
    fn shielded(&self, state: &GameState, effect: &Effect) -> Vec<CardIdx> {
        // きぜつしたポケモンのサイドの枚数は、ポケモンが受ける効果ではない。
        if matches!(effect, Effect::Damage(_) | Effect::ChangePrizes { .. }) {
            return Vec::new();
        }
        let guard = match self.origin {
            Origin::Attack(_) => Guard::Attack,
            Origin::Trainer(card) => match trainer_kind(state, card) {
                Some(kind @ (TrainerKind::Item | TrainerKind::Supporter)) => Guard::Trainer(kind),
                Some(TrainerKind::Stadium) => Guard::Stadium,
                Some(TrainerKind::Tool) | None => return Vec::new(),
            },
            Origin::Ability(_) => Guard::Ability,
            Origin::Tool(_) | Origin::Energy(_) => return Vec::new(),
        };
        let mut receivers: Vec<CardIdx> = match effect.recipient() {
            // 「ポケモン全員は」のワザの効果は、受けるときに場にいるポケモンも防げる（公式 Q&A のトドゼルガと
            // 「ミストエネルギー」）。
            Recipient::Player(player)
                if matches!(guard, Guard::Attack) && reaches_field(effect) =>
            {
                self.target_cards(state, Target::Field(player))
            }
            // トレーナーズの効果は、使ったときに受けるポケモンだけが防げる。あとからバトル場に出たか進化した
            // ポケモンは防げない（公式 Q&A のキャンセルコロンとキバゴ、オカルトマニアとカエンジシ）。
            Recipient::Player(player) if matches!(guard, Guard::Trainer(_)) => {
                receivers_now(state, self.player(player), effect)
            }
            Recipient::Nobody | Recipient::Player(_) => return Vec::new(),
            Recipient::Pokemon(target) => self.target_cards(state, target),
            Recipient::HoldersOf(var) => self
                .scope(state)
                .cards_to_move(var)
                .into_iter()
                .filter_map(|card| holder(state, card))
                .collect(),
        };
        // つけ替えるエネルギーやどうぐがついているポケモンも、それを失う効果を受ける。
        if let Effect::AttachEnergy { cards, .. }
        | Effect::AttachEnergyToEach { cards, .. }
        | Effect::AttachTool { cards, .. } = effect
        {
            let attached = self.vars.cards(*cards).iter();
            receivers.extend(attached.filter_map(|&card| holder(state, card)));
        }
        if receivers.is_empty() {
            return receivers;
        }
        let derived = state.derived();
        let attacker = self.attacker(state, derived);
        receivers
            .into_iter()
            // リスナーをかけられたポケモンは、その効果をもう受けているので、あとから防げない（p.36）。スタジアムの、
            // 出来事に合わせて働く効果は、そのときに受けるので防げる（公式 Q&A のルナトーンと危ない廃墟）。
            .filter(|&card| {
                let already = self.listened && !matches!(guard, Guard::Stadium);
                !(already && state.pokemon_id(card) == self.pokemon)
            })
            .filter(|&card| {
                let owner = state.find_pokemon(card).map(|at| at.player);
                let values = derived.pokemon(card);
                owner
                    .zip(values)
                    .is_some_and(|(owner, values)| match guard {
                        Guard::Attack => {
                            values.blocks_attack_effects(self.owner, owner)
                                || attacker.is_some_and(|attacker| {
                                    values.blocks_attack_effects_from(attacker, self.owner, owner)
                                })
                        }
                        Guard::Ability => values.blocks_ability_effects(self.owner, owner),
                        Guard::Stadium => values.blocks_stadium_effects(),
                        Guard::Trainer(kind) => {
                            values.blocks_trainer_effects(kind, self.owner, owner)
                        }
                    })
            })
            .collect()
    }

    /// ワザか特性の効果のダメカンが、場の `card` のポケモンにのらないか。
    fn counters_blocked(&self, state: &GameState, card: CardIdx) -> bool {
        let by_attack = match self.origin {
            Origin::Attack(_) => true,
            Origin::Ability(_) => false,
            Origin::Trainer(_) | Origin::Tool(_) | Origin::Energy(_) => return false,
        };
        let of_opponent = state
            .find_pokemon(card)
            .is_some_and(|at| at.player != self.owner);
        let derived = state.derived();
        let Some(values) = derived.pokemon(card).filter(|_| of_opponent) else {
            return false;
        };
        values.blocks_opponents_counters()
            || by_attack
                && self
                    .attacker(state, derived)
                    .is_some_and(|attacker| values.blocks_counters_from(attacker))
    }

    /// 効果を使った場のポケモンの、種類の判定に使う値。効果で場を離れていれば、種類は分からない。
    fn attacker<'a>(
        &self,
        state: &'a GameState,
        derived: &'a Derived,
    ) -> Option<AttackerTraits<'a>> {
        let pokemon = field_pokemon(state, self.pokemon?)?;
        let energy = self.attacker_energy();
        let traits = damage::attacker_traits(state, derived, pokemon.card(), energy)?;
        Some(AttackerTraits {
            uses_gx_attack: self.uses_gx_attack(state),
            ..traits
        })
    }

    /// 宣言したワザか、その効果で使っているワザに、GX ワザがあるか。
    fn uses_gx_attack(&self, state: &GameState) -> bool {
        let mut used = self.using.iter().flat_map(|using| &using.used);
        used.any(|&attack| attack_def(state, attack).is_some_and(|def| def.gx_attack))
    }

    /// 宣言したワザの効果で、GX ワザを使ったか。
    pub(crate) fn borrows_gx_attack(&self, state: &GameState) -> bool {
        let used = self.using.as_ref().map(|using| using.used.len());
        used.is_some_and(|used| used > 1) && self.uses_gx_attack(state)
    }

    /// `card` が、手札からカードを出せないプレイヤーの手札にあるか。
    fn stuck_in_hand(&self, state: &GameState, card: CardIdx) -> bool {
        let owner = state.card(card).map(CardInstance::owner);
        owner.is_some_and(|owner| {
            state.derived().cannot_play_from_hand(owner)
                && state.zones(owner).contains(Zone::Hand, card)
        })
    }

    /// 相手のこの効果で、`player` の山札がトラッシュされないか。`player` が自分で選んだときは
    /// トラッシュする（公式 Q&A のベロベルト「ベロリンチョイス」）。
    fn keeps_deck(&self, state: &GameState, player: PlayerId) -> bool {
        let covered = match self.origin {
            Origin::Attack(_) | Origin::Ability(_) | Origin::Tool(_) => true,
            Origin::Trainer(card) => trainer_kind(state, card) != Some(TrainerKind::Stadium),
            Origin::Energy(_) => false,
        };
        covered
            && player != self.owner
            && self.opponents_option.is_none()
            && state.derived().keeps_deck(player)
    }

    /// `store` に入れる `player` の山札のカードを、続けてトラッシュする効果で、それが防がれるか。防がれるなら、
    /// 山札を見ることも切ることもしない（公式 Q&A のビーダルと、ミルホッグ「しなさだめ」、野盗三姉妹、
    /// アローラ ベトベトン）。
    fn keeps_deck_unseen(&mut self, state: &GameState, player: PlayerId, store: Var) -> bool {
        if !self.keeps_deck(state, player) {
            return false;
        }
        let scope = self.scope(state);
        let eval = |expr: &Expr| scope.eval(expr);
        let mut tracer = Tracer::new(store, false, &eval);
        trace_tasks(&mut tracer, &self.tasks);
        let uses = tracer.finish();
        let discards = uses.iter().any(|used| used.purpose() == Purpose::Discard);
        if discards {
            let cards = u16::try_from(state.zones(player).deck().len()).unwrap_or(u16::MAX);
            self.kept_deck = Some(KeptDeck { player, cards });
        }
        discards
    }

    /// この効果で、使ったプレイヤーが、`player` のトラッシュのカードを手札に加えられないか。
    fn keeps_discard(&self, state: &GameState, player: PlayerId) -> bool {
        let covered = match self.origin {
            Origin::Ability(_) | Origin::Trainer(_) | Origin::Tool(_) => true,
            Origin::Attack(_) | Origin::Energy(_) => false,
        };
        covered && player == self.owner && state.derived().cannot_take_from_discard(player)
    }

    /// この効果で、使ったプレイヤーが、`player` のトラッシュの `card` を山札にもどせないか。
    fn keeps_trainer(&self, state: &GameState, player: PlayerId, card: CardIdx) -> bool {
        let Origin::Trainer(used) = self.origin else {
            return false;
        };
        let covered = matches!(
            trainer_kind(state, used),
            Some(TrainerKind::Item | TrainerKind::Supporter)
        );
        covered
            && player == self.owner
            && trainer_kind(state, card).is_some()
            && state.derived().keeps_trainers_in_discard(player)
    }

    /// 場の `card` が、この効果を受けないポケモン `shielded` についているなどで、`to` に動かないか。
    /// `to` が `None` なら、ポケモンにつけ替える。
    fn stays(
        &self,
        state: &GameState,
        card: CardIdx,
        to: Option<Destination>,
        shielded: &[CardIdx],
    ) -> bool {
        holder(state, card).is_some_and(|holder| {
            shielded.contains(&holder)
                || to.is_some_and(|to| self.keeps_energy(state, holder, card, to))
        }) || self.out_of_reach(card)
    }

    /// 相手のこの効果で、`holder` に付いているエネルギー `card` が、`to` に動かないか。
    fn keeps_energy(
        &self,
        state: &GameState,
        holder: CardIdx,
        card: CardIdx,
        to: Destination,
    ) -> bool {
        let returning = match to {
            Destination::Discard => false,
            Destination::Hand | Destination::DeckTop | Destination::DeckBottom => true,
            Destination::LostZone | Destination::Bench => return false,
        };
        let derived = state.derived();
        let Some(values) = derived.pokemon(holder) else {
            return false;
        };
        let is_basic = || {
            let kind = state
                .card(card)
                .and_then(|card| state.catalog().kind_attached(card.id()));
            match kind {
                Some(CardKind::BasicEnergy { .. }) => Some(true),
                Some(CardKind::SpecialEnergy) => Some(false),
                Some(CardKind::Pokemon { .. } | CardKind::Trainer(_)) | None => None,
            }
        };
        let of_opponent = || {
            let Origin::Trainer(used) = self.origin else {
                return false;
            };
            let covered = matches!(
                trainer_kind(state, used),
                Some(TrainerKind::Item | TrainerKind::Supporter)
            );
            covered
                && state
                    .card(card)
                    .is_some_and(|card| card.owner() != self.owner)
        };
        if is_basic().is_some_and(|basic| values.keeps_energy(basic, returning)) && of_opponent() {
            return true;
        }
        let by_effect = || match self.origin {
            Origin::Attack(_) | Origin::Ability(_) => true,
            Origin::Trainer(used) => trainer_kind(state, used).is_some(),
            Origin::Tool(_) | Origin::Energy(_) => false,
        };
        let is_opponents = || {
            let card = state.card(card);
            card.is_some_and(|card| card.owner() != self.owner)
        };
        !returning
            && values.keeps_basic_energies()
            && is_basic() == Some(true)
            && by_effect()
            && is_opponents()
    }

    /// 効果を使ったプレイヤーの手札か山札かトラッシュの `card` を、そのプレイヤーの場の `target` にのせて進化させる。
    /// 進化させたら `true`。手札からなら、「進化させたとき」の特性を使える（上級ガイド p.53）。
    fn evolve(
        &self,
        state: &mut GameState,
        card: CardIdx,
        target: CardIdx,
    ) -> Result<bool, InternalError> {
        let owner = self.owner;
        let from = [Zone::Hand, Zone::Deck, Zone::Discard]
            .into_iter()
            .find(|&zone| state.zones(owner).contains(zone, card));
        let own = state
            .find_pokemon(target)
            .is_some_and(|at| at.player == owner);
        let id = |card| state.card(card).map(|instance| instance.id());
        let evolves = match (id(card), id(target)) {
            (Some(evolution), Some(base)) => {
                state.catalog().can_evolve_from(evolution, base)
                    || can_skip_stage1(state, card, target)
            }
            (None, _) | (_, None) => false,
        };
        let allowed =
            !enters_only_by_replacing(state, card) && may_leave_hand_to_evolve(state, card, target);
        let Some(from) = from.filter(|_| own && evolves && allowed) else {
            return Ok(false);
        };
        state.evolve(card, Location::new(owner, from), target)?;
        state.apply_rules_on_evolving(card)?;
        if from == Zone::Hand {
            trigger::evolved_from_hand(state, card, owner);
        }
        Ok(true)
    }

    /// 効果を受けないポケモンにのせようとした進化カード `card` をトラッシュする（公式 Q&A のアリアドス
    /// 「トラップスレッド」とやみのいし、レッド&グリーン）。互換モードでは、C++ 版と同じく、元の場所に残す。
    fn discard_evolution(&mut self, state: &mut GameState, card: CardIdx) -> Result<(), ZoneError> {
        if state.config().rules == RuleSet::CabtCompatible {
            return Ok(());
        }
        let among = self.range_of(&[card]);
        let sight = Sight {
            watchers: Watchers::NOBODY,
            among: among.as_deref(),
        };
        if move_card(state, card, Destination::Discard, false, sight, None)? {
            self.moved(card);
            self.mark_change();
        }
        Ok(())
    }

    /// ワザのダメージを、`spec` の対象に同時に与える。ワザを使ったポケモンが、このワザの効果で場を離れていても与える。
    /// `coins` は、もう投げた、受けるポケモンのコイン。コインの結果を待つなら、続きを積んで `false` を返す。
    fn damage(
        &mut self,
        state: &mut GameState,
        spec: DamageSpec,
        mut coins: Vec<DamageCoin>,
    ) -> Result<bool, InternalError> {
        let Origin::Attack(card) = self.origin else {
            return Ok(true);
        };
        let on_field = self
            .pokemon
            .and_then(|id| field_pokemon(state, id))
            .map(FieldPokemon::card);
        let base = self.scope(state).eval(&spec.base);
        let targets = self.target_cards(state, spec.target);
        let derived = Arc::clone(state.derived());
        // 同時に受けるので、すべて計算してからのせる。
        let types = match on_field {
            Some(_) => None,
            None => damage::printed_types(state, card),
        };
        let types = types.as_deref();
        let Some(attacker) = self.attacking(state, &derived, on_field, types)? else {
            return Ok(true);
        };
        let mut results = Vec::with_capacity(targets.len());
        let mut reached = Vec::with_capacity(targets.len());
        for &target in &targets {
            let result = damage::attack_damage(state, &derived, &attacker, target, base, 0, &spec)?;
            let used_up = if result.reaches_defender {
                damage::used_up_tools(state, &derived, &attacker, target)
            } else {
                Vec::new()
            };
            let ignored = damage::ignores_effects_of(state, &attacker, target, &spec);
            results.push(result);
            reached.push((ignored, used_up));
        }
        let mut amounts = Vec::with_capacity(targets.len());
        let mut tools = Vec::new();
        for ((&target, result), (ignored, used_up)) in targets.iter().zip(&mut results).zip(reached)
        {
            if result.received && !ignored {
                let sources = derived
                    .pokemon(target)
                    .map(PokemonDerived::avoid_damage_coins);
                match self.flip_for_damage(state, target, false, sources, &mut coins) {
                    Some(true) => *result = DamageResult::default(),
                    Some(false) => {
                        let Some(less) = self.flip_for_less(state, &derived, target, &mut coins)
                        else {
                            self.tasks.push(Task::Damage { spec, coins });
                            return Ok(false);
                        };
                        let attacker = self.attacking(state, &derived, on_field, types)?;
                        if let Some(attacker) = attacker.filter(|_| less > 0) {
                            *result = damage::attack_damage(
                                state, &derived, &attacker, target, base, less, &spec,
                            )?;
                        }
                    }
                    None => {
                        self.tasks.push(Task::Damage { spec, coins });
                        return Ok(false);
                    }
                }
            }
            // コインでダメージを受けないなら、トラッシュしない（公式の記述なし）。
            if result.reaches_defender {
                tools.extend(used_up.into_iter().map(|tool| (target, tool)));
            }
            // 「きぜつせず、残り HP が 10 で残る」は、ダメカンをのせるときに判定する（docs/design-effects.md 5 章）。
            let mut amount =
                knockout::attack_damage_counters(state, &derived, target, result.amount)?;
            if knockout::is_lethal(state, &derived, target, amount) {
                let sources = derived.pokemon(target).map(PokemonDerived::survive_coins);
                match self.flip_for_damage(state, target, true, sources, &mut coins) {
                    Some(true) => {
                        amount = knockout::counters_to_survive(state, &derived, target, amount);
                    }
                    Some(false) => {}
                    None => {
                        self.tasks.push(Task::Damage { spec, coins });
                        return Ok(false);
                    }
                }
            }
            let by_opponent = state
                .find_pokemon(target)
                .is_some_and(|at| at.player != self.owner);
            if by_opponent && knockout::is_lethal(state, &derived, target, amount) {
                let survival = knockout::survival_tool(state, &derived, target)
                    .filter(|_| !self.negates_tools_next(state, &derived, target));
                if survival.is_some() {
                    amount = knockout::counters_to_survive(state, &derived, target, amount);
                }
                tools.extend(survival.map(|tool| (target, tool)));
            }
            let survived = amount != result.amount
                && knockout::is_lethal(state, &derived, target, result.amount)
                && !knockout::is_lethal(state, &derived, target, amount);
            amounts.push((amount, survived));
        }
        // 「ダメージを受けたとき」は段階 6 で照合する（docs/design-effects.md 6.2）。
        let events = targets
            .iter()
            .zip(&results)
            .filter_map(|(&target, result)| {
                let by_opponent = |at: &Location| at.player != self.owner;
                let at = state.find_pokemon(target).filter(by_opponent);
                Some(TriggerEvent::Damaged {
                    pokemon: state.pokemon_id(target)?,
                    received: result.received,
                    in_active_by_opponent: at.is_some_and(|at| at.zone == Zone::Active),
                    by_opponent: at.is_some(),
                    counters: result.amount,
                    heard_by: None,
                })
            });
        let events = events.collect();
        trigger::push_damage(state, events);
        for ((target, result), (amount, survived)) in targets.into_iter().zip(results).zip(amounts)
        {
            let max_hp = derived.pokemon(target).and_then(PokemonDerived::max_hp);
            let knocked_out = |state: &GameState| {
                state.pokemon_id(target).is_some_and(|id| {
                    field_pokemon(state, id)
                        .zip(max_hp)
                        .is_some_and(|(on_field, hp)| on_field.damage_counters().knocks_out(hp))
                })
            };
            let alive_before = !knocked_out(state);
            let at_full_hp = state
                .pokemon_id(target)
                .and_then(|id| field_pokemon(state, id))
                .is_some_and(|pokemon| pokemon.damage_counters().0 == 0);
            state.place_damage_counters(target, amount, on_field)?;
            if survived {
                let using = self.using.get_or_insert_default();
                using.survivors.extend(Survivor::new(state, target));
            }
            // 残り HP より多くても、計算したダメージの全部を与えたとする。
            let to_opponents_active = state
                .find_pokemon(target)
                .is_some_and(|at| at.zone == Zone::Active && at.player != self.owner);
            if to_opponents_active {
                let damage = u32::from(result.amount.0).saturating_mul(10);
                self.damage_dealt = self.damage_dealt.saturating_add(damage);
            }
            if let Some(pokemon) = state.pokemon_id(target) {
                // ダメージをのせて初めて残り HP がなくなったときだけ、ワザのダメージによるきぜつ。
                // 前後の効果でのせたダメカンによるきぜつは含めない。
                let lethal = alive_before && knocked_out(state);
                let by_opponent = state
                    .find_pokemon(target)
                    .is_some_and(|at| at.player != self.owner);
                if result.received && by_opponent {
                    let turn = state.turn();
                    let history = state.history_mut();
                    let in_active = to_opponents_active;
                    history.record_attack_damage(turn, pokemon, result.amount, in_active);
                }
                let mut known = self.knocked_out_by_damage.iter();
                if result.received && lethal && !known.any(|&(known, _)| known == pokemon) {
                    let attack = AttackKnockOut {
                        at_full_hp,
                        ..self.attack_knock_out(state, &derived, on_field, target)
                    };
                    self.knocked_out_by_damage.push((pokemon, attack));
                }
            }
            if result.received {
                self.mark_performed();
            }
        }
        for (pokemon, tool) in tools {
            state.discard_tool(pokemon, tool)?;
        }
        Ok(true)
    }

    /// このあとのワザの効果で、`target` のどうぐの効果がなくなるか。きぜつするかを決めるときには、もう働いていない
    /// （公式 Q&A のダーテング「よこしまなかぜ」ときあいのタスキ）。
    fn negates_tools_next(&self, state: &GameState, derived: &Derived, target: CardIdx) -> bool {
        fn negates(effect: &Effect) -> bool {
            if let Effect::Seq(effects) = effect {
                return effects.iter().any(negates);
            }
            matches!(
                effect,
                Effect::ApplyContinuousToPlayer {
                    effect: ContinuousEffect::NegateTools,
                    ..
                }
            )
        }
        // ほかのワザの効果で使うワザの効果は、このフレームに積んである。
        let mut next = self.tasks.iter();
        let queued = next.any(|task| matches!(task, Task::Run(effect) if negates(effect)));
        let written = || {
            let def = self.attack().and_then(|attack| attack_def(state, attack));
            def.is_some_and(|def| def.effects.as_ref().is_some_and(negates))
        };
        let owner = self.owner.opponent();
        (queued || written())
            && !(derived.pokemon(target))
                .is_some_and(|values| values.blocks_attack_effects(self.owner, owner))
    }

    /// 使ったポケモンが受けている効果で変わる、今のワザで自分が投げるコインの回数。
    fn coins_of_attack(&self, state: &GameState) -> Option<u32> {
        let attack = self.attack()?;
        let user = field_pokemon(state, self.pokemon?)?.card();
        let values = state.derived().pokemon(user)?;
        let count = values.coins_of_attack(state.catalog(), attack)?;
        Some(count.into())
    }

    /// 今のワザでダメージを与えるポケモン。場の `on_field` か、場を離れていれば、カードのタイプ `types` を持つ
    /// ワザのカード。
    fn attacking<'a>(
        &self,
        state: &'a GameState,
        derived: &'a Derived,
        on_field: Option<CardIdx>,
        types: Option<&'a [EnergyType]>,
    ) -> Result<Option<Attacking<'a>>, InternalError> {
        let attacker = if let Some(attacker) = on_field {
            Some(Attacking::new(state, derived, attacker)?)
        } else {
            let (card, energy) = (self.origin.card(), self.attacker_energy());
            types.and_then(|types| Attacking::departed(state, card, types, energy))
        };
        let start = self.using.as_ref().and_then(|using| using.hp_at_start);
        Ok(attacker.map(|attacker| {
            let attacker = attacker.using_gx_attack(self.uses_gx_attack(state));
            attacker.starting_at(start)
        }))
    }

    /// ワザのダメージを受ける `target` の持ち主が、効果 `sources` ごとに 1 回、オモテが出るまでコインを投げる。
    /// オモテが出たか、投げる効果が無くなったかを返す。`coins` にもう結果があれば、それを使う。結果を待つなら
    /// `None`。
    fn flip_for_damage(
        &mut self,
        state: &mut GameState,
        target: CardIdx,
        survive: bool,
        sources: Option<&[Source]>,
        coins: &mut Vec<DamageCoin>,
    ) -> Option<bool> {
        let sources = sources.unwrap_or_default();
        let Some(pokemon) = state.pokemon_id(target) else {
            return Some(false);
        };
        let flipped: Vec<bool> = coins
            .iter()
            .filter(|coin| coin.pokemon == pokemon && coin.survive == survive && !coin.less)
            .map(|coin| coin.heads)
            .collect();
        if flipped.contains(&true) {
            return Some(true);
        }
        for &source in sources.iter().skip(flipped.len()) {
            let heads = self.flip_coin_for(state, target, source)?;
            coins.push(DamageCoin {
                pokemon,
                survive,
                less: false,
                heads,
            });
            if heads {
                return Some(true);
            }
        }
        Some(false)
    }

    /// 「オモテなら、受けるダメージは〜される」のコインを、効果ごとに 1 回投げ、減らす大きさの合計を返す。`coins` に
    /// もう結果があれば、それを使う。結果を待つなら `None`。
    fn flip_for_less(
        &mut self,
        state: &mut GameState,
        derived: &Derived,
        target: CardIdx,
        coins: &mut Vec<DamageCoin>,
    ) -> Option<i32> {
        let sources = derived
            .pokemon(target)
            .map(PokemonDerived::less_damage_coins);
        let sources = sources.unwrap_or_default();
        if sources.is_empty() {
            return Some(0);
        }
        let pokemon = state.pokemon_id(target)?;
        let mut total = 0_i32;
        for (at, &(source, less)) in sources.iter().enumerate() {
            let mut flipped = coins.iter().filter(|c| c.pokemon == pokemon && c.less);
            let heads = if let Some(coin) = flipped.nth(at) {
                coin.heads
            } else {
                let heads = self.flip_coin_for(state, target, source)?;
                coins.push(DamageCoin {
                    pokemon,
                    survive: false,
                    less: true,
                    heads,
                });
                heads
            };
            if heads {
                total = total.saturating_add(less.into());
            }
        }
        Some(total)
    }

    /// `target` の持ち主が、効果 `source` のコインを 1 回投げ、オモテかを返す。結果を待つなら `None`。
    fn flip_coin_for(
        &mut self,
        state: &mut GameState,
        target: CardIdx,
        source: Source,
    ) -> Option<bool> {
        let owner = state.card(target)?.owner();
        let face = state.flip_effect_coin(owner)?;
        self.mark_change();
        if let Some(source) = state.card_view(source.card()) {
            state.emit(Event::EffectCoinFlipped { source, face });
        }
        Some(face == CoinFace::Heads)
    }

    /// `attacker` のワザのダメージで、場の `target` がきぜつするときの記録。`attacker` は、場を離れていれば
    /// `None`。`derived` は、ダメカンをのせる前の派生値。
    fn attack_knock_out(
        &self,
        state: &GameState,
        derived: &Derived,
        attacker: Option<CardIdx>,
        target: CardIdx,
    ) -> AttackKnockOut {
        let at = state.find_pokemon(target);
        let in_active = at.is_some_and(|at| at.zone == Zone::Active);
        let stage = state
            .card(target)
            .and_then(|card| state.catalog().stage(card.id()));
        let tags = damage::pokemon_tags(state, derived, target);
        // 多くとるのは、相手のポケモンがきぜつしたときだけ。
        let attacking = attacker
            .and_then(|attacker| derived.pokemon(attacker))
            .filter(|_| at.is_some_and(|at| at.player != self.owner));
        let more_prizes = attacking.map_or(0, |attacker| {
            attacker.more_prizes(stage, in_active.then_some(tags))
        });
        let more_if_still_active = attacking
            .filter(|_| in_active)
            .map_or(0, PokemonDerived::more_prizes_if_still_active);
        AttackKnockOut {
            user: self.owner,
            in_active,
            more_prizes,
            more_if_still_active,
            user_card: state
                .card(attacker.unwrap_or(self.origin.card()))
                .map(CardInstance::id),
            at_full_hp: false,
            lost_by: attacker
                .filter(|_| attacking.is_some_and(PokemonDerived::knocks_out_to_lost_zone)),
        }
    }

    /// 変数 `card` のポケモンの名前。
    fn name_of(&self, state: &GameState, card: Var) -> Option<CardName> {
        let card = state.card(*self.vars.cards(card).first()?)?;
        Some(state.catalog().named_pokemon(card.id())?.name)
    }

    /// `chooser` が選んだ `option` を行う。
    fn run_option(&mut self, chooser: PlayerId, option: Effect) {
        if chooser != self.owner && self.opponents_option.is_none() {
            self.opponents_option = u16::try_from(self.tasks.len()).ok();
        }
        self.tasks.push(Task::Run(option));
    }

    /// 選択を待つ。
    fn ask(&mut self, chooser: PlayerSpec, kind: AskKind) {
        let natural = self.player(chooser);
        // ジャンケンの手は、代わりに選べない（公式 Q&A のハンドコントロールとダンペイ）。
        let own = matches!(kind, AskKind::HandSign { .. });
        let chooser = self.decider.filter(|_| !own).unwrap_or(natural);
        self.tasks.push(Task::Ask(Ask {
            chooser,
            for_user: chooser != natural,
            kind,
        }));
    }

    fn player(&self, spec: PlayerSpec) -> PlayerId {
        match spec {
            PlayerSpec::You => self.owner,
            PlayerSpec::Opponent => self.owner.opponent(),
        }
    }

    /// 対象の場のポケモンのいちばん上のカード。
    fn target_cards(&self, state: &GameState, target: Target) -> Vec<CardIdx> {
        self.scope(state)
            .targets(target)
            .into_iter()
            .map(|pokemon| pokemon.card())
            .collect()
    }

    /// `player` が効果のコインを 1 回投げ、結果を出来事に出す。結果を待つなら `None`。
    fn flip_coin(&mut self, state: &mut GameState, player: PlayerSpec) -> Option<CoinFace> {
        let face = state.flip_effect_coin(self.player(player))?;
        self.mark_change();
        if let Some(source) = state.card_view(self.origin.card()) {
            state.emit(Event::EffectCoinFlipped { source, face });
        }
        Some(face)
    }

    /// コインを投げる命令 `flip` を始める。
    fn start_flip(&mut self, state: &GameState, flip: FlipOrder) {
        let task = match flip {
            FlipOrder::Coins {
                player,
                flips,
                store,
            } => Task::Flip {
                player,
                left: match flips {
                    Flips::Times(times) => Some(self.scope(state).eval(&times)),
                    Flips::UntilTails => None,
                },
                heads: 0,
                tails: 0,
                store,
            },
            FlipOrder::ForEach { pokemon, heads } => Task::FlipForEach {
                waiting: self.vars.pokemon(pokemon).iter().rev().copied().collect(),
                landed: Vec::new(),
                store: heads,
            },
        };
        self.tasks.push(task);
    }

    /// これから行うコインを投げる命令 `flip` を投げなおす効果があれば、投げ終えたあとに聞く。
    fn may_reflip(&mut self, state: &GameState, flip: &FlipOrder) {
        let none = match flip {
            FlipOrder::Coins { flips, .. } => *flips == Flips::Times(Expr::Const(0)),
            FlipOrder::ForEach { pokemon, .. } => self.vars.pokemon(*pokemon).is_empty(),
        };
        if none {
            return;
        }
        if let Some(reflip) = self.reflip_source(state, flip.is_own()) {
            self.remember_first_coins(flip);
            self.tasks.push(Task::Reflip {
                flip: flip.clone(),
                source: reflip.source,
                agreed: false,
            });
        }
    }

    /// 今のワザの最初のコインなら、投げる命令 `flip` の直前を覚える。
    fn remember_first_coins(&mut self, flip: &FlipOrder) {
        let restorable = self.vars.is_empty()
            && self.looked.is_none()
            && self.kept_deck.is_none()
            && self.chosen_together.is_none()
            && self.opponents_option.is_none();
        if !restorable || self.may_restart() {
            return;
        }
        if let Some(using) = &mut self.using {
            using.first_coins = Some(Box::new(FirstCoins {
                flip: flip.clone(),
                tasks: self.tasks.clone(),
                used: using.used.len(),
                energy: using.energy,
                counts: [0, 0],
                own_tails: 0,
            }));
        }
    }

    /// 続けてコインを投げ、そのあとで投げなおすかを聞くか。
    fn asks_after_next_flip(&self, state: &GameState) -> bool {
        let Some(Task::Run(Effect::FlipCoins { player, flips, .. })) = self.tasks.last() else {
            return false;
        };
        let flips = match flips {
            Flips::Times(Expr::Const(times)) => *times > 0,
            Flips::Times(_) => false,
            Flips::UntilTails => true,
        };
        flips
            && self.may_restart()
            && !self.shields_opponent(state)
            && self
                .reflip_source(state, *player == PlayerSpec::You)
                .is_some()
    }

    /// 今のワザの効果の、自分（`own`）か相手が投げるコインを投げなおさせる、この番にまだ使える効果。ワザを使っている
    /// ポケモン（公式 Q&A のヤドキング「ひらめきチャレンジ」）とプレイヤーが受けている効果だけを見る。2 つ以上あれば、
    /// ほかの効果を使えなくすることの少ないもの。
    fn reflip_source(&self, state: &GameState, own: bool) -> Option<CoinReflip> {
        self.using.as_ref().filter(|using| !using.reflipped)?;
        let turn = state.turn().filter(|turn| turn.player() == self.owner)?;
        let pokemon = field_pokemon(state, self.pokemon?)?;
        let values = state.derived().pokemon(pokemon.card())?;
        let of_player = state.derived().coin_reflips(self.owner);
        let reflips = values.coin_reflips().iter().chain(of_player).copied();
        let happenings = state.history().all_happenings(turn);
        let usable = |reflip: &CoinReflip| {
            !happenings.clone().any(|happening| match happening {
                Happening::CoinsReflipped(used) => match reflip.limit {
                    ReflipLimit::EachCard => used == reflip.source,
                    ReflipLimit::EachName => (state.card(reflip.source))
                        .is_some_and(|card| same_name(state, used, card.id())),
                    ReflipLimit::OnceInAll => true,
                },
                Happening::NoMoreReflips => true,
                Happening::MovedFromBench
                | Happening::Retreated
                | Happening::Healed
                | Happening::ToolAttachedFromHand
                | Happening::AttackCoinTails => false,
            })
        };
        reflips
            .filter(|reflip| (own || reflip.any_player) && usable(reflip))
            .min_by_key(|reflip| reflip.limit)
    }

    /// [`Task::Reflip`] を行う。
    fn reflip(
        &mut self,
        state: &mut GameState,
        flip: FlipOrder,
        source: CardIdx,
        agreed: bool,
    ) -> Result<(), InternalError> {
        if !agreed {
            let [heads, tails] = self.coins_of(&flip);
            let together = self.asks_after_next_flip(state);
            let first = self.using.as_mut().and_then(|u| u.first_coins.as_mut());
            let [before_heads, before_tails] = first.as_ref().map_or([0, 0], |first| first.counts);
            let coins = [
                before_heads.saturating_add(heads),
                before_tails.saturating_add(tails),
            ];
            // 続けて投げるコインは、合わせて投げなおす（公式 Q&A のヤミラミ「みわくのひとみ」とイリマ）。
            if together && let Some(first) = first {
                first.counts = coins;
                if flip.is_own() {
                    first.own_tails = first.own_tails.saturating_add(tails);
                }
                return Ok(());
            }
            let kind = AskKind::Reflip {
                flip,
                source,
                coins,
            };
            self.ask(PlayerSpec::You, kind);
            return Ok(());
        }
        if let Some(pokemon) = self.pokemon {
            let turn = state.turn();
            let once = field_pokemon(state, pokemon)
                .and_then(|user| state.derived().pokemon(user.card()))
                .is_some_and(|values| {
                    let mut reflips = values.coin_reflips().iter();
                    reflips.any(|r| r.source == source && r.limit == ReflipLimit::OnceInAll)
                });
            let history = state.history_mut();
            history.record(turn, pokemon, Happening::CoinsReflipped(source));
            if once {
                history.record(turn, pokemon, Happening::NoMoreReflips);
            }
        }
        let mut flip = flip;
        if let Some(using) = &mut self.using {
            using.reflipped = true;
            if let Some(first) = using.first_coins.take() {
                let undone = using.used.split_off(first.used.min(using.used.len()));
                restore_gx_attack(state, self.owner, self.pokemon, &using.used, &undone);
                let passed = first.used.saturating_sub(1);
                using.restart = using.passed.get(passed).copied();
                using.passed.truncate(passed);
                using.flipped_early = false;
                using.before_change = using.used.len();
                using.next = None;
                using.energy = first.energy;
                using.lost.clear();
                self.tasks = first.tasks;
                self.vars = Vars::default();
                self.watchers.clear();
                self.looked = None;
                self.kept_deck = None;
                self.chosen_together = None;
                self.opponents_option = None;
                flip = first.flip;
            }
        }
        self.start_flip(state, flip);
        Ok(())
    }

    /// コインを投げる命令 `flip` の結果の、オモテとウラの数。
    fn coins_of(&self, flip: &FlipOrder) -> [u32; 2] {
        let count = |pokemon: Var| u32::try_from(self.vars.pokemon(pokemon).len()).unwrap_or(0);
        match *flip {
            FlipOrder::Coins { store, .. } => {
                let (heads, tails) = self.vars.coins(store);
                [heads, tails]
            }
            FlipOrder::ForEach { pokemon, heads } => {
                let landed = count(heads);
                [landed, count(pokemon).saturating_sub(landed)]
            }
        }
    }

    /// [`Task::Flip`] を行う。結果を待つなら、続きを積んで `false` を返す。
    fn flip_coins(
        &mut self,
        state: &mut GameState,
        player: PlayerSpec,
        mut left: Option<u32>,
        [mut heads, mut tails]: [u32; 2],
        store: Var,
    ) -> bool {
        while left != Some(0) {
            let Some(face) = self.flip_coin(state, player) else {
                self.tasks.push(Task::Flip {
                    player,
                    left,
                    heads,
                    tails,
                    store,
                });
                return false;
            };
            match face {
                CoinFace::Heads => heads = heads.saturating_add(1),
                CoinFace::Tails => tails = tails.saturating_add(1),
            }
            left = match left {
                Some(left) => Some(left.saturating_sub(1)),
                None => (face == CoinFace::Tails).then_some(0),
            };
        }
        self.vars.set(store, Value::Coins { heads, tails });
        if player == PlayerSpec::You {
            self.landed(state, tails);
        }
        true
    }

    /// 投げ終えた自分のコイン `tails` 枚がウラだった。投げなおすかを、まだ聞いていなければ、あとで決まる。
    fn landed(&self, state: &mut GameState, tails: u32) {
        if !matches!(self.tasks.last(), Some(Task::Reflip { .. })) {
            self.keep_coins(state, tails);
        }
    }

    /// ワザで投げた自分のコインの結果が決まり、`tails` 枚がウラだった。
    fn keep_coins(&self, state: &mut GameState, tails: u32) {
        if tails == 0 || self.using.is_none() {
            return;
        }
        if let Some(pokemon) = self.pokemon {
            let turn = state.turn();
            let happening = Happening::AttackCoinTails;
            state.history_mut().record(turn, pokemon, happening);
        }
    }

    /// [`Task::FlipForEach`] を行う。結果を待つなら、続きを積んで `false` を返す。
    fn flip_for_each(
        &mut self,
        state: &mut GameState,
        mut waiting: Vec<PokemonId>,
        mut landed: Vec<PokemonId>,
        store: Var,
    ) -> bool {
        while let Some(id) = waiting.pop() {
            if field_pokemon(state, id).is_none() {
                continue;
            }
            match self.flip_coin(state, PlayerSpec::You) {
                Some(CoinFace::Heads) => landed.push(id),
                Some(CoinFace::Tails) => self.landed(state, 1),
                None => {
                    waiting.push(id);
                    self.tasks.push(Task::FlipForEach {
                        waiting,
                        landed,
                        store,
                    });
                    return false;
                }
            }
        }
        self.vars.set(store, Value::Pokemon(landed));
        true
    }

    /// `cards` を山札から動かすとき、動くカードの範囲として両者に分かるもの。`cards` が、見たカードと
    /// ほかのカードの両方を含むことは無い。
    fn range_of(&self, cards: &[CardIdx]) -> Option<Vec<CardIdx>> {
        let looked = &self.looked.as_ref()?.cards;
        cards
            .iter()
            .all(|card| looked.contains(card))
            .then(|| looked.clone())
    }

    /// 見たカードのうち `card` を動かした。山札にもどしても、もとの位置には無い。
    fn moved(&mut self, card: CardIdx) {
        if let Some(looked) = &mut self.looked {
            looked.cards.retain(|&other| other != card);
        }
    }

    /// 選んだエネルギー `card` を、`pokemon` につける。つけたら `true`。手札からトラッシュするコストがあれば、
    /// あとで払ってからつける。
    fn attach_or_pay(
        &mut self,
        state: &mut GameState,
        card: CardIdx,
        pokemon: CardIdx,
        shielded: &[CardIdx],
    ) -> Result<bool, ZoneError> {
        let costs = hand_cost(state, card) > 0;
        if !(costs && in_hand(state, card)) {
            return self.attach_energy(state, card, pokemon, shielded);
        }
        self.tasks.push(Task::AttachAtCost {
            card,
            pokemon,
            refused: shielded.contains(&pokemon),
            paid: false,
        });
        Ok(false)
    }

    /// エネルギーをつける `effect` のカードとつける先の組。つける先がなければ、その組は無い。
    fn attachments(&self, state: &GameState, effect: &Effect) -> Vec<(CardIdx, CardIdx)> {
        if let &Effect::AttachEnergy { cards, to } = effect {
            let to = self.target_cards(state, to).first().copied();
            let cards = self.vars.cards(cards).iter();
            to.map_or_else(Vec::new, |to| cards.map(|&card| (card, to)).collect())
        } else if let &Effect::AttachEnergyToEach { cards, to } = effect {
            let pokemon = self.target_cards(state, Target::Chosen(to));
            let cards = self.vars.cards(cards).iter().copied();
            cards.zip(pokemon).collect()
        } else if let &Effect::AttachThisCard { to } = effect {
            let to = self.target_cards(state, to).first().copied();
            to.map(|to| (self.origin.card(), to)).into_iter().collect()
        } else {
            Vec::new()
        }
    }

    /// `effect` で手札からつけるエネルギーのうち、つける前にコインを投げるもの。投げる順の逆に並ぶ。
    fn needing_coins(&self, state: &GameState, effect: &Effect) -> Vec<CardIdx> {
        if state.derived().energy_coin(self.owner).is_none() {
            return Vec::new();
        }
        let hand = state.zones(self.owner).hand();
        let attachments = self.attachments(state, effect).into_iter().rev();
        let cards = attachments.map(|(card, _)| card);
        cards.filter(|card| hand.contains(card)).collect()
    }

    /// [`Task::FlipToAttach`] を行う。結果を待つなら、続きを積んで `false` を返す。
    fn flip_to_attach(
        &mut self,
        state: &mut GameState,
        mut waiting: Vec<CardIdx>,
        mut failed: Vec<CardIdx>,
        effect: Effect,
    ) -> Result<bool, InternalError> {
        let source = state.derived().energy_coin(self.owner);
        while let Some(card) = waiting.pop() {
            let Some(face) = state.flip_effect_coin(self.owner) else {
                waiting.push(card);
                self.tasks.push(Task::FlipToAttach {
                    waiting,
                    failed,
                    effect,
                });
                return Ok(false);
            };
            self.mark_change();
            if let Some(source) = source.and_then(|source| state.card_view(source.card())) {
                state.emit(Event::EffectCoinFlipped { source, face });
            }
            if face == CoinFace::Tails {
                let hand = Location::new(self.owner, Zone::Hand);
                state.move_card(card, hand, Location::new(self.owner, Zone::Discard))?;
                failed.push(card);
            }
        }
        let shielded = self.shielded(state, &effect);
        self.attach_energies(state, &effect, &shielded, &failed)?;
        Ok(true)
    }

    /// エネルギーをつける `effect` で、`failed` のほかをつける。
    fn attach_energies(
        &mut self,
        state: &mut GameState,
        effect: &Effect,
        shielded: &[CardIdx],
        failed: &[CardIdx],
    ) -> Result<(), InternalError> {
        let attachments = self.attachments(state, effect);
        if matches!(effect, Effect::AttachThisCard { .. }) {
            for (card, to) in attachments {
                if !failed.contains(&card)
                    && !shielded.contains(&to)
                    && attach_this_card(state, card, to)?
                {
                    self.moved(card);
                    self.mark_performed();
                }
            }
            return Ok(());
        }
        let mut attached_all = !attachments.is_empty();
        for (card, pokemon) in attachments {
            if !failed.contains(&card) && self.attach_or_pay(state, card, pokemon, shielded)? {
                self.mark_performed();
            } else {
                attached_all = false;
            }
        }
        // 場につけたカードは、選んだことも両者に分かる。
        if let Effect::AttachEnergy { cards, .. } = *effect
            && attached_all
        {
            self.watchers.insert(cards, Watchers::EVERYONE);
        }
        Ok(())
    }

    /// 選んだエネルギー `card` を、`pokemon` につける。つけたら `true`。
    fn attach_energy(
        &mut self,
        state: &mut GameState,
        card: CardIdx,
        pokemon: CardIdx,
        shielded: &[CardIdx],
    ) -> Result<bool, ZoneError> {
        let from = holder(state, card);
        if from.is_some_and(|from| shielded.contains(&from)) || self.out_of_reach(card) {
            return Ok(false);
        }
        let refused = shielded.contains(&pokemon);
        if refused && let Some(from) = from {
            let moving = from != pokemon;
            if moving {
                state.detach_energy(card, Pile::Discard)?;
                self.mark_change();
            }
            return Ok(moving && state.config().rules == RuleSet::CabtCompatible);
        }
        let among = self.range_of(&[card]);
        let sight = Sight {
            watchers: Watchers::NOBODY,
            among: among.as_deref(),
        };
        let before = locate(state, card);
        let attached = attach_energy(state, card, pokemon, refused, sight)?;
        if attached || locate(state, card) != before {
            self.moved(card);
            self.mark_change();
        }
        Ok(attached)
    }

    /// `cards` のカードを `to` へ動かす。`reveal` なら全員に見せて動かす。
    fn move_cards(
        &mut self,
        state: &mut GameState,
        cards: Var,
        to: Destination,
        reveal: bool,
        shielded: &[CardIdx],
    ) -> Result<(), ZoneError> {
        let watchers = if reveal {
            Watchers::EVERYONE
        } else {
            self.watchers_of(cards)
        };
        let mut moved_all = true;
        let mut moving = self.scope(state).cards_to_move(cards);
        let heard = if to == Destination::Discard {
            trigger::heard_discards(state, &moving, self.owner, self.origin)
        } else {
            Vec::new()
        };
        if to == Destination::Discard && state.catalog().traits_in_game().returned_when_discarded {
            // 同時にトラッシュするスタジアムの効果は、手札にもどるカードにも働く（公式 Q&A の Uターンボードと
            // フラダリラボ）。
            moving.sort_by_key(|&card| {
                matches!(locate(state, card), Some(Place::Pile(from)) if from.zone == Zone::Stadium)
            });
        }
        for card in moving {
            let blocked = self.stays(state, card, Some(to), shielded);
            let among = self.range_of(&[card]);
            let sight = Sight {
                watchers,
                among: among.as_deref(),
            };
            let returns = !blocked && to == Destination::Discard && self.returns(state, card);
            let pile = locate(state, card).and_then(|place| match place {
                Place::Pile(from) => Some(from),
                Place::Pokemon(_) | Place::Attached | Place::Tool(_) => None,
            });
            let from_deck =
                to == Destination::Discard && pile.is_some_and(|from| from.zone == Zone::Deck);
            let discarded_from = pile
                .filter(|_| to == Destination::Discard)
                .map(|from| from.zone);
            let kept = pile.is_some_and(|from| {
                from_deck && self.keeps_deck(state, from.player)
                    || from.zone == Zone::Stadium && self.keeps_stadium(state, card)
                    || from.zone == Zone::Discard
                        && match to {
                            Destination::Hand => self.keeps_discard(state, from.player),
                            Destination::DeckTop | Destination::DeckBottom => {
                                self.keeps_trainer(state, from.player, card)
                            }
                            Destination::Discard | Destination::LostZone | Destination::Bench => {
                                false
                            }
                        }
            });
            let moved =
                !blocked && !kept && move_card(state, card, to, reveal, sight, Some(self.origin))?;
            if let Some(pokemon) = self.pokemon.filter(|_| moved && returns) {
                let energy = card;
                state.push_trigger_event(TriggerEvent::EnergyDiscardedByAttack { energy, pokemon });
            }
            self.moved(card);
            if let Some(from) = discarded_from.filter(|_| moved) {
                trigger::discarded_by_effect(state, card, from, self.owner, self.origin);
            }
            if let Some(&event) = heard.iter().find(|event| moved && event.is_about(card)) {
                state.push_trigger_event(event);
            }
            if moved {
                self.mark_performed();
            } else {
                moved_all = false;
            }
        }
        // 見える所に置いたカードは、選んだことも両者に分かる。
        let seen = match to {
            Destination::Discard | Destination::LostZone | Destination::Bench => true,
            Destination::Hand | Destination::DeckTop | Destination::DeckBottom => reveal,
        };
        if seen && moved_all {
            self.watchers.insert(cards, Watchers::EVERYONE);
        }
        Ok(())
    }

    /// 場のスタジアム `card` が、この効果を受けないか。
    fn keeps_stadium(&self, state: &GameState, card: CardIdx) -> bool {
        let Origin::Trainer(used) = self.origin else {
            return false;
        };
        let kind = trainer_kind(state, used);
        matches!(kind, Some(TrainerKind::Item | TrainerKind::Supporter))
            && !state.derived().stadiums_negated()
            && (state.card(card))
                .is_some_and(|stadium| state.catalog().stadium_ignores_trainers(stadium.id()))
    }

    /// トラッシュしようとしている `card` が、「このカードをつけているポケモンが使うワザの効果で、このカードが
    /// トラッシュされたなら」の効果を持ち、それが働くか。つけているポケモンのタイプと、特殊エネルギーの効果が
    /// なくなっているかは、トラッシュする前に見る。
    fn returns(&self, state: &GameState, card: CardIdx) -> bool {
        // 期限付きのリスナーは、かけた先のポケモンのワザではなく、ワザのあとの出来事もない。
        if self.listened || !matches!(self.origin, Origin::Attack(_)) {
            return false;
        }
        let Some(def) = state
            .card(card)
            .and_then(|card| state.catalog().special_energy(card.id()))
        else {
            return false;
        };
        let mut triggers = def.triggers.iter().filter_map(|trigger| {
            if let TriggerWhen::DiscardedByHoldersAttack(of_type) = trigger.when {
                Some(of_type)
            } else {
                None
            }
        });
        let Some(of_type) = triggers.next() else {
            return false;
        };
        let holder = holder(state, card);
        let is_user = holder.is_some_and(|holder| state.pokemon_id(holder) == self.pokemon);
        let derived = state.derived();
        is_user
            && holder
                .and_then(|holder| derived.pokemon(holder))
                .is_some_and(|values| {
                    !values.special_energy_negated()
                        && of_type.is_none_or(|wanted| values.types().contains(&wanted))
                })
    }

    /// コインを投げる順番を決める。公式では `chooser` が全員を 1 匹ずつ選んで並べる。互換モードでは
    /// C++ 版と同じく選ばせず、場の並び（バトル場、ベンチの順）にする（docs/design.md 7 章
    /// 「メガジガルデex『ムニキスゼロ』」）。
    fn order_for_coins(
        &mut self,
        state: &GameState,
        chooser: PlayerSpec,
        from: PokemonGroup,
        store: Var,
    ) {
        match state.config().rules {
            RuleSet::Official => {
                let available = self
                    .scope(state)
                    .pokemon_group(from, PokemonFilter::Any)
                    .len();
                let picks = self.picks(state, &Selection::All, available, Strictness::Exact);
                self.ask(
                    chooser,
                    AskKind::Pokemon {
                        from,
                        filter: PokemonFilter::Any,
                        picks,
                        picked: Vec::new(),
                        store,
                        order: true,
                        repeated: false,
                        energy: None,
                    },
                );
            }
            RuleSet::CabtCompatible => {
                let pokemon = self
                    .scope(state)
                    .pokemon_group(from, PokemonFilter::Any)
                    .into_iter()
                    .map(FieldPokemon::id)
                    .collect();
                self.vars.set(store, Value::Pokemon(pokemon));
            }
        }
    }

    /// `player` の山札の `end` から `count` 枚を見て、`end` に近い順に `store` に入れる。
    fn look_at_deck(
        &mut self,
        state: &mut GameState,
        player: PlayerSpec,
        end: DeckEnd,
        count: &Expr,
        store: Var,
    ) -> Result<(), InternalError> {
        let scope = self.scope(state);
        let player = scope.player(player);
        let count = usize::try_from(scope.eval(count)).unwrap_or(usize::MAX);
        if self.keeps_deck_unseen(state, player, store) {
            self.set_cards(store, Vec::new(), Watchers::EVERYONE);
            return Ok(());
        }
        let deck = state.zones(player).deck();
        // 山札の並びは、最後がいちばん上。
        let looked: Vec<CardIdx> = match end {
            DeckEnd::Top => deck.iter().rev().take(count).copied().collect(),
            DeckEnd::Bottom => deck.iter().take(count).copied().collect(),
        };
        for &card in &looked {
            state.reveal_in_place(card, self.owner)?;
        }
        self.looked = Some(LookedCards {
            by: self.owner,
            cards: looked.clone(),
        });
        self.set_cards(store, looked, Watchers::only(self.owner));
        Ok(())
    }

    fn choose_cards(
        &mut self,
        state: &mut GameState,
        chooser: PlayerSpec,
        from: CardSource,
        filter: CardFilter,
        selection: &Selection,
        store: Var,
    ) -> Result<(), InternalError> {
        let chooser_id = self.player(chooser);
        if let CardSource::Zone {
            player,
            zone: CardZone::Deck,
        } = from
        {
            if self.keeps_deck_unseen(state, self.player(player), store) {
                self.set_cards(store, Vec::new(), Watchers::EVERYONE);
                return Ok(());
            }
            // 山札のどこからでも選べるので、前に見た範囲の中から動くとは限らない。
            self.looked = None;
        }
        // 見えないカードから選ぶときは、選ぶ前に選ぶ側に見せる。
        let unseen = self.unseen_cards(state, from, chooser_id);
        let sees = !unseen.is_empty();
        for card in unseen {
            state.reveal(card, chooser_id)?;
        }
        // 代わりに選ぶ相手には、ここで初めて、選ぶ元のカードだけを見せる。
        let decider = self.decider.filter(|&decider| decider != chooser_id);
        if let Some(decider) = decider {
            for card in self.unseen_cards(state, from, decider) {
                state.reveal(card, decider)?;
            }
        }
        if let CardSource::Looked(var) | CardSource::Chosen(var) = from {
            let watchers = self.watchers_of(var).with(chooser_id);
            let watchers = decider.map_or(watchers, |decider| watchers.with(decider));
            self.watchers.insert(var, watchers);
        }
        let available = self.scope(state).selectable_cards(from, &filter, &[]).len();
        let strictness = if !filter.is_any() && self.hidden_from_others(state, from, chooser_id) {
            Strictness::MayChooseFewer
        } else {
            Strictness::Exact
        };
        let picks = self.picks(state, selection, available, strictness);
        let units = match selection {
            Selection::Units(count) | Selection::UpToUnits(count) => Some(Units {
                count: self.scope(state).eval(count),
                up_to: matches!(selection, Selection::UpToUnits(_)),
            }),
            Selection::Exactly(_)
            | Selection::UpTo(_)
            | Selection::AnyNumber
            | Selection::Between(..)
            | Selection::Repeated(_)
            | Selection::OneOfEach(_)
            | Selection::All => None,
        };
        let needs_one = self.up_to_needs_one(state, chooser, from, selection, store);
        let one_of_each = match selection {
            Selection::OneOfEach(types) => types.clone(),
            Selection::Exactly(_)
            | Selection::UpTo(_)
            | Selection::AnyNumber
            | Selection::Between(..)
            | Selection::Repeated(_)
            | Selection::All
            | Selection::Units(_)
            | Selection::UpToUnits(_) => Vec::new(),
        };
        let picks = if picks.min() == 0
            && (needs_one
                || (must_take_any(from, &filter, selection) && self.any_card_rule_applies(state))
                || self.choosing_none_is_futile(state, chooser, from, selection, store))
        {
            Picks::new(1, picks.max()).unwrap_or(picks)
        } else {
            picks
        };
        self.saw_unseen |= sees;
        self.ask(
            chooser,
            AskKind::Cards {
                from,
                filter,
                picks,
                picked: Vec::new(),
                store,
                order: matches!(selection, Selection::All),
                units,
                one_of_each,
            },
        );
        Ok(())
    }

    /// [`must_take_any`] のとき 1 枚以上を選ばせるか。C++ 版は、ワザの効果では 0 枚を選べる
    /// （docs/design.md 7 章「好きなカードを『●●枚まで』」）。
    fn any_card_rule_applies(&self, state: &GameState) -> bool {
        match state.config().rules {
            RuleSet::Official => true,
            RuleSet::CabtCompatible => match self.origin {
                Origin::Attack(_) => false,
                Origin::Trainer(_) | Origin::Ability(_) | Origin::Tool(_) | Origin::Energy(_) => {
                    true
                }
            },
        }
    }

    /// ワザのほかの効果か。「●●まで」は 1 から ●● までの数で、0 を選べるのはワザと、見えない領域から選ぶ
    /// ときだけ（上級ガイド p.41）。
    fn is_not_attack(&self) -> bool {
        match self.origin {
            Origin::Attack(_) => false,
            Origin::Trainer(_) | Origin::Ability(_) | Origin::Tool(_) | Origin::Energy(_) => true,
        }
    }

    /// 「●●匹まで」の 1 匹目をもう選んでいて、2 匹目からを選ぶ条件か。
    fn adds_to_chosen(&self, filter: PokemonFilter) -> bool {
        matches!(filter, PokemonFilter::OtherWithTag(first, _) if !self.vars.pokemon(first).is_empty())
    }

    /// 見える領域から「●●まで」選ぶので、1 枚以上を選ばせるか（上級ガイド p.41）。「それぞれ●枚まで」の
    /// ように続けて選ぶときは、合わせて 1 枚以上にする。
    fn up_to_needs_one(
        &mut self,
        state: &GameState,
        chooser: PlayerSpec,
        from: CardSource,
        selection: &Selection,
        store: Var,
    ) -> bool {
        let before = self.chosen_together.take();
        if !self.is_not_attack()
            || !is_up_to(selection)
            || self.hidden_from_others(state, from, self.player(chooser))
        {
            return false;
        }
        let before = before.filter(|&var| !self.vars.cards(var).is_empty());
        let mut next = self.tasks.iter().rev().map_while(|task| {
            let Task::Run(Effect::ChooseCards {
                chooser: by,
                from: of,
                filter,
                selection,
                ..
            }) = task
            else {
                return None;
            };
            (*by == chooser && *of == from && is_up_to(selection)).then_some(filter)
        });
        let Some(second) = next.next() else {
            return before.is_none();
        };
        let scope = self.scope(state);
        let mut later = std::iter::once(second).chain(next);
        let later = later.any(|filter| !scope.selectable_cards(from, filter, &[]).is_empty());
        // 前の選択で選んでいれば、その変数のまま次へ渡す。
        self.chosen_together = Some(before.unwrap_or(store));
        before.is_none() && !later
    }

    /// トレーナーズか特性を使ったプレイヤーの、最初の選択か。
    fn is_first_choice_of_user(&self, chooser: PlayerSpec) -> bool {
        let used = match self.origin {
            Origin::Trainer(_) | Origin::Ability(_) => true,
            Origin::Attack(_) | Origin::Tool(_) | Origin::Energy(_) => false,
        };
        used && self.player(chooser) == self.owner
            && self.performed == 0
            && !self.saw_unseen
            && self.vars.nothing_chosen()
    }

    /// トレーナーズか特性の最初の選択で、1 枚も選ばなければ状況が何も変わらないと分かっているか。
    /// 何も変わらない使い方はできないので、このときは 1 枚以上を選ぶ（上級ガイド p.40〜41、公式 Q&A の
    /// カメックス「みずびたし」）。ワザは 0 枚を選べる。使う人の制限なので、相手が選ぶときは当てはめない。
    fn choosing_none_is_futile(
        &self,
        state: &GameState,
        chooser: PlayerSpec,
        from: CardSource,
        selection: &Selection,
        store: Var,
    ) -> bool {
        if !self.is_first_choice_of_user(chooser) {
            return false;
        }
        // 相手の手札を見たことは変化だが、「●●枚まで」は 1 枚以上を選ぶ（公式 Q&A の「ビワ」）。
        // 「好きなだけ選び、ベンチに出す」は、ベンチの空きまで。
        if let CardSource::Zone {
            player,
            zone: CardZone::Hand,
        } = from
            && player != chooser
        {
            return matches!(selection, Selection::UpTo(count) if !matches!(count, Expr::BenchRoom(_)));
        }
        let none = Effect::ChooseCards {
            chooser,
            from,
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(0)),
            store,
        };
        let mut rest = vec![none];
        for task in self.tasks.iter().rev() {
            match task {
                Task::Run(effect) => rest.push(effect.clone()),
                Task::Repeat { body, .. } => rest.push(body.clone()),
                // 前の文を何も行わないので、後の文も行わない。
                Task::AndThen { .. } => {}
                Task::Ask(_)
                | Task::Custom { .. }
                | Task::ForEach { .. }
                | Task::Damage { .. }
                | Task::TakePrizes { .. }
                | Task::AttachAtCost { .. }
                | Task::UseSupporter { .. }
                | Task::Win { .. }
                | Task::Flip { .. }
                | Task::FlipForEach { .. }
                | Task::FlipToAttach { .. }
                | Task::Reflip { .. } => return false,
            }
        }
        !may_change(
            state,
            &Effect::Seq(rest),
            self.owner,
            self.pokemon,
            None,
            None,
        )
    }

    /// `from` のうち、選ぶ側 `chooser` がまだ知らないカード。山札（見たカードを含む）と、
    /// 相手の手札にある。
    fn unseen_cards(&self, state: &GameState, from: CardSource, chooser: PlayerId) -> Vec<CardIdx> {
        let cards: Vec<CardIdx> = match from {
            CardSource::Zone { player, zone } => {
                let player = self.player(player);
                let zones = state.zones(player);
                match zone {
                    CardZone::Deck => zones.deck().to_vec(),
                    CardZone::Hand if player != chooser => zones.hand().to_vec(),
                    CardZone::Hand | CardZone::Discard | CardZone::LostZone => Vec::new(),
                }
            }
            CardSource::Looked(_) | CardSource::Chosen(_) => {
                self.scope(state).source_cards(from, &CardFilter::Any)
            }
            // 場とトラッシュのカードは、どれも誰にも見えている。
            CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => Vec::new(),
        };
        let mut unseen: Vec<CardIdx> = cards
            .into_iter()
            .filter(|&card| {
                state
                    .card(card)
                    .is_some_and(|instance| !instance.is_known_by(chooser))
            })
            .collect();
        state.sort_for_showing(&mut unseen);
        unseen
    }

    /// `from` が、選ぶ側のほかには見えない領域か。山札（見たカードを含む）、選ぶ側の手札、
    /// ウラのサイド（上級ガイド p.16、68〜69）。
    fn hidden_from_others(&self, state: &GameState, from: CardSource, chooser: PlayerId) -> bool {
        match from {
            CardSource::Zone { player, zone } => {
                let player = self.player(player);
                match zone {
                    CardZone::Deck => true,
                    CardZone::Hand => player == chooser,
                    CardZone::Discard | CardZone::LostZone => false,
                }
            }
            CardSource::Looked(_) => true,
            CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => false,
            // 選んだカードのどれかが山札、選ぶ側の手札、ウラのサイドにあれば、ほかのプレイヤーには見えない。
            CardSource::Chosen(var) => self.vars.cards(var).iter().any(|&card| {
                state.card(card).is_some_and(|instance| {
                    let zones = state.zones(instance.owner());
                    zones.deck().contains(&card)
                        || (instance.owner() == chooser && zones.hand().contains(&card))
                        || (zones.prizes().contains(&card) && !instance.is_face_up())
                })
            }),
        }
    }

    /// 選ぶ数。対象が足りなければ、指定に一番近い数にする（上級ガイド p.17、40）。
    fn picks(
        &self,
        state: &GameState,
        selection: &Selection,
        available: usize,
        strictness: Strictness,
    ) -> Picks {
        let available = len_u8(available);
        let count = |expr| u8::try_from(self.scope(state).eval(expr)).unwrap_or(u8::MAX);
        let (min, max) = match selection {
            Selection::Exactly(expr) => {
                let max = count(expr).min(available);
                match strictness {
                    Strictness::Exact => (max, max),
                    Strictness::MayChooseFewer => (0, max),
                }
            }
            Selection::UpTo(expr) | Selection::UpToUnits(expr) => (0, count(expr).min(available)),
            // 選べるカードは、選ぶたびに個数から決める。
            Selection::Units(expr) => {
                let max = count(expr).min(available);
                (max, max)
            }
            Selection::AnyNumber => (0, available),
            Selection::Between(min, max) => {
                let max = count(max).min(available);
                (count(min).min(max), max)
            }
            Selection::Repeated(expr) => {
                let count = if available == 0 { 0 } else { count(expr) };
                (count, count)
            }
            Selection::All => (available, available),
            // 選べるカードは、選ぶたびにタイプから決める。
            Selection::OneOfEach(types) => {
                let max = len_u8(types.len()).min(available);
                (max, max)
            }
        };
        // min は max 以下に決めている。
        Picks::new(min, max).unwrap_or(Picks::up_to(max))
    }

    /// `player` のバトルポケモンを、`with` の最初のポケモンと入れ替える。入れ替えたら `true`。
    /// 効果を受けるポケモン（`receiver`）が `shielded` にあれば入れ替えない。
    fn switch(
        &self,
        state: &mut GameState,
        player: PlayerId,
        with: Var,
        receiver: SwitchReceiver,
        shielded: &[CardIdx],
    ) -> Result<bool, ZoneError> {
        let Some(&id) = self.vars.pokemon(with).first() else {
            return Ok(false);
        };
        let zones = state.zones(player);
        let Some(benched) = zones.bench().iter().find(|pokemon| pokemon.id() == id) else {
            return Ok(false);
        };
        let Some(active) = zones.active() else {
            return Ok(false);
        };
        let card = benched.card();
        let receiving = match receiver {
            SwitchReceiver::Active => active.card(),
            SwitchReceiver::Benched => card,
        };
        if shielded.contains(&receiving) {
            return Ok(false);
        }
        let poison = SpecialCondition::Poisoned;
        let conditions = *active.conditions();
        let blocks_stadium = |card| {
            let values = state.derived().pokemon(card);
            values.is_some_and(PokemonDerived::blocks_stadium_effects)
        };
        let follows = conditions.has(poison)
            && player == self.owner
            && matches!(self.origin, Origin::Trainer(_))
            && state.derived().poison_follows_switch(player)
            // スタジアムの効果を受けないポケモンには引きつがれない（公式 Q&A のダストアイランドとルナトーン）。
            && !blocks_stadium(card);
        state.switch_active(player, card)?;
        // 引きつぐだけなので、どくにならないポケモンもどくになり、すぐに回復する（公式 Q&A のダストアイランドと
        // コバルオンGX「メタルシンボル」）。
        if follows {
            let counters = conditions.inflicted_counters(CounterCondition::Poisoned);
            state.apply_condition(card, poison, counters)?;
        }
        Ok(true)
    }

    fn custom(
        &mut self,
        state: &GameState,
        id: CustomId,
        stage: CustomStage,
    ) -> Result<(), InternalError> {
        let function = state
            .catalog()
            .custom_effect(id)
            .ok_or(InternalError::NoCustomEffect(id))?;
        let step = function(
            &CustomCtx::new(self.scope(state), self.origin.card()),
            stage,
        );
        match step {
            CustomStep::Done => {}
            CustomStep::Run(effect) => self.tasks.push(Task::Run(effect)),
            CustomStep::RunThen(effect, next) => {
                self.tasks.push(Task::Custom { id, stage: next });
                self.tasks.push(Task::Run(effect));
            }
        }
        Ok(())
    }
}

/// `player` が今使えるグッズかサポート `card` の、コストと効果。使えなければ `None`。
fn usable_effect(state: &GameState, player: PlayerId, card: CardIdx) -> Option<Effect> {
    if !trainer_effect_usable(state, player, card, None) {
        return None;
    }
    effect_with_cost(state, card)
}

/// グッズかサポート `card` の、コストと効果。
pub(crate) fn effect_with_cost(state: &GameState, card: CardIdx) -> Option<Effect> {
    let usage = trainer_usage(state, card)?;
    let (filter, count, to) = match &usage.cost {
        Some(UseCost::DiscardFromHand { filter, count }) => {
            (filter.clone(), *count, Destination::Discard)
        }
        Some(UseCost::LoseFromHand { count }) => (CardFilter::Any, *count, Destination::LostZone),
        // トレーナーズには「このポケモン」が無い。
        Some(
            UseCost::KnockOutThis
            | UseCost::DiscardThis
            | UseCost::BenchThis
            | UseCost::LoseThis
            | UseCost::ActiveThis,
        ) => return None,
        None => return Some(usage.effect.clone()),
    };
    let paid = Var(0);
    let count = Expr::Const(u16::from(count));
    let cost = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter,
            // コストは、手札に無いことにして減らせない。
            selection: Selection::Between(count.clone(), count),
            store: paid,
        },
        Effect::MoveCards { cards: paid, to },
        Effect::Clear(paid),
    ]);
    Some(Effect::seq([cost, usage.effect.clone()]))
}

/// 指定より少なく選んでよいか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strictness {
    /// 指定の数（足りなければ、あるだけ）を選ぶ。
    Exact,
    /// ほかのプレイヤーが確かめられないので、少なくても 0 枚でもよい（上級ガイド p.16、68〜69）。
    MayChooseFewer,
}

/// 山札か見たカードから、種類を問わずに「●●枚まで」選ぶか。種類を決めていれば見つからなくてもよいが、
/// 好きなカードは 1 枚以上を選ぶ（上級ガイド p.16、公式 Q&A のカシオペア、ハッサク、ワザのジャローダex
/// 「グラスオーダー」）。「好きなだけ」は 0 枚でもよい。
fn must_take_any(from: CardSource, filter: &CardFilter, selection: &Selection) -> bool {
    let from_deck = match from {
        CardSource::Zone { zone, .. } => zone == CardZone::Deck,
        CardSource::Looked(_) => true,
        CardSource::Attached(_)
        | CardSource::Tools(_)
        | CardSource::WholeDiscard(_)
        | CardSource::ThisCard
        | CardSource::Playing
        | CardSource::Stadium
        | CardSource::StadiumOf(_)
        | CardSource::Chosen(_) => false,
    };
    from_deck && filter.is_any() && matches!(selection, Selection::UpTo(_))
}

/// 「●●まで」か。ベンチの空きまでは「好きなだけ」なので含めない。
fn is_up_to(selection: &Selection) -> bool {
    match selection {
        Selection::UpTo(count) => !matches!(count, Expr::BenchRoom(_)),
        Selection::UpToUnits(_) => true,
        Selection::Exactly(_)
        | Selection::AnyNumber
        | Selection::Between(..)
        | Selection::Repeated(_)
        | Selection::Units(_)
        | Selection::OneOfEach(_)
        | Selection::All => false,
    }
}

/// 手札、山札、トラッシュから選ぶときは、同じカードを 1 つの選択肢にまとめる
/// （docs/design-decisions.md 5 章）。付いているカードは場のポケモンのものなので、まとめない。
///
/// まとめたカードはカード ID の順に並べる。領域の並びのままだと、見えない山札や手札の並びが分かる。
fn distinct(state: &GameState, from: CardSource, cards: &[CardIdx]) -> Vec<CardIdx> {
    if !merges_copies(from) {
        return cards.to_vec();
    }
    let mut distinct = state.distinct_cards(cards, |_| true);
    state.sort_for_showing(&mut distinct);
    distinct
}

/// プレイヤーが受けて、場のポケモンに働く効果か。
fn reaches_field(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::ApplyContinuousToPlayer {
            recipients: Recipients::Field(_),
            ..
        }
    )
}

/// `player` が受けて場のポケモンに働く `effect` を、今受けるポケモン。場所と特殊状態は変わりうるので、今当てはまる
/// ものだけにする。
fn receivers_now(state: &GameState, player: PlayerId, effect: &Effect) -> Vec<CardIdx> {
    let zones = state.zones(player);
    if let Effect::EndAttackEffects { .. } = effect {
        return zones.field().map(FieldPokemon::card).collect();
    }
    let Effect::ApplyContinuousToPlayer {
        recipients: Recipients::Field(filter),
        ..
    } = effect
    else {
        return Vec::new();
    };
    let active = zones
        .active()
        .into_iter()
        .filter(|_| filter.position != Position::Bench);
    let bench = zones
        .bench()
        .iter()
        .filter(|_| filter.position != Position::Active);
    active
        .chain(bench)
        .filter(|pokemon| match filter.state {
            Some(FieldState::InCondition(condition)) => pokemon.conditions().has(condition),
            Some(FieldState::InAnyCondition) => !pokemon.conditions().is_empty(),
            Some(
                FieldState::Undamaged
                | FieldState::CountersAtLeast(_)
                | FieldState::RemainingHpAtMost(_)
                | FieldState::DamagedWithHpAtMost(_),
            )
            | None => true,
        })
        .map(FieldPokemon::card)
        .collect()
}

/// `from` から選ぶとき、同じカードを 1 つの選択肢にまとめるか。
fn merges_copies(from: CardSource) -> bool {
    match from {
        CardSource::Zone { .. }
        | CardSource::WholeDiscard(_)
        | CardSource::Looked(_)
        | CardSource::Chosen(_) => true,
        CardSource::Attached(_)
        | CardSource::Tools(_)
        | CardSource::ThisCard
        | CardSource::Playing
        | CardSource::Stadium
        | CardSource::StadiumOf(_) => false,
    }
}

/// `from` のカードのうち、`picked` のほかにまだ選べるものと、選べる数。
fn remaining_cards(
    scope: &Scope<'_>,
    from: CardSource,
    filter: &CardFilter,
    picks: Picks,
    picked: &[CardIdx],
    units: Option<Units>,
    one_of_each: &[EnergyType],
) -> (Vec<CardIdx>, Picks) {
    let mut remaining = scope.selectable_cards(from, filter, picked);
    remaining.retain(|card| !picked.contains(card));
    if let Some(units) = units {
        return units.narrow(scope.state, picks, picked, &remaining);
    }
    if !one_of_each.is_empty() {
        return one_of_each_left(scope.state, one_of_each, picks, picked, &remaining);
    }
    let picks = picks.capped(len_u8(remaining.len()));
    (remaining, picks)
}

/// ついているエネルギーを `types` について 1 個ずつ選ぶとき、`picked` のあとに続けて選べる `remaining` の中の
/// カードと、進み具合。どの 1 枚も、ほかのカードとは別のタイプのぶんとして選ぶ。複数個ぶんの 1 枚を 2 つ以上の
/// タイプのぶんとして選んでもよいが、できるだけ多くのタイプを満たすまでは終えられない。
fn one_of_each_left(
    state: &GameState,
    types: &[EnergyType],
    picks: Picks,
    picked: &[CardIdx],
    remaining: &[CardIdx],
) -> (Vec<CardIdx>, Picks) {
    let attached: EnergyUnits = (picked.iter().chain(remaining))
        .filter_map(|&card| attached_unit(state, card))
        .collect();
    let own_types = |cards: &[CardIdx]| attached.types_covered_by_one_each(cards, types);
    let already = own_types(picked);
    let candidates: Vec<CardIdx> = (remaining.iter().copied())
        .filter(|&card| own_types(&[picked, &[card]].concat()) > already)
        .collect();
    let all = [picked, remaining].concat();
    let left = own_types(&all).saturating_sub(already);
    let max = (picks.picked()).saturating_add(len_u8(left));
    // 1 枚で 2 つのタイプを満たすこともあるので、残りの枚数は選びながら決める。
    let short = attached.types_covered(picked, types) < attached.types_covered(&all, types);
    let min = (picks.picked()).saturating_add(u8::from(short));
    let narrowed = Picks::new(min, max).and_then(|new| new.with_picked(picks.picked()));
    (candidates, narrowed.unwrap_or(picks))
}

/// `player` が、サイドを `count` 枚とるときの、とる枚数。残っていなければ `None`。
fn prizes_to_take(state: &GameState, player: PlayerId, count: u8) -> Option<(PlayerId, u8)> {
    let count = count.min(len_u8(state.zones(player).prizes().len()));
    (count > 0).then_some((player, count))
}

fn len_u8(len: usize) -> u8 {
    u8::try_from(len).unwrap_or(u8::MAX)
}

fn counters(count: u32) -> DamageCounters {
    DamageCounters(u16::try_from(count).unwrap_or(u16::MAX))
}

/// `card` を持ち主の `to` へ動かす。動かせないとき（もう `to` にある、ベンチに空きが無い、
/// ベンチに出せないカードをベンチに出す、進化前のカード）は何もせず `false` を返す。
/// `reveal` なら全員に見せて動かす。場のカードと付いているカードは公開なので、見せても変わらない。
/// `source` は効果の出どころで、ベンチに出すときだけ見る。
fn move_card(
    state: &mut GameState,
    card: CardIdx,
    to: Destination,
    reveal: bool,
    sight: Sight<'_>,
    source: Option<Origin>,
) -> Result<bool, ZoneError> {
    let Some(owner) = state.card(card).map(|instance| instance.owner()) else {
        return Err(ZoneError::UnknownCard(card));
    };
    let Some(place) = locate(state, card) else {
        return Ok(false);
    };
    let on_field = matches!(place, Place::Pokemon(_) | Place::Attached | Place::Tool(_));
    if to == Destination::Hand && on_field && stays_on_field(state, card) {
        return Ok(false);
    }
    let zone = match to {
        Destination::Hand => Zone::Hand,
        Destination::Discard => Zone::Discard,
        Destination::LostZone => Zone::LostZone,
        Destination::DeckTop | Destination::DeckBottom => Zone::Deck,
        Destination::Bench => Zone::Bench,
    };
    let target = state.resting_place(card, Location::new(owner, zone));
    let from_discard = matches!(&place, Place::Pile(from) if from.zone == Zone::Discard);
    let stays = |card: &CardInstance| state.catalog().stays_in_discard(card.id());
    let returns = matches!(
        to,
        Destination::Hand | Destination::DeckTop | Destination::DeckBottom
    );
    if from_discard && returns && state.card(card).is_some_and(stays) {
        return Ok(false);
    }
    match place {
        Place::Pile(from) => match to {
            Destination::DeckTop => {
                move_pile(state, card, from, target, DeckEnd::Top, reveal, sight)?
            }
            Destination::DeckBottom => {
                move_pile(state, card, from, target, DeckEnd::Bottom, reveal, sight)?;
            }
            Destination::Hand | Destination::Discard | Destination::LostZone => {
                if from == target {
                    return Ok(false);
                }
                move_pile(state, card, from, target, DeckEnd::Top, reveal, sight)?;
            }
            Destination::Bench => {
                let benchable = can_enter_bench(state, card, source)
                    && (from.zone != Zone::Hand
                        || state.derived().may_play_card(state, owner, card));
                if !benchable || !state.zones(owner).has_room(Zone::Bench) {
                    return Ok(false);
                }
                move_pile(state, card, from, target, DeckEnd::Top, reveal, sight)?;
                if from.zone == Zone::Hand {
                    trigger::open_played_opportunities(state, owner, card);
                }
            }
        },
        Place::Pokemon(from) => match to {
            Destination::DeckTop => state.move_to_deck(card, from, DeckEnd::Top, sight)?,
            Destination::DeckBottom => state.move_to_deck(card, from, DeckEnd::Bottom, sight)?,
            Destination::Hand | Destination::Discard | Destination::LostZone => {
                state.move_card(card, from, target)?;
            }
            // 場のポケモンはもう場にいる。
            Destination::Bench => return Ok(false),
        },
        Place::Attached | Place::Tool(_) => {
            let pile = match to {
                Destination::Discard => Pile::Discard,
                Destination::LostZone => Pile::LostZone,
                Destination::Hand => Pile::Hand,
                Destination::DeckTop => Pile::Deck(DeckEnd::Top),
                Destination::DeckBottom => Pile::Deck(DeckEnd::Bottom),
                Destination::Bench => return Ok(false),
            };
            if let Place::Tool(pokemon) = place {
                state.detach_tool(pokemon, card, pile)?;
            } else {
                state.detach_energy(card, pile)?;
            }
        }
    }
    Ok(true)
}

/// 場のポケモン `pokemon`（いちばん上のカード）を退化させ、はがしたカードを `to` に動かす。進化前のカードが
/// 無いか、`to` が手札か山札でなければ、何もせず `false`。
fn devolve(state: &mut GameState, pokemon: CardIdx, to: Destination) -> Result<bool, ZoneError> {
    if to == Destination::Hand && stays_on_field(state, pokemon) {
        return Ok(false);
    }
    match to {
        Destination::Hand => state.devolve(pokemon, Pile::Hand),
        Destination::DeckTop => state.devolve(pokemon, Pile::Deck(DeckEnd::Top)),
        Destination::DeckBottom => state.devolve(pokemon, Pile::Deck(DeckEnd::Bottom)),
        Destination::Discard => state.devolve(pokemon, Pile::Discard),
        Destination::LostZone => state.devolve(pokemon, Pile::LostZone),
        Destination::Bench => Ok(false),
    }
}

/// 山札か手札かベンチの `card` を、空いている持ち主のバトル場に出す。出せなければ `false`。
fn put_in_active(state: &mut GameState, card: CardIdx) -> Result<bool, ZoneError> {
    let Some(instance) = state.card(card) else {
        return Err(ZoneError::UnknownCard(card));
    };
    let owner = instance.owner();
    let zones = state.zones(owner);
    if zones.active().is_none() && zones.contains(Zone::Bench, card) {
        let from = Location::new(owner, Zone::Bench);
        state.move_card(card, from, Location::new(owner, Zone::Active))?;
        return Ok(true);
    }
    let (catalog, id) = (state.catalog(), instance.id());
    let enters = catalog.can_be_benched(id)
        && !enters_only_by_replacing(state, card)
        && state.derived().may_put_in_play(catalog, owner, id);
    let zones = state.zones(owner);
    let from = if zones.bench().iter().any(|pokemon| pokemon.card() == card) {
        Zone::Bench
    } else if enters && zones.contains(Zone::Deck, card) {
        Zone::Deck
    } else if enters && zones.hand().contains(&card) {
        Zone::Hand
    } else {
        return Ok(false);
    };
    if zones.active().is_some() {
        return Ok(false);
    }
    let from = Location::new(owner, from);
    state.move_card(card, from, Location::new(owner, Zone::Active))?;
    Ok(true)
}

/// 場の `pokemon` をついているカードごとトラッシュし、いた場所に、同じ持ち主のトラッシュの `card` を出す。
/// 出せないなら、トラッシュもしない。
fn put_in_place_of(
    state: &mut GameState,
    card: CardIdx,
    pokemon: CardIdx,
    source: Origin,
) -> Result<bool, ZoneError> {
    let Some(place) = state.find_pokemon(pokemon) else {
        return Ok(false);
    };
    let owner = place.player;
    let enters = state.zones(owner).contains(Zone::Discard, card)
        && can_enter_bench(state, card, Some(source));
    if !enters
        || !move_card(
            state,
            pokemon,
            Destination::Discard,
            false,
            Sight::default(),
            None,
        )?
    {
        return Ok(false);
    }
    // もとのポケモンがいなくなって働き始めた特性は、新しく出るポケモンの特性より先とする。
    state.update_sheltered();
    state.update_ability_order();
    state.move_card(card, Location::new(owner, Zone::Discard), place)?;
    Ok(true)
}

/// 場の外の `from` にある `card` を `to` へ動かす。山札へは `end` に置く。`reveal` なら全員に見せて動かす。
fn move_pile(
    state: &mut GameState,
    card: CardIdx,
    from: Location,
    to: Location,
    end: DeckEnd,
    reveal: bool,
    sight: Sight<'_>,
) -> Result<(), ZoneError> {
    if to.zone != Zone::Deck {
        return state.move_card_watched(card, from, to, end, sight);
    }
    // 山札の中で置き直すときは、見せてから置き直す。
    if reveal && from == to {
        state.show(card, None)?;
    }
    state.move_to_deck(card, from, end, sight)
}

/// `card` が、トラッシュに行けないカードで、ロストゾーンにあるか。
fn replaces_discard(state: &GameState, card: CardIdx) -> bool {
    let Some(Place::Pile(at)) = locate(state, card) else {
        return false;
    };
    let discard = Location::new(at.player, Zone::Discard);
    at.zone == Zone::LostZone && state.resting_place(card, discard) != discard
}

/// 場のポケモンか、それについている `card` を、手札にもどせないか。
fn stays_on_field(state: &GameState, card: CardIdx) -> bool {
    let values = holder(state, card).and_then(|holder| state.derived().pokemon(holder));
    values.is_some_and(PokemonDerived::cannot_return_to_hand)
}

/// 山札、手札、トラッシュ、サイドのどれかにある `card` を、持ち主のスタジアムとして場に出す。場のスタジアムは、先に
/// トラッシュする。
fn put_stadium_in_play(
    state: &mut GameState,
    card: CardIdx,
    turned: bool,
) -> Result<bool, ZoneError> {
    let Some(Place::Pile(from)) = locate(state, card) else {
        return Ok(false);
    };
    replace_stadium(state, &[card], from, turned)?;
    Ok(true)
}

/// 山札か手札かトラッシュの「ポケモンのどうぐ」`tool` を、持ち主の場のポケモン `pokemon` につける。場のポケモンに
/// ついているなら、同じ側の `pokemon` につけ替える。つけられなければ、何もせず `false`。
fn attach_tool(state: &mut GameState, tool: CardIdx, pokemon: CardIdx) -> Result<bool, ZoneError> {
    let Some(instance) = state.card(tool) else {
        return Err(ZoneError::UnknownCard(tool));
    };
    let (id, owner) = (instance.id(), instance.owner());
    let is_tool = state.catalog().kind_attached(id) == Some(CardKind::Trainer(TrainerKind::Tool));
    if let Some(Place::Tool(_)) = locate(state, tool) {
        let to = state
            .pokemon_id(pokemon)
            .and_then(|id| field_pokemon(state, id));
        if !to.is_some_and(|to| takes_moved_tool(state, tool, to)) {
            return Ok(false);
        }
        state.move_tool(tool, pokemon)?;
        return Ok(true);
    }
    let free = state
        .zones(owner)
        .find_pokemon(pokemon)
        .is_some_and(|(_, pokemon)| has_room_for_tool(state, pokemon))
        && can_attach(state, tool, pokemon);
    let Some(Place::Pile(from)) = locate(state, tool).filter(|_| is_tool && free) else {
        return Ok(false);
    };
    state.attach_tool(tool, from, pokemon)?;
    Ok(true)
}

/// 場のポケモンか、手札などにある `card` を、[`Ability::attached`](crate::Ability::attached) の種類で `to` につける。
/// つけられなければ、何もせず `false`。
fn attach_this_card(state: &mut GameState, card: CardIdx, to: CardIdx) -> Result<bool, ZoneError> {
    let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
    let is_tool = state.catalog().kind_attached(id) == Some(CardKind::Trainer(TrainerKind::Tool));
    if let Some(Place::Pokemon(from)) = locate(state, card) {
        let zones = state.zones(from.player);
        let knocked_out = zones.find_pokemon(card);
        let knocked_out = knocked_out.filter(|(_, pokemon)| pokemon.is_knocked_out_by_effect());
        let knocked_out = knocked_out.map(|(_, pokemon)| pokemon.id());
        let target = zones.find_pokemon(to).filter(|_| to != card);
        let Some((_, target)) = target else {
            return Ok(false);
        };
        if is_tool && !has_room_for_tool(state, target) {
            return Ok(false);
        }
        if let Some(pokemon) = knocked_out {
            let to = target.id();
            let attach = KnockOutFrame::AttachInstead { pokemon, to };
            state.push_frame(Frame::KnockOut(attach));
            return Ok(true);
        }
        state.move_card(card, from, Location::new(from.player, Zone::Discard))?;
    }
    if is_tool {
        attach_tool(state, card, to)
    } else {
        attach_energy(state, card, to, false, Sight::default())
    }
}

/// `card` を受けとめる場のポケモン（いちばん上のカード）。場のポケモンならそれ自身、付いている
/// エネルギーかどうぐなら付いている先。場に無ければ `None`。
fn holder(state: &GameState, card: CardIdx) -> Option<CardIdx> {
    PlayerId::ALL.into_iter().find_map(|player| {
        let zones = state.zones(player);
        if zones.find_pokemon(card).is_some() {
            return Some(card);
        }
        zones
            .holder_of_energy(card)
            .or_else(|| zones.holder_of_tool(card))
            .map(|(_, holder)| holder)
    })
}

/// エネルギー `card` を場のポケモン `pokemon` につけるか、つけ替える。何もしなければ `false`。
/// つけ替える先につけられない特殊エネルギーは、トラッシュする（上級ガイド p.30）。場の外からつけるときは、
/// いったんつける（[`Effect::AttachEnergy`]）。`refused` は、場の外からつける先が、この効果を受けないこと。
fn attach_energy(
    state: &mut GameState,
    card: CardIdx,
    pokemon: CardIdx,
    refused: bool,
    sight: Sight<'_>,
) -> Result<bool, ZoneError> {
    let catalog = state.catalog();
    let (Some(energy), Some(holder)) = (state.card(card), state.card(pokemon)) else {
        return Ok(false);
    };
    let id = energy.id();
    // 相手のポケモンには、自分のカードをつけない。
    let is_energy = catalog.kind_attached(id).is_some_and(CardKind::is_energy);
    if energy.owner() != holder.owner() || !is_energy {
        return Ok(false);
    }
    let owner = energy.owner();
    let allowed = can_attach(state, card, pokemon);
    match locate(state, card) {
        Some(Place::Pile(from)) => {
            // 選んだあとで、手札から出せなくなっていることもある。
            let blocked =
                from.zone == Zone::Hand && !state.derived().may_attach_card(state, owner, card);
            let skipped = match state.config().rules {
                RuleSet::Official => false,
                RuleSet::CabtCompatible => !allowed || refused,
            };
            if skipped || blocked {
                return Ok(false);
            }
            let refuses =
                (state.derived().pokemon(pokemon)).is_some_and(PokemonDerived::no_energy_from_hand);
            if refused || (from.zone == Zone::Hand && refuses) {
                // つけたことにならないので、行えなかったことにする（公式 Q&A のアリアドス「トラップスレッド」と
                // 溶接工）。
                move_card(state, card, Destination::Discard, false, sight, None)?;
                return Ok(false);
            }
            state.attach_energy_seen(card, from, pokemon, sight)?;
        }
        Some(Place::Attached) => {
            let holder = PlayerId::ALL
                .into_iter()
                .find_map(|player| state.zones(player).holder_of_energy(card));
            if holder.is_some_and(|(_, holder)| holder == pokemon) {
                return Ok(false);
            }
            if allowed {
                state.move_energy(card, pokemon)?;
            } else {
                state.detach_energy(card, Pile::Discard)?;
            }
        }
        Some(Place::Pokemon(_) | Place::Tool(_)) | None => return Ok(false),
    }
    Ok(true)
}

/// サイドの `prizes` のどれもが何かを、位置ごとに知っているプレイヤー。
fn watchers_of_prizes(state: &GameState, prizes: &[CardIdx]) -> Watchers {
    let knows = |viewer: &PlayerId| {
        let placed = |&card: &CardIdx| state.card(card).is_some_and(|c| c.is_placed_by(*viewer));
        prizes.iter().all(placed)
    };
    let knowing = PlayerId::ALL.into_iter().filter(knows);
    knowing.fold(Watchers::NOBODY, Watchers::with)
}

/// 手札の `card` をつけるコストを払うプレイヤー。払えないか、手札から出せないなら `None`。
fn pays_to_attach(state: &GameState, card: CardIdx) -> Option<PlayerId> {
    let owner = state.card(card)?.owner();
    let allowed = in_hand(state, card)
        && can_pay_hand_cost(state, owner, card)
        && state.derived().may_play_card(state, owner, card);
    allowed.then_some(owner)
}

/// `card` が、持ち主の手札にあるか。
fn in_hand(state: &GameState, card: CardIdx) -> bool {
    let owner = state.card(card).map(|card| card.owner());
    owner.is_some_and(|owner| state.zones(owner).hand().contains(&card))
}

/// カードのある場所。
#[derive(PartialEq, Eq)]
enum Place {
    /// 山札、手札、トラッシュ、ロストゾーン、サイド、場のスタジアム、使っているトレーナーズ。
    Pile(Location),
    /// 場のポケモンのいちばん上のカード。
    Pokemon(Location),
    /// 場のポケモンに付いているエネルギー。
    Attached,
    /// 場のポケモン（いちばん上のカード）に付いているどうぐ。
    Tool(CardIdx),
}

/// `card` のある場所。場のポケモンの下に重なっている進化前のカードなら `None`。
fn locate(state: &GameState, card: CardIdx) -> Option<Place> {
    PlayerId::ALL.into_iter().find_map(|player| {
        let zones = state.zones(player);
        for zone in [
            Zone::Deck,
            Zone::Hand,
            Zone::Discard,
            Zone::Prizes,
            Zone::Stadium,
            Zone::Playing,
            Zone::LostZone,
        ] {
            if zones.contains(zone, card) {
                return Some(Place::Pile(Location::new(player, zone)));
            }
        }
        if let Some((zone, _)) = zones.find_pokemon(card) {
            return Some(Place::Pokemon(Location::new(player, zone)));
        }
        let tool = zones.holder_of_tool(card);
        zones
            .holder_of_energy(card)
            .map(|_| Place::Attached)
            .or(tool.map(|(_, holder)| Place::Tool(holder)))
    })
}

/// `card` のトレーナーズの種類。トレーナーズでなければ `None`。
pub(super) fn trainer_kind(state: &GameState, card: CardIdx) -> Option<TrainerKind> {
    let id = state.card(card)?.id();
    state.catalog().kind(id)?.trainer()
}

/// 防ぐ効果のうち、効果の出どころで決まる種類。
#[derive(Clone, Copy)]
enum Guard {
    /// ワザの効果を受けない。
    Attack,
    /// 相手の特性の効果を受けない。
    Ability,
    /// 相手が手札から出したこの種類のトレーナーズの効果を受けない。
    Trainer(TrainerKind),
    /// スタジアムの効果を受けない。
    Stadium,
}
