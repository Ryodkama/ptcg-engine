//! 宣言して使う「〜したとき、1 回使える」特性（docs/design-effects.md 6.3、上級ガイド p.53〜54）。
//!
//! 進化させる、ベンチに出す、エネルギーをつける、バトル場とベンチを入れ替わる、の行動のあと、その特性を使う
//! 行動を番の中の行動の一覧に出す。ほかの行動を選んだら、使わなかった機会は消える。ワザや番の終わりの効果で
//! 入れ替わったときは、番の中の行動を選ばないので、使うかだけを選ぶ（`TurnFrame::DeclaredAbilities`）。

use serde::{Deserialize, Serialize};

use crate::applied::Origin;
use crate::card::CardInstance;
use crate::catalog::{Ability, DeclaredWhen, EffectSlot, MovedPokemon};
use crate::decision::{Choice, InternalError};
use crate::derived::{Derived, PokemonDerived};
use crate::effect::{
    CardFilter, EffectFrame, SeenBy, declared_may_be_used, field_pokemon, matches_filter,
    picks_stadium, same_name,
};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardIdx, PlayerId, PokemonId};
use crate::stack::Frame;
use crate::state::{GameState, ZoneError};
use crate::trigger::Triggers;
use crate::zones::FieldPokemon;

/// 宣言して使う特性を、使える機会 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Opportunity {
    pokemon: PokemonId,
    ability: AbilityIndex,
    /// 機会を得た特性が書かれているカード。いちばん上のカードか、BREAK進化ポケモンが引きつぐカード。カードが変われば、
    /// 特性も別のものになる。
    #[serde(default)]
    card: Option<CardIdx>,
    /// エネルギーをつけて得た機会なら、つけたエネルギー。1 枚ごとに 1 つの機会にする。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    energy: Option<CardIdx>,
}

impl Opportunity {
    /// `pokemon` が持つ、`card` に書かれている `ability` 番目の特性の機会か。
    fn is_for(&self, pokemon: PokemonId, card: CardIdx, ability: AbilityIndex) -> bool {
        self.pokemon == pokemon && self.ability == ability && self.card.is_none_or(|of| of == card)
    }
}

impl Triggers {
    /// `opportunities` の機会だけがあり、照合を待つ出来事は無い。ポケモンの番号、いちばん上のカード、特性の
    /// 並び順で、選べる行動に出る順。
    pub(crate) fn with_opportunities(
        opportunities: impl IntoIterator<Item = (PokemonId, CardIdx, AbilityIndex, Option<CardIdx>)>,
    ) -> Self {
        let opportunities = opportunities.into_iter();
        Self {
            opportunities: opportunities
                .map(|(pokemon, card, ability, energy)| Opportunity {
                    pokemon,
                    ability,
                    card: Some(card),
                    energy,
                })
                .collect(),
            ..Self::default()
        }
    }

    /// 機会を得たポケモン、特性が書かれているカード、特性の並び順、効果が使うつけたエネルギー。
    pub(crate) fn opportunities(
        &self,
    ) -> impl Iterator<Item = (PokemonId, Option<CardIdx>, AbilityIndex, Option<CardIdx>)> + '_
    {
        let opportunities = self.opportunities.iter();
        opportunities.map(|open| (open.pokemon, open.card, open.ability, open.energy))
    }
}

/// 前の行動で得た機会を消す。番の中の行動を選ぶたびに、その行動を行う前に呼ぶ。
pub(crate) fn clear_opportunities(state: &mut GameState) {
    state.triggers_mut().opportunities.clear();
}

/// 場のポケモン `pokemon`（いちばん上のカード）に `when` の行動をしたので使えるようになった特性を記録する。
pub(crate) fn open_opportunities(state: &mut GameState, pokemon: CardIdx, when: DeclaredWhen) {
    let opened = matching(state, pokemon, |ability| ability == when);
    add(state, opened);
}

/// 場のポケモン `pokemon`（いちばん上のカード）に、手札から `energy` をつけたので使えるようになった特性を記録する。
pub(crate) fn open_attached_opportunities(
    state: &mut GameState,
    pokemon: CardIdx,
    energy: CardIdx,
) {
    let attached = energy;
    let energy = state.card(energy).map(CardInstance::id);
    let mut opened = matching(state, pokemon, |when| match when {
        DeclaredWhen::EnergyAttached => true,
        DeclaredWhen::BasicEnergyAttached(_) => {
            matches_filter(state, attached, &CardFilter::BasicEnergy)
        }
        DeclaredWhen::EnergyOfAttached(wanted) => {
            matches_filter(state, attached, &CardFilter::EnergyOf(wanted))
        }
        DeclaredWhen::EnergyAttachedNamed(part) => {
            energy.is_some_and(|energy| state.catalog().name_contains(energy, part))
        }
        DeclaredWhen::Evolved
        | DeclaredWhen::PlayedToBench
        | DeclaredWhen::ToolAttachedNamed(_)
        | DeclaredWhen::PlayedWithAttack(_)
        | DeclaredWhen::MovedToActive(_)
        | DeclaredWhen::MovedToBench => false,
    });
    for opportunity in &mut opened {
        opportunity.energy = Some(attached);
    }
    add(state, opened);
}

/// 場のポケモン `pokemon`（いちばん上のカード）に、手札からどうぐ `tool` をつけたので使えるようになった特性を記録する。
pub(crate) fn open_tool_opportunities(state: &mut GameState, pokemon: CardIdx, tool: CardIdx) {
    if !state.catalog().traits_in_game().hears_played_cards {
        return;
    }
    let Some(tool) = state.card(tool).map(CardInstance::id) else {
        return;
    };
    let opened = matching(state, pokemon, |when| {
        matches!(when, DeclaredWhen::ToolAttachedNamed(part)
            if state.catalog().name_contains(tool, part))
    });
    add(state, opened);
}

/// `player` が手札から場に出したポケモン `played`（いちばん上のカード）で使えるようになった、場のポケモンの特性を
/// 記録する。
pub(crate) fn open_played_opportunities(state: &mut GameState, player: PlayerId, played: CardIdx) {
    if !state.catalog().traits_in_game().hears_played_cards {
        return;
    }
    let field = state.zones(player).field().map(FieldPokemon::card);
    let holders: Vec<CardIdx> = field.collect();
    for holder in holders {
        let opened = matching(state, holder, |when| {
            matches!(when, DeclaredWhen::PlayedWithAttack(skill)
                if matches_filter(state, played, &CardFilter::WithSkill(skill)))
        });
        add(state, opened);
    }
}

/// 場のカード `pokemon` の `ability` 番目の特性を、使えるようになる出来事。
fn when_of(state: &GameState, pokemon: CardIdx, ability: AbilityIndex) -> Option<DeclaredWhen> {
    let abilities = state.catalog().abilities(state.card(pokemon)?.id());
    declared_when(abilities.get(usize::from(ability.0))?)
}

/// `player` のポケモン `promoted` がベンチからバトル場に出るか、`benched` がバトル場からベンチにもどったので
/// 使えるようになった特性を記録する。相手の番とポケモンチェックで得た機会は、使うかを聞く前に次の番の始まりで
/// 消える（公式 Q&A のテツノブジンex「タキオンビット」）。
pub(crate) fn open_move_opportunities(
    state: &mut GameState,
    player: PlayerId,
    promoted: Option<CardIdx>,
    benched: Option<CardIdx>,
) {
    let field: Vec<CardIdx> = state
        .zones(player)
        .field()
        .map(FieldPokemon::card)
        .collect();
    let mut opened = Vec::new();
    for holder in field {
        opened.extend(matching(state, holder, |when| match when {
            DeclaredWhen::MovedToActive(MovedPokemon::This) => promoted == Some(holder),
            DeclaredWhen::MovedToActive(MovedPokemon::OwnNamed(name)) => {
                promoted.is_some_and(|promoted| same_name(state, promoted, name))
            }
            DeclaredWhen::MovedToBench => benched == Some(holder),
            DeclaredWhen::ToolAttachedNamed(_) | DeclaredWhen::PlayedWithAttack(_) => false,
            DeclaredWhen::Evolved
            | DeclaredWhen::PlayedToBench
            | DeclaredWhen::EnergyAttached
            | DeclaredWhen::EnergyAttachedNamed(_)
            | DeclaredWhen::BasicEnergyAttached(_)
            | DeclaredWhen::EnergyOfAttached(_) => false,
        }));
    }
    add(state, opened);
}

/// 場のポケモン `pokemon`（いちばん上のカード）の、使えるようになる出来事が `when` を満たす特性。
fn matching(
    state: &GameState,
    pokemon: CardIdx,
    when: impl Fn(DeclaredWhen) -> bool,
) -> Vec<Opportunity> {
    let Some(id) = state.pokemon_id(pokemon) else {
        return Vec::new();
    };
    let Some(holder) = field_pokemon(state, id) else {
        return Vec::new();
    };
    let mut opened = Vec::new();
    for of in state.text_cards(holder) {
        let Some(card) = state.card(of) else {
            continue;
        };
        for (index, ability) in (0..=u8::MAX).zip(state.catalog().abilities(card.id())) {
            // 「このカードを手札から出して進化させたとき」は、BREAK進化のカードを出したときには働かない（効果文の
            // 「このカード」は、下のカード。公式 Q&A に記述なし）。
            let when = |declared| {
                when(declared) && (of == pokemon || !matches!(declared, DeclaredWhen::Evolved))
            };
            if declared_when(ability).is_some_and(when) {
                opened.push(Opportunity {
                    pokemon: id,
                    ability: AbilityIndex(index),
                    card: Some(of),
                    energy: None,
                });
            }
        }
    }
    opened
}

fn add(state: &mut GameState, opened: Vec<Opportunity>) {
    let opportunities = &mut state.triggers_mut().opportunities;
    for opportunity in opened {
        if !opportunities.contains(&opportunity) {
            opportunities.push(opportunity);
        }
    }
}

/// 使う特性の機会だけを消す。同じ行動で得たほかの特性は、続けて使える。`one` なら、つけたエネルギー 1 枚ぶんだけを消す
/// （「エネルギーをつけるたび、1回使える」。公式 Q&A のフシギバナ&ツタージャGXとアシレーヌ「ハーモニクス」）。
fn close(
    state: &mut GameState,
    pokemon: PokemonId,
    card: CardIdx,
    ability: AbilityIndex,
    one: bool,
) {
    let opportunities = &mut state.triggers_mut().opportunities;
    let mut closed = false;
    opportunities.retain(|open| {
        let used = open.is_for(pokemon, card, ability) && !(one && closed);
        closed |= used;
        !used
    });
}

fn declared_when(ability: &Ability) -> Option<DeclaredWhen> {
    ability.declared.as_ref().map(|declared| declared.when)
}

/// `player` が今使える、宣言して使う特性。特性がなくなっているポケモンの特性、使える条件を
/// 満たさないか使っても何も変わらないと分かっている特性と、宣言して使う特性でない番号（壊れた保存データ）は出さない。
pub(crate) fn declared_choices(
    state: &GameState,
    player: PlayerId,
    derived: &Derived,
) -> Vec<Choice> {
    choices_seen_by(state, player, derived, SeenBy::Owner)
}

/// 相手から見て、`player` が今使えるかもしれない、宣言して使う特性。相手の知らない手札の中身では変わらない。
/// [`declared_choices`] の特性を、すべて含む。
pub(crate) fn declared_in_public(state: &GameState, player: PlayerId) -> Vec<Choice> {
    choices_seen_by(state, player, state.derived(), SeenBy::Both)
}

fn choices_seen_by(
    state: &GameState,
    player: PlayerId,
    derived: &Derived,
    seen: SeenBy,
) -> Vec<Choice> {
    let opportunities = &state.triggers().opportunities;
    if opportunities.is_empty() {
        return Vec::new();
    }
    // 同じ特性の機会は、つけたエネルギーの数だけある。
    let mut offered: Vec<(PokemonId, Option<CardIdx>, AbilityIndex)> = Vec::new();
    opportunities
        .iter()
        .filter(|opportunity| {
            let ability = (opportunity.pokemon, opportunity.card, opportunity.ability);
            let first = !offered.contains(&ability);
            offered.push(ability);
            first
        })
        .filter_map(|opportunity| {
            let holder = state
                .zones(player)
                .field()
                .find(|pokemon| pokemon.id() == opportunity.pokemon)?;
            let pokemon = holder.card();
            let of = opportunity.card.unwrap_or(pokemon);
            if !state.text_cards(holder).any(|card| card == of) {
                return None;
            }
            let declared = state.card(of).is_some_and(|card| {
                state
                    .catalog()
                    .abilities(card.id())
                    .get(usize::from(opportunity.ability.0))
                    .and_then(|ability| ability.declared.as_ref())
                    .is_some_and(|declared| {
                        // 「〜出たとき、1回使える」は、同じ番にもう一度出ても使えない。
                        let once = match declared.when {
                            DeclaredWhen::MovedToActive(_) | DeclaredWhen::MovedToBench => true,
                            DeclaredWhen::Evolved
                            | DeclaredWhen::PlayedToBench
                            | DeclaredWhen::EnergyAttached
                            | DeclaredWhen::EnergyAttachedNamed(_)
                            | DeclaredWhen::BasicEnergyAttached(_)
                            | DeclaredWhen::EnergyOfAttached(_)
                            | DeclaredWhen::ToolAttachedNamed(_)
                            | DeclaredWhen::PlayedWithAttack(_) => false,
                        };
                        if once
                            && state.used_abilities().used(
                                opportunity.pokemon,
                                of,
                                opportunity.ability,
                            )
                        {
                            return false;
                        }
                        // 起動の特性と同じく、何も変わらないと分かっているなら使えない。
                        let text = (card.id(), EffectSlot::Ability(opportunity.ability));
                        declared_may_be_used(
                            state,
                            text,
                            declared,
                            player,
                            opportunity.pokemon,
                            seen,
                        )
                    })
            });
            (declared
                && derived
                    .pokemon(pokemon)
                    .is_some_and(PokemonDerived::abilities_active))
            .then_some(Choice::UseAbility {
                pokemon: of,
                ability: opportunity.ability,
            })
        })
        .collect()
}

/// `choice` で使う、宣言して使う特性が、場のスタジアムを動かすか。
pub(super) fn takes_stadium(state: &GameState, choice: Choice) -> bool {
    let Choice::UseAbility { pokemon, ability } = choice else {
        return false;
    };
    let Some(card) = state.card(pokemon) else {
        return false;
    };
    let ability = state
        .catalog()
        .abilities(card.id())
        .get(usize::from(ability.0));
    ability
        .and_then(|ability| ability.declared.as_ref())
        .is_some_and(|declared| picks_stadium(&declared.effect))
}

/// [`declared_choices`] のうち、手札からエネルギーをつけたので使えるもの。
pub(super) fn attached_choices(state: &GameState, player: PlayerId) -> Vec<Choice> {
    if state.triggers().opportunities.is_empty() {
        return Vec::new();
    }
    let by_energy = |choice: &Choice| {
        let Choice::UseAbility { pokemon, ability } = *choice else {
            return false;
        };
        let abilities = state
            .card(pokemon)
            .map(|card| state.catalog().abilities(card.id()));
        let when = abilities
            .and_then(|abilities| abilities.get(usize::from(ability.0)))
            .and_then(declared_when);
        matches!(
            when,
            Some(
                DeclaredWhen::EnergyAttached
                    | DeclaredWhen::EnergyAttachedNamed(_)
                    | DeclaredWhen::BasicEnergyAttached(_)
                    | DeclaredWhen::EnergyOfAttached(_)
            )
        )
    };
    let mut choices = declared_choices(state, player, state.derived());
    choices.retain(by_energy);
    choices
}

/// 場のポケモンが持つ、`of` に書かれている `ability` 番目の、宣言して使う特性の効果を始める。
///
/// # Errors
///
/// - `of` がアリーナに無い：[`ZoneError::UnknownCard`]
/// - その特性が宣言して使う特性でない：[`InternalError::UnexpectedChoice`]
pub(crate) fn use_declared(
    state: &mut GameState,
    of: CardIdx,
    ability: AbilityIndex,
) -> Result<(), InternalError> {
    let id = state.card(of).ok_or(ZoneError::UnknownCard(of))?.id();
    let effect = state
        .catalog()
        .abilities(id)
        .get(usize::from(ability.0))
        .and_then(|ability| ability.declared.as_ref())
        .map(|declared| declared.effect.clone())
        .ok_or(InternalError::UnexpectedChoice(Choice::UseAbility {
            pokemon: of,
            ability,
        }))?;
    let mut players = PlayerId::ALL.into_iter();
    let (player, pokemon, number) = players
        .find_map(|player| {
            let holder = state.holder_of_text(player, of)?;
            Some((player, holder.card(), holder.id()))
        })
        .ok_or(ZoneError::NotInPlay(of))?;
    let frame = EffectFrame::new(state, effect, Origin::Ability(pokemon))?;
    // 「この番、●●を使っていたなら」の判定のため、起動の特性と同じく記録する。
    let when = when_of(state, of, ability);
    let frame = if let Some(DeclaredWhen::BasicEnergyAttached(store)) = when {
        let opened = state.triggers().opportunities.iter();
        let opened = opened.filter(|open| open.is_for(number, of, ability));
        frame.with_known_cards(store, opened.filter_map(|open| open.energy).collect())
    } else {
        frame
    };
    let one = matches!(
        when,
        Some(
            DeclaredWhen::EnergyAttached
                | DeclaredWhen::EnergyAttachedNamed(_)
                | DeclaredWhen::EnergyOfAttached(_)
        )
    );
    close(state, number, of, ability, one);
    state
        .used_abilities_mut()
        .record(player, Some(number), of, ability);
    // 宣言して使うので、起動の特性と同じく使ったことを両者に知らせる。
    if let Some(pokemon) = state.pokemon_ref(pokemon) {
        state.emit(Event::AbilityUsed {
            pokemon,
            ability,
            of: (pokemon.card().idx() != of).then_some(id),
        });
    }
    state.push_frame(Frame::Effect(frame));
    Ok(())
}
