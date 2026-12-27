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
use crate::catalog::{AttachedTo, Trigger, TriggerPokemon, TriggerWhen, Whose};
use crate::config::RuleSet;
use crate::derived::PokemonDerived;
use crate::effect::{Effect, field_pokemon};
use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::knockout::AttackKnockOut;
use crate::stack::Frame;
use crate::state::GameState;
use crate::turn::TurnInfo;

pub(crate) use declared::{
    Opportunity, clear_opportunities, declared_choices, open_move_opportunities,
    open_opportunities, use_declared,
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
    /// 番の終わり。
    EndOfTurn,
    /// 番の後のポケモンチェック。
    Checkup,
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
    },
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

impl TriggerEvent {
    fn timing(self) -> TriggerTiming {
        match self {
            TriggerEvent::Damaged { .. } => TriggerTiming::OnDamaged,
            TriggerEvent::EnergyAttached { .. } => TriggerTiming::OnAttachEnergy,
            TriggerEvent::EnergyDiscardedByAttack { .. } => TriggerTiming::AfterAttack,
            TriggerEvent::KnockedOut { .. } => TriggerTiming::OnKnockOut,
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
        if self.events.is_empty() {
            return Vec::new();
        }
        let (taken, rest) = self
            .events
            .iter()
            .partition(|event| event.timing() == timing);
        self.events = rest;
        taken
    }
}

impl GameState {
    /// 照合に使う出来事を出す。出来事の列を作る設定にかかわらず出す。
    pub(crate) fn push_trigger_event(&mut self, event: TriggerEvent) {
        self.triggers_mut().events.push(event);
    }
}

/// 照合して働くことになった効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Pending {
    origin: Origin,
    /// 「このポケモン」。
    holder: PokemonId,
    effect: Effect,
    /// 効果を使ったプレイヤー。前の版の保存データには無く、そのときは `origin` のカードの持ち主とする。
    #[serde(default)]
    user: Option<PlayerId>,
}

/// 効果が働く機会。照合のキューの出来事か、時期そのもの。
#[derive(Debug, Clone, Copy)]
enum Occasion {
    Event(TriggerEvent),
    EndOfTurn,
    Checkup,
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

/// `timing` の出来事を照合し、働く効果があれば、それを順に行うフレームを返す。積むのは呼ぶ側。
pub(crate) fn take_matches(state: &mut GameState, timing: TriggerTiming) -> Option<TriggerFrame> {
    let occasions: Vec<Occasion> = match timing {
        TriggerTiming::EndOfTurn => vec![Occasion::EndOfTurn],
        TriggerTiming::Checkup => vec![Occasion::Checkup],
        TriggerTiming::OnDamaged
        | TriggerTiming::AfterAttack
        | TriggerTiming::OnKnockOut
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
    let pending = collect(state, &occasions);
    (!pending.is_empty()).then(|| TriggerFrame::new(timing, pending))
}

/// `occasions` のそれぞれに働く効果を、機会の順、聞いているものの順に並べる。
/// 受けている効果は、番の中かポケモンチェックの中かで働くものを選ぶ。
fn collect(state: &GameState, occasions: &[Occasion]) -> Vec<Pending> {
    let Some(turn) = state.turn() else {
        return Vec::new();
    };
    let listeners = listeners(state, turn);
    occasions
        .iter()
        .flat_map(|&occasion| {
            let heard = listeners
                .iter()
                .filter(|listener| listener.hears(state, occasion, turn))
                .map(|listener| Pending {
                    origin: listener.origin,
                    holder: listener.holder,
                    effect: listener.trigger.effect.clone(),
                    user: Some(listener.user),
                });
            heard
                .chain(of_discarded_energy(state, occasion))
                .collect::<Vec<_>>()
        })
        .collect()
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
            holder: pokemon,
            effect: trigger.effect.clone(),
            user: Some(card.owner()),
        })
        .collect()
}

/// 出来事を聞いているもの。特性か、場のポケモンにかけた期限付きのリスナー。
struct Listener<'a> {
    /// 「このポケモン」。
    holder: PokemonId,
    /// 効果を使ったプレイヤー。「自分」「相手」をこのプレイヤーから見る。
    user: PlayerId,
    origin: Origin,
    trigger: &'a Trigger,
}

/// 今聞いているもの。番のプレイヤー、相手の順に、バトル場、ベンチの順で、特性（表記の順）、
/// 付いているどうぐ（つけた順）、付いている特殊エネルギー（つけた順）、受けたリスナー（受けた順）と並べる。
/// 並びは順番を選ぶ判断の選択肢の並びにだけ使う。
fn listeners(state: &GameState, turn: TurnInfo) -> Vec<Listener<'_>> {
    let phase = state.phase();
    let special_energy = state.derived().special_energy_in_play();
    let mut listeners = Vec::new();
    for player in [turn.player(), turn.player().opponent()] {
        for pokemon in state.zones(player).field() {
            let card = pokemon.card();
            let holder = pokemon.id();
            if let Some(instance) = state.card(card) {
                for ability in state.catalog().abilities(instance.id()) {
                    let is_active = || {
                        state
                            .derived()
                            .pokemon(card)
                            .is_some_and(PokemonDerived::abilities_active)
                    };
                    if ability.triggers.is_empty() || !is_active() {
                        continue;
                    }
                    listeners.extend(ability.triggers.iter().map(|trigger| Listener {
                        holder,
                        user: player,
                        origin: Origin::Ability(card),
                        trigger,
                    }));
                }
            }
            for &tool in pokemon.tools() {
                let Some(instance) = state.card(tool) else {
                    continue;
                };
                let triggers = state.catalog().tool_triggers(instance.id());
                let is_negated = || {
                    state
                        .derived()
                        .pokemon(card)
                        .is_some_and(PokemonDerived::tools_negated)
                };
                if triggers.is_empty() || is_negated() {
                    continue;
                }
                listeners.extend(triggers.iter().map(|trigger| Listener {
                    holder,
                    user: player,
                    origin: Origin::Tool(tool),
                    trigger,
                }));
            }
            let energies = if special_energy {
                pokemon.energies()
            } else {
                &[]
            };
            for &energy in energies {
                let def =
                    (state.card(energy)).and_then(|card| state.catalog().special_energy(card.id()));
                let Some(def) = def.filter(|def| !def.triggers.is_empty()) else {
                    continue;
                };
                let is_negated = state
                    .derived()
                    .pokemon(card)
                    .is_some_and(PokemonDerived::special_energy_negated);
                if is_negated {
                    continue;
                }
                listeners.extend(def.triggers.iter().map(|trigger| Listener {
                    holder,
                    user: player,
                    origin: Origin::Energy(energy),
                    trigger,
                }));
            }
            listeners.extend(
                state
                    .listeners_on(holder, phase)
                    .map(|(trigger, origin, user)| Listener {
                        holder,
                        user,
                        origin,
                        trigger,
                    }),
            );
        }
    }
    listeners
}

impl Listener<'_> {
    fn hears(&self, state: &GameState, occasion: Occasion, turn: TurnInfo) -> bool {
        match self.trigger.when {
            TriggerWhen::Damaged => matches!(
                occasion,
                Occasion::Event(TriggerEvent::Damaged { pokemon, received: true, .. })
                    if pokemon == self.holder
            ),
            TriggerWhen::DamagedInActiveByOpponent => matches!(
                occasion,
                Occasion::Event(TriggerEvent::Damaged {
                    pokemon,
                    received: true,
                    in_active_by_opponent: true,
                }) if pokemon == self.holder
            ),
            TriggerWhen::EnergyAttached(to) => {
                let Occasion::Event(TriggerEvent::EnergyAttached { pokemon, owner, .. }) = occasion
                else {
                    return false;
                };
                match to {
                    TriggerPokemon::This => pokemon == self.holder,
                    TriggerPokemon::Field(whose) => is_whose(whose, self.user, owner),
                }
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
                let of_type = |wanted| {
                    field_pokemon(state, pokemon)
                        .and_then(|pokemon| state.derived().pokemon(pokemon.card()))
                        .is_some_and(|values| values.types().contains(&wanted))
                };
                pokemon == self.holder
                    && attached.energy == self.origin.card()
                    && match to {
                        AttachedTo::Any => true,
                        AttachedTo::Bench => attached.benched,
                        AttachedTo::OfType(wanted) => of_type(wanted),
                    }
            }
            // もう付いていないので、[`of_discarded_energy`] で照合する。
            TriggerWhen::DiscardedByHoldersAttack(_) => false,
            TriggerWhen::EndOfTurn(whose) => {
                matches!(occasion, Occasion::EndOfTurn) && is_whose(whose, self.user, turn.player())
            }
            TriggerWhen::Checkup => matches!(occasion, Occasion::Checkup),
            TriggerWhen::KnockedOut { pokemon: of, when } => {
                let Occasion::Event(TriggerEvent::KnockedOut {
                    pokemon,
                    owner,
                    attack,
                }) = occasion
                else {
                    return false;
                };
                let whose = match of {
                    TriggerPokemon::This => pokemon == self.holder,
                    TriggerPokemon::Field(whose) => is_whose(whose, self.user, owner),
                };
                whose && when.holds(attack, owner)
            }
        }
    }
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
