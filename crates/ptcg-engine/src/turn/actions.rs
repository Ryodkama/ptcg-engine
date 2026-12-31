//! 番の中の行動：たねポケモンをベンチに出す、進化させる、エネルギーをつける、にげる
//! （上級ガイド p.7〜11）、トレーナーズと特性を使う（使えるかと使ったあとの処理は `play`）、
//! ワザを使う（宣言のあとの手順は `attack`）。
//!
//! 選べる行動の一覧と、選んだ行動の処理を持つ。一覧と `apply` の検証は同じ一覧から作るので
//! （docs/design-decisions.md 2 章）、できない行動は一覧に出さないだけでよい。

use crate::applied::Origin;
use crate::attachment;
use crate::attack;
use crate::card::CardInstance;
use crate::catalog::{CardKind, ContinuousEffect, DeclaredWhen, PokemonAction};
use crate::decision::{Choice, InternalError, NewActiveReason, Picks};
use crate::derived::{Derived, PokemonDerived, Source, most_more_cards};
use crate::effect::{
    Effect, EffectFrame, PlayerSpec, Purpose, attached_unit, enters_only_by_replacing,
};
use crate::event::Event;
use crate::history::Happening;
use crate::ids::CardIdx;
use crate::ids::PlayerId;
use crate::knockout::KnockOutFrame;
use crate::play::{self, PlayWay};
use crate::rng::CoinFace;
use crate::stack::{Frame, Progress};
use crate::state::{DistinctCard, GameState, ZoneError};
use crate::trigger::{self, TriggerEvent};
use crate::zones::{FieldPokemon, Location, Pile, Zone};

use super::{OncePerTurn, TurnFrame, TurnInfo};

/// 番の中で、手番のプレイヤーが選べる行動。番を終えることは、いつでも選べる。
///
/// 並びは、直前の行動で使えるようになった宣言して使う特性、手札のカードの行動（手札の順。
/// たねポケモンを出す、進化させる、エネルギーをつける、トレーナーズを使う、手札で使う特性）、起動の特性、トラッシュで使う効果、ワザ、
/// にげる、番を終える。公式ルールでは決まらないので、C++ 版の選択肢の並びに合わせる。
pub(super) fn main_actions(state: &GameState, turn: TurnInfo) -> Vec<Choice> {
    let player = turn.player();
    let zones = state.zones(player);
    let can_play_basic = zones.bench_room() > 0;
    let derived = state.derived();
    let can_attach =
        !turn.has_used(OncePerTurn::AttachEnergy) || derived.attaches_any_number(player);
    let mut choices = trigger::declared_choices(state, player, derived);
    // 広げ直さずに済むことが多い数。
    choices.reserve(24);
    let catalog = state.catalog();
    for DistinctCard { card, id, kind, .. } in state.distinct_kinds(zones.hand(), |_| true) {
        // 化石は、手札ではグッズなので、グッズを出せないなら出せない（公式 Q&A のフリージオ「カチカチロック」）。
        let is_fossil = || {
            kind.trainer()
                .is_some_and(|kind| derived.may_play(player, kind))
                && catalog.is_fossil(id)
                && !catalog.enters_only_in_setup(id)
                && derived.may_play_card(state, player, card)
        };
        let is_basic = || {
            kind.is_basic_pokemon()
                && !enters_only_by_replacing(state, card)
                && derived.may_play_card(state, player, card)
        };
        let by_ability = || {
            kind.is_pokemon()
                && play::benched_from_hand(state, player, id)
                && derived.may_play_card(state, player, card)
        };
        if can_play_basic && (is_basic() || is_fossil() || by_ability()) {
            choices.push(Choice::PlayBasic { card });
        }
        // 進化先は同じカードをまとめるが、進化させるポケモンはまとめない。
        if kind.is_pokemon() && !kind.is_basic_pokemon() && derived.may_evolve_from_hand(player) {
            choices.extend(
                zones
                    .field()
                    .filter(|pokemon| can_evolve(state, turn, derived, card, pokemon))
                    .map(|pokemon| Choice::Evolve {
                        card,
                        target: pokemon.card(),
                    }),
            );
        }
        // 同じエネルギーはまとめるが、つける先のポケモンはまとめない（docs/design-decisions.md 5 章）。
        if kind.is_energy()
            && can_attach
            && derived.may_play_card(state, player, card)
            && (kind != CardKind::SpecialEnergy
                || attachment::can_pay_hand_cost(state, player, card))
        {
            choices.extend(
                zones
                    .field()
                    .filter(|pokemon| attachment::can_attach(state, card, pokemon.card()))
                    .filter(|pokemon| {
                        let values = derived.pokemon(pokemon.card());
                        !values.is_some_and(PokemonDerived::no_energy_from_hand)
                    })
                    .map(|pokemon| Choice::Attach {
                        energy: card,
                        to: pokemon.card(),
                    }),
            );
        }
        if let Some(trainer) = kind.trainer() {
            play::add_hand_choices(state, turn, derived, (card, trainer), &mut choices);
        }
        choices.extend(play::hand_ability_choices(state, player, card, id));
    }
    choices.extend(play::ability_choices(state, turn, derived));
    choices.extend(play::discard_choices(state, player));
    choices.extend(
        zones
            .field()
            .map(FieldPokemon::card)
            .filter(|&pokemon| may_leave_play(state, player, pokemon))
            .map(|pokemon| Choice::DiscardFossil { pokemon }),
    );
    choices.extend(play::stadium_choice(state, turn));
    choices.extend(attack::attack_choices(state, turn, derived));
    if can_retreat(state, turn, derived) {
        choices.push(Choice::Retreat);
    }
    choices.push(Choice::EndTurn);
    choices
}

/// `card` が化石か。
fn is_fossil(state: &GameState, card: CardIdx) -> bool {
    let id = state.card(card).map(CardInstance::id);
    id.is_some_and(|id| state.catalog().is_fossil(id))
}

/// 場の `card` が、自分の番にいつでもトラッシュできる化石か、バトル場から山札の下にもどせる人形か。
fn may_leave_play(state: &GameState, player: PlayerId, card: CardIdx) -> bool {
    let is_active = || state.zones(player).contains(Zone::Active, card);
    is_fossil(state, card) && (!returns_to_deck(state, card) || is_active())
}

/// 場に出したトレーナーズ `card` が、トラッシュする代わりに山札の下にもどせるか。
fn returns_to_deck(state: &GameState, card: CardIdx) -> bool {
    let id = state.card(card).map(CardInstance::id);
    let passives = id.map(|id| state.catalog().trainer_passives(id));
    let mut passives = passives.unwrap_or_default().iter();
    passives.any(|passive| passive.effect == ContinuousEffect::ReturnsFromActiveToDeck)
}

/// 手札の進化ポケモン `card` で、場の `pokemon` を進化させられるか（上級ガイド p.8、あそびかた
/// 「ポケモンを進化させる」）。プレイヤーが手札から進化させられるかは見ない。おたがいの最初の番は進化できず、
/// 場に出したか進化したその番のポケモンも、そうできる効果を受けていなければ進化できない。
fn can_evolve(
    state: &GameState,
    turn: TurnInfo,
    derived: &Derived,
    card: CardIdx,
    pokemon: &FieldPokemon,
) -> bool {
    let id = |card| state.card(card).map(CardInstance::id);
    let (Some(evolution), Some(base)) = (id(card), id(pokemon.card())) else {
        return false;
    };
    let catalog = state.catalog();
    let as_other = || {
        derived.pokemon(pokemon.card()).is_some_and(|values| {
            let mut names = values.evolves_from_hand_as().iter();
            let stages = values.evolves_from_hand_into();
            names.any(|&(name, into)| {
                catalog.tags(evolution).contains(into) && catalog.can_evolve_from(evolution, name)
            }) || heals_before_evolving(state, values, card)
                || (!stages.is_empty()
                    && catalog
                        .stage(evolution)
                        .is_some_and(|stage| stages.contains(&stage)))
        })
    };
    let player = turn.player();
    if !(catalog.can_evolve_from(evolution, base) || as_other())
        || enters_only_by_replacing(state, card)
        || !derived.may_play_card(state, player, card)
        || derived
            .pokemon(pokemon.card())
            .is_some_and(PokemonDerived::cannot_evolve_by_hand)
    {
        return false;
    }
    evolution_timing_allows(turn, pokemon)
        || derived
            .pokemon(pokemon.card())
            .is_some_and(PokemonDerived::may_evolve_any_turn)
        || catalog
            .ancient_trait(evolution)
            .iter()
            .any(|passive| passive.effect == ContinuousEffect::EvolvesFromHandAnyTurn)
        || (is_past_first_turns(turn)
            && catalog.pokemon(evolution).is_some_and(|stats| {
                derived
                    .pokemon(pokemon.card())
                    .is_some_and(|d| stats.types.iter().any(|t| d.may_evolve_on_entered_turn(t)))
            }))
}

/// 手札の `card` への進化が、派生値 `values` のポケモンの、進化の前に HP をすべて回復する効果によるか。
fn heals_before_evolving(state: &GameState, values: &PokemonDerived, card: CardIdx) -> bool {
    let catalog = state.catalog();
    let mut names = values.evolves_from_hand_healing_as().iter();
    names.any(|&name| {
        state
            .card(card)
            .is_some_and(|card| catalog.can_evolve_from(card.id(), name))
    })
}

/// おたがいの最初の番を過ぎたか。番の数が 1 と 2 は、先攻と後攻の最初の番。
fn is_past_first_turns(turn: TurnInfo) -> bool {
    turn.number() > 2
}

/// 進化の時期の制限（上級ガイド p.8）で、今の番に `pokemon` を進化させてよいか。おたがいの最初の
/// 番ではなく、`pokemon` がこの番に場に出たのでも進化したのでもない。
pub(crate) fn evolution_timing_allows(turn: TurnInfo, pokemon: &FieldPokemon) -> bool {
    is_past_first_turns(turn) && pokemon.entered_turn().is_none_or(|t| t < turn.number())
}

/// にげられるか（上級ガイド p.7〜8）。この番にまだにげておらず、ベンチにポケモンがいて、
/// バトルポケモンがねむり・マヒでなく、にげるためのエネルギーの数以上のエネルギーが付いている。
/// ベンチが満員でもにげられる。にげられない効果は、にげるためのエネルギーが
/// なくなる効果より優先する（p.17）。
fn can_retreat(state: &GameState, turn: TurnInfo, derived: &Derived) -> bool {
    let player = turn.player();
    let zones = state.zones(player);
    let Some(field) = zones.active() else {
        return false;
    };
    let Some(active) = derived.pokemon(field.card()) else {
        return false;
    };
    let by_rule = !field.conditions().restricts(PokemonAction::Retreat);
    let enough_energy = active
        .retreat_cost()
        .is_some_and(|cost| active.energy().total() >= u32::from(cost.0));
    !turn.has_used(OncePerTurn::Retreat)
        && !zones.bench().is_empty()
        && enough_energy
        && active.may(PokemonAction::Retreat, by_rule)
}

/// `player` のバトルポケモンの、継続効果を反映したにげるためのエネルギーの数。
/// バトルポケモンがいなければ `None`。数は個数で、1 枚で複数個ぶんのエネルギーは個数で払う
/// （p.24、30）。
pub(super) fn retreat_cost(state: &GameState, player: PlayerId) -> Option<u8> {
    let active = state.zones(player).active()?;
    state
        .derived()
        .pokemon(active.card())
        .and_then(PokemonDerived::retreat_cost)
        .map(|cost| cost.0)
}

/// 番の中の行動を選んだあとの処理。
pub(super) fn answer_main(state: &mut GameState, choice: Choice) -> Result<(), InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    // 宣言して使う特性は、ほかの行動を選んだら使えなくなる（上級ガイド p.53〜54）。同じ行動で使えるように
    // なったほかの特性は、続けて使える（公式 Q&A のラティオス「ラスターアシスト」）。
    if !matches!(choice, Choice::UseAbility { pokemon, ability }
        if play::is_declared(state, pokemon, ability))
    {
        trigger::clear_opportunities(state);
    }
    if let Some(card) = trainer_to_play(state, choice)
        && state.derived().trainer_coin(player).is_some()
    {
        state.reveal(card, player.opponent())?;
        state.push_frame(Frame::Turn(TurnFrame::TrainerCoin { choice }));
        return Ok(());
    }
    if let Choice::Attach { energy, to } = choice
        && state.derived().energy_coin(player).is_some()
    {
        state.reveal(energy, player.opponent())?;
        // 同時につけるなら、2 枚とも選んでから、1 枚ごとにコインを投げる。
        if !attachment::second_energies(state, player, energy, to).is_empty() {
            state.push_frame(Frame::Turn(TurnFrame::Main));
            state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
            play::start_attaching(state, player, energy, to);
            return Ok(());
        }
        state.push_frame(Frame::Turn(TurnFrame::AttachCoin { energy, to }));
        return Ok(());
    }
    perform(state, player, choice)
}

/// 番の中の行動で、手札のエネルギーを同時につける。
pub(crate) fn attach_from_hand(
    state: &mut GameState,
    player: PlayerId,
    energies: impl IntoIterator<Item = CardIdx>,
    to: CardIdx,
) -> Result<(), InternalError> {
    for energy in energies {
        state.attach_energy(energy, Location::new(player, Zone::Hand), to)?;
    }
    state.mark_used(OncePerTurn::AttachEnergy)
}

/// `target` が手札の `card` に進化する前に使える、特性の効果。
fn effect_before_evolving(state: &GameState, card: CardIdx, target: CardIdx) -> Option<Effect> {
    let catalog = state.catalog();
    let abilities = catalog.abilities(state.card(target)?.id());
    let mut before = abilities.iter().filter_map(|a| a.before_evolving.as_ref());
    let into = catalog.name_id(state.card(card)?.id())?;
    let found = before.find(|before| catalog.name_id(before.into) == Some(into))?;
    let active = state.derived().pokemon(target)?.abilities_active();
    active.then(|| found.effect.clone())
}

/// 手札の `card` を出して、場の `target` を進化させる。
pub(super) fn evolve_from_hand(
    state: &mut GameState,
    player: PlayerId,
    card: CardIdx,
    target: CardIdx,
) -> Result<(), InternalError> {
    let values = state.derived().pokemon(target);
    if values
        .is_some_and(|values| heals_before_evolving(state, values, card) && !values.cannot_heal())
        && let Some((_, pokemon)) = state.zones(player).find_pokemon(target)
    {
        let counters = pokemon.damage_counters();
        state.heal(target, counters)?;
    }
    state.evolve(card, Location::new(player, Zone::Hand), target)?;
    state.apply_rules_on_evolving(card)?;
    trigger::evolved_from_hand(state, card, player);
    Ok(())
}

/// 選んだ行動をする。トレーナーズを使うときのコインは、もう投げてある。
fn perform(state: &mut GameState, player: PlayerId, choice: Choice) -> Result<(), InternalError> {
    let unexpected = InternalError::UnexpectedChoice(choice);
    let hand = Location::new(player, Zone::Hand);
    match choice {
        Choice::PlayBasic { card } => {
            state.move_card(card, hand, Location::new(player, Zone::Bench))?;
            trigger::open_opportunities(state, card, DeclaredWhen::PlayedToBench);
            trigger::open_played_opportunities(state, player, card);
        }
        Choice::Play { card } => return play::play(state, player, card, PlayWay::Plain),
        Choice::PlayTogether { card } => {
            return play::play(state, player, card, PlayWay::Together);
        }
        Choice::PlayTurned { card } => return play::play(state, player, card, PlayWay::Turned),
        Choice::AttachTool { tool, to } => play::attach_tool(state, player, tool, to)?,
        Choice::Evolve { card, target } => {
            if let Some(effect) = effect_before_evolving(state, card, target) {
                state.reveal(card, player.opponent())?;
                state.push_frame(Frame::Turn(TurnFrame::Main));
                state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
                state.push_frame(Frame::Turn(TurnFrame::Evolve { card, target }));
                let effect = Effect::Optional {
                    chooser: PlayerSpec::You,
                    effect: Box::new(effect),
                };
                let frame = EffectFrame::new(state, effect, Origin::Ability(target))?;
                state.push_frame(Frame::Effect(frame));
                return Ok(());
            }
            evolve_from_hand(state, player, card, target)?;
        }
        Choice::Attach { energy, to }
            if attachment::hand_cost(state, energy) > 0
                || !attachment::second_energies(state, player, energy, to).is_empty() =>
        {
            state.reveal(energy, player.opponent())?;
            state.push_frame(Frame::Turn(TurnFrame::Main));
            state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
            play::start_attaching(state, player, energy, to);
            return Ok(());
        }
        Choice::Attach { energy, to } => attach_from_hand(state, player, [energy], to)?,
        // 起動の特性と宣言して使う特性は、カードの定義で分ける。
        Choice::UseAbility { pokemon, ability } if !play::is_declared(state, pokemon, ability) => {
            return play::use_ability(state, player, pokemon, ability);
        }
        Choice::UseAbility { pokemon, ability } => {
            state.push_frame(Frame::Turn(TurnFrame::Main));
            state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
            return trigger::use_declared(state, pokemon, ability);
        }
        Choice::UseInDiscard { card } => return play::use_in_discard(state, player, card),
        Choice::UseStadium => return play::use_stadium(state, player),
        Choice::DiscardFossil { pokemon } if returns_to_deck(state, pokemon) => {
            state.return_doll_to_deck(pokemon)?;
        }
        // きぜつではないので、サイドはとられない（公式 Q&A の「めずらしい化石」）。
        Choice::DiscardFossil { pokemon } => {
            let from = state
                .find_pokemon(pokemon)
                .ok_or(ZoneError::NotInPlay(pokemon))?;
            state.move_card(pokemon, from, Location::new(player, Zone::Discard))?;
        }
        Choice::Retreat => {
            state.mark_used(OncePerTurn::Retreat)?;
            state.emit(Event::Retreat { player });
            let cost = retreat_cost(state, player).ok_or(unexpected)?;
            state.push_frame(Frame::Turn(TurnFrame::Main));
            if retreat_coin(state, player).is_some() {
                state.push_frame(Frame::Turn(TurnFrame::RetreatCoin { cost }));
            } else {
                push_retreat(state, cost);
            }
            return Ok(());
        }
        Choice::Attack { attack: index } => {
            let declaration = attack::Declaration {
                from_bench: None,
                of: None,
                attack: index,
                second: false,
            };
            return attack::declare(state, declaration);
        }
        Choice::AttackOf { card, attack } => {
            let declaration = attack::Declaration {
                from_bench: None,
                of: Some(card),
                attack,
                second: false,
            };
            return attack::declare(state, declaration);
        }
        Choice::BenchAttack {
            pokemon,
            of,
            attack,
        } => {
            let declaration = attack::Declaration {
                from_bench: Some(pokemon),
                of,
                attack,
                second: false,
            };
            return attack::declare(state, declaration);
        }
        Choice::EndTurn => {
            state.push_frame(Frame::Turn(TurnFrame::End));
            return Ok(());
        }
        Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::Card(_)
        | Choice::PrizeSlot(_)
        | Choice::Done
        | Choice::Yes
        | Choice::No
        | Choice::Option(_)
        | Choice::Number(_)
        | Choice::OtherNumber
        | Choice::HandSign(_) => return Err(unexpected),
    }
    // 進化で最大 HP が下がったり、継続効果の出どころや受ける位置が変わったりして、残り HP が
    // なくなることがある。ワザやポケモンチェック以外で残り HP がなくなったときも、すぐにきぜつの
    // 処理をする（上級ガイド p.12、docs/design-effects.md 7.2）。処理を終えてから次の行動を選ぶ。
    // 「エネルギーをつけるたび」の効果は、その前に行う。
    state.push_frame(Frame::Turn(TurnFrame::Main));
    state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
    trigger::queue_moves(state);
    Ok(())
}

/// 番の中の行動のほかで得た機会の、宣言して使う特性を使うかを選んだあとの処理。残りの機会を続けて選ぶ。
/// `frame` は、答えた判断のフレーム。
pub(super) fn answer_declared(
    state: &mut GameState,
    frame: TurnFrame,
    choice: Choice,
) -> Result<(), InternalError> {
    if choice == Choice::Done {
        // トリガーの前に使わなかった特性は、トリガーのあとに使える。
        if frame != TurnFrame::DeclaredBeforeTriggers {
            trigger::clear_opportunities(state);
        }
        return Ok(());
    }
    let Choice::UseAbility { pokemon, ability } = choice else {
        return Err(InternalError::UnexpectedChoice(choice));
    };
    state.push_frame(Frame::Turn(frame));
    // ワザの手順の途中なら、きぜつはワザの最後の確認に任せる。
    if !state.has_frame(|frame| matches!(frame, Frame::Attack(_))) {
        state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
    }
    trigger::use_declared(state, pokemon, ability)
}

/// 2 回目のワザを使うかを選んだあとの処理。
pub(super) fn answer_second_attack(
    state: &mut GameState,
    choice: Choice,
) -> Result<(), InternalError> {
    let (of, attack) = match choice {
        Choice::Attack { attack } => (None, attack),
        Choice::AttackOf { card, attack } => (Some(card), attack),
        Choice::Done => return Ok(()),
        Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::Card(_)
        | Choice::PrizeSlot(_)
        | Choice::PlayBasic { .. }
        | Choice::Evolve { .. }
        | Choice::Attach { .. }
        | Choice::AttachTool { .. }
        | Choice::Play { .. }
        | Choice::PlayTogether { .. }
        | Choice::PlayTurned { .. }
        | Choice::Retreat
        | Choice::BenchAttack { .. }
        | Choice::UseAbility { .. }
        | Choice::UseStadium
        | Choice::DiscardFossil { .. }
        | Choice::EndTurn
        | Choice::Yes
        | Choice::No
        | Choice::Option(_)
        | Choice::Number(_)
        | Choice::UseInDiscard { .. }
        | Choice::OtherNumber
        | Choice::HandSign(_) => return Err(InternalError::UnexpectedChoice(choice)),
    };
    let declaration = attack::Declaration {
        from_bench: None,
        of,
        attack,
        second: true,
    };
    attack::declare(state, declaration)
}

/// にげるためにトラッシュできるエネルギーと、選ぶ枚数。バトルポケモンに付いているもので、同じカードは
/// まとめる（付属物の無い 1 枚なので、docs/design-decisions.md 5 章の考えでまとめる）。
///
/// `cost` 個のうち、これまでに `cards` 枚で `discarded` 個ぶんをトラッシュした。数え方は、効果で選ぶときと同じ
/// （[`most_more_cards`]）。公式 Q&A のダッシュポーチは、2 個でにげるのに 2 個ぶんの 2 枚を選べる。
pub(super) fn retreat_energy_choices(
    state: &GameState,
    player: PlayerId,
    cost: u8,
    discarded: u8,
    cards: u8,
) -> Option<(Vec<Choice>, Picks)> {
    let (paid, count) = (u32::from(discarded), u32::from(cost));
    let most = most_more_cards(state.config().rules, count, u32::from(cards), paid);
    // 選び終えたら、派生値を求め直す前に終える。
    if most == 0 {
        return None;
    }
    let active = state.zones(player).active()?;
    let energy = state.derived().pokemon(active.card())?.energy();
    let attached = active.energies();
    let most = usize::try_from(most)
        .unwrap_or(usize::MAX)
        .min(attached.len());
    let after = |more: usize| cards.saturating_add(u8::try_from(more).unwrap_or(u8::MAX));
    let least = energy.fewest_cards(count.saturating_sub(paid));
    let picks = Picks::new(after(least), after(most))?.with_picked(cards)?;
    // ポケモンのカードも、エネルギーとしてついている。
    let choices = state
        .distinct_cards(attached, |_| true)
        .into_iter()
        .map(Choice::Card)
        .collect();
    Some((choices, picks))
}

/// にげるためのエネルギーを置く領域。置き換える効果を受けていれば手札（docs/design-effects.md 5 章）。
pub(super) fn retreat_energy_pile(state: &GameState, player: PlayerId, energy: CardIdx) -> Pile {
    let is_basic = || {
        let id = state.card(energy).map(CardInstance::id);
        let kind = id.and_then(|id| state.catalog().kind(id));
        kind.is_some_and(CardKind::is_basic_energy)
    };
    let to_hand = state.zones(player).active().is_some_and(|active| {
        let values = state.derived().pokemon(active.card());
        values.is_some_and(|values| {
            values.retreat_energy_to_hand() || values.basic_retreat_energy_to_hand() && is_basic()
        })
    });
    if to_hand { Pile::Hand } else { Pile::Discard }
}

/// にげるために選んだ `energy` の行き先。
pub(super) fn retreat_energy_purpose(
    state: &GameState,
    player: PlayerId,
    energy: CardIdx,
) -> Purpose {
    if retreat_energy_pile(state, player, energy) == Pile::Hand {
        Purpose::ToHand
    } else {
        Purpose::Discard
    }
}

/// 上級ガイド p.7〜8：エネルギーをトラッシュしてから、ベンチのポケモンと入れ替える。
fn push_retreat(state: &mut GameState, cost: u8) {
    let frames = [
        TurnFrame::RetreatEnergy {
            cost,
            discarded: 0,
            cards: 0,
        },
        TurnFrame::RetreatSwitch,
    ];
    state.push_frames(frames.into_iter().map(Frame::Turn));
}

/// `choice` が、手札のトレーナーズ（化石も）を使う行動なら、そのカード。
pub(super) fn trainer_to_play(state: &GameState, choice: Choice) -> Option<CardIdx> {
    let (Choice::Play { card }
    | Choice::PlayTogether { card }
    | Choice::PlayTurned { card }
    | Choice::PlayBasic { card }
    | Choice::AttachTool { tool: card, .. }) = choice
    else {
        return None;
    };
    let id = state.card(card)?.id();
    state.catalog().kind(id)?.trainer().map(|_| card)
}

/// トレーナーズを使う前のコインを投げる。ウラなら、使ったことにならず、トラッシュする。
pub(super) fn flip_to_play(
    state: &mut GameState,
    choice: Choice,
) -> Result<Progress, InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let card = trainer_to_play(state, choice).ok_or(InternalError::UnexpectedChoice(choice))?;
    let source = state.derived().trainer_coin(player);
    let Some(face) = state.flip_effect_coin(player) else {
        state.push_frame(Frame::Turn(TurnFrame::TrainerCoin { choice }));
        return Ok(Progress::Flipping);
    };
    if let Some(source) = source.and_then(|source| state.card_view(source.card())) {
        state.emit(Event::EffectCoinFlipped { source, face });
    }
    match face {
        CoinFace::Heads => perform(state, player, choice)?,
        CoinFace::Tails => {
            let hand = Location::new(player, Zone::Hand);
            // 同時に使うカードは、どれもトラッシュする。
            let together = matches!(choice, Choice::PlayTogether { .. });
            let cards = play::played_together(state, player, card, together);
            for card in cards.unwrap_or_default() {
                state.move_card(card, hand, Location::new(player, Zone::Discard))?;
            }
            // トラッシュの枚数で変わる継続効果で、残り HP がなくなることがある。
            state.push_frame(Frame::Turn(TurnFrame::Main));
            state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
        }
    }
    Ok(Progress::Running)
}

/// 手札の `energy` を `to` につける前のコインを投げる。ウラなら、つけたことにならず、トラッシュする。
pub(super) fn flip_to_attach(
    state: &mut GameState,
    energy: CardIdx,
    to: CardIdx,
) -> Result<Progress, InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let source = state.derived().energy_coin(player);
    let Some(face) = state.flip_effect_coin(player) else {
        state.push_frame(Frame::Turn(TurnFrame::AttachCoin { energy, to }));
        return Ok(Progress::Flipping);
    };
    if let Some(source) = source.and_then(|source| state.card_view(source.card())) {
        state.emit(Event::EffectCoinFlipped { source, face });
    }
    match face {
        CoinFace::Heads => perform(state, player, Choice::Attach { energy, to })?,
        CoinFace::Tails => {
            let hand = Location::new(player, Zone::Hand);
            state.move_card(energy, hand, Location::new(player, Zone::Discard))?;
            state.push_frame(Frame::Turn(TurnFrame::Main));
            state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
        }
    }
    Ok(Progress::Running)
}

/// 手札の `energy` と `second` を同時に `to` につける前のコインを、1 枚ごとに投げる。ウラのカードだけをトラッシュし、
/// どちらもウラなら、この番にもう一度つけられる（公式 Q&A のアシレーヌとヌメルゴン「ぬるぬるルーム」）。`passed` は、
/// もうオモテが出たカード。
pub(super) fn flip_to_attach_together(
    state: &mut GameState,
    energy: CardIdx,
    second: Option<CardIdx>,
    passed: Option<CardIdx>,
    to: CardIdx,
) -> Result<Progress, InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let source = state.derived().energy_coin(player);
    let Some(face) = state.flip_effect_coin(player) else {
        state.push_frame(Frame::Turn(TurnFrame::AttachCoins {
            energy,
            second,
            passed,
            to,
        }));
        return Ok(Progress::Flipping);
    };
    if let Some(source) = source.and_then(|source| state.card_view(source.card())) {
        state.emit(Event::EffectCoinFlipped { source, face });
    }
    let heads = match face {
        CoinFace::Heads => Some(energy),
        CoinFace::Tails => {
            let hand = Location::new(player, Zone::Hand);
            state.move_card(energy, hand, Location::new(player, Zone::Discard))?;
            None
        }
    };
    if let Some(next) = second {
        state.push_frame(Frame::Turn(TurnFrame::AttachCoins {
            energy: next,
            second: None,
            passed: heads,
            to,
        }));
        return Ok(Progress::Running);
    }
    let mut kept = passed.into_iter().chain(heads);
    if let Some(first) = kept.next() {
        play::attach_together(state, player, first, kept.next(), to);
    }
    Ok(Progress::Running)
}

/// `player` のバトルポケモンがにげるときに、コインを投げさせる効果の出どころ。
fn retreat_coin(state: &GameState, player: PlayerId) -> Option<Source> {
    let active = state.zones(player).active()?;
    state.derived().pokemon(active.card())?.retreat_coin()
}

/// にげるときのコインを投げる。ウラなら、エネルギーをトラッシュせず、入れ替えもしない。
pub(super) fn flip_to_retreat(state: &mut GameState, cost: u8) -> Result<Progress, InternalError> {
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    let source = retreat_coin(state, player);
    let Some(face) = state.flip_effect_coin(player) else {
        state.push_frame(Frame::Turn(TurnFrame::RetreatCoin { cost }));
        return Ok(Progress::Flipping);
    };
    if let Some(source) = source.and_then(|source| state.card_view(source.card())) {
        state.emit(Event::EffectCoinFlipped { source, face });
    }
    match face {
        CoinFace::Heads => push_retreat(state, cost),
        CoinFace::Tails => {}
    }
    Ok(Progress::Running)
}

pub(super) fn answer_retreat_energy(
    state: &mut GameState,
    cost: u8,
    discarded: u8,
    cards: u8,
    choice: Choice,
) -> Result<(), InternalError> {
    // 必要な個数に届いたので、もうトラッシュしない。
    if choice == Choice::Done {
        return Ok(());
    }
    let Choice::Card(energy) = choice else {
        return Err(InternalError::UnexpectedChoice(choice));
    };
    // 外すと働く個数が分からなくなるので、先に数える。
    let units = attached_unit(state, energy).map_or(1, |unit| unit.count);
    let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
    state.detach_energy(energy, retreat_energy_pile(state, player, energy))?;
    state.push_frame(Frame::Turn(TurnFrame::RetreatEnergy {
        cost,
        discarded: discarded.saturating_add(units),
        cards: cards.saturating_add(1),
    }));
    Ok(())
}

/// 新しいバトルポケモンにできる、ベンチのポケモン。場のポケモンはまとめない。
pub(super) fn new_active_choices(state: &GameState, player: PlayerId) -> Vec<Choice> {
    state
        .zones(player)
        .bench()
        .iter()
        .map(|pokemon| Choice::Card(pokemon.card()))
        .collect()
}

pub(super) fn answer_new_active(
    state: &mut GameState,
    player: PlayerId,
    reason: NewActiveReason,
    choice: Choice,
) -> Result<(), InternalError> {
    let Choice::Card(card) = choice else {
        return Err(InternalError::UnexpectedChoice(choice));
    };
    match reason {
        NewActiveReason::Retreat => {
            if let Some(active) = state.zones(player).active().map(FieldPokemon::id) {
                let turn = state.turn();
                let history = state.history_mut();
                history.record(turn, active, Happening::Retreated);
            }
            state.switch_active(player, card)?;
            if state.catalog().traits_in_game().hears_retreat
                && let Some(pokemon) = state.pokemon_id(card)
            {
                let owner = player;
                state.push_trigger_event(TriggerEvent::Retreated { pokemon, owner });
            }
        }
        NewActiveReason::KnockedOut => state.move_card(
            card,
            Location::new(player, Zone::Bench),
            Location::new(player, Zone::Active),
        )?,
    }
    if reason == NewActiveReason::KnockedOut {
        state.zones_mut(player).set_next_active_by_opponent(false);
    }
    // おたがいが続けてバトル場に出すときは、先に出たほうを先とする。
    state.update_sheltered();
    state.update_ability_order();
    // ワザの手順の途中なら、ワザのダメージによるきぜつを見分けられるように、ワザの最後の確認に任せる。
    if state.has_frame(|frame| matches!(frame, Frame::Attack(_))) {
        return Ok(());
    }
    // 場の位置や、にげるためにトラッシュしたエネルギーで働く継続効果が変わり、残り HP がなくなる
    // ことがある。「ベンチにもどるたび」の効果は、その前に行う。
    state.push_frame(Frame::KnockOut(KnockOutFrame::Check));
    trigger::queue_moves(state);
    Ok(())
}

#[cfg(test)]
mod tests;
