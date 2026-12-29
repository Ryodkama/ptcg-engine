//! 場にも手札にも無いカードを使う：トラッシュにあるカードと、番のはじめに引いて手札に加える前のカード。

use crate::applied::Origin;
use crate::catalog::{Ability, EffectSlot, UseEffect, UseFrom};
use crate::decision::{Choice, InternalError};
use crate::effect::{CardSource, Destination, Effect, can_enter_bench};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardId, CardIdx, PlayerId};
use crate::state::{GameState, ZoneError};
use crate::zones::{Location, Zone};

use super::{PlayFrame, User, start, usable};

/// 手番のプレイヤーが、トラッシュのカードで選べる行動。
pub(crate) fn discard_choices(state: &GameState, player: PlayerId) -> Vec<Choice> {
    if !state.catalog().traits_in_game().used_from_discard {
        return Vec::new();
    }
    let cards = state.distinct_cards(state.zones(player).discard(), |_| true);
    cards
        .into_iter()
        .flat_map(|card| choices(state, player, card, UseFrom::Discard))
        .collect()
}

/// 番のはじめに引いた `card` を、手札に加える前に使う答え。
pub(crate) fn drawn_choices(state: &GameState, player: PlayerId, card: CardIdx) -> Vec<Choice> {
    choices(state, player, card, UseFrom::Drawn)
}

/// `id` のカードに書かれている、`from` から使う効果。特性なら、その並び順を添える。
fn usages(
    state: &GameState,
    id: CardId,
    from: UseFrom,
) -> impl Iterator<Item = (Option<AbilityIndex>, &UseEffect)> {
    let catalog = state.catalog();
    let abilities = (0..).map(AbilityIndex).zip(catalog.abilities(id));
    let abilities = abilities.filter_map(move |(index, ability): (_, &Ability)| {
        Some((Some(index), ability.used_from(from)?))
    });
    let trainer = catalog.trainer_effect_from(id, from);
    abilities.chain(trainer.map(|usage| (None, usage)))
}

fn choices(state: &GameState, player: PlayerId, card: CardIdx, from: UseFrom) -> Vec<Choice> {
    let Some(id) = state.card(card).map(|card| card.id()) else {
        return Vec::new();
    };
    // 手札にもどすだけの効果は、もどせないなら使えない（公式 Q&A のタマタマ「ぞうしょく」とリククラゲ
    // 「ねんきんコロニー」）。
    let stuck = from == UseFrom::Discard && state.derived().cannot_take_from_discard(player);
    let negated = || {
        from == UseFrom::Discard
            && (state.derived()).negates_out_of_play(state.catalog(), player, id)
    };
    usages(state, id, from)
        .filter(|&(ability, usage)| {
            let user = User {
                player,
                pokemon: None,
                playing: Some(card),
                text: (id, ability.map_or(EffectSlot::Trainer, EffectSlot::Ability)),
            };
            !(stuck && moves_itself(&usage.effect, Destination::Hand))
                && can_bench_itself(state, card, &usage.effect)
                && usable(state, usage, user)
                && !(ability.is_some() && negated())
        })
        .map(|(ability, _)| match (ability, from) {
            (Some(ability), UseFrom::Discard | UseFrom::Drawn) => Choice::UseAbility {
                pokemon: card,
                ability,
            },
            (None, UseFrom::Discard) => Choice::UseInDiscard { card },
            (None, UseFrom::Drawn) => Choice::Play { card },
        })
        .collect()
}

/// `effect` が `card` 自身をベンチに出すなら、今出せるか。出せないカードで、後半の効果だけを使わせない。
///
/// 手札から出せなくする効果は見ない。手札から使うなら、[`moves_itself`] と合わせて別に見る。
pub(super) fn can_bench_itself(state: &GameState, card: CardIdx, effect: &Effect) -> bool {
    !moves_itself(effect, Destination::Bench)
        || can_enter_bench(state, card, Some(Origin::Ability(card)))
}

/// `effect` が、このカード自身を `wanted` に動かすか。
pub(super) fn moves_itself(effect: &Effect, wanted: Destination) -> bool {
    if let Effect::AndThen { first, .. } = effect {
        return moves_itself(first, wanted);
    }
    let Effect::Seq(steps) = effect else {
        return false;
    };
    steps.iter().any(|step| {
        let (Effect::MoveCards { cards, to } | Effect::MoveCardsRevealed { cards, to }) = step
        else {
            return false;
        };
        *to == wanted
            && steps.iter().any(|step| {
                matches!(step, Effect::CollectCards { from: CardSource::ThisCard, store, .. }
                    if store == cards)
            })
    })
}

/// `player` が `from` の `card` を使う。`ability` は使う特性で、トレーナーズの効果なら `None`。
pub(super) fn use_from(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    ability: Option<AbilityIndex>,
    from: UseFrom,
) -> Result<(), InternalError> {
    let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
    let usage = usages(state, id, from)
        .find(|&(slot, _)| slot == ability)
        .map(|(_, usage)| usage.clone())
        .ok_or(match ability {
            Some(ability) => InternalError::NoAbility(ability),
            None => InternalError::NoTrainerEffect(id),
        })?;
    if let Some(card) = state.card_view(card) {
        state.emit(Event::UsedOutsidePlay {
            player,
            card,
            from,
            ability,
        });
    }
    let origin = match ability {
        Some(_) => Origin::Ability(card),
        None => Origin::Trainer(card),
    };
    // 引いたカードは手札に加える前に使うので、手札ではなく、使っているカードの場所に置く。
    let after = match from {
        UseFrom::Discard => None,
        UseFrom::Drawn => {
            let hand = Location::new(player, Zone::Hand);
            state.move_card(card, hand, Location::new(player, Zone::Playing))?;
            Some(match ability {
                Some(_) => PlayFrame::AddToHand { card },
                None => PlayFrame::Discard { card },
            })
        }
    };
    start(state, &usage, origin, player, after)
}

/// トラッシュの `card` の、手札に加えるなどのトレーナーズの効果を使う。
pub(crate) fn use_in_discard(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
) -> Result<(), InternalError> {
    use_from(state, player, card, None, UseFrom::Discard)
}

/// 番のはじめに引いたカードを、`choice` のとおりに使う。
pub(crate) fn use_drawn(
    state: &mut GameState,
    player: PlayerId,
    choice: Choice,
) -> Result<(), InternalError> {
    let (card, ability) = if let Choice::UseAbility { pokemon, ability } = choice {
        (pokemon, Some(ability))
    } else if let Choice::Play { card } = choice {
        (card, None)
    } else {
        return Err(InternalError::UnexpectedChoice(choice));
    };
    use_from(state, player, card, ability, UseFrom::Drawn)
}
