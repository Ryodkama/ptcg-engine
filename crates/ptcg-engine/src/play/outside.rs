//! 場にも手札にも無いカードを使う：トラッシュにあるカードと、番のはじめに引いたかサイドからとって、手札に加える
//! 前のカード。

use crate::applied::{Origin, Phase};
use crate::attachment;
use crate::card::CardInstance;
use crate::catalog::{Ability, EffectSlot, UseEffect, UseFrom};
use crate::decision::{Choice, InternalError};
use crate::effect::{CardSource, Destination, Effect, EffectFrame, can_enter_bench};
use crate::event::Event;
use crate::ids::{AbilityIndex, CardId, CardIdx, NameId, PlayerId};
use crate::knockout::KnockOutFrame;
use crate::stack::Frame;
use crate::state::{GameState, ZoneError};
use crate::turn::TurnFrame;
use crate::zones::{FieldPokemon, Location, Zone};

use super::{PlayFrame, User, start, usable};

/// 手番のプレイヤーが、トラッシュのカードで選べる行動。
pub(crate) fn discard_choices(state: &GameState, player: PlayerId) -> Vec<Choice> {
    let traits = state.catalog().traits_in_game();
    if !traits.used_from_discard && !traits.united_in_discard {
        return Vec::new();
    }
    let cards = state.distinct_cards(state.zones(player).discard(), |_| true);
    let mut offered: Vec<Choice> = Vec::new();
    // 同じ名前の別の刷りは、どちらを代表にしても同じ 1 匹になる。
    let mut united: Vec<Option<NameId>> = Vec::new();
    for card in cards {
        offered.extend(choices(state, player, card, UseFrom::Discard));
        if traits.united_in_discard && can_unite(state, player, card) {
            let name = state.card(card).map(CardInstance::id);
            let name = name.and_then(|id| state.catalog().name_id(id));
            if !united.contains(&name) {
                united.push(name);
                offered.push(Choice::UseInDiscard { card });
            }
        }
    }
    offered
}

/// `player` が、トラッシュの `card` を代表にして、組み合わせるポケモンをベンチに出せるか。同じ名前のポケモンは、
/// 対戦中に 1 回だけ出せる（カードのルールと、公式 Q&A のポケモンV-UNION）。
fn can_unite(state: &GameState, player: PlayerId, card: CardIdx) -> bool {
    let Some(id) = state.card(card).map(CardInstance::id) else {
        return false;
    };
    let catalog = state.catalog();
    let name = catalog.name_id(id);
    let mut before = state.history().once_per_game(player).iter();
    state.zones(player).has_room(Zone::Bench)
        && united_with(state, player, card).is_some()
        && !before.any(|&before| catalog.name_id(before) == name)
        && state.derived().may_put_in_play(catalog, player, id)
}

/// トラッシュの `card` が、組み合わせるポケモンを表す種類で、ほかの種類もトラッシュにそろっていれば、組み合わせる
/// カード。
fn united_with(state: &GameState, player: PlayerId, card: CardIdx) -> Option<Vec<CardIdx>> {
    let catalog = state.catalog();
    let def = |card: CardIdx| catalog.def_id(state.card(card)?.id());
    let id = state.card(card)?.id();
    let (&first, others) = catalog.union_parts(id).split_first()?;
    if first != id {
        return None;
    }
    let discard = state.zones(player).discard();
    let part = |&part: &CardId| {
        let mut same = discard.iter().copied();
        same.find(|&other| def(other) == catalog.def_id(part))
    };
    others.iter().map(part).collect()
}

/// トラッシュの `card` とほかの種類を組み合わせて、ベンチに出す。
fn unite(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    others: &[CardIdx],
) -> Result<(), InternalError> {
    let seen = state.card_view(card).ok_or(ZoneError::UnknownCard(card))?;
    state.emit(Event::UsedOutsidePlay {
        player,
        card: seen,
        from: UseFrom::Discard,
        ability: None,
    });
    state.unite(player, card, others)?;
    state.history_mut().record_once_per_game(player, seen.id());
    state.push_frame(Frame::Turn(TurnFrame::Main));
    state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
    Ok(())
}

/// 番のはじめに引いた `card` を、手札に加える前に使う答え。
pub(crate) fn drawn_choices(state: &GameState, player: PlayerId, card: CardIdx) -> Vec<Choice> {
    choices(state, player, card, UseFrom::Drawn)
}

/// `player` がとるサイド `card` に、手札に加える前の使い方があるか。今使えるかは見ない。
///
/// 自分の番に、ウラのサイドをとるときだけ使える。ロストゾーンに置くなら使えない（公式 Q&A のガメノデス
/// 「ロストブロック」とトレジャーエネルギー）。
pub(crate) fn has_use_as_prize(state: &GameState, player: PlayerId, card: CardIdx) -> bool {
    let Some(id) = state.card(card).map(|card| card.id()) else {
        return false;
    };
    (is_attachable_prize(state, id) || usages(state, id, UseFrom::Prize).next().is_some())
        && (state.turn()).is_some_and(|turn| turn.player() == player && turn.phase() == Phase::Turn)
        && !state.is_face_up_prize(card)
        && !state.derived().loses_prizes(player)
}

fn is_attachable_prize(state: &GameState, id: CardId) -> bool {
    let def = state.catalog().special_energy(id);
    def.is_some_and(|def| def.attachable_as_prize)
}

/// サイドからとった `cards` を、手札に加える前に使う答え。ほかの効果で別の場所へ動いたカードは使えない。
pub(crate) fn prize_choices(state: &GameState, player: PlayerId, cards: &[CardIdx]) -> Vec<Choice> {
    let zones = state.zones(player);
    // 前の版の保存データでは、まだサイドにある。
    let held =
        |&card: &CardIdx| zones.contains(Zone::Hand, card) || zones.contains(Zone::Prizes, card);
    let held: Vec<CardIdx> = cards.iter().copied().filter(held).collect();
    let held = state.distinct_cards(&held, |_| true);
    held.into_iter()
        .flat_map(|card| {
            let mut uses = choices(state, player, card, UseFrom::Prize);
            uses.extend(attach_choices(state, player, card));
            uses
        })
        .collect()
}

/// サイドからとったエネルギー `card` をつける答え。手札からつけるのではないので、番に 1 回の数にも、手札から
/// つけられなくする効果にもかからない。
fn attach_choices(state: &GameState, player: PlayerId, card: CardIdx) -> Vec<Choice> {
    let id = state.card(card).map(|card| card.id());
    if !id.is_some_and(|id| is_attachable_prize(state, id)) {
        return Vec::new();
    }
    let field = state.zones(player).field().map(FieldPokemon::card);
    field
        .filter(|&to| attachment::can_attach(state, card, to))
        .map(|to| Choice::Attach { energy: card, to })
        .collect()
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
            && (state.derived()).negates_out_of_play(state.catalog(), player, id, Zone::Discard)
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
                && !ability
                    .is_some_and(|ability| state.used_abilities().used_out_of_play(card, ability))
        })
        .map(|(ability, _)| match (ability, from) {
            (Some(ability), UseFrom::Discard | UseFrom::Drawn | UseFrom::Prize) => {
                Choice::UseAbility {
                    pokemon: card,
                    ability,
                }
            }
            (None, UseFrom::Discard) => Choice::UseInDiscard { card },
            (None, UseFrom::Drawn | UseFrom::Prize) => Choice::Play { card },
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

/// `effect` が、いつもこのカード自身を動かすか。動かすなら、もどってきたときにまた使える（公式 Q&A のタマタマ
/// 「ぞうしょく」）。動かさないことがあるなら、「1回使える」を数える。
fn collects_itself(effect: &Effect) -> bool {
    if let Effect::AndThen { first, .. } = effect {
        collects_itself(first)
    } else if let Effect::Seq(steps) = effect {
        steps.iter().any(collects_itself)
    } else {
        matches!(
            effect,
            Effect::CollectCards {
                from: CardSource::ThisCard,
                ..
            }
        )
    }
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
    if let Some(ability) = ability
        && from == UseFrom::Discard
        && !collects_itself(&usage.effect)
    {
        let used = state.used_abilities_mut();
        used.record(player, None, card, ability);
    }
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
    // 引いたカードとサイドからとったカードは手札に加える前に使うので、手札ではなく、使っているカードの場所に置く。
    let after = match from {
        UseFrom::Discard => None,
        UseFrom::Drawn | UseFrom::Prize => {
            let hand = Location::new(player, Zone::Hand);
            state.move_card(card, hand, Location::new(player, Zone::Playing))?;
            Some(match ability {
                Some(_) => PlayFrame::AddToHand { card },
                None => PlayFrame::Discard { card },
            })
        }
    };
    match from {
        UseFrom::Discard | UseFrom::Drawn => start(state, &usage, origin, player, after),
        // サイドをとる途中なので、きぜつの確認は、とり終えたあとの手順に任せる。
        UseFrom::Prize => {
            let effect = EffectFrame::new(state, usage.effect, origin)?.used_by(player);
            for frame in after
                .map(Frame::Play)
                .into_iter()
                .chain([Frame::Effect(effect)])
            {
                state.push_frame(frame);
            }
            Ok(())
        }
    }
}

/// トラッシュの `card` の、手札に加えるなどのトレーナーズの効果を使うか、組み合わせてベンチに出す。
pub(crate) fn use_in_discard(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
) -> Result<(), InternalError> {
    if let Some(others) = united_with(state, player, card) {
        return unite(state, player, card, &others);
    }
    use_from(state, player, card, None, UseFrom::Discard)
}

/// 番のはじめに引いたカードを、`choice` のとおりに使う。
pub(crate) fn use_drawn(
    state: &mut GameState,
    player: PlayerId,
    choice: Choice,
) -> Result<(), InternalError> {
    let (card, ability) = used_card(choice)?;
    use_from(state, player, card, ability, UseFrom::Drawn)
}

/// サイドからとったカードを、`choice` のとおりに使うか、つける。
pub(crate) fn use_prize(
    state: &mut GameState,
    player: PlayerId,
    choice: Choice,
) -> Result<(), InternalError> {
    if let Choice::Attach { energy, to } = choice {
        // 手札からつけたときの効果が働かないように、手札を離れてからつける。
        let [hand, playing] = [Zone::Hand, Zone::Playing].map(|zone| Location::new(player, zone));
        state.move_card(energy, hand, playing)?;
        return Ok(state.attach_energy(energy, playing, to)?);
    }
    let (card, ability) = used_card(choice)?;
    use_from(state, player, card, ability, UseFrom::Prize)
}

/// 手札に加える前のカードを使う `choice` の、カードと、特性ならその並び順。
fn used_card(choice: Choice) -> Result<(CardIdx, Option<AbilityIndex>), InternalError> {
    if let Choice::UseAbility { pokemon, ability } = choice {
        Ok((pokemon, Some(ability)))
    } else if let Choice::Play { card } = choice {
        Ok((card, None))
    } else {
        Err(InternalError::UnexpectedChoice(choice))
    }
}
