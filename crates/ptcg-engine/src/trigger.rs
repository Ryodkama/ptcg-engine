//! トリガー（docs/design.md 5 章、docs/design-effects.md 6 章）。
//!
//! 状態を変える処理は、照合に使う出来事（[`TriggerEvent`]）を状態の中のキューに出し、その場では
//! 効果を働かせない。決まった区切りで [`queue`] を呼び、その時期の出来事を、場の特性と期限付きの
//! リスナーに照合する。働く効果が 2 つ以上なら、時期ごとに決まった 1 人が次に行うものを 1 つずつ選ぶ。
//!
//! 照合の出来事は出来事の列（`event`）とは別に持ち、状態と一緒に複製・保存する。出来事の列を
//! 作らない設定でも、同じように働く（docs/design-decisions.md 10.5）。
//!
//! 宣言して使う「〜したとき、1 回使える」特性の機会（6.3）も、ここで持つ。

mod declared;
mod frame;

use serde::{Deserialize, Serialize};

use crate::applied::{Origin, Phase};
use crate::catalog::{
    AttachedTo, DeclaredWhen, EnergyType, Position, TrainerKind, Trigger, TriggerPokemon,
    TriggerWhen, Whose,
};
use crate::config::RuleSet;
use crate::damage::DamageCounters;
use crate::derived::PokemonDerived;
use crate::effect::{
    CardFilter, Cond, Effect, Target, field_pokemon, holds_now, matches_filter, pokemon_has_tag,
    same_name,
};
use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::knockout::{AttackKnockOut, any_knocked_out};
use crate::stack::Frame;
use crate::state::GameState;
use crate::turn::{TurnFrame, TurnInfo};
use crate::zones::Zone;

pub(crate) use declared::{
    Opportunity, clear_opportunities, declared_choices, declared_in_public,
    open_attached_opportunities, open_move_opportunities, open_opportunities,
    open_played_opportunities, open_tool_opportunities, use_declared,
};
pub(crate) use frame::TriggerFrame;

/// 同時に働く効果をまとめて照合する時期。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerTiming {
    /// ワザのダメージと効果のあと。ワザの効果でトラッシュした特殊エネルギーをつけなおすか、手札にもどす。
    AfterAttack,
    /// ワザの手順の段階 6。ワザのダメージを受けたとき。
    OnDamaged,
    /// きぜつの処理の手順 2。きぜつしたとき。
    OnKnockOut,
    /// エネルギーをつけたあと。番の中の行動のあとか、効果を解決し終えたあと。
    OnAttachEnergy,
    /// たねポケモンがベンチに出たか、バトルポケモンがベンチにもどったか、手札から進化させたあと。時期は [`TriggerTiming::OnAttachEnergy`] と同じで、その前に行う
    /// （同時のときの順はガイドに記述なし）。
    OnBenched,
    /// カードが山札か手札からトラッシュされたあと。時期は [`TriggerTiming::OnAttachEnergy`] と同じで、そのあとに行う
    /// （同時のときの順はガイドに記述なし）。
    OnDiscardedFromDeck,
    /// 自分のトレーナーズの効果でトラッシュされたあと。時期は [`TriggerTiming::OnDiscardedFromDeck`] と同じで、その前に
    /// 行う（公式 Q&A のマタドガス「ホワイトホール」とモロバレル「どっきりほうし」）。
    OnDiscardedByTrainer,
    /// 番の終わり。
    EndOfTurn,
    /// 番の後のポケモンチェック。
    Checkup,
}

impl TriggerWhen {
    /// この出来事を照合する時期。同じ出来事の [`TriggerEvent::timing`] と合わせる。
    fn timing(self) -> TriggerTiming {
        match self {
            TriggerWhen::Damaged
            | TriggerWhen::DamagedInActiveByOpponent
            | TriggerWhen::DamagedByOpponent
            | TriggerWhen::OwnDamagedInActiveByOpponent(_)
            | TriggerWhen::OwnNamedDamagedInActiveByOpponent(_) => TriggerTiming::OnDamaged,
            TriggerWhen::OpponentsActiveBenched(_)
            | TriggerWhen::OpponentRetreated
            | TriggerWhen::EvolvedFromHand(_)
            | TriggerWhen::BasicPutOnBench { .. }
            | TriggerWhen::BasicPlayedToBench
            | TriggerWhen::OwnActiveBenched => TriggerTiming::OnBenched,
            TriggerWhen::EnergyAttachedFromHand(_)
            | TriggerWhen::EnergyOfAttachedFromHand(_)
            | TriggerWhen::EnergyAttached(_)
            | TriggerWhen::AttachedFromHand(_) => TriggerTiming::OnAttachEnergy,
            TriggerWhen::DiscardedByHoldersAttack(_) => TriggerTiming::AfterAttack,
            TriggerWhen::DiscardedFromDeckByOpponent | TriggerWhen::DiscardedFromHandByOpponent => {
                TriggerTiming::OnDiscardedFromDeck
            }
            TriggerWhen::DiscardedByOwnTrainer(_) => TriggerTiming::OnDiscardedByTrainer,
            TriggerWhen::EndOfTurn(_) => TriggerTiming::EndOfTurn,
            TriggerWhen::Checkup | TriggerWhen::StayedAsleep => TriggerTiming::Checkup,
            TriggerWhen::KnockedOut { .. } => TriggerTiming::OnKnockOut,
        }
    }
}

/// 時期の集まり。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct TimingSet(u16);

impl TimingSet {
    /// `triggers` を照合する時期を足す。
    pub(crate) fn add<'a>(&mut self, triggers: impl IntoIterator<Item = &'a Trigger>) {
        for trigger in triggers {
            self.0 |= Self::bit(trigger.when.timing());
        }
    }

    fn contains(self, timing: TriggerTiming) -> bool {
        self.0 & Self::bit(timing) != 0
    }

    fn bit(timing: TriggerTiming) -> u16 {
        1 << timing as u16
    }
}

impl TriggerTiming {
    /// 同時に働く効果の順番を決めるプレイヤー（docs/design-effects.md 6.1 の表）。
    /// `turn` は今の番で、ポケモンチェックの間は終えた番。
    ///
    /// 表に無い時期はガイドに記述が無く、番を行っているプレイヤーが決める。時期を足すときは、ここに加える。
    #[must_use]
    pub fn orderer(self, turn: TurnInfo) -> PlayerId {
        let current = turn.player();
        match self {
            // ワザを受けたポケモンの持ち主（上級ガイド p.52）。ワザを使うのは番のプレイヤー。
            TriggerTiming::OnDamaged => current.opponent(),
            // 番を行っているプレイヤー（p.52、54、62）。
            TriggerTiming::OnKnockOut
            | TriggerTiming::AfterAttack
            | TriggerTiming::OnAttachEnergy
            | TriggerTiming::OnBenched
            | TriggerTiming::OnDiscardedFromDeck
            | TriggerTiming::OnDiscardedByTrainer
            | TriggerTiming::EndOfTurn => current,
            // 次の番を行うプレイヤー（p.14、54）。
            TriggerTiming::Checkup => current.opponent(),
        }
    }
}

/// 今の状態で、`timing` の同時に働く効果の順番を決めるプレイヤー。番の外なら `None`。
///
/// 互換モードでは C++ 版に合わせ、ポケモンチェックの間は時期によらず次の番を行うプレイヤーが決める
/// （docs/design.md 7 章「同時に起きたトリガーの順番を決める人」）。C++ 版は一覧の最後のトリガーの
/// 種類と番の中かどうかで決め、番の中は公式の表と同じ人になる。違うのは、ポケモンチェックで
/// きぜつしたときの効果だけ。
pub(crate) fn orderer(state: &GameState, timing: TriggerTiming) -> Option<PlayerId> {
    let turn = state.turn()?;
    let official = timing.orderer(turn);
    Some(match state.config().rules {
        RuleSet::Official => official,
        RuleSet::CabtCompatible => match turn.phase() {
            Phase::Turn => official,
            Phase::Checkup => turn.player().opponent(),
        },
    })
}

/// 照合に使う出来事。出来事の列とは別に、状態の中のキューに出す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum TriggerEvent {
    /// ワザのダメージを受けた。`received` は 10 以上のダメージを受けたか
    /// （docs/design-effects.md 3.1、上級ガイド p.51）。
    /// `in_active_by_opponent` は、バトル場で相手のポケモンから受けたか。
    Damaged {
        pokemon: PokemonId,
        received: bool,
        #[serde(default)]
        in_active_by_opponent: bool,
        /// 相手のポケモンから受けたか。
        #[serde(default)]
        by_opponent: bool,
        /// 受けたダメージぶんのダメカン。残り HP より多いこともある。
        #[serde(default)]
        counters: DamageCounters,
        /// この効果だけが聞く。無ければ、照合するときに働いている効果のすべてが聞く。
        #[serde(default, skip_serializing_if = "Option::is_none")]
        heard_by: Option<Origin>,
    },
    /// `owner` のたねポケモン `pokemon` が、場の外からベンチに出た。
    BasicPutOnBench {
        pokemon: PokemonId,
        owner: PlayerId,
        /// 手札から出たか。
        #[serde(default)]
        from_hand: bool,
    },
    /// `owner` のバトルポケモン `pokemon` がベンチにもどった。`facing` は、そのときの相手のバトルポケモン。
    Benched {
        pokemon: PokemonId,
        owner: PlayerId,
        #[serde(default)]
        facing: Option<PokemonId>,
    },
    /// `owner` のバトルポケモンがにげて、`pokemon` が新しくバトル場に出た。
    Retreated { pokemon: PokemonId, owner: PlayerId },
    /// `owner` の場のポケモン `pokemon` を、手札のカードで進化させた。
    EvolvedFromHand { pokemon: PokemonId, owner: PlayerId },
    /// 場のポケモンにエネルギーを 1 枚つけた。1 枚で複数個ぶんのエネルギーでも 1 つ（p.29、54）。
    EnergyAttached {
        pokemon: PokemonId,
        owner: PlayerId,
        /// 手札からつけたなら、そのエネルギー。
        #[serde(default)]
        from_hand: Option<AttachedFromHand>,
    },
    /// ワザを使ったポケモン `pokemon` に付いていた特殊エネルギーが、そのワザの効果でトラッシュされ、ワザの
    /// あとの効果が働く。働くかは、トラッシュするときに決めておく。
    EnergyDiscardedByAttack { energy: CardIdx, pokemon: PokemonId },
    /// `card` が、[`TriggerWhen::DiscardedFromDeckByOpponent`] の条件を満たして山札からトラッシュされた。
    DiscardedFromDeck { card: CardIdx },
    /// `card` が、[`TriggerWhen::DiscardedFromHandByOpponent`] の条件を満たして手札からトラッシュされた。
    DiscardedFromHand { card: CardIdx },
    /// `card` が、[`TriggerWhen::DiscardedByOwnTrainer`] の条件を満たして、`trainer` の効果でトラッシュされた。
    DiscardedByTrainer { card: CardIdx, trainer: CardIdx },
    /// ポケモンチェックのコインがウラで、`pokemon` がねむりから回復しなかった。
    StayedAsleep { pokemon: PokemonId },
    /// 場のポケモンがきぜつした。`attack` は、ワザのダメージを受けてきぜつしたときの記録。
    KnockedOut {
        pokemon: PokemonId,
        owner: PlayerId,
        // 前の版の保存データは、ワザを使ったプレイヤーだけを持つ。黙って「なし」と読まず、エラーにする。
        #[serde(alias = "attacker")]
        attack: Option<AttackKnockOut>,
    },
}

/// 手札からつけたエネルギー。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttachedFromHand {
    pub(crate) energy: CardIdx,
    /// つけたときに、つけたポケモンがベンチにいたか。
    pub(crate) benched: bool,
}

/// 働く効果が読む、出来事のようす。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct EventFacts {
    /// 出来事が起きたポケモン。
    pub(crate) pokemon: Option<PokemonId>,
    /// 受けたワザのダメージぶんのダメカン。
    pub(crate) counters: DamageCounters,
}

impl TriggerEvent {
    /// ワザのダメージの出来事なら、`origin` の効果だけが聞くものにする。
    fn heard_by(mut self, origin: Origin) -> Self {
        if let TriggerEvent::Damaged { heard_by, .. } = &mut self {
            *heard_by = Some(origin);
        }
        self
    }

    /// `earlier` と同じダメージを、別の効果が聞くために分けた出来事か（[`push_damage`]）。1 つのダメージで同じ効果の
    /// 出来事は 1 つなので、同じ効果がもう一度聞くなら、別のダメージ。
    fn is_same_damage(self, earlier: &[TriggerEvent]) -> bool {
        let TriggerEvent::Damaged {
            heard_by: Some(origin),
            ..
        } = self
        else {
            return false;
        };
        !earlier.contains(&self)
            && (earlier.first()).is_some_and(|first| first.heard_by(origin) == self)
    }

    /// `card` がトレーナーズの効果でトラッシュされる出来事か。
    pub(crate) fn is_about(self, card: CardIdx) -> bool {
        matches!(self, TriggerEvent::DiscardedByTrainer { card: of, .. } if of == card)
    }

    fn facts(self) -> EventFacts {
        let (pokemon, counters) = match self {
            TriggerEvent::DiscardedFromDeck { .. }
            | TriggerEvent::DiscardedFromHand { .. }
            | TriggerEvent::DiscardedByTrainer { .. } => {
                return EventFacts::default();
            }
            TriggerEvent::Damaged {
                pokemon, counters, ..
            } => (pokemon, counters),
            TriggerEvent::Benched { pokemon, .. }
            | TriggerEvent::Retreated { pokemon, .. }
            | TriggerEvent::BasicPutOnBench { pokemon, .. }
            | TriggerEvent::EvolvedFromHand { pokemon, .. }
            | TriggerEvent::EnergyAttached { pokemon, .. }
            | TriggerEvent::EnergyDiscardedByAttack { pokemon, .. }
            | TriggerEvent::StayedAsleep { pokemon }
            | TriggerEvent::KnockedOut { pokemon, .. } => (pokemon, DamageCounters::default()),
        };
        EventFacts {
            pokemon: Some(pokemon),
            counters,
        }
    }

    fn timing(self) -> TriggerTiming {
        match self {
            TriggerEvent::Damaged { .. } => TriggerTiming::OnDamaged,
            TriggerEvent::EnergyAttached { .. } => TriggerTiming::OnAttachEnergy,
            TriggerEvent::Benched { .. }
            | TriggerEvent::Retreated { .. }
            | TriggerEvent::BasicPutOnBench { .. }
            | TriggerEvent::EvolvedFromHand { .. } => TriggerTiming::OnBenched,
            TriggerEvent::EnergyDiscardedByAttack { .. } => TriggerTiming::AfterAttack,
            TriggerEvent::DiscardedFromDeck { .. } | TriggerEvent::DiscardedFromHand { .. } => {
                TriggerTiming::OnDiscardedFromDeck
            }
            TriggerEvent::DiscardedByTrainer { .. } => TriggerTiming::OnDiscardedByTrainer,
            TriggerEvent::KnockedOut { .. } => TriggerTiming::OnKnockOut,
            TriggerEvent::StayedAsleep { .. } => TriggerTiming::Checkup,
        }
    }
}

/// 照合を待つ出来事と、宣言して使う特性の機会。状態の一部として複製・保存する。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Triggers {
    /// 照合を待つ出来事。起きた順。
    events: Vec<TriggerEvent>,
    /// 直前の番の中の行動で得た、宣言して使う特性の機会。
    opportunities: Vec<Opportunity>,
}

impl Triggers {
    /// 出来事と機会の数。
    pub(crate) fn len(&self) -> usize {
        self.events.len().saturating_add(self.opportunities.len())
    }

    /// `timing` の出来事を、起きた順に取り出す。
    fn take(&mut self, timing: TriggerTiming) -> Vec<TriggerEvent> {
        let in_time = |event: &TriggerEvent| event.timing() == timing;
        if !self.events.iter().any(in_time) {
            return Vec::new();
        }
        if self.events.iter().all(in_time) {
            return std::mem::take(&mut self.events);
        }
        let (taken, rest) = self.events.iter().partition(|event| in_time(event));
        self.events = rest;
        taken
    }
}

impl GameState {
    /// 照合に使う出来事を出す。出来事の列を作る設定にかかわらず出す。
    pub(crate) fn push_trigger_event(&mut self, event: TriggerEvent) {
        self.triggers_mut().events.push(event);
    }

    /// 場のポケモン `pokemon` のいちばん上のカードがはがれたので、それまでに受けたワザのダメージの出来事を捨てる。
    /// ダメージを受けたのは、退化する前のポケモン（公式 Q&A のディアルガ「ときをけずる」とラッキーエネルギー）。
    pub(crate) fn forget_damage(&mut self, pokemon: PokemonId) {
        self.triggers_mut().events.retain(
            |event| !matches!(event, TriggerEvent::Damaged { pokemon: damaged, .. } if *damaged == pokemon),
        );
    }
}

/// ワザのダメージの出来事 `events` を出す。ダメカンをのせる前に呼ぶ。
///
/// 「ダメージを受けたとき」の効果は、ダメージを受ける前に働いていて、照合するときにも働いているものだけが働く
/// （公式 Q&A のラッキーエネルギー、ヨノワール「ゴーストブリーチ」、ディンルーex「じゅばくのだいち」）。それで、
/// 今聞いている効果ごとに出来事を分ける。互換モードの動きは前のままで、照合するときの状態だけで決める（ダメージを
/// 与えた時点で決める C++ 版とは違う）。
pub(crate) fn push_damage(state: &mut GameState, events: Vec<TriggerEvent>) {
    let heard = match state.config().rules {
        RuleSet::Official => heard_damage(state, &events),
        RuleSet::CabtCompatible => events,
    };
    state.triggers_mut().events.extend(heard);
}

fn heard_damage(state: &GameState, events: &[TriggerEvent]) -> Vec<TriggerEvent> {
    let received =
        |event: &TriggerEvent| matches!(event, TriggerEvent::Damaged { received: true, .. });
    let Some(turn) = state.turn().filter(|_| events.iter().any(received)) else {
        return Vec::new();
    };
    let listeners = listeners(state, turn, TriggerTiming::OnDamaged);
    let mut heard = Vec::new();
    for &event in events {
        debug_assert!(misses_none(state, turn, &listeners, Occasion::Event(event)));
        let mut origins: Vec<Origin> = Vec::new();
        for listener in &listeners {
            if !origins.contains(&listener.origin)
                && listener.hears(state, Occasion::Event(event), turn)
            {
                origins.push(listener.origin);
            }
        }
        heard.extend(origins.into_iter().map(|origin| event.heard_by(origin)));
    }
    heard
}

/// 照合して働くことになった効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    origin: Origin,
    /// 「このポケモン」。プレイヤーのリスナーには無い。
    holder: Option<PokemonId>,
    effect: Effect,
    /// 効果を使ったプレイヤー。前の版の保存データには無く、そのときは `origin` のカードの持ち主とする。
    #[serde(default)]
    user: Option<PlayerId>,
    /// `user` に代わって選ぶ相手。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decider: Option<PlayerId>,
    /// 働いた出来事。
    #[serde(default)]
    event: EventFacts,
    /// エネルギーをつけたポケモンの、つけたときのいちばん上のカード。順番を待つ間に進化すると、そのポケモンは
    /// 場からいなくなり、そのポケモンへの効果は何もしない（公式 Q&A のポポッコ「ソーラーしんか」と
    /// メディカルエネルギー）。
    #[serde(default)]
    attached_to: Option<CardIdx>,
}

/// 効果が働く機会。照合のキューの出来事か、時期そのもの。
#[derive(Debug, Clone, Copy)]
enum Occasion {
    Event(TriggerEvent),
    EndOfTurn,
    Checkup,
}

impl Occasion {
    fn facts(self) -> EventFacts {
        match self {
            Occasion::Event(event) => event.facts(),
            Occasion::EndOfTurn | Occasion::Checkup => EventFacts::default(),
        }
    }

    /// エネルギーをつけた出来事なら、つけたポケモンのいちばん上のカード。
    fn attached_to(self, state: &GameState) -> Option<CardIdx> {
        let Occasion::Event(TriggerEvent::EnergyAttached { pokemon, .. }) = self else {
            return None;
        };
        field_pokemon(state, pokemon).map(|pokemon| pokemon.card())
    }
}

/// `timing` の出来事を照合し、働く効果があれば、順に行うフレームを積む。
///
/// 照合には、この時点の派生値を使う。前の段階で特性がなくなったポケモンの特性は働かない
/// （上級ガイド p.62〜63）。照合したあとで特性がなくなっても、働くことになった効果は行う
/// （ガイドに記述なし）。
pub(crate) fn queue(state: &mut GameState, timing: TriggerTiming) {
    if let Some(frame) = take_matches(state, timing) {
        state.push_frame(Frame::Trigger(frame));
    }
}

/// `player` が使った `origin` の効果で、`card` が `from` からトラッシュされたあとに呼ぶ。山札か手札からの
/// トラッシュで働く特性を持つカードなら、出来事を出す。
pub(crate) fn discarded_by_effect(
    state: &mut GameState,
    card: CardIdx,
    from: Zone,
    player: PlayerId,
    origin: Origin,
) {
    let (when, event) = match from {
        Zone::Deck => (
            TriggerWhen::DiscardedFromDeckByOpponent,
            TriggerEvent::DiscardedFromDeck { card },
        ),
        Zone::Hand => (
            TriggerWhen::DiscardedFromHandByOpponent,
            TriggerEvent::DiscardedFromHand { card },
        ),
        Zone::Active
        | Zone::Bench
        | Zone::Prizes
        | Zone::Discard
        | Zone::Stadium
        | Zone::Playing
        | Zone::LostZone => return,
    };
    let Some(instance) = state.card(card) else {
        return;
    };
    let abilities = state.catalog().abilities(instance.id()).iter();
    let mut triggers = abilities.flat_map(|ability| &ability.triggers);
    if !triggers.any(|trigger| trigger.when == when) {
        return;
    }
    let kind = |card| {
        let id = state.card(card)?.id();
        state.catalog().kind(id)?.trainer()
    };
    let counts = match origin {
        Origin::Attack(_) | Origin::Ability(_) => true,
        Origin::Trainer(card) => {
            matches!(kind(card), Some(TrainerKind::Item | TrainerKind::Supporter))
        }
        Origin::Tool(_) | Origin::Energy(_) => false,
    };
    let opponents_turn = state.turn().is_some_and(|turn| turn.player() == player);
    let owner = instance.owner();
    let negated = || {
        let derived = state.derived();
        derived.negates_out_of_play(state.catalog(), owner, instance.id(), Zone::Discard)
    };
    if counts && opponents_turn && owner != player && !negated() {
        state.push_trigger_event(event);
    }
}

/// `player` が使った `origin` の効果で、`cards` をトラッシュするなら、それで働く特性の出来事。同時にトラッシュする
/// ポケモンの特性でなくなっている特性も働かないので、トラッシュする前に呼ぶ（公式 Q&A のディグダ「ちかこうさく」と
/// アローラ ベトベトン）。出来事は、トラッシュしたあとに出す。
pub(crate) fn heard_discards(
    state: &GameState,
    cards: &[CardIdx],
    player: PlayerId,
    origin: Origin,
) -> Vec<TriggerEvent> {
    let Origin::Trainer(trainer) = origin else {
        return Vec::new();
    };
    if !state.catalog().traits_in_game().heard_when_discarded
        || state.turn().is_none_or(|turn| turn.player() != player)
    {
        return Vec::new();
    }
    let hears = |&card: &CardIdx| {
        let Some(instance) = state.card(card).filter(|card| card.owner() == player) else {
            return false;
        };
        let (id, derived, zones) = (instance.id(), state.derived(), state.zones(player));
        let mut triggers = own_discard_triggers(state, card, trainer);
        triggers.next().is_some()
            && if zones.hand().contains(&card) {
                !derived.negates_out_of_play(state.catalog(), player, id, Zone::Discard)
            } else {
                let values = derived.pokemon(card);
                values.is_some_and(PokemonDerived::abilities_active)
            }
    };
    let heard = cards.iter().copied().filter(hears);
    heard
        .map(|card| TriggerEvent::DiscardedByTrainer { card, trainer })
        .collect()
}

/// `card` の特性のうち、`trainer` の効果でトラッシュされたときに働くもの。
fn own_discard_triggers(
    state: &GameState,
    card: CardIdx,
    trainer: CardIdx,
) -> impl Iterator<Item = &Trigger> {
    let id = state.card(card).map(|card| card.id());
    let abilities = id.map_or(&[][..], |id| state.catalog().abilities(id));
    let triggers = abilities.iter().flat_map(|ability| &ability.triggers);
    triggers.filter(move |trigger| {
        matches!(trigger.when, TriggerWhen::DiscardedByOwnTrainer(name)
            if same_name(state, trainer, name))
    })
}

/// 番の中の行動か効果で起きた、ポケモンの出入り、エネルギーをつけたこと、山札からトラッシュしたことを照合する。
pub(crate) fn queue_moves(state: &mut GameState) {
    if state.triggers().events.is_empty() {
        return;
    }
    // あとに積むものを先に行う。
    queue(state, TriggerTiming::OnDiscardedFromDeck);
    if state.catalog().traits_in_game().heard_when_discarded {
        queue(state, TriggerTiming::OnDiscardedByTrainer);
    }
    queue(state, TriggerTiming::OnAttachEnergy);
    let mut events = state.triggers().events.iter();
    let evolved = events.any(|event| matches!(event, TriggerEvent::EvolvedFromHand { .. }));
    if let Some(frame) = take_matches(state, TriggerTiming::OnBenched) {
        // 選べる特性が無ければ、判断を出さずに進む。
        let ask = evolved || order_matters(state, &frame);
        state.push_frame(Frame::Trigger(frame));
        if ask {
            state.push_frame(Frame::Turn(TurnFrame::DeclaredBeforeTriggers));
        }
    }
}

/// ベンチに出したときか、バトル場とベンチを入れ替わったときに使える特性と、`frame` の効果のどちらを先にするかで、
/// 結果が変わりうるか。
///
/// `frame` の効果を先に行うと、特性が使えなくなるか（公式 Q&A の大口の沼とネオラントV）、ポケモンがきぜつする
/// とき。特性がスタジアムを動かすときも変わる。聞くかどうかで手札が相手に分からないように、両者に見えている
/// ことだけで決める。
fn order_matters(state: &GameState, frame: &TriggerFrame) -> bool {
    let Some(turn) = state.turn() else {
        return false;
    };
    let usable = |state: &GameState| declared_in_public(state, turn.player());
    let before = usable(state);
    if before.is_empty() {
        return false;
    }
    if before
        .iter()
        .any(|&choice| declared::takes_stadium(state, choice))
    {
        return true;
    }
    // 複製の上で、先に行ってみる。
    let mut after = state.clone();
    if !matches!(frame.clone().finish(&mut after), Ok(true)) {
        return true;
    }
    // ワザの途中では、特性を使い終えてからきぜつを確かめるので、きぜつしても特性は使える。
    let in_attack = state.has_frame(|frame| matches!(frame, Frame::Attack(_)));
    usable(&after) != before || !in_attack && !matches!(any_knocked_out(&after), Ok(false))
}

/// `player` が、手札の `card` で場のポケモンを進化させたあとに呼ぶ。
pub(crate) fn evolved_from_hand(state: &mut GameState, card: CardIdx, player: PlayerId) {
    open_opportunities(state, card, DeclaredWhen::Evolved);
    open_played_opportunities(state, player, card);
    if let Some(pokemon) = state.pokemon_id(card) {
        let owner = player;
        state.push_trigger_event(TriggerEvent::EvolvedFromHand { pokemon, owner });
    }
}

/// `timing` の出来事を照合し、働く効果があれば、それを順に行うフレームを返す。積むのは呼ぶ側。
pub(crate) fn take_matches(state: &mut GameState, timing: TriggerTiming) -> Option<TriggerFrame> {
    let occasions: Vec<Occasion> = match timing {
        TriggerTiming::EndOfTurn => vec![Occasion::EndOfTurn],
        TriggerTiming::Checkup => vec![Occasion::Checkup],
        TriggerTiming::OnDamaged
        | TriggerTiming::AfterAttack
        | TriggerTiming::OnKnockOut
        | TriggerTiming::OnBenched
        | TriggerTiming::OnDiscardedFromDeck
        | TriggerTiming::OnDiscardedByTrainer
        | TriggerTiming::OnAttachEnergy => state
            .triggers_mut()
            .take(timing)
            .into_iter()
            .map(Occasion::Event)
            .collect(),
    };
    if occasions.is_empty() {
        return None;
    }
    let pending = collect(state, timing, &occasions);
    (!pending.is_empty()).then(|| TriggerFrame::new(timing, pending))
}

/// ポケモンチェックで特殊状態を確かめたことで働く効果を、まだ行っていない `remaining` に足す。
pub(crate) fn add_checkup_events(
    state: &mut GameState,
    remaining: Option<TriggerFrame>,
) -> Option<TriggerFrame> {
    let events = state.triggers_mut().take(TriggerTiming::Checkup);
    if events.is_empty() {
        return remaining;
    }
    let occasions: Vec<Occasion> = events.into_iter().map(Occasion::Event).collect();
    let pending = collect(state, TriggerTiming::Checkup, &occasions);
    match remaining {
        Some(remaining) => Some(remaining.with_more(pending)),
        None if pending.is_empty() => None,
        None => Some(TriggerFrame::new(TriggerTiming::Checkup, pending)),
    }
}

/// `timing` の `occasions` のそれぞれに働く効果を、機会の順、聞いているものの順に並べる。
/// 受けている効果は、番の中かポケモンチェックの中かで働くものを選ぶ。
fn collect(state: &GameState, timing: TriggerTiming, occasions: &[Occasion]) -> Vec<Pending> {
    let Some(turn) = state.turn() else {
        return Vec::new();
    };
    let listeners = listeners(state, turn, timing);
    // 重ならない特性は、持ち主ごとに 1 匹ぶんだけ働く。同じ特性かは、名前で決める。
    let mut worked: Vec<(PlayerId, &str)> = Vec::new();
    let mut same_damage: Vec<TriggerEvent> = Vec::new();
    let mut pending = Vec::new();
    for &occasion in occasions {
        debug_assert!(misses_none(state, turn, &listeners, occasion));
        if !listeners.is_empty() {
            let event = match occasion {
                Occasion::Event(event) => Some(event),
                Occasion::EndOfTurn | Occasion::Checkup => None,
            };
            if !event.is_some_and(|event| event.is_same_damage(&same_damage)) {
                worked.clear();
                same_damage.clear();
            }
            same_damage.extend(event);
        }
        for listener in &listeners {
            let (user, holder) = (listener.user, listener.holder);
            if !listener.hears(state, occasion, turn)
                || !this_qualifies(state, &listener.trigger.effect, user, holder)
            {
                continue;
            }
            if let Some(name) = listener.once {
                if worked.contains(&(user, name)) {
                    continue;
                }
                worked.push((user, name));
            }
            pending.push(Pending {
                origin: listener.origin,
                holder,
                effect: listener.trigger.effect.clone(),
                user: Some(user),
                decider: listener.decider,
                event: occasion.facts(),
                attached_to: occasion.attached_to(state),
            });
        }
        pending.extend(of_discarded_energy(state, occasion));
        pending.extend(of_discarded_pokemon(state, occasion));
        pending.extend(of_stadium(state, occasion, turn));
    }
    pending
}

/// ワザの効果でトラッシュした特殊エネルギーの、ワザのあとに働く効果。もう付いていないので、聞いているものの
/// 中には無い。
fn of_discarded_energy(state: &GameState, occasion: Occasion) -> Vec<Pending> {
    let Occasion::Event(TriggerEvent::EnergyDiscardedByAttack { energy, pokemon }) = occasion
    else {
        return Vec::new();
    };
    let Some(card) = state.card(energy) else {
        return Vec::new();
    };
    let catalog = state.catalog();
    let triggers = catalog.special_energy(card.id()).map(|def| &def.triggers);
    triggers
        .into_iter()
        .flatten()
        .filter(|trigger| matches!(trigger.when, TriggerWhen::DiscardedByHoldersAttack(_)))
        .map(|trigger| Pending {
            origin: Origin::Energy(energy),
            holder: Some(pokemon),
            effect: trigger.effect.clone(),
            user: Some(card.owner()),
            decider: None,
            event: occasion.facts(),
            attached_to: None,
        })
        .collect()
}

/// 山札か手札からトラッシュされたポケモンの、それで働く特性。場にいないので「このポケモン」は無い。特性がなくなって
/// いるかは、出来事を出すとき（[`discarded_by_effect`]、[`heard_discards`]）に見る。
fn of_discarded_pokemon(state: &GameState, occasion: Occasion) -> Vec<Pending> {
    let Occasion::Event(event) = occasion else {
        return Vec::new();
    };
    let (card, triggers): (_, Vec<&Trigger>) = match event {
        TriggerEvent::DiscardedFromDeck { card } => {
            let when = TriggerWhen::DiscardedFromDeckByOpponent;
            (card, triggers_at(state, card, when).collect())
        }
        TriggerEvent::DiscardedFromHand { card } => {
            let when = TriggerWhen::DiscardedFromHandByOpponent;
            (card, triggers_at(state, card, when).collect())
        }
        TriggerEvent::DiscardedByTrainer { card, trainer } => {
            (card, own_discard_triggers(state, card, trainer).collect())
        }
        TriggerEvent::Damaged { .. }
        | TriggerEvent::BasicPutOnBench { .. }
        | TriggerEvent::Benched { .. }
        | TriggerEvent::Retreated { .. }
        | TriggerEvent::EvolvedFromHand { .. }
        | TriggerEvent::EnergyAttached { .. }
        | TriggerEvent::EnergyDiscardedByAttack { .. }
        | TriggerEvent::StayedAsleep { .. }
        | TriggerEvent::KnockedOut { .. } => return Vec::new(),
    };
    let Some(owner) = state.card(card).map(|card| card.owner()) else {
        return Vec::new();
    };
    triggers
        .into_iter()
        .map(|trigger| Pending {
            origin: Origin::Ability(card),
            holder: None,
            effect: trigger.effect.clone(),
            user: Some(owner),
            decider: None,
            event: occasion.facts(),
            attached_to: None,
        })
        .collect()
}

/// `card` の特性のうち、`when` に働くもの。
fn triggers_at(
    state: &GameState,
    card: CardIdx,
    when: TriggerWhen,
) -> impl Iterator<Item = &Trigger> {
    let id = state.card(card).map(|card| card.id());
    let abilities = id.map_or(&[][..], |id| state.catalog().abilities(id));
    let triggers = abilities.iter().flat_map(|ability| &ability.triggers);
    triggers.filter(move |trigger| trigger.when == when)
}

/// 場のスタジアムの、出来事に合わせて働く効果。効果を使うのは出来事のポケモンの持ち主で、「このポケモン」は
/// 出来事のポケモン。
fn of_stadium(state: &GameState, occasion: Occasion, turn: TurnInfo) -> Vec<Pending> {
    let event = match occasion {
        Occasion::Event(event) => event,
        Occasion::Checkup => return stadium_at_checkup(state),
        Occasion::EndOfTurn => return Vec::new(),
    };
    let (TriggerEvent::BasicPutOnBench { pokemon, owner, .. }
    | TriggerEvent::Benched { pokemon, owner, .. }
    | TriggerEvent::EvolvedFromHand { pokemon, owner }
    | TriggerEvent::EnergyAttached {
        pokemon,
        owner,
        from_hand: Some(_),
    }) = event
    else {
        return Vec::new();
    };
    let user = turn.player();
    let own_turn = owner == user;
    let hears = |trigger: &&Trigger| match (event, trigger.when) {
        (TriggerEvent::BasicPutOnBench { .. }, TriggerWhen::BasicPutOnBench { except }) => {
            own_turn && except.is_none_or(|except| !is_of_type(state, pokemon, except))
        }
        (TriggerEvent::BasicPutOnBench { from_hand, .. }, TriggerWhen::BasicPlayedToBench) => {
            from_hand
        }
        (TriggerEvent::Benched { .. }, TriggerWhen::OwnActiveBenched) => own_turn,
        (TriggerEvent::EnergyAttached { .. }, TriggerWhen::EnergyAttachedFromHand(of)) => {
            is_about(state, None, user, of, pokemon, owner)
                && this_qualifies(state, &trigger.effect, owner, Some(pokemon))
        }
        (TriggerEvent::EvolvedFromHand { .. }, TriggerWhen::EvolvedFromHand(of)) => {
            own_turn && is_about(state, None, user, of, pokemon, owner)
        }
        (
            _,
            TriggerWhen::Damaged
            | TriggerWhen::DamagedInActiveByOpponent
            | TriggerWhen::DamagedByOpponent
            | TriggerWhen::OwnDamagedInActiveByOpponent(_)
            | TriggerWhen::OwnNamedDamagedInActiveByOpponent(_)
            | TriggerWhen::OpponentsActiveBenched(_)
            | TriggerWhen::OpponentRetreated
            | TriggerWhen::EnergyAttachedFromHand(_)
            | TriggerWhen::EnergyOfAttachedFromHand(_)
            | TriggerWhen::EvolvedFromHand(_)
            | TriggerWhen::BasicPutOnBench { .. }
            | TriggerWhen::BasicPlayedToBench
            | TriggerWhen::OwnActiveBenched
            | TriggerWhen::EnergyAttached(_)
            | TriggerWhen::AttachedFromHand(_)
            | TriggerWhen::DiscardedByHoldersAttack(_)
            | TriggerWhen::DiscardedFromDeckByOpponent
            | TriggerWhen::DiscardedFromHandByOpponent
            | TriggerWhen::DiscardedByOwnTrainer(_)
            | TriggerWhen::EndOfTurn(_)
            | TriggerWhen::Checkup
            | TriggerWhen::StayedAsleep
            | TriggerWhen::KnockedOut { .. },
        ) => false,
    };
    let pending: Vec<Pending> = PlayerId::ALL
        .into_iter()
        .filter_map(|player| state.zones(player).stadium())
        .filter_map(|stadium| Some((stadium, state.card(stadium)?.id())))
        .flat_map(|(stadium, id)| {
            let triggers = state.catalog().trainer_triggers(id).iter();
            triggers.filter(hears).map(move |trigger| Pending {
                origin: Origin::Trainer(stadium),
                holder: Some(pokemon),
                effect: trigger.effect.clone(),
                user: Some(owner),
                decider: None,
                event: occasion.facts(),
                attached_to: occasion.attached_to(state),
            })
        })
        .collect();
    unless_negated(state, pending)
}

/// スタジアムの効果 `pending` を、スタジアムの効果がなくなっていれば捨てる。
fn unless_negated(state: &GameState, pending: Vec<Pending>) -> Vec<Pending> {
    if pending.is_empty() || state.derived().stadiums_negated() {
        return Vec::new();
    }
    pending
}

/// 場のスタジアムの、ポケモンチェックのたびに働く効果。使うのはスタジアムの持ち主。
fn stadium_at_checkup(state: &GameState) -> Vec<Pending> {
    let stadiums = PlayerId::ALL.into_iter();
    let stadiums = stadiums.filter_map(|player| Some((player, state.zones(player).stadium()?)));
    let triggers = stadiums.flat_map(|(owner, stadium)| {
        let id = state.card(stadium).map(|card| card.id());
        let triggers = id.map(|id| state.catalog().trainer_triggers(id));
        let triggers = triggers.unwrap_or_default().iter();
        triggers.map(move |trigger| (owner, stadium, trigger))
    });
    let pending = triggers
        .filter(|(.., trigger)| trigger.when == TriggerWhen::Checkup)
        .map(|(owner, stadium, trigger)| Pending {
            origin: Origin::Trainer(stadium),
            holder: None,
            effect: trigger.effect.clone(),
            user: Some(owner),
            decider: None,
            event: Occasion::Checkup.facts(),
            attached_to: None,
        });
    unless_negated(state, pending.collect())
}

/// 出来事を聞いているもの。特性か、場のポケモンかプレイヤーの期限付きのリスナー。
struct Listener<'a> {
    /// 「このポケモン」。プレイヤーのリスナーには無い。
    holder: Option<PokemonId>,
    /// 効果を使ったプレイヤー。「自分」「相手」をこのプレイヤーから見る。
    user: PlayerId,
    /// `user` に代わって選ぶ相手。
    decider: Option<PlayerId>,
    origin: Origin,
    trigger: &'a Trigger,
    /// 重ならない特性なら、その名前。
    once: Option<&'a str>,
}

/// `timing` の出来事を、今聞いているもの。番のプレイヤー、相手の順に、バトル場、ベンチの順で、特性（表記の順）、
/// 付いているどうぐ（つけた順）、付いている特殊エネルギー（つけた順）、受けたリスナー（受けた順）、そのあとに
/// プレイヤーのリスナー（使った順）と並べる。
/// 並びは順番を選ぶ判断の選択肢の並びにだけ使う。
///
/// ほとんどの出来事は、聞くものが場に無い。聞くものがあるときだけ、なくなっているかを派生値で見る。
fn listeners(state: &GameState, turn: TurnInfo, timing: TriggerTiming) -> Vec<Listener<'_>> {
    let in_time = move |trigger: &&Trigger| trigger.when.timing() == timing;
    // 対戦のどのカードも聞かない時期なら、場のカードを調べない。
    let heard = state.catalog().heard_timings();
    let by_ability = heard.abilities.contains(timing);
    let by_tool = heard.trainers.contains(timing);
    let by_energy = heard.energies.contains(timing);
    listeners_among(state, turn, [by_ability, by_tool, by_energy], in_time)
}

/// `listeners` が、時期で絞らずに照合したときに `occasion` を聞くものを、すべて含むか。[`TriggerWhen::timing`] の誤りと、
/// [`HeardTimings`](crate::catalog::HeardTimings) の漏れを見つける。
fn misses_none(
    state: &GameState,
    turn: TurnInfo,
    listeners: &[Listener<'_>],
    occasion: Occasion,
) -> bool {
    let all = listeners_among(state, turn, [true; 3], |_| true);
    let hears = |listener: &&Listener<'_>| listener.hears(state, occasion, turn);
    let same = |(a, b): (&Listener<'_>, &Listener<'_>)| {
        a.origin == b.origin && a.holder == b.holder && std::ptr::eq(a.trigger, b.trigger)
    };
    let (heard, expected) = (listeners.iter().filter(hears), all.iter().filter(hears));
    heard.clone().count() == expected.clone().count() && heard.zip(expected).all(same)
}

/// 今聞いているもののうち、`in_time` に当てはまるもの。特性、どうぐ、特殊エネルギーは、調べるものだけを `true` にする。
#[inline]
fn listeners_among<'a>(
    state: &'a GameState,
    turn: TurnInfo,
    [by_ability, by_tool, by_energy]: [bool; 3],
    in_time: impl Fn(&&Trigger) -> bool + Copy,
) -> Vec<Listener<'a>> {
    let phase = state.phase();
    let mut listeners = Vec::new();
    let by_effect = state.effects().has_any() || !state.player_listeners().is_empty();
    if !(by_ability || by_tool || by_energy || by_effect) {
        return listeners;
    }
    for player in [turn.player(), turn.player().opponent()] {
        for pokemon in state.zones(player).field() {
            let card = pokemon.card();
            let id = pokemon.id();
            let holder = Some(id);
            for of in state.text_cards(pokemon).take_while(|_| by_ability) {
                let Some(instance) = state.card(of) else {
                    continue;
                };
                for ability in state.catalog().abilities(instance.id()) {
                    let is_active = || {
                        state
                            .derived()
                            .pokemon(card)
                            .is_some_and(PokemonDerived::abilities_active)
                    };
                    if !ability.triggers.iter().any(|t| in_time(&t)) || !is_active() {
                        continue;
                    }
                    // 「このカードを手札から出して進化させたとき」は、BREAK進化のカードを出したときには働かない
                    // （`declared`）。
                    let of_this_card = TriggerWhen::EvolvedFromHand(TriggerPokemon::This);
                    let triggers = ability.triggers.iter().filter(in_time);
                    let triggers = triggers.filter(|t| of == card || t.when != of_this_card);
                    listeners.extend(triggers.map(|trigger| Listener {
                        holder,
                        user: player,
                        decider: None,
                        origin: Origin::Ability(card),
                        trigger,
                        once: ability.triggers_once.then_some(ability.name.as_str()),
                    }));
                }
            }
            for &tool in pokemon.tools().iter().take_while(|_| by_tool) {
                let Some(instance) = state.card(tool) else {
                    continue;
                };
                let triggers = state.catalog().trainer_triggers(instance.id());
                let is_negated = || {
                    state
                        .derived()
                        .pokemon(card)
                        .is_some_and(|values| values.tool_negated(tool))
                };
                if !triggers.iter().any(|t| in_time(&t)) || is_negated() {
                    continue;
                }
                listeners.extend(triggers.iter().filter(in_time).map(|trigger| Listener {
                    holder,
                    user: player,
                    decider: None,
                    origin: Origin::Tool(tool),
                    trigger,
                    once: None,
                }));
            }
            for &energy in pokemon.energies().iter().take_while(|_| by_energy) {
                let def =
                    (state.card(energy)).and_then(|card| state.catalog().special_energy(card.id()));
                let Some(def) = def.filter(|def| def.triggers.iter().any(|t| in_time(&t))) else {
                    continue;
                };
                let is_negated = state
                    .derived()
                    .pokemon(card)
                    .is_some_and(PokemonDerived::special_energy_negated);
                if is_negated {
                    continue;
                }
                listeners.extend(def.triggers.iter().filter(in_time).map(|trigger| Listener {
                    holder,
                    user: player,
                    decider: None,
                    origin: Origin::Energy(energy),
                    trigger,
                    once: None,
                }));
            }
            listeners.extend(
                state
                    .listeners_on(id, phase)
                    .filter(|(trigger, ..)| in_time(trigger))
                    .map(|(trigger, origin, user)| Listener {
                        holder,
                        user,
                        decider: None,
                        origin,
                        trigger,
                        once: None,
                    }),
            );
        }
        let own = state.listeners_of(player, phase);
        let own = own.filter(|(trigger, ..)| in_time(trigger));
        listeners.extend(own.map(|(trigger, origin, decider)| Listener {
            holder: None,
            user: player,
            decider,
            origin,
            trigger,
            once: None,
        }));
    }
    listeners
}

/// 効果の全体にかかる条件のうち、「このポケモン」だけで決まるもの（「このポケモンがバトル場にいるかぎり」など）を
/// 満たすか。満たさなければ働かないので、順番を選ぶものにも数えない。
fn this_qualifies(
    state: &GameState,
    effect: &Effect,
    user: PlayerId,
    holder: Option<PokemonId>,
) -> bool {
    let Effect::If {
        cond,
        otherwise: None,
        ..
    } = effect
    else {
        return true;
    };
    let conds = if let Cond::And(conds) = cond {
        conds.as_slice()
    } else {
        std::slice::from_ref(cond)
    };
    conds
        .iter()
        .filter(|cond| {
            matches!(
                cond,
                Cond::IsActive(Target::This) | Cond::Matches(Target::This, _)
            )
        })
        .all(|cond| holds_now(state, cond, user, holder))
}

impl Listener<'_> {
    fn hears(&self, state: &GameState, occasion: Occasion, turn: TurnInfo) -> bool {
        if let Occasion::Event(TriggerEvent::Damaged {
            heard_by: Some(origin),
            ..
        }) = occasion
            && origin != self.origin
        {
            return false;
        }
        match self.trigger.when {
            TriggerWhen::Damaged => matches!(
                occasion,
                Occasion::Event(TriggerEvent::Damaged { pokemon, received: true, .. })
                    if Some(pokemon) == self.holder
            ),
            TriggerWhen::DamagedInActiveByOpponent => matches!(
                occasion,
                Occasion::Event(TriggerEvent::Damaged {
                    pokemon,
                    received: true,
                    in_active_by_opponent: true,
                    ..
                }) if Some(pokemon) == self.holder
            ),
            TriggerWhen::DamagedByOpponent => matches!(
                occasion,
                Occasion::Event(TriggerEvent::Damaged {
                    pokemon,
                    received: true,
                    by_opponent: true,
                    ..
                }) if Some(pokemon) == self.holder
            ),
            TriggerWhen::OwnDamagedInActiveByOpponent(wanted) => {
                // ワザを使うのは番のプレイヤーなので、受けたのは相手の番の、自分のポケモン。
                matches!(
                    occasion,
                    Occasion::Event(TriggerEvent::Damaged {
                        pokemon,
                        received: true,
                        in_active_by_opponent: true,
                        ..
                    }) if turn.player() != self.user && is_of_type(state, pokemon, wanted)
                )
            }
            TriggerWhen::OwnNamedDamagedInActiveByOpponent(names) => {
                let Occasion::Event(TriggerEvent::Damaged {
                    pokemon,
                    received: true,
                    in_active_by_opponent: true,
                    ..
                }) = occasion
                else {
                    return false;
                };
                let named = |name| {
                    field_pokemon(state, pokemon)
                        .is_some_and(|pokemon| same_name(state, pokemon.card(), name))
                };
                turn.player() != self.user && names.into_iter().any(named)
            }
            TriggerWhen::OpponentRetreated => matches!(
                occasion,
                Occasion::Event(TriggerEvent::Retreated { owner, .. })
                    if owner != self.user && turn.player() == owner
            ),
            TriggerWhen::OpponentsActiveBenched(position) => {
                let Occasion::Event(TriggerEvent::Benched { owner, facing, .. }) = occasion else {
                    return false;
                };
                let in_active = facing.is_some() && facing == self.holder;
                owner != self.user
                    && turn.player() == owner
                    && match position {
                        Position::Any => true,
                        Position::Active => in_active,
                        Position::Bench => !in_active,
                    }
            }
            // スタジアムだけが持つ（[`of_stadium`]）。
            TriggerWhen::BasicPutOnBench { .. }
            | TriggerWhen::BasicPlayedToBench
            | TriggerWhen::OwnActiveBenched => false,
            TriggerWhen::EnergyOfAttachedFromHand(wanted) => {
                let Occasion::Event(TriggerEvent::EnergyAttached {
                    pokemon,
                    from_hand: Some(AttachedFromHand { energy, .. }),
                    ..
                }) = occasion
                else {
                    return false;
                };
                let filter = CardFilter::EnergyOf(wanted);
                Some(pokemon) == self.holder && matches_filter(state, energy, &filter)
            }
            TriggerWhen::EnergyAttachedFromHand(to) => matches!(
                occasion,
                Occasion::Event(TriggerEvent::EnergyAttached {
                    pokemon,
                    owner,
                    from_hand: Some(_),
                }) if self.is_about(state, to, pokemon, owner)
            ),
            TriggerWhen::EvolvedFromHand(of) => matches!(
                occasion,
                Occasion::Event(TriggerEvent::EvolvedFromHand { pokemon, owner })
                    if self.is_about(state, of, pokemon, owner)
            ),
            TriggerWhen::EnergyAttached(to) => {
                let Occasion::Event(TriggerEvent::EnergyAttached { pokemon, owner, .. }) = occasion
                else {
                    return false;
                };
                self.is_about(state, to, pokemon, owner)
            }
            TriggerWhen::AttachedFromHand(to) => {
                let Occasion::Event(TriggerEvent::EnergyAttached {
                    pokemon,
                    from_hand: Some(attached),
                    ..
                }) = occasion
                else {
                    return false;
                };
                Some(pokemon) == self.holder
                    && attached.energy == self.origin.card()
                    && match to {
                        AttachedTo::Any => true,
                        AttachedTo::Bench => attached.benched,
                        AttachedTo::Active => !attached.benched,
                        AttachedTo::OfType(wanted) => is_of_type(state, pokemon, wanted),
                    }
            }
            // もう付いていないので、[`of_discarded_energy`] で照合する。
            TriggerWhen::DiscardedByHoldersAttack(_) => false,
            // 場のポケモンではない（[`of_discarded_pokemon`]）。
            TriggerWhen::DiscardedFromDeckByOpponent
            | TriggerWhen::DiscardedFromHandByOpponent
            | TriggerWhen::DiscardedByOwnTrainer(_) => false,
            TriggerWhen::EndOfTurn(whose) => {
                matches!(occasion, Occasion::EndOfTurn) && is_whose(whose, self.user, turn.player())
            }
            TriggerWhen::Checkup => matches!(occasion, Occasion::Checkup),
            TriggerWhen::StayedAsleep => matches!(
                occasion,
                Occasion::Event(TriggerEvent::StayedAsleep { pokemon })
                    if Some(pokemon) == self.holder
            ),
            TriggerWhen::KnockedOut { pokemon: of, when } => {
                let Occasion::Event(TriggerEvent::KnockedOut {
                    pokemon,
                    owner,
                    attack,
                }) = occasion
                else {
                    return false;
                };
                self.is_about(state, of, pokemon, owner)
                    && when.holds(state.catalog(), attack, owner)
            }
        }
    }

    /// 出来事が起きた、`owner` の場のポケモン `pokemon` が、`wanted` のポケモンか。
    fn is_about(
        &self,
        state: &GameState,
        wanted: TriggerPokemon,
        pokemon: PokemonId,
        owner: PlayerId,
    ) -> bool {
        is_about(state, self.holder, self.user, wanted, pokemon, owner)
    }
}

/// 出来事が起きた、`owner` の場のポケモン `pokemon` が、`wanted` のポケモンか。`wanted` は、「このポケモン」が
/// `holder` で、`user` が使う効果のもの。
fn is_about(
    state: &GameState,
    holder: Option<PokemonId>,
    user: PlayerId,
    wanted: TriggerPokemon,
    pokemon: PokemonId,
    owner: PlayerId,
) -> bool {
    match wanted {
        TriggerPokemon::This => Some(pokemon) == holder,
        TriggerPokemon::Field(whose) => is_whose(whose, user, owner),
        TriggerPokemon::Active(whose) => {
            let active = state.zones(owner).active();
            is_whose(whose, user, owner) && active.is_some_and(|p| p.id() == pokemon)
        }
        TriggerPokemon::OfType(whose, wanted) => {
            is_whose(whose, user, owner) && is_of_type(state, pokemon, wanted)
        }
        TriggerPokemon::ExceptType(whose, except) => {
            is_whose(whose, user, owner) && !is_of_type(state, pokemon, except)
        }
        TriggerPokemon::WithTag(whose, tag) => {
            let on_field = field_pokemon(state, pokemon);
            is_whose(whose, user, owner)
                && on_field.is_some_and(|pokemon| pokemon_has_tag(state, pokemon, tag))
        }
    }
}

/// 場のポケモン `pokemon` が、このタイプか。
fn is_of_type(state: &GameState, pokemon: PokemonId, wanted: EnergyType) -> bool {
    field_pokemon(state, pokemon)
        .and_then(|pokemon| state.derived().pokemon(pokemon.card()))
        .is_some_and(|values| values.types().contains(&wanted))
}

/// `player` が、`user` から見て `whose` のプレイヤーか。
fn is_whose(whose: Whose, user: PlayerId, player: PlayerId) -> bool {
    match whose {
        Whose::Own => player == user,
        Whose::Opponent => player != user,
        Whose::Both => true,
    }
}

#[cfg(test)]
mod tests;
