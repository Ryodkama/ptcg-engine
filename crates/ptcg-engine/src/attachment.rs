//! 付いているポケモンにつけられないエネルギーのトラッシュ。
//!
//! 「ロケット団のエネルギー」は、「ロケット団のポケモン」以外に付いているならトラッシュする。進化などで
//! 付いている先が変わったときに、きぜつを確かめるのと同じ時点で確かめる。つけられないポケモンに
//! つけ替えたときにトラッシュする扱い（上級ガイド p.30）と合わせる。

use crate::ids::{CardIdx, PlayerId};
use crate::state::{GameState, ZoneError};
use crate::zones::Pile;

/// 場のポケモンに付いているエネルギーのうち、そのポケモンにつけられないものを、エネルギーの持ち主の
/// トラッシュへ移す。番のプレイヤーかどうかに関わらず、カードの参照で指す（docs/design.md 7 章）。
/// 1 枚でも移したら `true`。
pub(crate) fn discard_unattachable_energy(state: &mut GameState) -> Result<bool, ZoneError> {
    let catalog = state.catalog();
    let mut discard: Vec<CardIdx> = Vec::new();
    for player in PlayerId::ALL {
        for pokemon in state.zones(player).field() {
            let Some(holder) = state.card(pokemon.card()) else {
                continue;
            };
            discard.extend(pokemon.energies().iter().copied().filter(|&energy| {
                state
                    .card(energy)
                    .is_some_and(|card| !catalog.can_attach(card.id(), holder.id()))
            }));
        }
    }
    for &energy in &discard {
        state.detach_energy(energy, Pile::Discard)?;
    }
    Ok(!discard.is_empty())
}

#[cfg(test)]
mod tests;
