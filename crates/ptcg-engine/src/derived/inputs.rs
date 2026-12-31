//! 派生値が決まるもの。
//!
//! 派生値の計算は状態を直接読まず、ここに写したものだけを読む。写したものが前と同じなら、
//! 計算し直さなくても派生値は同じになる。ダメカン、手札の枚数などは、読む効果が場にあるときだけ写す。
//! ここに無いものは派生値に影響しない。

use smallvec::SmallVec;

use crate::applied::{AppliedKind, Origin, Phase};
use crate::card::CardInstance;
use crate::catalog::{CardKind, ContinuousEffect, Passive, Reads, TrainerKind};
use crate::condition::SpecialConditions;
use crate::damage::DamageCounters;
use crate::effect::field_pokemon;
use crate::ids::{CardId, CardIdx, NamePartId, PlayerId};
use crate::state::GameState;
use crate::turn::TurnInfo;
use crate::zones::Zone;

use super::whose_matches;

/// 場の 1 枚のカード。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) card: CardIdx,
    pub(super) id: CardId,
}

/// 場のポケモン 1 匹。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FieldInput {
    pub(super) player: PlayerId,
    pub(super) top: Placed,
    pub(super) zone: Zone,
    /// つけた順。
    pub(super) energies: SmallVec<[Placed; 2]>,
    /// つけた順。
    pub(super) tools: SmallVec<[Placed; 1]>,
    /// ダメカンと特殊状態。読む効果があるときだけ写す。
    pub(super) condition: Option<(DamageCounters, SpecialConditions)>,
}

/// 効果が数えるもの。並びはプレイヤー 0、1 の順。読む効果があるときだけ写し、無ければ 0。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Counts {
    prizes_left: [usize; 2],
    hands: [usize; 2],
    lost_zones: [usize; 2],
    /// トラッシュにある、この名前のカードの枚数。
    discarded: Vec<(PlayerId, CardId, usize)>,
    /// トラッシュに、名前にこの言葉がつくカードがあるプレイヤー。
    discarded_parts: Vec<(PlayerId, NamePartId)>,
    /// トラッシュにある、この種類のトレーナーズの枚数。
    discarded_trainers: Vec<(PlayerId, TrainerKind, usize)>,
    /// この番に手札からこの名前のトレーナーズを使ったプレイヤー。
    played: Vec<(PlayerId, CardId)>,
    /// 今の番のプレイヤー。ポケモンチェックでは `None`。
    turn_player: Option<PlayerId>,
}

/// 対戦の始めのサイドの枚数（あそびかた「対戦の準備」）。
const PRIZE_COUNT: usize = 6;

impl Counts {
    fn of(counts: [usize; 2], player: PlayerId) -> usize {
        let [first, second] = counts;
        match player {
            PlayerId::P0 => first,
            PlayerId::P1 => second,
        }
    }

    /// `player` がとったサイドの枚数。サイドが 6 枚より多いなら 0（公式 Q&A のウツロイドGX「パラサイトGX」）。
    pub(super) fn prizes_taken(&self, player: PlayerId) -> usize {
        PRIZE_COUNT.saturating_sub(self.prizes_left(player))
    }

    /// `player` のサイドの残り枚数。
    pub(super) fn prizes_left(&self, player: PlayerId) -> usize {
        Self::of(self.prizes_left, player)
    }

    /// `player` のトラッシュにある、`kind` のトレーナーズの枚数。
    pub(super) fn discarded_trainers(&self, player: PlayerId, kind: TrainerKind) -> usize {
        let mut counts = self.discarded_trainers.iter();
        let found = counts.find(|&&(owner, of, _)| (owner, of) == (player, kind));
        found.map_or(0, |&(_, _, count)| count)
    }

    /// `player` が、この番に手札から `card` と同じ名前のトレーナーズを使っていたか。
    pub(super) fn has_played(&self, player: PlayerId, card: CardId) -> bool {
        self.played.contains(&(player, card))
    }

    /// 今が `player` の番の中か。
    pub(super) fn is_turn_of(&self, player: PlayerId) -> bool {
        self.turn_player == Some(player)
    }

    /// `player` の手札の枚数。
    pub(super) fn hand(&self, player: PlayerId) -> usize {
        Self::of(self.hands, player)
    }

    /// `player` のロストゾーンの枚数。
    pub(super) fn lost_zone(&self, player: PlayerId) -> usize {
        Self::of(self.lost_zones, player)
    }

    /// `player` のトラッシュにある、`named` と同じ名前のカードの枚数。
    pub(super) fn discarded(&self, player: PlayerId, named: CardId) -> usize {
        self.discarded
            .iter()
            .find(|&&(owner, id, _)| (owner, id) == (player, named))
            .map_or(0, |&(_, _, count)| count)
    }

    /// `player` のトラッシュに、名前に `part` がつくカードがあるか。
    pub(super) fn has_discarded_part(&self, player: PlayerId, part: NamePartId) -> bool {
        self.discarded_parts.contains(&(player, part))
    }
}

/// プレイヤーが受けて働いている継続効果 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OnPlayer {
    pub(super) player: PlayerId,
    pub(super) passive: Passive,
    pub(super) origin: Origin,
    /// 受けない場のポケモンの、いちばん上のカード。
    pub(super) except: Vec<CardIdx>,
}

/// 特性をなくす効果などの順を決めるもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Order {
    /// [`GameState::ability_order`]。
    pub(super) started: Box<[CardIdx]>,
    /// 先攻のプレイヤー。同時に働き始めた効果の順に使う。
    pub(super) first_player: Option<PlayerId>,
}

#[cold]
fn granted(state: &GameState, phase: Phase) -> Box<[(CardIdx, Passive)]> {
    let field = PlayerId::ALL
        .into_iter()
        .flat_map(|player| state.zones(player).field());
    field
        .flat_map(|pokemon| {
            let card = pokemon.card();
            let effects = state.effects_on(pokemon.id(), phase);
            effects.filter_map(move |(kind, _)| match kind {
                AppliedKind::Ability(ability) => Some((card, ability.as_ref().clone())),
                AppliedKind::Continuous(_) | AppliedKind::Listener(_) => None,
                #[cfg(test)]
                AppliedKind::Test(_) => None,
            })
        })
        .collect()
}

/// 派生値が決まるもの。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Inputs {
    /// プレイヤー 0、1 の順に、バトル場、ベンチの順。
    pub(super) field: SmallVec<[FieldInput; 12]>,
    /// 場のスタジアムと、出したプレイヤー。
    pub(super) stadiums: SmallVec<[(PlayerId, Placed); 1]>,
    /// ポケモンが受けて働いている継続効果。`field` の順に、受けた順。
    pub(super) on_pokemon: Vec<(CardIdx, ContinuousEffect, Origin)>,
    /// 効果でポケモンが持つようになった特性。`field` の順に、持った順。ほとんどの盤面には無いので、場所を取らない形で
    /// 持つ。
    granted: Option<Box<[(CardIdx, Passive)]>>,
    /// BREAK進化ポケモンと、それが引きつぐカード。BREAK進化ポケモンが対戦に無ければ、場所を取らない形で持つ。
    inherited: Option<Box<[(CardIdx, Placed)]>>,
    /// プレイヤーが受けて働いている継続効果。プレイヤー 0、1 の順に、受けた順。
    pub(super) on_players: Vec<OnPlayer>,
    /// サイドの残り枚数が、相手より多いプレイヤー。
    pub(super) more_prizes: Option<PlayerId>,
    /// 後攻プレイヤーの最初の番か。
    pub(super) second_players_first_turn: bool,
    /// 今が最初の番のプレイヤー。
    pub(super) first_turn_of: Option<PlayerId>,
    /// 特性をなくす効果などの順。順番で結果が変わるカードが対戦にあるときだけ写し、無ければ場所を取らない形で持つ。
    order: Option<Box<Order>>,
    pub(super) counts: Counts,
    /// 数を読むかもしれない効果が場にあるか。無ければ `counts` は空のまま。
    reads_counts: bool,
}

impl Inputs {
    /// 山札、手札、トラッシュ、ロストゾーンの枚数や中身と、これまでに起きたことで、変わりうるか。
    pub(super) fn reads_counts(&self) -> bool {
        self.reads_counts
    }

    /// 今の盤面のもの。`phase` は、受けている効果のうち働くものを決める。
    pub(crate) fn new(state: &GameState, phase: Phase) -> Self {
        let placed = |card| {
            state.card(card).map(|instance| Placed {
                card,
                id: instance.id(),
            })
        };
        let mut inputs = Self {
            second_players_first_turn: state
                .turn()
                .is_some_and(TurnInfo::is_second_players_first_turn),
            first_turn_of: state
                .turn()
                .filter(|turn| {
                    turn.is_first_players_first_turn() || turn.is_second_players_first_turn()
                })
                .map(TurnInfo::player),
            more_prizes: PlayerId::ALL.into_iter().find(|&player| {
                let prizes = |player| state.zones(player).prizes().len();
                prizes(player) > prizes(player.opponent())
            }),
            ..Self::default()
        };
        for player in PlayerId::ALL {
            let zones = state.zones(player);
            let active = zones.active().map(|pokemon| (Zone::Active, pokemon));
            let bench = zones.bench().iter().map(|pokemon| (Zone::Bench, pokemon));
            for (zone, pokemon) in active.into_iter().chain(bench) {
                let Some(top) = placed(pokemon.card()) else {
                    continue;
                };
                let energies = pokemon.energies().iter().copied();
                let tools = pokemon.tools().iter().copied();
                inputs.field.push(FieldInput {
                    player,
                    top,
                    zone,
                    energies: energies.filter_map(placed).collect(),
                    tools: tools.filter_map(placed).collect(),
                    condition: None,
                });
                inputs
                    .on_pokemon
                    .extend(
                        state.effects_on(pokemon.id(), phase).filter_map(
                            |(kind, origin)| match kind {
                                AppliedKind::Continuous(effect) => {
                                    Some((top.card, *effect, origin))
                                }
                                // 特性は `granted` で集める。リスナーは派生値ではなく、トリガーの照合
                                // （`trigger`）で使う。
                                AppliedKind::Ability(_) | AppliedKind::Listener(_) => None,
                                #[cfg(test)]
                                AppliedKind::Test(_) => None,
                            },
                        ),
                    );
            }
            let stadium = zones.stadium().and_then(placed);
            // 効果文の「自分」は、上側に書かれた効果が向いているプレイヤー。
            let toward = if zones.stadium_turned() {
                player.opponent()
            } else {
                player
            };
            inputs
                .stadiums
                .extend(stadium.map(|stadium| (toward, stadium)));
            let effects = state.effects_on_player(player, phase);
            inputs
                .on_players
                .extend(effects.map(|(passive, origin, except)| {
                    OnPlayer {
                        player,
                        passive: passive.clone(),
                        origin,
                        except: except
                            .iter()
                            .filter_map(|&id| Some(field_pokemon(state, id)?.card()))
                            .collect(),
                    }
                }));
        }
        if state.effects().has_abilities() {
            inputs.granted = Some(granted(state, phase));
        }
        if state.catalog().has_break_evolution() {
            let field = PlayerId::ALL.into_iter();
            let field = field.flat_map(|player| state.zones(player).field());
            let below = field.filter_map(|pokemon| {
                Some((pokemon.card(), placed(state.inherited_card(pokemon)?)?))
            });
            inputs.inherited = Some(below.collect());
        }
        if state.catalog().traits_in_game().ability_order_matters {
            inputs.order = Some(Box::new(Order {
                started: state.ability_order().into(),
                first_player: state.turn().map(TurnInfo::first_player),
            }));
        }
        inputs.read_more(state, phase);
        inputs
    }

    /// 特性をなくす効果などの順。順番で結果が変わるカードが対戦に無ければ `None`。
    pub(super) fn order(&self) -> Option<&Order> {
        self.order.as_deref()
    }

    /// BREAK進化ポケモンと、それが引きつぐカード。
    pub(super) fn inherited(&self) -> &[(CardIdx, Placed)] {
        self.inherited.as_deref().unwrap_or_default()
    }

    /// 効果でポケモンが持つようになった特性。
    pub(super) fn granted(&self) -> &[(CardIdx, Passive)] {
        self.granted.as_deref().unwrap_or_default()
    }

    /// 場の継続効果が読む、ダメカンや手札の枚数などを写す。働かない効果のぶんも写してよい。
    fn read_more(&mut self, state: &GameState, phase: Phase) {
        let catalog = state.catalog();
        // ほとんどの盤面には無いので、先に確かめる。
        let any = |placed: &[Placed]| placed.iter().any(|card| catalog.reads_counts(card.id));
        let on_field = self.field.iter().any(|pokemon| {
            catalog.reads_counts(pokemon.top.id) || any(&pokemon.energies) || any(&pokemon.tools)
        });
        let stadium = |(_, card): &(_, Placed)| catalog.reads_counts(card.id);
        let on_player = |on_player: &OnPlayer| on_player.passive.reads_counts();
        let granted = |(_, passive): &(_, Passive)| passive.reads_counts();
        let inherited = |(_, below): &(_, Placed)| catalog.reads_counts(below.id);
        if !on_field
            && !self.stadiums.iter().any(stadium)
            && !self.on_players.iter().any(on_player)
            && !self.granted().iter().any(granted)
            && !self.inherited().iter().any(inherited)
        {
            return;
        }
        self.reads_counts = true;
        let mut reads = Reads::default();
        let mut discarded: SmallVec<[(PlayerId, CardId); 2]> = SmallVec::new();
        let mut parts: SmallVec<[(PlayerId, NamePartId); 2]> = SmallVec::new();
        let mut trainers: SmallVec<[(PlayerId, TrainerKind); 2]> = SmallVec::new();
        let mut played: SmallVec<[(PlayerId, CardId); 2]> = SmallVec::new();
        let mut add = |player, passive: &Passive| {
            let more = passive.reads();
            reads.field_state |= more.field_state;
            reads.prizes |= more.prizes;
            reads.hands |= more.hands;
            reads.lost_zones |= more.lost_zones;
            reads.turn_player |= more.turn_player;
            if let Some(named) = more.discarded
                && !discarded.contains(&(player, named))
            {
                discarded.push((player, named));
            }
            if let Some(kind) = more.discarded_trainers
                && !trainers.contains(&(player, kind))
            {
                trainers.push((player, kind));
            }
            if let Some(card) = more.played
                && !played.contains(&(player, card))
            {
                played.push((player, card));
            }
            if let Some((whose, part)) = more.discarded_part {
                let players = PlayerId::ALL.into_iter();
                let read = players.filter(|&read| whose_matches(whose, player, read));
                parts.extend(read.map(|read| (read, part)));
            }
        };
        for pokemon in &self.field {
            let player = pokemon.player;
            let abilities = catalog.abilities(pokemon.top.id).iter();
            let ancient_trait = catalog.ancient_trait(pokemon.top.id);
            for passive in abilities.flat_map(|ability| &ability.passives) {
                add(player, passive);
            }
            for passive in ancient_trait {
                add(player, passive);
            }
            for (_, below) in (self.inherited().iter()).filter(|(top, _)| *top == pokemon.top.card)
            {
                let abilities = catalog.abilities(below.id).iter();
                abilities
                    .flat_map(|ability| &ability.passives)
                    .for_each(|passive| add(player, passive));
            }
            for tool in &pokemon.tools {
                let passives = catalog.trainer_passives(tool.id).iter();
                passives.for_each(|passive| add(player, passive));
            }
            for energy in &pokemon.energies {
                let def = catalog.special_energy(energy.id);
                let passives = def.into_iter().flat_map(|def| &def.passives);
                passives.for_each(|passive| add(player, passive));
            }
            let granted = self.granted().iter();
            for (_, passive) in granted.filter(|(card, _)| *card == pokemon.top.card) {
                add(player, passive);
            }
        }
        for &(player, stadium) in &self.stadiums {
            let passives = catalog.trainer_passives(stadium.id).iter();
            passives.for_each(|passive| add(player, passive));
        }
        for on_player in &self.on_players {
            add(on_player.player, &on_player.passive);
        }
        if reads.field_state {
            for pokemon in &mut self.field {
                let found = state.zones(pokemon.player).find_pokemon(pokemon.top.card);
                pokemon.condition =
                    found.map(|(_, found)| (found.damage_counters(), *found.conditions()));
            }
        }
        if reads.prizes {
            self.counts.prizes_left =
                PlayerId::ALL.map(|player| state.zones(player).prizes().len());
        }
        if reads.hands {
            self.counts.hands = PlayerId::ALL.map(|player| state.zones(player).hand().len());
        }
        if reads.lost_zones {
            self.counts.lost_zones =
                PlayerId::ALL.map(|player| state.zones(player).lost_zone().len());
        }
        if reads.turn_player && phase == Phase::Turn {
            self.counts.turn_player = state.turn().map(TurnInfo::player);
        }
        for (player, named) in discarded {
            let name = catalog.name_id(named);
            let same = |&&card: &&CardIdx| {
                let id = state.card(card).map(CardInstance::id);
                name.is_some() && id.and_then(|id| catalog.name_id(id)) == name
            };
            let count = state.zones(player).discard().iter().filter(same).count();
            self.counts.discarded.push((player, named, count));
        }
        for (player, kind) in trainers {
            let of_kind = |&&card: &&CardIdx| {
                let id = state.card(card).map(CardInstance::id);
                id.and_then(|id| catalog.kind(id)) == Some(CardKind::Trainer(kind))
            };
            let count = state.zones(player).discard().iter().filter(of_kind);
            let count = count.count();
            self.counts.discarded_trainers.push((player, kind, count));
        }
        for (player, named) in played {
            let name = catalog.name_id(named);
            let mut used = state.history().played_this_turn(state.turn(), player);
            let same = |card: CardIdx| {
                let id = state.card(card).map(CardInstance::id);
                name.is_some() && id.and_then(|id| catalog.name_id(id)) == name
            };
            if used.any(same) {
                self.counts.played.push((player, named));
            }
        }
        for (player, part) in parts {
            let id = |&card: &CardIdx| state.card(card).map(CardInstance::id);
            let mut ids = state.zones(player).discard().iter().filter_map(id);
            if ids.any(|id| catalog.name_contains(id, part)) {
                self.counts.discarded_parts.push((player, part));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use smallvec::smallvec;

    use super::*;

    /// 同じ枚数で中身だけが違うときと、同じ添字で ID だけが違うとき（作り直した裏向きのポケモン）も区別する。
    #[test]
    fn inputs_differ_when_only_a_card_differs() {
        let placed = |card, id| Placed {
            card: CardIdx(card),
            id: CardId(id),
        };
        let field = |top, energy| Inputs {
            field: smallvec![FieldInput {
                player: PlayerId::P0,
                top,
                zone: Zone::Active,
                energies: smallvec![energy],
                tools: smallvec![],
                condition: None,
            }],
            ..Inputs::default()
        };
        let inputs = field(placed(0, 1), placed(1, 10));
        assert_eq!(inputs, inputs.clone());
        assert_ne!(inputs, field(placed(0, 2), placed(1, 10)));
        assert_ne!(inputs, field(placed(0, 1), placed(2, 10)));
        assert_ne!(inputs, field(placed(0, 1), placed(1, 11)));
    }

    /// ダメカンや手札の枚数は、読む効果が場にあるときだけ区別する。
    #[test]
    fn counts_are_copied_only_when_an_effect_reads_them() {
        use crate::catalog::{
            EnergyType, FieldFilter, FieldState, HandCondition, PassiveCondition, PassiveCount,
            Position, Recipients, Whose,
        };
        use crate::testing::{Side, TestCatalog, TestPokemon, pokemon};

        let (plain, tool, fire) = (CardId(1), CardId(2), CardId(3));
        let boost = || Passive::new(Recipients::This, ContinuousEffect::MaxHp(10));
        let undamaged = FieldFilter::new(Whose::Own, Position::Any).in_state(FieldState::Undamaged);
        let inputs = |passive: Passive, counters, hand: usize, prizes: usize, discard: usize| {
            let cards = TestCatalog::new()
                .add_pokemon(plain, TestPokemon::basic(EnergyType::Fire, 100))
                .add_energy(fire, EnergyType::Fire)
                .add_tool(tool, [passive]);
            let active = pokemon(plain).tools([tool]).counters(counters);
            let you = Side::new().active(active).hand(vec![fire; hand]);
            let you = you.prizes(vec![fire; prizes]).discard(vec![fire; discard]);
            let opponent = Side::new().active(plain).prizes([fire]);
            let game = crate::testing::Scenario::new(cards.build());
            let game = game.you(you).opponent(opponent).build();
            let inputs = Inputs::new(game.state(), game.state().phase());
            let state: Vec<_> = inputs
                .field
                .iter()
                .map(|pokemon| pokemon.condition)
                .collect();
            (state, inputs.counts)
        };
        let base = |passive| inputs(passive, 0, 1, 3, 1);
        let changed = |passive| {
            [
                inputs(Passive::clone(&passive), 1, 1, 3, 1),
                inputs(Passive::clone(&passive), 0, 2, 3, 1),
                inputs(Passive::clone(&passive), 0, 1, 4, 1),
                inputs(passive, 0, 1, 3, 2),
            ]
        };
        let same_name = PassiveCount::Discarded(fire);
        let passives = [
            (boost(), [false; 4]),
            (
                boost().only_while(PassiveCondition::Holder(undamaged)),
                [true, false, false, false],
            ),
            (
                boost().only_while(PassiveCondition::Hand(HandCondition::Same)),
                [false, true, false, false],
            ),
            (
                boost().per(PassiveCount::PrizesTaken(Whose::Own)),
                [false, false, true, false],
            ),
            (boost().per(same_name), [false, false, false, true]),
        ];
        for (passive, differs) in passives {
            let before = base(passive.clone());
            let found = changed(passive.clone()).map(|after| after != before);
            assert_eq!(found, differs, "{passive:?}");
        }
        assert_eq!(base(boost()).1, Counts::default());
    }

    /// 山札から手札に動かしたとき、手札の枚数を読む効果が場にあるときだけ、覚えた派生値を捨てる。
    #[test]
    fn moving_between_piles_forgets_only_when_an_effect_counts_cards() {
        use std::sync::Arc;

        use crate::catalog::{EnergyType, HandCondition, PassiveCondition, Recipients};
        use crate::testing::{Scenario, Side, TestCatalog, TestPokemon, pokemon};
        use crate::zones::Location;

        let (plain, tool, fire) = (CardId(1), CardId(2), CardId(3));
        let boost = || Passive::new(Recipients::This, ContinuousEffect::MaxHp(10));
        let by_hand = boost().only_while(PassiveCondition::Hand(HandCondition::Same));
        for (passive, max_hp) in [(boost(), 110), (by_hand, 100)] {
            let kept = max_hp == 110;
            let cards = TestCatalog::new()
                .add_pokemon(plain, TestPokemon::basic(EnergyType::Fire, 100))
                .add_energy(fire, EnergyType::Fire)
                .add_tool(tool, [passive]);
            let you = Side::new().active(pokemon(plain).tools([tool]));
            let game = Scenario::new(cards.build());
            let game = game.you(you.deck([fire, fire]).prizes([fire]));
            let opponent = Side::new().active(plain).deck([fire]).prizes([fire]);
            let mut state = game.opponent(opponent).build().state().clone();
            let active = state.zones(PlayerId::P0).active().unwrap().card();
            assert_eq!(state.max_hp(active).unwrap().0, 110);
            let before = Arc::clone(state.derived());
            let hand = Location::new(PlayerId::P0, Zone::Hand);
            state.move_deck_top(PlayerId::P0, hand).unwrap();
            assert_eq!(Arc::ptr_eq(&before, state.derived()), kept);
            assert_eq!(state.max_hp(active).unwrap().0, max_hp);
        }
    }
}
