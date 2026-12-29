//! ワザの効果で持つようになった特性のテスト（#286）。

use super::*;
use crate::applied::{AppliedKind, Duration, EffectPeriod, Origin};
use crate::catalog::{
    ContinuousEffect, FieldFilter, FieldState, Passive, PassiveCondition, Position, Recipients,
    Whose,
};
use crate::effect::{Destination, Effect, Target};
use crate::observe::PokemonEffect;
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::{Checked, check_information_set};

/// ワザは、0：相手の場のポケモン全員の弱点が超タイプになる特性を持つ、1：相手のダメカンがのっているポケモンの
/// 特性がなくなる特性を持つ。
const GIFTED: CardId = CardId(1);
/// [`GIFTED`] から進化し、[`GIFTED`] の 0 と同じワザを持つ。
const EVOLVED: CardId = CardId(2);
/// 炎が弱点。
const WEAK: CardId = CardId(3);
/// バトル場にいるかぎり、相手のバトルポケモンの特性をなくす。弱点は炎。
const NEGATER: CardId = CardId(4);
const FIRE_CARD: CardId = CardId(5);

fn theirs() -> FieldFilter {
    FieldFilter::new(Whose::Opponent, Position::Any)
}

fn weakness() -> Passive {
    let effect = ContinuousEffect::WeaknessType(EnergyType::Psychic);
    Passive::new(Recipients::Field(theirs()), effect)
}

fn negation() -> Passive {
    let damaged = theirs().in_state(FieldState::CountersAtLeast(1));
    Passive::new(
        Recipients::Field(damaged),
        ContinuousEffect::NegateAbilities,
    )
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Colorless, 200);
    let grant = |ability| Effect::GrantAbility {
        target: Target::This,
        ability: Box::new(ability),
    };
    let active = FieldFilter::new(Whose::Opponent, Position::Active);
    let while_active = FieldFilter::new(Whose::Own, Position::Active);
    TestCatalog::new()
        .add_pokemon(
            GIFTED,
            basic()
                .attack_without_damage(&[])
                .effect(grant(weakness()))
                .attack_without_damage(&[])
                .effect(grant(negation())),
        )
        .add_pokemon(
            EVOLVED,
            basic()
                .evolves_from(Stage::Stage1, GIFTED)
                .attack_without_damage(&[])
                .effect(grant(weakness())),
        )
        .add_pokemon(WEAK, basic().weak_to(EnergyType::Fire, 2))
        .add_pokemon(
            NEGATER,
            basic().weak_to(EnergyType::Fire, 2).ability([Passive::new(
                Recipients::Field(active),
                ContinuousEffect::NegateAbilities,
            )
            .only_while(PassiveCondition::Holder(while_active))]),
        )
        .add_energy(FIRE_CARD, EnergyType::Fire)
        .build()
}

fn game(opponent: CardId) -> Game {
    let you = Side::new().active(GIFTED).bench(WEAK).hand([EVOLVED]);
    let side = |side: Side| side.prizes([WEAK; 3]).deck([WEAK; 6]);
    Scenario::new(cards())
        .turn(3)
        .you(side(you))
        .opponent(side(Side::new().active(opponent).bench(WEAK)))
        .build()
}

/// 自分の番に `attack` のワザを使い、次の自分の番まで進める。
fn grant(game: &mut Game, attack: u8) {
    game.use_attack(attack);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

fn has_ability(game: &Game, pokemon: CardIdx) -> bool {
    let values = game.state().derived();
    values.pokemon(pokemon).unwrap().abilities_active()
}

/// 相手のバトルポケモンとベンチポケモンの、弱点のタイプ。
fn weak_to(game: &Game) -> [EnergyType; 2] {
    let cards = [game.active(OPPONENT), game.bench(OPPONENT, 0)].map(|pokemon| pokemon.card());
    let values = game.state().derived();
    cards.map(|card| {
        values
            .pokemon(card)
            .unwrap()
            .weakness()
            .unwrap()
            .energy_type
    })
}

const PSYCHIC: [EnergyType; 2] = [EnergyType::Psychic; 2];
const PRINTED: [EnergyType; 2] = [EnergyType::Fire; 2];

/// ワザのあとから働き、ベンチにもどっても、番が変わっても残る（公式 Q&A のアンノーンVSTAR「スターサイファー」）。
#[test]
fn a_granted_ability_works_until_the_pokemon_leaves_play() {
    let mut game = game(WEAK);
    let holder = game.active(YOU).card();
    assert!(!has_ability(&game, holder));
    assert_eq!(weak_to(&game), PRINTED);
    grant(&mut game, 0);
    assert!(has_ability(&game, holder));
    assert_eq!(weak_to(&game), PSYCHIC);

    let benched = game.bench(YOU, 0).card();
    game.state_mut().switch_active(YOU, benched).unwrap();
    assert!(has_ability(&game, holder));
    assert_eq!(weak_to(&game), PSYCHIC);

    game.state_mut().return_pokemon_to_hand(holder).unwrap();
    assert_eq!(weak_to(&game), PRINTED);
    let effects = game.state().effects();
    assert_eq!(effects.holders().count(), 0);
}

/// 進化すると、受けていた効果と同じく消える。公式の記述なし。
#[test]
fn a_granted_ability_is_lost_by_evolving() {
    let mut game = game(WEAK);
    grant(&mut game, 0);
    let (card, target) = (game.in_hand(YOU, EVOLVED), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    game.decision();
    assert!(!has_ability(&game, card));
    assert_eq!(weak_to(&game), PRINTED);
}

/// 退化しても、受けていた効果と同じく消える。公式の記述なし。
#[test]
fn a_granted_ability_is_lost_by_devolving() {
    let mut game = game(WEAK);
    let (card, target) = (game.in_hand(YOU, EVOLVED), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    grant(&mut game, 0);
    assert!(has_ability(&game, card));
    assert_eq!(weak_to(&game), PSYCHIC);
    game.resolve(Effect::Devolve {
        target: Target::This,
        to: Destination::Hand,
    });
    game.decision();
    let devolved = game.active(YOU).card();
    assert_eq!(devolved, target);
    assert!(!has_ability(&game, devolved));
    assert_eq!(weak_to(&game), PRINTED);
}

/// 特性をなくす効果でなくなり、その効果がなくなると、また働く（公式 Q&A のケッキング「なまけがお」、頂への
/// 雪道、ゲッコウガ「かげぬい」）。
#[test]
fn a_granted_ability_can_be_negated_and_comes_back() {
    let mut game = game(NEGATER);
    let holder = game.active(YOU).card();
    grant(&mut game, 0);
    assert!(!has_ability(&game, holder));
    assert_eq!(weak_to(&game), PRINTED);
    let benched = game.bench(OPPONENT, 0).card();
    game.state_mut().switch_active(OPPONENT, benched).unwrap();
    assert!(has_ability(&game, holder));
    assert_eq!(weak_to(&game), PSYCHIC);

    let kind = AppliedKind::Continuous(ContinuousEffect::NegateAbilities);
    let state = game.state_mut();
    state
        .apply_owners_effect(holder, kind, Duration::ThisTurn, Origin::Attack(benched))
        .unwrap();
    assert!(!has_ability(&game, holder));
    assert_eq!(weak_to(&game), PRINTED);
}

/// 持った特性の条件は、そのときどきのダメカンを読む。互いになくしあうなら、先に働いていたほうが残る。
#[test]
fn a_granted_ability_reads_the_field() {
    let mut game = game(NEGATER);
    let negater = game.active(OPPONENT).card();
    let holder = game.active(YOU).card();
    let benched = game.bench(OPPONENT, 0).card();
    game.state_mut().switch_active(OPPONENT, benched).unwrap();
    grant(&mut game, 1);
    assert!(has_ability(&game, negater));
    game.place_damage_counters(negater, 1);
    assert!(!has_ability(&game, negater));
    assert!(has_ability(&game, holder));
    game.state_mut().update_ability_order();
    game.state_mut().switch_active(OPPONENT, negater).unwrap();
    assert!(!has_ability(&game, negater) && has_ability(&game, holder));
}

/// 両者に見え、保存と、見えないカードの作り直しのあとも残る。
#[test]
fn a_granted_ability_is_public_and_restored() {
    let mut game = game(WEAK);
    grant(&mut game, 0);
    for viewer in [YOU, OPPONENT] {
        let observation = game.state().observe(viewer);
        let active = observation.player(YOU).active().unwrap();
        let [effect] = active.effects() else {
            panic!("{:?}", active.effects());
        };
        let ability = PokemonEffect::Ability(Box::new(weakness()));
        assert_eq!(effect.effect(), &ability);
        assert_eq!(effect.period(), EffectPeriod::WhileInPlay);
    }
    let saved = serde_json::to_value(game.state()).unwrap();
    assert_eq!(
        &GameState::restore(saved, game.catalog()).unwrap(),
        game.state()
    );
    let mut sampler = GameRng::from_seed([7; 32]);
    for viewer in PlayerId::ALL {
        let deck: Vec<CardId> = game
            .state()
            .cards()
            .iter()
            .filter(|card| card.owner() != viewer)
            .map(|card| card.id())
            .collect();
        assert!(matches!(
            check_information_set(game.state(), viewer, &deck, &mut sampler),
            Checked::Ok
        ));
    }
}
