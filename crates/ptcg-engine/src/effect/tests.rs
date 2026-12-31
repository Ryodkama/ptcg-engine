//! 効果の木と、効果を解決するフレームのテスト。カードは架空のもの。

mod choices;
mod coin_choice;
mod conditions;
mod evolution;
mod field;
mod flow;
mod hand_signs;
mod instructions;
mod lost_zone;
mod player_effects;
mod prism_star;
mod prizes;
mod records;
mod sided_stadium;
mod sources;
mod sun_moon;
mod telling;
mod turns;

use std::sync::Arc;

use super::*;
use crate::catalog::{CardCatalog, EnergyType, Stage};
use crate::decision::{Choice, DecisionKind, EffectPrompt, PendingDecision};
use crate::event::Event;
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::testing::{Game, Scenario, Side, TestCatalog, TestPokemon, YOU};
use crate::zones::Zone;

/// 炎のたねポケモン。HP 100、にげるためのエネルギーは 3 個。ワザは【無】30 で、効果は無い。
const MON: CardId = CardId(1);
/// 水のたねポケモン。HP 60。
const OTHER: CardId = CardId(2);
/// [`MON`] から進化する 1 進化ポケモン。HP 130。
const EVOLVED: CardId = CardId(3);
/// 山札を埋める 1 進化ポケモン。たねポケモンではない。
const FILLER: CardId = CardId(4);
const FIRE_ENERGY: CardId = CardId(11);
const WATER_ENERGY: CardId = CardId(12);

const V0: Var = Var(0);
const V1: Var = Var(1);

fn catalog() -> TestCatalog {
    let basic = TestPokemon::basic;
    TestCatalog::new()
        .add_pokemon(
            MON,
            basic(EnergyType::Fire, 100)
                .retreat(3)
                .attack(&[EnergyType::Colorless], 30),
        )
        .add_pokemon(OTHER, basic(EnergyType::Water, 60))
        .add_pokemon(
            EVOLVED,
            basic(EnergyType::Fire, 130).evolves_from(Stage::Stage1, MON),
        )
        .add_pokemon(
            FILLER,
            basic(EnergyType::Colorless, 50).stage(Stage::Stage1),
        )
        .add_energy(FIRE_ENERGY, EnergyType::Fire)
        .add_energy(WATER_ENERGY, EnergyType::Water)
}

fn cards() -> Arc<dyn CardCatalog> {
    catalog().build()
}

/// 相手のバトルポケモンが [`MON`] で、サイドが 1 枚ずつの場面に、自分の盤面 `you` を置いたもの。
fn scenario(you: Side) -> Scenario {
    Scenario::new(cards())
        .you(you.prizes([OTHER]))
        .opponent(Side::new().active(MON).prizes([OTHER]))
}

/// `you` の場面で、`effect` を解決し始めた対戦。
fn resolving(you: Side, effect: Effect) -> Game {
    let mut game = scenario(you).build();
    game.resolve(effect);
    game
}

/// 効果を解決し終え、番の中の行動を待っているか。
fn assert_resolved(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// 効果の中の判断。効果の中の判断を待っていなければ panic する。
fn effect_decision(game: &mut Game) -> PendingDecision {
    let decision = game.decision();
    assert!(
        matches!(decision.kind(), DecisionKind::EffectChoice { .. }),
        "効果の中の判断ではない：{decision:?}"
    );
    decision
}

/// 効果の中の判断で、何を選ぶか。
fn prompt(game: &mut Game) -> EffectPrompt {
    match effect_decision(game).kind() {
        DecisionKind::EffectChoice { prompt, .. } => prompt,
        other @ (DecisionKind::ChooseTurnOrder
        | DecisionKind::MulliganExtraDraw { .. }
        | DecisionKind::Mulligan
        | DecisionKind::FirstTurnCard
        | DecisionKind::SetupActive
        | DecisionKind::SetupBench
        | DecisionKind::MainAction
        | DecisionKind::RetreatEnergy { .. }
        | DecisionKind::UseCost { .. }
        | DecisionKind::NewActive { .. }
        | DecisionKind::TakePrize { .. }
        | DecisionKind::TrimBench { .. }
        | DecisionKind::TrimTools { .. }
        | DecisionKind::TriggerOrder { .. }
        | DecisionKind::CheckupBefore
        | DecisionKind::DeclaredAbility
        | DecisionKind::DrawnCard { .. }
        | DecisionKind::TakenPrizes
        | DecisionKind::SecondAttack) => panic!("効果の中の判断ではない：{other:?}"),
    }
}

/// `player` の `zone` にある、最初の `id` のカード。
fn card_in(game: &Game, player: PlayerId, zone: Zone, id: CardId) -> CardIdx {
    let zones = game.state().zones(player);
    let cards = match zone {
        Zone::Deck => zones.deck(),
        Zone::Hand => zones.hand(),
        Zone::Discard => zones.discard(),
        Zone::Prizes => zones.prizes(),
        Zone::Playing => zones.playing(),
        Zone::LostZone => zones.lost_zone(),
        Zone::Stadium | Zone::Active | Zone::Bench => {
            panic!("場のポケモンは active と bench で見る")
        }
    };
    cards
        .iter()
        .copied()
        .find(|&card| game.id_of(card) == id)
        .unwrap_or_else(|| panic!("{player:?} の {zone:?} に {id:?} が無い"))
}

/// 取り出した出来事のうち、`keep` が拾うもの。
fn events<T>(game: &mut Game, keep: impl Fn(Event) -> Option<T>) -> Vec<T> {
    game.state_mut()
        .take_events()
        .events()
        .filter_map(keep)
        .collect()
}

/// 取り出した出来事のうち、山札を切った数。
fn shuffles(game: &mut Game) -> usize {
    events(game, |event| {
        if let Event::DeckShuffled { player } = event {
            Some(player)
        } else {
            None
        }
    })
    .len()
}

/// 相手のバトルポケモンにダメカンを `count` 個のせる。
fn counters_on_opponent(count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(count),
    }
}

/// 自分が山札を `count` 枚引く。
fn draw(count: u16) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(count),
    }
}

/// 自分の手札から `filter` のカードを `selection` の数だけ選んで `store` に入れる。
fn choose_from_hand(filter: CardFilter, selection: Selection, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Hand,
        },
        filter,
        selection,
        store,
    }
}
