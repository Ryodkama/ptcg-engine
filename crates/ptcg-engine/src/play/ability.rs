//! 起動の特性を使う（上級ガイド p.56〜58、docs/design-effects.md 9.1）。

use crate::applied::{Origin, Phase};
use crate::catalog::{AbilityLimit, Activated};
use crate::decision::{Choice, InternalError};
use crate::derived::Derived;
use crate::effect::{EffectFrame, holds_now};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardId, CardIdx, PlayerId, PokemonId};
use crate::stack::Frame;
use crate::state::{GameState, ZoneError};
use crate::turn::TurnInfo;
use crate::zones::FieldPokemon;

use super::{UsedAbilities, User, start, usable};

/// 手番のプレイヤーが使える起動の特性。バトル場、ベンチの順に、特性の並び順で並べる。
pub(crate) fn ability_choices(state: &GameState, turn: TurnInfo, derived: &Derived) -> Vec<Choice> {
    let player = turn.player();
    let mut choices = Vec::new();
    for pokemon in state.zones(player).field() {
        // 特性がなくなっているポケモンは使えない（上級ガイド p.46〜47）。
        if !derived
            .pokemon(pokemon.card())
            .is_some_and(|derived| derived.abilities_active())
        {
            continue;
        }
        let Some(id) = state.card(pokemon.card()).map(|instance| instance.id()) else {
            continue;
        };
        for (i, ability) in state.catalog().abilities(id).iter().enumerate() {
            let (Some(activated), Ok(index)) = (&ability.activated, u8::try_from(i)) else {
                continue;
            };
            let index = AbilityIndex(index);
            if within_limit(state, player, pokemon, index, activated, &ability.name)
                && usable(
                    state,
                    &activated.usage,
                    User {
                        player,
                        pokemon: Some(pokemon.id()),
                        playing: None,
                    },
                )
            {
                choices.push(Choice::UseAbility {
                    pokemon: pokemon.card(),
                    ability: index,
                });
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
    let user = User {
        player,
        pokemon: None,
        playing: Some(card),
    };
    let negated = || {
        let derived = state.derived();
        derived.negates_out_of_play(state.catalog(), player, id)
    };
    let abilities = (0..).zip(state.catalog().abilities(id));
    abilities
        .filter(|(_, ability)| {
            let usage = ability.activated_in_hand.as_ref();
            usage.is_some_and(|usage| !negated() && usable(state, usage, user))
        })
        .map(|(index, _)| Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(index),
        })
        .collect()
}

/// `player` が、とろうとしているサイド `card` で、手札に加える前に使える特性。自分の番に、ウラのサイドをとるとき
/// だけ使える（公式 Q&A のラッキー「ラッキーボーナス」）。
pub(crate) fn prize_ability_choices(
    state: &GameState,
    player: PlayerId,
    card: CardIdx,
) -> Vec<Choice> {
    let own_turn =
        (state.turn()).is_some_and(|turn| turn.player() == player && turn.phase() == Phase::Turn);
    let Some(id) = state.card(card).map(|card| card.id()) else {
        return Vec::new();
    };
    if !own_turn || state.is_face_up_prize(card) {
        return Vec::new();
    }
    let user = User {
        player,
        pokemon: None,
        playing: Some(card),
    };
    let abilities = (0..).zip(state.catalog().abilities(id));
    abilities
        .filter(|(_, ability)| {
            let usage = ability.activated_as_prize.as_ref();
            usage.is_some_and(|usage| usable(state, usage, user))
        })
        .map(|(index, _)| Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(index),
        })
        .collect()
}

/// `player` が、とろうとしているサイド `card` の `index` 番目の特性を使う。残りのサイドをとる途中なので、きぜつの
/// 確認は、とり終えたあとの手順に任せる。
pub(crate) fn use_prize_ability(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    index: AbilityIndex,
) -> Result<(), InternalError> {
    let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
    let usage = (state.catalog().abilities(id))
        .get(usize::from(index.0))
        .and_then(|ability| ability.activated_as_prize.clone())
        .ok_or(InternalError::NoAbility(index))?;
    if let Some(card) = state.card_view(card) {
        state.emit(Event::HandAbilityUsed {
            player,
            card,
            ability: index,
        });
    }
    let effect = EffectFrame::new(state, usage.effect, Origin::Ability(card))?.used_by(player);
    state.push_frame(Frame::Effect(effect));
    Ok(())
}

/// 使える回数の制限の内か。
fn within_limit(
    state: &GameState,
    player: PlayerId,
    pokemon: &FieldPokemon,
    index: AbilityIndex,
    activated: &Activated,
    name: &str,
) -> bool {
    let used = state.used_abilities();
    match activated.limit {
        AbilityLimit::Unlimited => true,
        // 1 匹ごとに数える。場を離れて出直したポケモンは番号が変わるので、また使える（p.56、60）。
        AbilityLimit::OncePerTurn => !used.used(pokemon.id(), pokemon.card(), index),
        // 同じ名前の特性は、どのポケモンのものでも番に 1 回（p.57〜58）。
        AbilityLimit::OncePerTurnByName => !used.used_name(state, player, |used| used == name),
    }
}

impl UsedAbilities {
    /// この番に、場のポケモン `pokemon`（いちばん上のカードが `card`）が `ability` 番目の特性を使ったか。
    pub(crate) fn used(&self, pokemon: PokemonId, card: CardIdx, ability: AbilityIndex) -> bool {
        self.0.iter().any(|record| {
            record.pokemon == pokemon && record.card == card && record.ability == ability
        })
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
            if record.pokemon != pokemon.id() || before_evolving {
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

/// 場か手札のポケモン `pokemon` の `index` 番目の特性を使う。
pub(crate) fn use_ability(
    state: &mut GameState,
    player: PlayerId,
    pokemon: CardIdx,
    index: AbilityIndex,
) -> Result<(), InternalError> {
    let id = state
        .card(pokemon)
        .ok_or(ZoneError::UnknownCard(pokemon))?
        .id();
    if state.zones(player).hand().contains(&pokemon) {
        return use_in_hand(state, player, pokemon, id, index);
    }
    let usage = state
        .catalog()
        .abilities(id)
        .get(usize::from(index.0))
        .and_then(|ability| ability.activated.as_ref())
        .map(|activated| activated.usage.clone())
        .ok_or(InternalError::NoAbility(index))?;
    let pokemon_id = state
        .pokemon_id(pokemon)
        .ok_or(ZoneError::NotInPlay(pokemon))?;
    state
        .used_abilities_mut()
        .record(player, pokemon_id, pokemon, index);
    if let Some(pokemon) = state.pokemon_ref(pokemon) {
        state.emit(Event::AbilityUsed {
            pokemon,
            ability: index,
        });
    }
    start(state, &usage, Origin::Ability(pokemon), player, [])
}

/// 手札の `card`（ID は `id`）の `index` 番目の特性を使う。
fn use_in_hand(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    id: CardId,
    index: AbilityIndex,
) -> Result<(), InternalError> {
    let usage = state
        .catalog()
        .abilities(id)
        .get(usize::from(index.0))
        .and_then(|ability| ability.activated_in_hand.clone())
        .ok_or(InternalError::NoAbility(index))?;
    if let Some(card) = state.card_view(card) {
        state.emit(Event::HandAbilityUsed {
            player,
            card,
            ability: index,
        });
    }
    start(state, &usage, Origin::Ability(card), player, [])
}

/// 手札のポケモン `id` を、`player` が、その特性でベンチに出せるか。空きは見ない。
pub(crate) fn benched_from_hand(state: &GameState, player: PlayerId, id: CardId) -> bool {
    let mut abilities = state.catalog().abilities(id).iter();
    abilities.any(|ability| {
        let condition = ability.benched_from_hand.as_ref();
        condition.is_some_and(|condition| holds_now(state, condition, player, None))
    }) && !(state.derived()).negates_out_of_play(state.catalog(), player, id)
}
