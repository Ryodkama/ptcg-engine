//! フレア団ハイパーギアのテスト。カードは架空のもの。
//!
//! 効果文：このポケモンのどうぐは、相手のポケモンEXにつけて使う。／［このカードがポケモンからはがれたら、この
//! カードを持ち主のトラッシュにおく。］

use std::sync::Arc;

use crate::catalog::{
    CardCatalog, CardTag, ContinuousEffect, EnergyType, Passive, Recipients, Stage,
};
use crate::damage::DamageCounters;
use crate::decision::{Choice, DecisionKind};
use crate::ids::CardId;
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU};
use crate::zones::{Location, Pile, Zone};

const EX: CardId = CardId(1);
/// [`EX`] から進化する「M進化ポケモン」。これも「ポケモンEX」。
const MEGA: CardId = CardId(2);
const PLAIN: CardId = CardId(3);
/// 相手のポケモンへのワザのダメージが「-20」される。
const GEAR: CardId = CardId(11);
/// ふつうのどうぐ。
const TOOL: CardId = CardId(12);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Darkness, 100).attack(&[], 50);
    let less = [
        ContinuousEffect::DamageToOpponentsActive(-20),
        ContinuousEffect::DamageToOpponentsBench(-20),
    ];
    TestCatalog::new()
        .add_pokemon(EX, basic().tags([CardTag::RuleBox, CardTag::OldEx]))
        .add_pokemon(
            MEGA,
            basic().evolves_from(Stage::Mega, EX).tags([
                CardTag::RuleBox,
                CardTag::OldEx,
                CardTag::MegaEvolution,
            ]),
        )
        .add_pokemon(PLAIN, basic())
        .add_tool(GEAR, less.map(|less| Passive::new(Recipients::This, less)))
        .tagged(GEAR, [CardTag::FlareGear])
        .add_tool(TOOL, [])
        .build()
}

/// 相手のバトル場に [`EX`]、ベンチに [`PLAIN`] がいる。自分のバトルポケモンも [`EX`]。
fn game() -> Game {
    Scenario::new(cards())
        .turn(3)
        .you(
            Side::new()
                .active(EX)
                .hand([GEAR, GEAR, TOOL])
                .deck([PLAIN; 3])
                .prizes([PLAIN; 2]),
        )
        .opponent(
            Side::new()
                .active(EX)
                .bench(PLAIN)
                .hand([MEGA, TOOL])
                .deck([PLAIN; 3])
                .prizes([PLAIN; 2]),
        )
        .build()
}

fn attach(game: &mut Game) {
    let tool = game.in_hand(YOU, GEAR);
    let to = game.active(OPPONENT).card();
    game.apply(Choice::AttachTool { tool, to });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

#[test]
fn a_gear_attaches_only_to_an_opponents_pokemon_ex() {
    let mut game = game();
    let gear = game.in_hand(YOU, GEAR);
    let targets = |game: &mut Game, wanted| -> Vec<_> {
        let choices = game.decision();
        let choices = choices.choices().iter();
        choices
            .filter_map(|choice| {
                if let Choice::AttachTool { tool, to } = *choice
                    && tool == wanted
                {
                    return Some(to);
                }
                None
            })
            .collect()
    };
    let theirs = game.active(OPPONENT).card();
    assert_eq!(targets(&mut game, gear), [theirs]);
    let mine = game.active(YOU).card();
    let tool = game.in_hand(YOU, TOOL);
    assert_eq!(targets(&mut game, tool), [mine]);
    attach(&mut game);
    assert_eq!(game.state().check_invariants(), Ok(()));
    // どうぐは 1 匹に 1 枚なので、2 枚目も、相手のふつうのどうぐもつけられない。
    let second = game.in_hand(YOU, GEAR);
    assert_eq!(targets(&mut game, second), []);
    game.end_turn();
    let tool = game.in_hand(OPPONENT, TOOL);
    let bench = game.bench(OPPONENT, 0).card();
    assert_eq!(targets(&mut game, tool), [bench]);
}

/// 効果を受けるのは、ついているポケモン。「相手」は、そのポケモンから見た相手。
#[test]
fn the_effect_works_from_the_holders_side() {
    let mut game = game();
    attach(&mut game);
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
}

/// はがれたら、行き先が手札や山札でも、持ち主のトラッシュに置く。
#[test]
fn a_detached_gear_goes_to_its_owners_discard_pile() {
    for pile in [Pile::Hand, Pile::LostZone, Pile::Discard] {
        let mut game = game();
        attach(&mut game);
        let holder = game.active(OPPONENT).card();
        let gear = game.active(OPPONENT).tools()[0];
        let state = game.state_mut();
        state.detach_tool(holder, gear, pile).unwrap();
        assert_eq!(game.ids(YOU, Zone::Discard), [GEAR]);
        assert_eq!(game.state().check_invariants(), Ok(()));
    }
}

/// ポケモンごと場を離れるときも同じ。
#[test]
fn a_gear_does_not_leave_the_field_with_its_holder() {
    for zone in [Zone::Hand, Zone::Deck, Zone::Discard, Zone::LostZone] {
        let mut game = game();
        attach(&mut game);
        let holder = game.active(OPPONENT).card();
        let bench = game.bench(OPPONENT, 0).card();
        let state = game.state_mut();
        state.switch_active(OPPONENT, bench).unwrap();
        let from = Location::new(OPPONENT, Zone::Bench);
        let to = Location::new(OPPONENT, zone);
        state.move_card(holder, from, to).unwrap();
        assert_eq!(game.ids(YOU, Zone::Discard), [GEAR]);
        assert!(game.ids(OPPONENT, zone).contains(&EX));
        assert!(!game.ids(OPPONENT, zone).contains(&GEAR));
        assert_eq!(game.state().check_invariants(), Ok(()));
    }
}

/// M進化しても「ポケモンEX」なので残る。「ポケモンEX」でないポケモンに入れ替わったら、トラッシュする
/// （公式 Q&A の「ニンジャごっこ」）。
#[test]
fn a_gear_stays_only_on_a_pokemon_ex() {
    let mut game = game();
    attach(&mut game);
    game.end_turn();
    let card = game.in_hand(OPPONENT, MEGA);
    let target = game.active(OPPONENT).card();
    game.apply(Choice::Evolve { card, target });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).tools().len(), 1);

    let deck = game.state().zones(OPPONENT).deck().to_vec();
    let plain = deck[0];
    let state = game.state_mut();
    assert!(state.replace_card(plain, card).unwrap());
    // 次の番の終わりに、場の状態を確かめる。
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).card(), plain);
    assert!(game.active(OPPONENT).tools().is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard), [GEAR]);
}

/// 組み立てる盤面では、相手のポケモンについているカードとして、持ち主のデッキの枚数に数える。
#[test]
fn a_situation_keeps_the_owner_of_a_gear() {
    let mut game = game();
    attach(&mut game);
    for me in [YOU, OPPONENT] {
        let seen = game.state().information_set(me).unwrap();
        let situation = seen.situation().unwrap();
        let info = situation.information_set(game.catalog()).unwrap();
        assert_eq!(info.situation().unwrap(), situation);
    }
}
