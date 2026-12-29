//! つけられないエネルギーのトラッシュのテスト。カードは架空のもの。
//!
//! 効果文（ロケット団のエネルギー）：「ロケット団のポケモン」にしかつけられず、「ロケット団の
//! ポケモン」以外についているなら、トラッシュする。

mod gear;

use std::sync::Arc;

use crate::catalog::{CardCatalog, EnergyType, Provides, Stage};
use crate::decision::{Choice, DecisionKind};
use crate::ids::CardId;
use crate::testing::{OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::Zone;

/// 「ロケット団のポケモン」のたねポケモン。
const ROCKET: CardId = CardId(1);
/// [`ROCKET`] から進化する、「ロケット団のポケモン」でない 1 進化ポケモン。
const EVOLVED: CardId = CardId(2);
/// 「ロケット団のポケモン」でないたねポケモン。
const PLAIN: CardId = CardId(3);
/// [`ROCKET`] にしかつけられない特殊エネルギー。
const ROCKET_ENERGY: CardId = CardId(11);
const FIRE_ENERGY: CardId = CardId(12);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Darkness, hp);
    TestCatalog::new()
        .add_pokemon(ROCKET, basic(70))
        .add_pokemon(EVOLVED, basic(120).evolves_from(Stage::Stage1, ROCKET))
        .add_pokemon(PLAIN, basic(100))
        .add_special_energy(ROCKET_ENERGY, Provides::Type(EnergyType::Darkness), 2)
        .attach_only_to(ROCKET_ENERGY, [ROCKET])
        .add_energy(FIRE_ENERGY, EnergyType::Fire)
        .build()
}

/// 進化して付いている先が「ロケット団のポケモン」でなくなったら、トラッシュする。
/// 一緒に付いている基本エネルギーは残る。
#[test]
fn energy_left_on_a_pokemon_it_cannot_attach_to_is_discarded() {
    let mut game = Scenario::new(cards())
        .turn(3)
        .you(
            Side::new()
                .active(pokemon(ROCKET).energies([ROCKET_ENERGY, FIRE_ENERGY]))
                .hand([EVOLVED]),
        )
        .opponent(Side::new().active(PLAIN))
        .build();
    let card = game.in_hand(YOU, EVOLVED);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let energies: Vec<CardId> = game
        .active(YOU)
        .energies()
        .iter()
        .map(|&energy| game.id_of(energy))
        .collect();
    assert_eq!(energies, [FIRE_ENERGY]);
    assert_eq!(game.ids(YOU, Zone::Discard), [ROCKET_ENERGY]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

/// docs/design.md 7 章「ロケット団のエネルギーの自動トラッシュ」：番のプレイヤーでない側のカードも、
/// そのカードの持ち主のトラッシュへ移す。C++ 版は番のプレイヤーの同じ位置のカードを捨てる。
#[test]
fn the_discarded_energy_is_the_card_itself_whoever_has_the_turn() {
    let mut game = Scenario::new(cards())
        .you(
            Side::new()
                .active(pokemon(ROCKET).energies([FIRE_ENERGY, ROCKET_ENERGY]))
                .hand([FIRE_ENERGY]),
        )
        .opponent(Side::new().active(pokemon(PLAIN).energies([FIRE_ENERGY, ROCKET_ENERGY])))
        .build();
    let energy = game.in_hand(YOU, FIRE_ENERGY);
    let to = game.active(YOU).card();
    game.apply(Choice::Attach { energy, to });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let attached = |game: &crate::testing::Game, player| -> Vec<CardId> {
        game.active(player)
            .energies()
            .iter()
            .map(|&energy| game.id_of(energy))
            .collect()
    };
    assert_eq!(
        attached(&game, YOU),
        [FIRE_ENERGY, ROCKET_ENERGY, FIRE_ENERGY]
    );
    assert!(game.ids(YOU, Zone::Discard).is_empty());
    assert_eq!(attached(&game, OPPONENT), [FIRE_ENERGY]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ROCKET_ENERGY]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}
