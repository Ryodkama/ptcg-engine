//! 起動の特性を使う（上級ガイド p.56〜58、docs/design-effects.md 9.1）。

use crate::applied::Origin;
use crate::catalog::{Ability, AbilityLimit, Activated, EffectSlot, UseEffect, UseFrom};
use crate::decision::{Choice, InternalError};
use crate::derived::Derived;
use crate::effect::{Destination, holds_now};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardId, CardIdx, PlayerId, PokemonId};
use crate::state::{GameState, ZoneError};
use crate::turn::TurnInfo;
use crate::zones::{FieldPokemon, Zone};

use super::outside::{can_bench_itself, moves_itself, use_from};
use super::{UsedAbilities, User, start, usable};

/// 手番のプレイヤーが使える起動の特性。バトル場、ベンチの順に、特性の並び順で並べる。どうぐの特性は、
/// 付いているポケモンの特性のあとに並べる。
pub(crate) fn ability_choices(state: &GameState, turn: TurnInfo, derived: &Derived) -> Vec<Choice> {
    let player = turn.player();
    let mut choices = Vec::new();
    for pokemon in state.zones(player).field() {
        let Some(derived) = derived.pokemon(pokemon.card()) else {
            continue;
        };
        // 特性がなくなっているポケモンは使えない（上級ガイド p.46〜47）。どうぐの特性は使える（公式 Q&A の
        // 森の封印石と頂への雪道）。
        let is_active = derived.abilities_active();
        let own = is_active.then(|| state.text_cards(pokemon));
        for card in own
            .into_iter()
            .flatten()
            .chain(derived.usable_tools().iter().copied())
        {
            let Some(id) = state.card(card).map(|instance| instance.id()) else {
                continue;
            };
            for (i, ability) in state.catalog().abilities(id).iter().enumerate() {
                let (Some(activated), Ok(index)) = (&ability.activated, u8::try_from(i)) else {
                    continue;
                };
                let index = AbilityIndex(index);
                if within_limit(
                    state,
                    player,
                    (pokemon.id(), card),
                    index,
                    activated,
                    &ability.name,
                ) && usable(
                    state,
                    &activated.usage,
                    User {
                        player,
                        pokemon: Some(pokemon.id()),
                        playing: None,
                        text: (id, EffectSlot::Ability(index)),
                    },
                ) {
                    choices.push(Choice::UseAbility {
                        pokemon: card,
                        ability: index,
                    });
                }
            }
        }
    }
    choices
}

/// 手番のプレイヤーが、手札の `card`（ID は `id`）で使える特性。
pub(crate) fn hand_ability_choices(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    id: CardId,
) -> Vec<Choice> {
    if state.derived().cannot_play_from_hand(player) {
        return Vec::new();
    }
    let negated = || {
        let derived = state.derived();
        derived.negates_out_of_play(state.catalog(), player, id, Zone::Hand)
    };
    // 手札から出せないカードで、ベンチに出したあとの効果だけを使わせない（公式 Q&A のロケット団のアーボック）。
    // 特殊エネルギーとしてつけるのも、特殊エネルギーを出せない番には使えない（公式 Q&A のデンヂムシ「バッテリー」
    // とドンカラスGX「よるのしはいしゃ」）。
    let stuck = |usage: &UseEffect| {
        let derived = state.derived();
        moves_itself(&usage.effect, Destination::Bench)
            && !derived.may_play_card(state, player, card)
            || state.catalog().has_attached_pokemon()
                && usage.effect.attaches_this_card()
                && !derived.may_attach_card(state, player, card)
    };
    usable_outside_play(state, player, card, id, |ability| {
        let activated = ability.activated_in_hand.as_ref()?;
        let usage = &activated.usage;
        let once = activated.limit == AbilityLimit::OncePerTurnByName;
        let left = !once || !used_named(state, player, &ability.name);
        (left && !negated() && !stuck(usage)).then_some(usage)
    })
}

/// 場に無い `card` の特性のうち、`usage` の使い方で今使えるもの。
fn usable_outside_play(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
    id: CardId,
    usage: impl Fn(&Ability) -> Option<&UseEffect>,
) -> Vec<Choice> {
    let abilities = (0..).map(AbilityIndex).zip(state.catalog().abilities(id));
    abilities
        .filter(|&(index, ability)| {
            let user = User {
                player,
                pokemon: None,
                playing: Some(card),
                text: (id, EffectSlot::Ability(index)),
            };
            usage(ability).is_some_and(|usage| {
                usable(state, usage, user) && can_bench_itself(state, card, &usage.effect)
            })
        })
        .map(|(ability, _)| Choice::UseAbility {
            pokemon: card,
            ability,
        })
        .collect()
}

/// 使える回数の制限の内か。
fn within_limit(
    state: &GameState,
    player: PlayerId,
    (pokemon, card): (PokemonId, CardIdx),
    index: AbilityIndex,
    activated: &Activated,
    name: &str,
) -> bool {
    let used = state.used_abilities();
    match activated.limit {
        AbilityLimit::Unlimited => true,
        // 1 匹ごとに数える。場を離れて出直したポケモンは番号が変わるので、また使える（p.56、60）。
        // BREAK進化する前に使った特性は、引きついだあとも、同じ番には使えない（公式 Q&A のゲッコウガBREAK）。
        AbilityLimit::OncePerTurn => !used.used(pokemon, card, index),
        // 同じ名前の特性は、どのポケモンのものでも番に 1 回（p.57〜58）。
        AbilityLimit::OncePerTurnByName => !used_named(state, player, name),
        AbilityLimit::VstarPower => !state.history().vstar_power_used(player),
    }
}

/// この番に、`player` が名前が `name` の特性を使ったか。
fn used_named(state: &GameState, player: PlayerId, name: &str) -> bool {
    let used = state.used_abilities();
    used.used_name(state, player, |used| used == name)
}

impl UsedAbilities {
    /// この番に、場のポケモン `pokemon` が、`card` に書かれている `ability` 番目の特性を使ったか。
    pub(crate) fn used(&self, pokemon: PokemonId, card: CardIdx, ability: AbilityIndex) -> bool {
        self.0.iter().any(|record| {
            record.pokemon == Some(pokemon) && record.card == card && record.ability == ability
        })
    }

    /// 場の `pokemon` のBREAK進化のカードをはがして、`card` がいちばん上になったあとの記録。引きついでいた特性を使って
    /// いても、また使える（公式 Q&A のゲッコウガBREAKと退化スプレー）。名前で数える特性のために、使ったことは残す。
    pub(crate) fn forget_inherited(&mut self, pokemon: PokemonId, card: CardIdx) {
        for record in &mut self.0 {
            if record.pokemon == Some(pokemon) && record.card == card {
                record.pokemon = None;
            }
        }
    }

    /// 場のポケモンのいちばん上のカードが `card` に入れ替わったあとの記録。特性を使った状態も引きつぐので、
    /// `card` が持つ同じ名前の特性を使ったことにする（公式 Q&A の変化の書）。
    pub(crate) fn inherited(&self, state: &GameState, card: CardIdx) -> Self {
        let abilities = |card: CardIdx| {
            let instance = state.card(card);
            instance.map_or(&[][..], |card| state.catalog().abilities(card.id()))
        };
        let field = |player| state.zones(player).field();
        let mut pokemon = PlayerId::ALL.into_iter().flat_map(field);
        let Some(pokemon) = pokemon.find(|pokemon| pokemon.card() == card) else {
            return self.clone();
        };
        let mut used = self.clone();
        for record in &mut used.0 {
            // 下に重なっているカードの特性は、進化する前に使ったもの。
            let before_evolving = pokemon.cards().any(|under| under == record.card);
            if record.pokemon != Some(pokemon.id()) || before_evolving {
                continue;
            }
            let name = abilities(record.card).get(usize::from(record.ability.0));
            let same = name.and_then(|old| {
                let mut new = abilities(card).iter();
                new.position(|new| {
                    let is_usable = new.activated.is_some() || new.declared.is_some();
                    is_usable && new.name == old.name
                })
            });
            if let Some(Ok(index)) = same.map(u8::try_from) {
                (record.card, record.ability) = (card, AbilityIndex(index));
            }
        }
        used
    }

    /// この番に、`player` が名前が `name` を満たす特性を使ったか。使ったポケモンが場を離れていても数える。
    pub(crate) fn used_name(
        &self,
        state: &GameState,
        player: PlayerId,
        name: impl Fn(&str) -> bool,
    ) -> bool {
        self.0.iter().any(|record| {
            record.player == player
                && state
                    .card(record.card)
                    .and_then(|instance| {
                        state
                            .catalog()
                            .abilities(instance.id())
                            .get(usize::from(record.ability.0))
                    })
                    .is_some_and(|ability| name(&ability.name))
        })
    }
}

/// 場のポケモン `pokemon` の `index` 番目の特性が、宣言して使う特性か。
pub(crate) fn is_declared(state: &GameState, pokemon: CardIdx, index: AbilityIndex) -> bool {
    state.card(pokemon).is_some_and(|card| {
        state
            .catalog()
            .abilities(card.id())
            .get(usize::from(index.0))
            .is_some_and(|ability| ability.declared.is_some())
    })
}

/// 場か手札かトラッシュのポケモンか、場のポケモンが引きつぐカードか、場のポケモンに付いているどうぐ `card` の、
/// `index` 番目の特性を使う。
pub(crate) fn use_ability(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    index: AbilityIndex,
) -> Result<(), InternalError> {
    let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
    if state.zones(player).hand().contains(&card) {
        return use_in_hand(state, player, card, id, index);
    }
    if state.zones(player).discard().contains(&card) {
        return use_from(state, player, card, Some(index), UseFrom::Discard);
    }
    let activated = state
        .catalog()
        .abilities(id)
        .get(usize::from(index.0))
        .and_then(|ability| ability.activated.clone())
        .ok_or(InternalError::NoAbility(index))?;
    let holder = state.holder_of_text(player, card);
    let is_own = holder.is_some();
    let has_tool = |pokemon: &&FieldPokemon| pokemon.tools().contains(&card);
    let (user_id, user) = holder
        .or_else(|| state.zones(player).field().find(has_tool))
        .map(|user| (user.id(), user.card()))
        .ok_or(ZoneError::NotInPlay(card))?;
    if activated.limit == AbilityLimit::VstarPower {
        state.history_mut().record_vstar_power(player);
    }
    // どうぐの特性は、ポケモンの特性ではない（公式 Q&A の森の封印石とデンチュラ）。
    if is_own {
        state
            .used_abilities_mut()
            .record(player, Some(user_id), card, index);
    }
    if let Some(pokemon) = state.pokemon_ref(user) {
        state.emit(Event::AbilityUsed {
            pokemon,
            ability: index,
            of: (user != card).then_some(id),
        });
    }
    let usage = (activated.usage.effect, activated.usage.cost);
    start(state, usage, Origin::Ability(user), player, [])
}

/// 手札の `card`（ID は `id`）の `index` 番目の特性を使う。
fn use_in_hand(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    id: CardId,
    index: AbilityIndex,
) -> Result<(), InternalError> {
    let Activated { limit, usage } = state
        .catalog()
        .abilities(id)
        .get(usize::from(index.0))
        .and_then(|ability| ability.activated_in_hand.clone())
        .ok_or(InternalError::NoAbility(index))?;
    if limit == AbilityLimit::OncePerTurnByName {
        let used = state.used_abilities_mut();
        used.record(player, None, card, index);
    }
    if let Some(card) = state.card_view(card) {
        state.emit(Event::HandAbilityUsed {
            player,
            card,
            ability: index,
        });
    }
    let usage = (usage.effect, usage.cost);
    start(state, usage, Origin::Ability(card), player, [])
}

/// 手札のポケモン `id` を、`player` が、その特性でベンチに出せるか。空きは見ない。
pub(crate) fn benched_from_hand(state: &GameState, player: PlayerId, id: CardId) -> bool {
    let mut abilities = state.catalog().abilities(id).iter();
    abilities.any(|ability| {
        let condition = ability.benched_from_hand.as_ref();
        condition.is_some_and(|condition| holds_now(state, condition, player, None))
    }) && !(state.derived()).negates_out_of_play(state.catalog(), player, id, Zone::Hand)
}
