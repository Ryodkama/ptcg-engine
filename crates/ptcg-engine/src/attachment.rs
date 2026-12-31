//! 付いているポケモンにつけられないエネルギーとどうぐと、番の終わりにトラッシュするエネルギーとどうぐのトラッシュ。
//!
//! 「ロケット団のエネルギー」は、「ロケット団のポケモン」以外に付いているならトラッシュする。進化などで
//! 付いている先が変わったときに、きぜつを確かめるのと同じ時点で確かめる。つけられないポケモンに
//! つけ替えたときにトラッシュする扱い（上級ガイド p.30）と合わせる。フレア団ハイパーギアも、付いている先が
//! 「ポケモンEX」でなくなったときにトラッシュする（公式 Q&A の「ニンジャごっこ」）。

use crate::catalog::{CardKind, CardTag, DiscardTurn};
use crate::derived::PokemonDerived;
use crate::ids::{CardIdx, PlayerId};
use crate::state::{GameState, ZoneError};
use crate::zones::Pile;

/// どうぐかエネルギー `card` を、カードの定義の上で、場のポケモン `pokemon` につけられるか。
pub(crate) fn can_attach(state: &GameState, card: CardIdx, pokemon: CardIdx) -> bool {
    let is_gear = is_flare_gear(state, card);
    let (Some(card), Some(target)) = (state.card(card), state.card(pokemon)) else {
        return false;
    };
    // フレア団ハイパーギアは、相手の「ポケモンEX」につける。
    if is_gear {
        let tags = state.catalog().tags(target.id());
        return card.owner() != target.owner() && tags.contains(CardTag::OldEx);
    }
    // 派生値は重いので、タイプで限るカードのときだけ求める。
    let has_type = |wanted| {
        let values = state.derived().pokemon(pokemon);
        values.is_some_and(|values| values.types().contains(&wanted))
    };
    (state.catalog()).can_attach(card.id(), target.id(), &has_type)
}

/// `card` がフレア団ハイパーギアか。
pub(crate) fn is_flare_gear(state: &GameState, card: CardIdx) -> bool {
    if !state.catalog().traits_in_game().attached_to_opponent {
        return false;
    }
    let id = state.card(card).map(|card| card.id());
    id.is_some_and(|id| state.catalog().tags(id).contains(CardTag::FlareGear))
}

/// 場のポケモンに付いているフレア団ハイパーギアのうち、そのポケモンにつけられないものを、持ち主のトラッシュへ
/// 移す。
pub(crate) fn discard_unattachable_gears(state: &mut GameState) -> Result<(), ZoneError> {
    if !state.catalog().traits_in_game().attached_to_opponent {
        return Ok(());
    }
    let mut discard: Vec<(CardIdx, CardIdx)> = Vec::new();
    for player in PlayerId::ALL {
        for pokemon in state.zones(player).field() {
            let holder = pokemon.card();
            let gears = pokemon.tools().iter().copied();
            let gears = gears.filter(|&tool| is_flare_gear(state, tool));
            let wrong = gears.filter(|&gear| !can_attach(state, gear, holder));
            discard.extend(wrong.map(|gear| (holder, gear)));
        }
    }
    for (holder, gear) in discard {
        state.discard_tool(holder, gear)?;
    }
    Ok(())
}

/// 手札の `card` をポケモンにつけるときに、手札からトラッシュするほかのカードの枚数。
pub(crate) fn hand_cost(state: &GameState, card: CardIdx) -> u8 {
    let id = state.card(card).map(|card| card.id());
    id.and_then(|id| state.catalog().special_energy(id))
        .map_or(0, |def| def.hand_cost)
}

/// `player` が、手札の `card` をつけるときの [`hand_cost`] を払えるか。
pub(crate) fn can_pay_hand_cost(state: &GameState, player: PlayerId, card: CardIdx) -> bool {
    let cost = hand_cost(state, card);
    cost == 0 || state.zones(player).hand().len() > usize::from(cost)
}

/// 番の中の行動で、手札の `first` を場のポケモン `to` につけるとき、同時につけられるほかのエネルギー。つけるための
/// コストを、どちらのぶんも払えるものに限る。
pub(crate) fn second_energies(
    state: &GameState,
    player: PlayerId,
    first: CardIdx,
    to: CardIdx,
) -> Vec<CardIdx> {
    if !state.catalog().traits_in_game().two_energies_from_hand {
        return Vec::new();
    }
    let derived = state.derived();
    if !(derived.pokemon(to)).is_some_and(PokemonDerived::takes_two_energies) {
        return Vec::new();
    }
    let hand = state.zones(player).hand();
    let is_energy = |card| {
        let id = state.card(card).map(|card| card.id());
        let kind = id.and_then(|id| state.catalog().kind(id));
        kind.is_some_and(CardKind::is_energy)
    };
    let affordable = |card| {
        let cost = usize::from(hand_cost(state, first)) + usize::from(hand_cost(state, card));
        hand.len() >= cost.saturating_add(2)
    };
    let others = hand.iter().copied().filter(|&card| card != first);
    others
        .filter(|&card| {
            is_energy(card)
                && derived.may_play_card(state, player, card)
                && can_attach(state, card, to)
                && affordable(card)
        })
        .collect()
}

/// 場のポケモンに付いているエネルギーのうち、そのポケモンにつけられないものを、エネルギーの持ち主の
/// トラッシュへ移す。番のプレイヤーかどうかに関わらず、カードの参照で指す（docs/design.md 7 章）。
pub(crate) fn discard_unattachable_energy(state: &mut GameState) -> Result<(), ZoneError> {
    // つけられるポケモンを限るのは、特殊エネルギーだけ。
    if !state.derived().special_energy_in_play() {
        return Ok(());
    }
    let mut discard: Vec<CardIdx> = Vec::new();
    for player in PlayerId::ALL {
        for pokemon in state.zones(player).field() {
            let energies = pokemon.energies().iter().copied();
            let mut found = energies
                .filter(|&energy| !can_attach(state, energy, pokemon.card()))
                .peekable();
            // 「〜以外についているなら、トラッシュする」も効果なので、なくなっていれば残る（公式 Q&A の
            // 「トリプル加速エネルギー」とヨノワール「ゴーストブリーチ」）。
            let negated = found.peek().is_some()
                && (state.derived().pokemon(pokemon.card()))
                    .is_some_and(PokemonDerived::special_energy_negated);
            if !negated {
                discard.extend(found);
            }
        }
    }
    for energy in discard {
        state.detach_energy(energy, Pile::Discard)?;
    }
    Ok(())
}

/// `player` の番の終わりに、「自分の番の終わりにトラッシュする」どうぐとエネルギーを `player` の場から、「つけた番の
/// 終わりにトラッシュする」エネルギーを両方の場から、すべてトラッシュする。1 枚でもトラッシュしたら `true`。効果の
/// なくなったカードは残る（どうぐは公式 Q&A の「ワザマシン デヴォリューション」と「ジャミングタワー」）。
pub(crate) fn discard_at_end_of_turn(
    state: &mut GameState,
    player: PlayerId,
) -> Result<bool, ZoneError> {
    let energies = discard_energies(state, player)?;
    let tools = discard_tools(state, player)?;
    Ok(energies || tools)
}

fn discard_tools(state: &mut GameState, player: PlayerId) -> Result<bool, ZoneError> {
    let mut discard: Vec<(CardIdx, CardIdx)> = Vec::new();
    for pokemon in state.zones(player).field() {
        let ends = |&&tool: &&CardIdx| {
            let id = state.card(tool).map(|card| card.id());
            id.is_some_and(|id| state.catalog().tool_discarded_at_end_of_turn(id))
        };
        let holder = pokemon.card();
        let mut found = pokemon.tools().iter().filter(ends).peekable();
        // 派生値は重いので、あるときだけ求める。
        if found.peek().is_some() {
            let values = state.derived().pokemon(holder);
            let works = |tool| !values.is_some_and(|values| values.tool_negated(tool));
            discard.extend(
                found
                    .filter(|&&tool| works(tool))
                    .map(|&tool| (holder, tool)),
            );
        }
    }
    for &(holder, tool) in &discard {
        state.detach_tool(holder, tool, Pile::Discard)?;
    }
    Ok(!discard.is_empty())
}

fn discard_energies(state: &mut GameState, player: PlayerId) -> Result<bool, ZoneError> {
    if !state.derived().special_energy_in_play() {
        return Ok(false);
    }
    let catalog = state.catalog();
    let ends = |energy: CardIdx, holder: PlayerId| {
        let id = state.card(energy).map(|card| card.id());
        let def = id.and_then(|id| catalog.special_energy(id));
        match def.and_then(|def| def.discarded_at_end_of_turn) {
            Some(DiscardTurn::Own) => holder == player,
            // つけた番を過ぎて残るのは、その番に効果がなくなっていたものだけ（docs/design-cards.md）。
            Some(DiscardTurn::Attached) => true,
            None => false,
        }
    };
    let mut discard: Vec<CardIdx> = Vec::new();
    let field = PlayerId::ALL.into_iter();
    let field = field.flat_map(|holder| state.zones(holder).field().map(move |on| (holder, on)));
    for (holder, pokemon) in field {
        let energies = pokemon.energies().iter().copied();
        let found: Vec<CardIdx> = energies.filter(|&energy| ends(energy, holder)).collect();
        // 派生値は重いので、あるときだけ求める。
        let negated = !found.is_empty()
            && (state.derived().pokemon(pokemon.card()))
                .is_some_and(PokemonDerived::special_energy_negated);
        if !negated {
            discard.extend(found);
        }
    }
    for &energy in &discard {
        state.detach_energy(energy, Pile::Discard)?;
    }
    Ok(!discard.is_empty())
}

#[cfg(test)]
mod tests;
