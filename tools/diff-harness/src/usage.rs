//! 比べた対戦で、どのカードの何が使われたか（#177）。
//!
//! 「一致した」だけでは、そのカードが何もしなかった場合と見分けられない。使ったワザ、使った特性、
//! 出したトレーナーズを対戦ごとに集め、一度も使われなかったものを知らせる。場にいるだけで働く特性と、
//! 出来事に合わせて働く特性は、働いたことが出来事に出ないので、場に出たことで数える。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ptcg_cards::{CardData, CardDb};
use ptcg_engine::{
    AbilityIndex, AttackIndex, CardCatalog, CardId, CardIdx, Choice, GameState, PlayerId,
};

/// カードの使い方の 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Use {
    /// トレーナーズを手札から出した。
    Played(CardId),
    /// 場のスタジアムの、番ごとに 1 回使える効果を使った。
    Stadium(CardId),
    /// ワザを使った。
    Attack(CardId, AttackIndex),
    /// 起動の特性か、宣言して使う特性を使った。
    Ability(CardId, AbilityIndex),
    /// ポケモンが場にいた。
    InPlay(CardId),
}

impl fmt::Display for Use {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Use::Played(id) => write!(f, "{} played", id.0),
            Use::Stadium(id) => write!(f, "{} stadium", id.0),
            Use::Attack(id, attack) => write!(f, "{} attack:{}", id.0, attack.0),
            Use::Ability(id, ability) => write!(f, "{} ability:{}", id.0, ability.0),
            Use::InPlay(id) => write!(f, "{} in_play", id.0),
        }
    }
}

/// 番の中で `choice` を選んだときの使い方と、場にいるポケモンを `uses` に足す。
pub(crate) fn collect(
    state: &GameState,
    player: PlayerId,
    choice: Choice,
    uses: &mut BTreeSet<Use>,
) {
    for owner in PlayerId::ALL {
        let zones = state.zones(owner);
        let field = zones.active().into_iter().chain(zones.bench());
        uses.extend(
            field
                .filter_map(|p| id_of(state, p.card()))
                .map(Use::InPlay),
        );
    }
    uses.extend(used_by(state, player, choice));
}

fn id_of(state: &GameState, card: CardIdx) -> Option<CardId> {
    state.card(card).map(ptcg_engine::CardInstance::id)
}

/// `player` が `choice` を選ぶと、何を使うことになるか。
pub(crate) fn used_by(state: &GameState, player: PlayerId, choice: Choice) -> Option<Use> {
    let id = |card| id_of(state, card);
    match choice {
        Choice::Play { card }
        | Choice::PlayTogether { card }
        | Choice::PlayTurned { card }
        | Choice::AttachTool { tool: card, .. } => id(card).map(Use::Played),
        Choice::UseAbility { pokemon, ability } => id(pokemon).map(|c| Use::Ability(c, ability)),
        Choice::UseStadium => PlayerId::ALL
            .into_iter()
            .find_map(|p| state.zones(p).stadium())
            .and_then(id)
            .map(Use::Stadium),
        Choice::Attack { attack } => state
            .zones(player)
            .active()
            .and_then(|active| id(active.card()))
            .map(|c| Use::Attack(c, attack)),
        Choice::AttackOf { card, attack }
        | Choice::BenchAttack {
            of: Some(card),
            attack,
            ..
        }
        | Choice::BenchAttack {
            pokemon: card,
            of: None,
            attack,
        } => id(card).map(|c| Use::Attack(c, attack)),
        // 化石は、たねポケモンとして出すトレーナーズ。
        Choice::PlayBasic { card } => id(card).map(Use::Played),
        Choice::DiscardFossil { .. }
        | Choice::Evolve { .. }
        | Choice::Attach { .. }
        | Choice::Retreat
        | Choice::EndTurn
        | Choice::GoFirst
        | Choice::GoSecond
        | Choice::Count(_)
        | Choice::Card(_)
        | Choice::PrizeSlot(_)
        | Choice::Done
        | Choice::Yes
        | Choice::No
        | Choice::Option(_)
        | Choice::Number(_)
        | Choice::UseInDiscard { .. }
        | Choice::OtherNumber
        | Choice::HandSign(_) => None,
    }
}

/// カードで比べたいものの一覧。ポケモンはワザと特性ごと、トレーナーズは出したこと。
pub(crate) fn wanted(db: &CardDb, id: CardId) -> Vec<Use> {
    match db.get(id) {
        Some(CardData::Pokemon(pokemon)) => {
            let attacks = (0..).take(pokemon.attacks.len()).map(AttackIndex);
            let abilities = db.abilities(id).iter().zip(0..).map(|(ability, index)| {
                let used_off_field = ability.activated_in_hand.is_some()
                    || ability.activated_as_prize.is_some()
                    || ability.activated_in_discard.is_some()
                    || ability.activated_when_drawn.is_some();
                if used_off_field || ability.activated.is_some() || ability.declared.is_some() {
                    Use::Ability(id, AbilityIndex(index))
                } else {
                    Use::InPlay(id)
                }
            });
            let attacks = attacks.map(|attack| Use::Attack(id, attack));
            attacks.chain(abilities).collect()
        }
        Some(CardData::Trainer(trainer)) => {
            let used_from_field = trainer.trainer_kind == ptcg_cards::TrainerKind::Stadium
                && db.trainer_effect(id).is_some();
            let mut uses = vec![Use::Played(id)];
            uses.extend(used_from_field.then_some(Use::Stadium(id)));
            uses.extend(trainer.fossil.as_ref().map(|_| Use::InPlay(id)));
            let attacks = (0..).take(trainer.attacks.len()).map(AttackIndex);
            uses.extend(attacks.map(|attack| Use::Attack(id, attack)));
            // どうぐの特性は、みな自分の番に使うもの
            let abilities = (0..).take(trainer.abilities.len()).map(AbilityIndex);
            uses.extend(abilities.map(|ability| Use::Ability(id, ability)));
            uses
        }
        Some(CardData::BasicEnergy(_) | CardData::SpecialEnergy(_)) | None => Vec::new(),
    }
}

/// `wanted` のそれぞれが使われた対戦の数。使われなかったものは 0。
pub(crate) fn count<'a>(
    wanted: impl IntoIterator<Item = Use>,
    games: impl IntoIterator<Item = &'a BTreeSet<Use>>,
) -> BTreeMap<Use, usize> {
    let mut counts: BTreeMap<Use, usize> = wanted.into_iter().map(|u| (u, 0)).collect();
    for used in games.into_iter().flatten() {
        if let Some(count) = counts.get_mut(used) {
            *count += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::sample_db;

    #[test]
    fn every_attack_and_trainer_is_wanted() {
        let db = sample_db();
        let attack = |index| Use::Attack(CardId(1), AttackIndex(index));
        assert_eq!(wanted(&db, CardId(1)), [attack(0), attack(1)]);
        assert_eq!(wanted(&db, CardId(202)), [Use::Played(CardId(202))]);
        assert!(wanted(&db, CardId(101)).is_empty());
    }

    #[test]
    fn unused_cards_are_counted_as_zero() {
        let (used, unused) = (Use::Played(CardId(1)), Use::Played(CardId(2)));
        let games = [
            BTreeSet::from([used, Use::InPlay(CardId(3))]),
            [used].into(),
        ];
        assert_eq!(
            count([used, unused], &games),
            [(used, 2), (unused, 0)].into()
        );
    }
}
