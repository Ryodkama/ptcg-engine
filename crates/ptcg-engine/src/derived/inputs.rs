//! 派生値が決まるもの。
//!
//! 派生値の計算は状態を直接読まず、ここに写したものだけを読む。写したものが前と同じなら、
//! 計算し直さなくても派生値は同じになる。手札や山札、ダメカンなど、ここに無いものは派生値に
//! 影響しない。

use smallvec::SmallVec;

use crate::applied::{AppliedKind, Origin, Phase};
use crate::catalog::{ContinuousEffect, Passive};
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::state::GameState;
use crate::turn::TurnInfo;
use crate::zones::Zone;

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
    /// プレイヤーが受けて働いている継続効果。プレイヤー 0、1 の順に、受けた順。
    pub(super) on_players: Vec<(PlayerId, Passive, Origin)>,
    /// サイドの残り枚数が、相手より多いプレイヤー。
    pub(super) more_prizes: Option<PlayerId>,
    /// 後攻プレイヤーの最初の番か。
    pub(super) second_players_first_turn: bool,
}

impl Inputs {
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
                });
                inputs
                    .on_pokemon
                    .extend(
                        state.effects_on(pokemon.id(), phase).filter_map(
                            |(kind, origin)| match kind {
                                AppliedKind::Continuous(effect) => {
                                    Some((top.card, *effect, origin))
                                }
                                // リスナーは派生値ではなく、トリガーの照合（`trigger`）で使う。
                                AppliedKind::Listener(_) => None,
                                #[cfg(test)]
                                AppliedKind::Test(_) => None,
                            },
                        ),
                    );
            }
            let stadium = zones.stadium().and_then(placed);
            inputs
                .stadiums
                .extend(stadium.map(|stadium| (player, stadium)));
            let effects = state.effects_on_player(player, phase);
            inputs
                .on_players
                .extend(effects.map(|(passive, origin)| (player, passive.clone(), origin)));
        }
        inputs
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
            }],
            ..Inputs::default()
        };
        let inputs = field(placed(0, 1), placed(1, 10));
        assert_eq!(inputs, inputs.clone());
        assert_ne!(inputs, field(placed(0, 2), placed(1, 10)));
        assert_ne!(inputs, field(placed(0, 1), placed(2, 10)));
        assert_ne!(inputs, field(placed(0, 1), placed(1, 11)));
    }
}
