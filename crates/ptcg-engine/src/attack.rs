//! ワザ（上級ガイド p.4〜5「ワザを使う手順」、docs/design-effects.md 2 章）。
//!
//! 宣言できるワザの一覧と、宣言したあとの手順を処理のスタックの段階（[`AttackStage`]）として持つ。
//! M1 は効果文を扱わないので、段階はダメージ計算ときぜつの確認だけにする
//! （docs/design-decisions.md 2.10）。失敗のコイン、こんらん、効果、ダメージを受けたとき（M2）は、
//! ガイドの手順の順に段階を足す。

use std::slice;

use serde::{Deserialize, Serialize};

use crate::catalog::{Attack, CardKind, DamageMark, EnergyType, PokemonStats};
use crate::damage::{Defender, attack_damage};
use crate::decision::{Choice, InternalError};
use crate::event::Event;
use crate::ids::{AttackIndex, CardIdx, PlayerId};
use crate::knockout;
use crate::stack::{Frame, Progress};
use crate::state::{GameState, ZoneError};
use crate::turn::{TurnFrame, TurnInfo};

/// 手番のプレイヤーが宣言できるワザ。並びはバトルポケモンのワザの並び。
///
/// 先攻の最初の番は、ワザを使えない（あそびかた、docs/design-decisions.md 2.8）。
pub(crate) fn attack_choices(state: &GameState, turn: TurnInfo) -> Vec<Choice> {
    if turn.is_first_players_first_turn() {
        return Vec::new();
    }
    let player = turn.player();
    let Some(active) = state.zones(player).active() else {
        return Vec::new();
    };
    let Some(stats) = pokemon_stats(state, active.card()) else {
        return Vec::new();
    };
    let energies = attached_energy_types(state, active.energies());
    stats
        .attacks
        .iter()
        .enumerate()
        .filter(|(_, attack)| has_printed_damage_only(attack) && pays_cost(&attack.cost, &energies))
        .filter_map(|(i, _)| u8::try_from(i).ok())
        .map(|i| Choice::Attack {
            attack: AttackIndex(i),
        })
        .collect()
}

/// ワザを宣言する。ワザのあとは番が終わる（上級ガイド p.4）。
pub(crate) fn declare(state: &mut GameState, attack: AttackIndex) {
    let attacker = state
        .turn()
        .and_then(|turn| state.zones(turn.player()).active())
        .and_then(|active| state.pokemon_ref(active.card()));
    if let Some(pokemon) = attacker {
        state.emit(Event::AttackUsed { pokemon, attack });
    }
    state.push_frame(Frame::Turn(TurnFrame::End));
    state.push_frame(Frame::Attack(AttackFrame {
        attack,
        stage: AttackStage::Damage,
    }));
}

/// ダメージの表記の数だけで M1 のダメージを決められるか。
///
/// `×` の数は 1 回あたりのダメージで、効果文が無いと素点にならないので、M2 まで宣言させない。
/// `＋`、`－` は表記の数を素点にする（docs/design-decisions.md 2.10）。
fn has_printed_damage_only(attack: &Attack) -> bool {
    match attack.damage.and_then(|damage| damage.mark) {
        Some(DamageMark::Times) => false,
        Some(DamageMark::Plus | DamageMark::Minus) | None => true,
    }
}

/// 付いているエネルギーで `cost` を満たすか（上級ガイド p.4）。
///
/// タイプの指定は同じタイプのエネルギーでだけ満たし、【無】は残りのどのエネルギーでも満たす。
/// M1 は基本エネルギーだけなので、1 枚が 1 個のエネルギーで、タイプは 1 つ。
fn pays_cost(cost: &[EnergyType], energies: &[EnergyType]) -> bool {
    let typed_needs_met = cost
        .iter()
        .filter(|&&need| need != EnergyType::Colorless)
        .all(|&need| {
            let required = cost.iter().filter(|&&c| c == need).count();
            let attached = energies.iter().filter(|&&e| e == need).count();
            attached >= required
        });
    typed_needs_met && energies.len() >= cost.len()
}

/// 付いているエネルギーのタイプ。基本エネルギーでないカードは数えない。
fn attached_energy_types(state: &GameState, energies: &[CardIdx]) -> Vec<EnergyType> {
    energies
        .iter()
        .filter_map(
            |&card| match state.catalog().kind(state.card(card)?.id())? {
                CardKind::BasicEnergy { energy_type } => Some(energy_type),
                CardKind::Pokemon { .. } => None,
            },
        )
        .collect()
}

fn pokemon_stats(state: &GameState, card: CardIdx) -> Option<PokemonStats<'_>> {
    state.catalog().pokemon(state.card(card)?.id())
}

/// `player` のバトルポケモンと、その定義。
fn active_stats(
    state: &GameState,
    player: PlayerId,
) -> Result<(CardIdx, PokemonStats<'_>), InternalError> {
    let card = state
        .zones(player)
        .active()
        .ok_or(InternalError::NoActive(player))?
        .card();
    let id = state.card(card).ok_or(ZoneError::UnknownCard(card))?.id();
    let stats = state
        .catalog()
        .pokemon(id)
        .ok_or(InternalError::NoPokemonStats(id))?;
    Ok((card, stats))
}

/// 宣言したワザの手順の 1 段。
///
/// ワザを使うポケモンは保存せず、手番のプレイヤーのバトルポケモンから毎回導く。
/// ポケモンの同一性（`PokemonId`、docs/design-effects.md 9.1）を入れたら、それで持つ。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AttackFrame {
    attack: AttackIndex,
    stage: AttackStage,
}

/// ワザの手順の段階（docs/design-effects.md 2.1 の `AttackStage` のうち、M1 で使うもの）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AttackStage {
    /// 4. ダメージ計算。相手のバトルポケモンにダメカンをのせる。
    Damage,
    /// 7. きぜつの確認（上級ガイド p.5、p.12）。
    KnockOut,
}

impl AttackFrame {
    pub(crate) fn run(self, state: &mut GameState) -> Result<Progress, InternalError> {
        match self.stage {
            AttackStage::Damage => {
                let attack = self.attack;
                self.deal_damage(state)?;
                state.push_frame(Frame::Attack(AttackFrame {
                    attack,
                    stage: AttackStage::KnockOut,
                }));
            }
            AttackStage::KnockOut => knockout::check(state)?,
        }
        Ok(Progress::Running)
    }

    /// 相手のバトルポケモンに、ワザのダメージを与える。ダメージの表記が無いワザは何もしない。
    fn deal_damage(self, state: &mut GameState) -> Result<(), InternalError> {
        let player = state.turn().ok_or(InternalError::NotInTurn)?.player();
        let (_, attacker) = active_stats(state, player)?;
        let attacker_type = attacker.pokemon_type;
        let Some(damage) = attacker
            .attacks
            .get(usize::from(self.attack.0))
            .ok_or(InternalError::NoAttack(self.attack))?
            .damage
        else {
            return Ok(());
        };
        let (target, defender) = active_stats(state, player.opponent())?;
        let defender = Defender {
            weakness: defender.weakness,
            resistance: defender.resistance,
        };
        let counters = attack_damage(damage.base, slice::from_ref(&attacker_type), defender);
        state.place_damage_counters(target, counters)?;
        Ok(())
    }

    /// 盤面と食い違っていないか。手番のプレイヤーのバトルポケモンに、M1 で扱えるこのワザがある。
    pub(crate) fn is_consistent(&self, state: &GameState) -> bool {
        let Some(turn) = state.turn() else {
            return false;
        };
        let Ok((_, stats)) = active_stats(state, turn.player()) else {
            return false;
        };
        stats
            .attacks
            .get(usize::from(self.attack.0))
            .is_some_and(has_printed_damage_only)
    }
}

#[cfg(test)]
mod tests;
