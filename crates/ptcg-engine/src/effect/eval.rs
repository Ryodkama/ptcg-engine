//! 効果の木の式と条件を、今の盤面で求める。状態は変えない。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::card::CardInstance;
use crate::catalog::{CardKind, CardTag, EnergyType, Stage};
use crate::derived::{EnergyUnit, PokemonDerived};
use crate::history::Happening;
use crate::ids::{CardId, CardIdx, PlayerId, PokemonId};
use crate::state::GameState;
use crate::turn::evolution_timing_allows;
use crate::zones::{FieldPokemon, Zone};

use super::tree::{
    CardFilter, CardSource, CardZone, Cmp, Cond, Expr, PlayerSpec, PokemonFilter, PokemonGroup,
    Target, Var,
};

/// 変数に入れた値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Value {
    /// カード。並びは見た順か選んだ順。
    Cards(Vec<CardIdx>),
    /// 場のポケモン。並びは選んだ順。
    Pokemon(Vec<PokemonId>),
    /// 取り除いたダメカンの数。
    Counters(u32),
    /// コインの結果。
    Coins {
        /// オモテの数。
        heads: u32,
        /// ウラの数。
        tails: u32,
    },
}

impl Cmp {
    /// `a` と `b` が、この比べ方を満たすか。
    pub(super) fn holds(self, a: u32, b: u32) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Ne => a != b,
            Cmp::Lt => a < b,
            Cmp::Le => a <= b,
            Cmp::Gt => a > b,
            Cmp::Ge => a >= b,
        }
    }
}

/// 1 つの効果の解決の中の変数。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Vars(BTreeMap<Var, Value>);

impl Vars {
    pub(crate) fn set(&mut self, var: Var, value: Value) {
        self.0.insert(var, value);
    }

    pub(crate) fn clear(&mut self, var: Var) {
        self.0.remove(&var);
    }

    /// 変数に入れたカード。カードでないか、入れていなければ空。
    pub(crate) fn cards(&self, var: Var) -> &[CardIdx] {
        match self.0.get(&var) {
            Some(Value::Cards(cards)) => cards,
            Some(Value::Pokemon(_) | Value::Counters(_) | Value::Coins { .. }) | None => &[],
        }
    }

    /// カードを入れた変数。1 枚も選ばなかったものも含む。
    pub(crate) fn card_vars(&self) -> Vec<Var> {
        let is_cards = |value: &Value| match value {
            Value::Cards(_) => true,
            Value::Pokemon(_) | Value::Counters(_) | Value::Coins { .. } => false,
        };
        self.0
            .iter()
            .filter(|(_, value)| is_cards(value))
            .map(|(&var, _)| var)
            .collect()
    }

    /// 変数に入れたポケモン。ポケモンでないか、入れていなければ空。
    pub(crate) fn pokemon(&self, var: Var) -> &[PokemonId] {
        match self.0.get(&var) {
            Some(Value::Pokemon(pokemon)) => pokemon,
            Some(Value::Cards(_) | Value::Counters(_) | Value::Coins { .. }) | None => &[],
        }
    }

    /// 変数に入れたコインのオモテとウラの数。コインでないか、入れていなければ 0。
    pub(crate) fn coins(&self, var: Var) -> (u32, u32) {
        match self.0.get(&var) {
            Some(&Value::Coins { heads, tails }) => (heads, tails),
            Some(Value::Cards(_) | Value::Pokemon(_) | Value::Counters(_)) | None => (0, 0),
        }
    }

    /// 変数に入れたものの数。取り除いたダメカンなら、その数。
    fn count(&self, var: Var) -> u32 {
        let len = |len: usize| u32::try_from(len).unwrap_or(u32::MAX);
        match self.0.get(&var) {
            Some(Value::Cards(cards)) => len(cards.len()),
            Some(Value::Pokemon(pokemon)) => len(pokemon.len()),
            Some(&Value::Coins { heads, tails }) => heads.saturating_add(tails),
            Some(&Value::Counters(counters)) => counters,
            None => 0,
        }
    }
}

/// 式と条件を求めるときの文脈。効果を使ったプレイヤーと出どころのポケモン、変数。
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub(crate) state: &'a GameState,
    pub(crate) owner: PlayerId,
    pub(crate) pokemon: Option<PokemonId>,
    pub(crate) vars: &'a Vars,
    /// 手札から使おうとしているトレーナーズ。使うと手札を離れるので、手札のカードに数えない。
    pub(crate) playing: Option<CardIdx>,
    /// 効果を持つカード。使う前の判定では `None`。
    pub(crate) source: Option<CardIdx>,
}

impl<'a> Scope<'a> {
    pub(crate) fn player(&self, spec: PlayerSpec) -> PlayerId {
        match spec {
            PlayerSpec::You => self.owner,
            PlayerSpec::Opponent => self.owner.opponent(),
        }
    }

    /// `player` の手札のうち、使おうとしているトレーナーズを除いたもの。
    fn hand(&self, player: PlayerSpec) -> impl Iterator<Item = CardIdx> + 'a {
        let playing = self.playing;
        let hand = self.state.zones(self.player(player)).hand();
        hand.iter()
            .copied()
            .filter(move |&card| Some(card) != playing)
    }

    /// 対象の場のポケモン。今は場にいないものは除く。
    pub(crate) fn targets(&self, target: Target) -> Vec<&'a FieldPokemon> {
        let state = self.state;
        match target {
            Target::This => self
                .pokemon
                .and_then(|id| field_pokemon(state, id))
                .into_iter()
                .collect(),
            Target::Active(player) => state
                .zones(self.player(player))
                .active()
                .into_iter()
                .collect(),
            Target::Bench(player) => state.zones(self.player(player)).bench().iter().collect(),
            Target::Field(player) => state.zones(self.player(player)).field().collect(),
            Target::Chosen(var) => self
                .vars
                .pokemon(var)
                .iter()
                .filter_map(|&id| field_pokemon(state, id))
                .collect(),
            Target::AttackUser => state
                .turn()
                .and_then(|turn| {
                    let used = state.history().last_attack(turn.player())?;
                    (used.turn == turn.number_nonzero()).then_some(used)
                })
                .and_then(|used| {
                    field_pokemon(state, used.pokemon)
                        .filter(|pokemon| used.card.is_none_or(|card| card == pokemon.card()))
                })
                .into_iter()
                .collect(),
        }
    }

    /// 選ぶ元の場のポケモンのうち、`filter` を満たすもの。バトル場、ベンチの順。
    pub(crate) fn pokemon_group(
        &self,
        group: PokemonGroup,
        filter: PokemonFilter,
    ) -> Vec<&'a FieldPokemon> {
        let zones = |spec| self.state.zones(self.player(spec));
        let pokemon: Vec<&FieldPokemon> = match group {
            PokemonGroup::Active(player) => zones(player).active().into_iter().collect(),
            PokemonGroup::Bench(player) => zones(player).bench().iter().collect(),
            PokemonGroup::Field(player) => zones(player).field().collect(),
        };
        // 派生値は重いので、タイプで絞るときだけ求める。
        let derived = matches!(filter, PokemonFilter::OfType(_)).then(|| self.state.derived());
        pokemon
            .into_iter()
            .filter(|pokemon| match filter {
                PokemonFilter::Any => true,
                PokemonFilter::Damaged => pokemon.damage_counters().0 > 0,
                PokemonFilter::Other(var) => self.is_other(var, pokemon),
                PokemonFilter::OtherWithTag(var, tag) => {
                    self.is_other(var, pokemon) && has_tag(self.state, pokemon.card(), tag)
                }
                PokemonFilter::NameContains(part) => self
                    .state
                    .card(pokemon.card())
                    .is_some_and(|card| self.state.catalog().name_contains(card.id(), part)),
                PokemonFilter::SameName(card) => same_name(self.state, pokemon.card(), card),
                PokemonFilter::OfType(wanted) => derived
                    .as_ref()
                    .and_then(|derived| derived.pokemon(pokemon.card()))
                    .is_some_and(|values| values.types().contains(&wanted)),
                PokemonFilter::WithTag(tag) => has_tag(self.state, pokemon.card(), tag),
                PokemonFilter::OfStage(wanted) => self
                    .state
                    .card(pokemon.card())
                    .and_then(|instance| self.state.catalog().stage(instance.id()))
                    .is_some_and(|stage| stage == wanted),
                PokemonFilter::DamagedWithTag(tag) => {
                    pokemon.damage_counters().0 > 0 && has_tag(self.state, pokemon.card(), tag)
                }
                PokemonFilter::SkipsStage1Into(var) => self
                    .vars
                    .cards(var)
                    .first()
                    .is_some_and(|&card| may_skip_stage1(self.state, card, pokemon)),
            })
            .collect()
    }

    /// `pokemon` が、変数 `var` のポケモンでも、`var` のカードが付いているポケモンでもないか。
    fn is_other(&self, var: Var, pokemon: &FieldPokemon) -> bool {
        let cards = self.vars.cards(var);
        !self.vars.pokemon(var).contains(&pokemon.id())
            && !pokemon.cards().any(|card| cards.contains(&card))
    }

    /// 選ぶ元のカードのうち、`filter` を満たすもの。同じカードもまとめない。
    pub(crate) fn source_cards(&self, from: CardSource, filter: &CardFilter) -> Vec<CardIdx> {
        self.source_cards_after(from, filter, &[])
    }

    /// [`Scope::source_cards`] と同じだが、同じ選択で `picked` を選んだあとに選べるもの。
    /// `picked` 自身も、条件を満たせば含む。
    pub(crate) fn source_cards_after(
        &self,
        from: CardSource,
        filter: &CardFilter,
        picked: &[CardIdx],
    ) -> Vec<CardIdx> {
        let state = self.state;
        let cards: Vec<CardIdx> = match from {
            CardSource::Zone { player, zone } => {
                let zones = state.zones(self.player(player));
                match zone {
                    // 山札は上から順にする。
                    CardZone::Deck => zones.deck().iter().rev().copied().collect(),
                    CardZone::Hand => self.hand(player).collect(),
                    CardZone::Discard => zones.discard().to_vec(),
                }
            }
            CardSource::Looked(var) => self
                .vars
                .cards(var)
                .iter()
                .copied()
                .filter(|&card| in_deck(state, card))
                .collect(),
            CardSource::Attached(target) => self
                .targets(target)
                .into_iter()
                .flat_map(|pokemon| pokemon.energies().iter().copied())
                .collect(),
            CardSource::Tools(target) => self
                .targets(target)
                .into_iter()
                .flat_map(|pokemon| pokemon.tools().iter().copied())
                .collect(),
            CardSource::ThisEnergy => self.source.into_iter().collect(),
            CardSource::Stadium => PlayerId::ALL
                .into_iter()
                .filter_map(|player| state.zones(player).stadium())
                .collect(),
            CardSource::Chosen(var) => self
                .vars
                .cards(var)
                .iter()
                .copied()
                .filter(|&card| !on_field(state, card))
                .collect(),
        };
        cards
            .into_iter()
            .filter(|&card| matches_after(state, card, filter, picked))
            .collect()
    }

    /// 変数に入れた、動かすカード。ポケモンを入れていれば、場にいるもののいちばん上のカード。
    pub(crate) fn cards_to_move(&self, var: Var) -> Vec<CardIdx> {
        let cards = self.vars.cards(var);
        if !cards.is_empty() {
            return cards.to_vec();
        }
        self.targets(Target::Chosen(var))
            .into_iter()
            .map(FieldPokemon::card)
            .collect()
    }

    pub(crate) fn eval(&self, expr: &Expr) -> u32 {
        let total = |values: Vec<u32>| values.into_iter().fold(0_u32, u32::saturating_add);
        let len = |len: usize| u32::try_from(len).unwrap_or(u32::MAX);
        match expr {
            &Expr::Const(value) => u32::from(value),
            &Expr::Heads(var) => self.vars.coins(var).0,
            &Expr::Tails(var) => self.vars.coins(var).1,
            &Expr::Count(var) => self.vars.count(var),
            Expr::CountOf(var, filter) => len(self
                .vars
                .cards(*var)
                .iter()
                .filter(|&&card| matches_filter(self.state, card, filter))
                .count()),
            &Expr::CardsIn { player, zone } => {
                let zones = self.state.zones(self.player(player));
                len(match zone {
                    CardZone::Deck => zones.deck().len(),
                    CardZone::Hand => self.hand(player).count(),
                    CardZone::Discard => zones.discard().len(),
                })
            }
            Expr::CardsMatching { from, filter } => len(self.source_cards(*from, filter).len()),
            &Expr::PokemonCount(target) => len(self.targets(target).len()),
            &Expr::PokemonMatching { from, filter } => len(self.pokemon_group(from, filter).len()),
            &Expr::BenchRoom(player) => {
                u32::from(self.state.zones(self.player(player)).bench_room())
            }
            &Expr::PrizesRemaining(player) => {
                len(self.state.zones(self.player(player)).prizes().len())
            }
            &Expr::DamageCounters(target) => total(
                self.targets(target)
                    .iter()
                    .map(|pokemon| u32::from(pokemon.damage_counters().0))
                    .collect(),
            ),
            &Expr::Energies(target) => self.energies(target, |values| values.energy().total()),
            &Expr::EnergiesOf(target, energy_type) => {
                self.energies(target, |values| values.energy().count_of(energy_type))
            }
            &Expr::RetreatCost(target) => {
                let derived = self.state.derived();
                total(
                    self.targets(target)
                        .iter()
                        .filter_map(|pokemon| derived.pokemon(pokemon.card())?.retreat_cost())
                        .map(|cost| u32::from(cost.0))
                        .collect(),
                )
            }
            Expr::Holds(cond) => u32::from(self.holds(cond)),
            Expr::Add(a, b) => self.eval(a).saturating_add(self.eval(b)),
            Expr::Sub(a, b) => self.eval(a).saturating_sub(self.eval(b)),
            Expr::Mul(a, b) => self.eval(a).saturating_mul(self.eval(b)),
            Expr::Min(a, b) => self.eval(a).min(self.eval(b)),
        }
    }

    /// 対象のポケモンごとに `count` で数えたエネルギーの合計。
    fn energies(&self, target: Target, count: impl Fn(&PokemonDerived) -> u32) -> u32 {
        let targets = self.targets(target);
        // 派生値は重いので、エネルギーの付いたポケモンがいるときだけ求める。
        if targets.iter().all(|pokemon| pokemon.energies().is_empty()) {
            return 0;
        }
        let derived = self.state.derived();
        targets
            .iter()
            .filter_map(|pokemon| derived.pokemon(pokemon.card()))
            .fold(0, |sum, values| sum.saturating_add(count(values)))
    }

    pub(crate) fn holds(&self, cond: &Cond) -> bool {
        let turn = self.state.turn();
        let history = self.state.history();
        let any_happened = |target: Target, happening| {
            self.targets(target)
                .iter()
                .any(|pokemon| history.happened(turn, pokemon.id(), happening))
        };
        match cond {
            Cond::And(conds) => conds.iter().all(|cond| self.holds(cond)),
            Cond::Or(conds) => conds.iter().any(|cond| self.holds(cond)),
            Cond::Not(cond) => !self.holds(cond),
            Cond::Compare(a, cmp, b) => cmp.holds(self.eval(a), self.eval(b)),
            &Cond::KnockedOutLastTurn(player) => {
                history.knocked_out_last_turn(turn, self.player(player))
            }
            &Cond::FirstTurnOf(player) => {
                turn.is_some_and(|turn| turn.number() <= 2 && turn.player() == self.player(player))
            }
            // 進化した番は場のポケモンが持つ。下にカードが重なっていて、それが今の番なら、
            // この番に進化した。
            &Cond::Evolved(target) => self.targets(target).iter().any(|pokemon| {
                !pokemon.evolved_from().is_empty()
                    && turn.is_some_and(|turn| pokemon.entered_turn() == Some(turn.number()))
            }),
            &Cond::MovedFromBench(target) => any_happened(target, Happening::MovedFromBench),
            &Cond::Healed(target) => any_happened(target, Happening::Healed),
            &Cond::InCondition(target, condition) => {
                self.targets(target).iter().any(|pokemon| match condition {
                    Some(condition) => pokemon.conditions().has(condition),
                    None => !pokemon.conditions().is_empty(),
                })
            }
            &Cond::IsActive(target) => self.targets(target).iter().any(|pokemon| {
                self.state
                    .find_pokemon(pokemon.card())
                    .is_some_and(|at| at.zone == Zone::Active)
            }),
            Cond::UsedAbilityNamed(player, part) => {
                self.state
                    .used_abilities()
                    .used_name(self.state, self.player(*player), |name| {
                        name.contains(part.as_str())
                    })
            }
        }
    }
}

/// 場のポケモンに付いているエネルギー `card` の、働くタイプと個数。付いていなければ `None`。
pub(crate) fn attached_unit(state: &GameState, card: CardIdx) -> Option<EnergyUnit> {
    let (_, holder) = PlayerId::ALL
        .into_iter()
        .find_map(|player| state.zones(player).holder_of_energy(card))?;
    state.derived().pokemon(holder)?.energy().unit(card)
}

/// 番号が `id` の場のポケモン。
pub(crate) fn field_pokemon(state: &GameState, id: PokemonId) -> Option<&FieldPokemon> {
    PlayerId::ALL.into_iter().find_map(|player| {
        state
            .zones(player)
            .field()
            .find(|pokemon| pokemon.id() == id)
    })
}

/// 場のポケモン `pokemon`（いちばん上のカード）が、カード `card` と同じ名前か。
/// 名前の分からないカードは、どの名前とも同じとしない。
fn same_name(state: &GameState, pokemon: CardIdx, card: CardId) -> bool {
    let catalog = state.catalog();
    let name = state
        .card(pokemon)
        .and_then(|instance| catalog.name_id(instance.id()));
    name.is_some_and(|name| catalog.name_id(card) == Some(name))
}

/// 場のポケモンのいちばん上のカード `pokemon` が、タグ `tag` を持つか。
fn has_tag(state: &GameState, pokemon: CardIdx, tag: CardTag) -> bool {
    state
        .card(pokemon)
        .is_some_and(|instance| state.catalog().tags(instance.id()).contains(tag))
}

/// 2 進化 `card` を、場のたねポケモン `pokemon` へ、今 1 進化をとばして進化させてよいか。
/// 進化の時期の制限（上級ガイド p.8）を守る。
pub(crate) fn may_skip_stage1(state: &GameState, card: CardIdx, pokemon: &FieldPokemon) -> bool {
    let timing = state
        .turn()
        .is_some_and(|turn| evolution_timing_allows(turn, pokemon));
    timing && can_skip_stage1(state, card, pokemon.card())
}

/// 2 進化 `card` を、場のたねポケモンのいちばん上のカード `base` へ、1 進化をとばして進化できるか。
/// 時期の制限は見ない。
pub(crate) fn can_skip_stage1(state: &GameState, card: CardIdx, base: CardIdx) -> bool {
    let catalog = state.catalog();
    let id = |card| state.card(card).map(CardInstance::id);
    match (id(card), id(base)) {
        (Some(evolution), Some(base)) => {
            catalog.kind(evolution).is_some_and(|kind| {
                matches!(
                    kind,
                    CardKind::Pokemon {
                        stage: Stage::Stage2,
                        ..
                    }
                )
            }) && catalog.is_basic_pokemon(base)
                && catalog.can_evolve_skipping_stage1(evolution, base)
        }
        (None, _) | (_, None) => false,
    }
}

/// `card` が場のポケモンか、それに付いているか重なっているカードか。
fn on_field(state: &GameState, card: CardIdx) -> bool {
    PlayerId::ALL.into_iter().any(|player| {
        state
            .zones(player)
            .field()
            .any(|pokemon| pokemon.cards().any(|held| held == card))
    })
}

/// `card` が持ち主の山札にあるか。
fn in_deck(state: &GameState, card: CardIdx) -> bool {
    state
        .card(card)
        .is_some_and(|instance| state.zones(instance.owner()).deck().contains(&card))
}

/// `card` が `filter` を満たすか。選んでいる途中でないときに使う。
pub(crate) fn matches_filter(state: &GameState, card: CardIdx, filter: &CardFilter) -> bool {
    matches_after(state, card, filter, &[])
}

/// `card` が、同じ選択で `picked` を選んだあとに `filter` を満たすか。
fn matches_after(
    state: &GameState,
    card: CardIdx,
    filter: &CardFilter,
    picked: &[CardIdx],
) -> bool {
    let Some(id) = state.card(card).map(|instance| instance.id()) else {
        return false;
    };
    let catalog = state.catalog();
    let Some(kind) = catalog.kind(id) else {
        return false;
    };
    match filter {
        CardFilter::Any => true,
        CardFilter::Pokemon => kind.is_pokemon(),
        CardFilter::BasicPokemon => kind.is_basic_pokemon(),
        CardFilter::PokemonOfType(wanted) => catalog
            .pokemon(id)
            .is_some_and(|stats| stats.pokemon_type == *wanted),
        CardFilter::PokemonWithTag(tag) => kind.is_pokemon() && catalog.tags(id).contains(*tag),
        CardFilter::WithTag(tag) => catalog.tags(id).contains(*tag),
        CardFilter::NameContains(part) => catalog.name_contains(id, *part),
        CardFilter::SameName(named) => catalog
            .name_id(id)
            .is_some_and(|name| catalog.name_id(*named) == Some(name)),
        CardFilter::BasicEnergy => kind.is_basic_energy(),
        CardFilter::BasicEnergyOf(wanted) => match kind {
            CardKind::BasicEnergy { energy_type } => energy_type == *wanted,
            CardKind::Pokemon { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_) => false,
        },
        CardFilter::EnergyOf(wanted) => match kind {
            CardKind::BasicEnergy { energy_type } => energy_type == *wanted,
            CardKind::SpecialEnergy => {
                attached_unit(state, card).is_some_and(|unit| unit.provides.includes(*wanted))
            }
            CardKind::Pokemon { .. } | CardKind::Trainer(_) => false,
        },
        CardFilter::AttachableFromHand => state.card(card).is_some_and(|instance| {
            let derived = state.derived();
            derived.may_play_card(state, instance.owner(), card)
        }),
        CardFilter::PokemonOfStage(wanted) => {
            matches!(kind, CardKind::Pokemon { stage, .. } if stage == *wanted)
        }
        CardFilter::HpAtMost(most) => catalog
            .pokemon(id)
            .is_some_and(|stats| stats.hp.0 <= most.0),
        CardFilter::Trainer(wanted) => kind.trainer() == Some(*wanted),
        CardFilter::AnyTrainer => kind.trainer().is_some(),
        CardFilter::DifferentTypeFromPicked => card_type(state, id).is_none_or(|wanted| {
            picked.iter().all(|&other| {
                state
                    .card(other)
                    .and_then(|other| card_type(state, other.id()))
                    != Some(wanted)
            })
        }),
        CardFilter::AllOf(filters) => filters
            .iter()
            .all(|filter| matches_after(state, card, filter, picked)),
        CardFilter::AnyOf(filters) => filters
            .iter()
            .any(|filter| matches_after(state, card, filter, picked)),
        CardFilter::Not(filter) => !matches_after(state, card, filter, picked),
        CardFilter::SkipsStage1 => state.card(card).is_some_and(|instance| {
            state
                .zones(instance.owner())
                .field()
                .any(|pokemon| may_skip_stage1(state, card, pokemon))
        }),
    }
}

/// カードのタイプ。ポケモンのタイプか、基本エネルギーのタイプ。ほかのカードには無い。
fn card_type(state: &GameState, id: CardId) -> Option<EnergyType> {
    let catalog = state.catalog();
    match catalog.kind(id)? {
        CardKind::Pokemon { .. } => catalog.pokemon(id).map(|stats| stats.pokemon_type),
        CardKind::BasicEnergy { energy_type } => Some(energy_type),
        CardKind::SpecialEnergy | CardKind::Trainer(_) => None,
    }
}
