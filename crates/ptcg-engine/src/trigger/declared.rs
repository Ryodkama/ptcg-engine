//! 宣言して使う「〜したとき、1 回使える」特性（docs/design-effects.md 6.3、上級ガイド p.53〜54）。
//!
//! 進化させる、ベンチに出す、エネルギーをつける、の行動のあと、その特性を使う行動を番の中の行動の
//! 一覧に出す。ほかの行動を選んだら、使わなかった機会は消える。

use serde::{Deserialize, Serialize};

use crate::applied::{Origin, Phase};
use crate::catalog::{Ability, DeclaredWhen};
use crate::decision::{Choice, InternalError};
use crate::derived::{PokemonDerived, compute_derived};
use crate::effect::{EffectFrame, holds_now, may_change};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardIdx, PlayerId, PokemonId};
use crate::stack::Frame;
use crate::state::{GameState, ZoneError};

/// 宣言して使う特性を、使える機会 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Opportunity {
    pokemon: PokemonId,
    ability: AbilityIndex,
}

/// 前の行動で得た機会を消す。番の中の行動を選ぶたびに、その行動を行う前に呼ぶ。
pub(crate) fn clear_opportunities(state: &mut GameState) {
    state.triggers_mut().opportunities.clear();
}

/// 場のポケモン `pokemon`（いちばん上のカード）に `when` の行動をしたので使えるようになった特性を記録する。
pub(crate) fn open_opportunities(state: &mut GameState, pokemon: CardIdx, when: DeclaredWhen) {
    let Some(id) = state.pokemon_id(pokemon) else {
        return;
    };
    let Some(card) = state.card(pokemon) else {
        return;
    };
    let opened: Vec<Opportunity> = (0..=u8::MAX)
        .zip(state.catalog().abilities(card.id()))
        .filter(|(_, ability)| declared_when(ability) == Some(when))
        .map(|(index, _)| Opportunity {
            pokemon: id,
            ability: AbilityIndex(index),
        })
        .collect();
    state.triggers_mut().opportunities = opened;
}

fn declared_when(ability: &Ability) -> Option<DeclaredWhen> {
    ability.declared.as_ref().map(|declared| declared.when)
}

/// `player` が今使える、宣言して使う特性。特性がなくなっているポケモンの特性、使える条件を
/// 満たさないか使っても何も変わらないと分かっている特性と、宣言して使う特性でない番号（壊れた保存データ）は出さない。
pub(crate) fn declared_choices(state: &GameState, player: PlayerId) -> Vec<Choice> {
    let opportunities = &state.triggers().opportunities;
    if opportunities.is_empty() {
        return Vec::new();
    }
    let derived = compute_derived(state, Phase::Turn);
    opportunities
        .iter()
        .filter_map(|opportunity| {
            let pokemon = state
                .zones(player)
                .field()
                .find(|pokemon| pokemon.id() == opportunity.pokemon)?
                .card();
            let declared = state.card(pokemon).is_some_and(|card| {
                state
                    .catalog()
                    .abilities(card.id())
                    .get(usize::from(opportunity.ability.0))
                    .and_then(|ability| ability.declared.as_ref())
                    .is_some_and(|declared| {
                        let pokemon = Some(opportunity.pokemon);
                        // 起動の特性と同じく、何も変わらないと分かっているなら使えない。
                        holds_now(state, &declared.condition, player, pokemon)
                            && may_change(state, &declared.effect, player, pokemon, None, false)
                    })
            });
            (declared
                && derived
                    .pokemon(pokemon)
                    .is_some_and(PokemonDerived::abilities_active))
            .then_some(Choice::UseAbility {
                pokemon,
                ability: opportunity.ability,
            })
        })
        .collect()
}

/// 場のポケモン `pokemon` の `ability` 番目の、宣言して使う特性の効果を始める。
///
/// # Errors
///
/// - `pokemon` がアリーナに無い：[`ZoneError::UnknownCard`]
/// - その特性が宣言して使う特性でない：[`InternalError::UnexpectedChoice`]
pub(crate) fn use_declared(
    state: &mut GameState,
    pokemon: CardIdx,
    ability: AbilityIndex,
) -> Result<(), InternalError> {
    let id = state
        .card(pokemon)
        .ok_or(ZoneError::UnknownCard(pokemon))?
        .id();
    let effect = state
        .catalog()
        .abilities(id)
        .get(usize::from(ability.0))
        .and_then(|ability| ability.declared.as_ref())
        .map(|declared| declared.effect.clone())
        .ok_or(InternalError::UnexpectedChoice(Choice::UseAbility {
            pokemon,
            ability,
        }))?;
    let frame = EffectFrame::new(state, effect, Origin::Ability(pokemon))?;
    // 「この番、●●を使っていたなら」の判定のため、起動の特性と同じく記録する。
    let (Some(player), Some(id)) = (
        state.find_pokemon(pokemon).map(|at| at.player),
        state.pokemon_id(pokemon),
    ) else {
        return Err(ZoneError::NotInPlay(pokemon).into());
    };
    state
        .used_abilities_mut()
        .record(player, id, pokemon, ability);
    // 宣言して使うので、起動の特性と同じく使ったことを両者に知らせる。
    if let Some(pokemon) = state.pokemon_ref(pokemon) {
        state.emit(Event::AbilityUsed { pokemon, ability });
    }
    state.push_frame(Frame::Effect(frame));
    Ok(())
}
