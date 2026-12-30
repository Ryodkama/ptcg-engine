//! BREAK進化ポケモンが引きつぐもののテスト。カードは架空のもの。根拠は、カードのルール「BREAK進化する前の●●の
//! 「ワザ・特性・弱点・抵抗力・にげる」を引きつぐ。」と、公式 Q&A。

use std::sync::Arc;

use crate::attack::{AttackOrder, AttackPart};
use crate::catalog::{
    AbilityLimit, AttackerKind, CardCatalog, CardTag, ContinuousEffect, DeclaredWhen, EnergyType,
    FieldFilter, Hp, Passive, Position, Recipients, RetreatCost, Stage, TriggerPokemon,
    TriggerWhen, UseEffect, Whose,
};
use crate::damage::DamageSpec;
use crate::decision::{Choice, DecisionKind};
use crate::effect::{
    CardFilter, CardZone, Destination, Effect, Expr, PlayerSpec, Selection, Target, Var,
};
use crate::event::Event;
use crate::ids::{AbilityIndex, AttackIndex, CardId, CardIdx};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::Zone;

const BASIC: CardId = CardId(1);
/// [`BASIC`] から進化する、[`BREAK`] の下のポケモン。
const LOWER: CardId = CardId(2);
const BREAK: CardId = CardId(3);
const ENERGY: CardId = CardId(4);
/// 特性をなくすスタジアム。
const SNOW: CardId = CardId(5);
/// タイプが炎のたねポケモン。60 ダメージのワザを持つ。
const FOE: CardId = CardId(6);

fn draw(count: u16) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(count),
    }
}

/// 50 ダメージ、エネルギー 2 個のワザを持つ、たねポケモン [`LOWER`]。
fn lower() -> TestPokemon {
    TestPokemon::basic(EnergyType::Grass, 90)
        .evolves_from(Stage::Stage1, BASIC)
        .weak_to(EnergyType::Fire, 2)
        .resists(EnergyType::Water, 20)
        .retreat(2)
        .attack(&[EnergyType::Colorless; 2], 50)
}

fn cards(lower: TestPokemon) -> Arc<dyn CardCatalog> {
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    TestCatalog::new()
        .add_pokemon(BASIC, TestPokemon::basic(EnergyType::Grass, 60))
        .add_pokemon(LOWER, lower)
        .add_pokemon(
            BREAK,
            TestPokemon::basic(EnergyType::Psychic, 150)
                .evolves_from(Stage::Break, LOWER)
                .tags([CardTag::RuleBox, CardTag::Break])
                .attack(&[EnergyType::Colorless; 3], 100),
        )
        .add_energy(ENERGY, EnergyType::Grass)
        .add_stadium(
            SNOW,
            [Passive::new(everyone, ContinuousEffect::NegateAbilities)],
        )
        .add_pokemon(
            FOE,
            TestPokemon::basic(EnergyType::Fire, 300).attack(&[], 60),
        )
        .build()
}

fn game(lower: TestPokemon, you: Side) -> Game {
    Scenario::new(cards(lower))
        .turn(3)
        .you(you.deck([ENERGY; 9]).prizes([ENERGY; 3]))
        .opponent(
            Side::new()
                .active(FOE)
                .deck([ENERGY; 9])
                .prizes([ENERGY; 3]),
        )
        .build()
}

fn evolve(game: &mut Game, id: CardId) {
    let card = game.in_hand(YOU, id);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
}

/// `energies` 個のエネルギーをつけた [`LOWER`] を、[`BREAK`] に進化させた対戦。
fn evolved(ability: impl FnOnce(TestPokemon) -> TestPokemon, energies: usize) -> Game {
    let holder = pokemon(LOWER).energies(vec![ENERGY; energies]);
    let mut game = game(
        ability(lower()),
        Side::new().active(holder).hand([BREAK, ENERGY]),
    );
    evolve(&mut game, BREAK);
    game
}

/// 下に重なっているカード。
fn below(game: &Game) -> CardIdx {
    *game.active(YOU).evolved_from().last().unwrap()
}

fn ability_of(pokemon: CardIdx) -> Choice {
    Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    }
}

fn once(effect: Effect) -> impl FnOnce(TestPokemon) -> TestPokemon {
    let usage = UseEffect::new(effect);
    |lower| lower.activated_ability("ひく", AbilityLimit::OncePerTurn, usage)
}

fn passive(effect: ContinuousEffect) -> impl FnOnce(TestPokemon) -> TestPokemon {
    move |lower| lower.ability([Passive::new(Recipients::This, effect)])
}

/// 弱点、抵抗力、にげるエネルギーは引きつぎ、HP とタイプは自分のもの。
#[test]
fn weakness_resistance_and_retreat_are_inherited() {
    let game = evolved(|lower| lower, 0);
    let derived = game.state().derived();
    let values = derived.pokemon(game.active(YOU).card()).unwrap();
    assert_eq!(values.weakness().unwrap().energy_type, EnergyType::Fire);
    assert_eq!(values.resistance().unwrap().energy_type, EnergyType::Water);
    assert_eq!(values.retreat_cost(), Some(RetreatCost(2)));
    assert_eq!(values.max_hp(), Some(Hp(150)));
    assert_eq!(values.types(), [EnergyType::Psychic]);
}

/// 引きついだ弱点で、受けるダメージが 2 倍になる。
#[test]
fn inherited_weakness_counts_for_damage() {
    let mut game = evolved(|lower| lower, 0);
    game.end_turn();
    game.use_attack(0);
    game.decision();
    assert_eq!(game.damage_counters(YOU).0, 12);
}

/// 引きついだワザは、下のカードのワザとして選べる。エネルギーが足りないワザは選べない。
#[test]
fn an_inherited_attack_is_used_as_an_attack_of_the_lower_card() {
    let mut game = evolved(|lower| lower, 2);
    let inherited = Choice::AttackOf {
        card: below(&game),
        attack: AttackIndex(0),
    };
    assert_eq!(game.offered_attacks(), [0_u8; 0]);
    game.apply(inherited);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 5);
    let mut none = evolved(|lower| lower, 1);
    let inherited = Choice::AttackOf {
        card: below(&none),
        attack: AttackIndex(0),
    };
    assert!(!none.offers(inherited));
}

/// 引きついだ特性は、BREAK進化したあとに使え、番に 1 回だけ。
#[test]
fn an_inherited_ability_is_used_once_a_turn() {
    let mut game = evolved(once(draw(1)), 0);
    let (top, lower) = (game.active(YOU).card(), below(&game));
    assert!(!game.offers(ability_of(top)));
    game.apply(ability_of(lower));
    assert!(!game.offers(ability_of(lower)));
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 2);
}

/// 進化する前に使った特性は、同じ番には使えない（公式 Q&A のゲッコウガBREAK「きょだいみずしゅりけん」と
/// マフォクシーBREAK）。
#[test]
fn an_ability_used_before_evolving_stays_used() {
    let you = Side::new().active(LOWER).hand([BREAK]);
    let mut game = game(once(draw(1))(lower()), you);
    let lower = game.active(YOU).card();
    game.apply(ability_of(lower));
    evolve(&mut game, BREAK);
    assert_eq!(below(&game), lower);
    assert!(!game.offers(ability_of(lower)));
}

/// 引きついだ特性を使ったあとで退化したら、また使える（公式 Q&A のゲッコウガBREAKと退化スプレー）。
#[test]
fn an_inherited_ability_can_be_used_again_after_devolving() {
    let mut game = evolved(once(draw(1)), 0);
    let lower = below(&game);
    game.apply(ability_of(lower));
    game.resolve(Effect::Devolve {
        target: Target::Active(PlayerSpec::You),
        to: Destination::Hand,
    });
    game.decision();
    assert_eq!(game.active(YOU).card(), lower);
    game.apply(ability_of(lower));
    assert!(!game.offers(ability_of(lower)));
}

/// 特性をなくす効果は、引きついだ特性もなくす（公式 Q&A のギラティナ「ひかりをのみこむ」と頂への雪道）。
#[test]
fn an_inherited_ability_can_be_negated() {
    let you = Side::new().active(LOWER).hand([BREAK]).stadium(SNOW);
    let mut game = game(once(draw(1))(lower()), you);
    evolve(&mut game, BREAK);
    let lower = below(&game);
    assert!(!game.offers(ability_of(lower)));
}

/// 場にあるかぎり働く特性も引きつぐ。
#[test]
fn an_inherited_passive_keeps_working() {
    let game = evolved(passive(ContinuousEffect::MaxHp(30)), 0);
    let derived = game.state().derived();
    let values = derived.pokemon(game.active(YOU).card()).unwrap();
    assert!(values.abilities_active());
    assert_eq!(values.max_hp(), Some(Hp(180)));
}

/// 「このワザに必要なエネルギー」の効果は、BREAK進化ポケモンに書かれているワザではなく、引きついだワザに働く。
#[test]
fn an_inherited_cost_change_applies_to_the_inherited_attack() {
    let less = ContinuousEffect::AttackCostOf {
        attack: AttackIndex(0),
        amount: -1,
    };
    let mut game = evolved(passive(less), 1);
    let inherited = Choice::AttackOf {
        card: below(&game),
        attack: AttackIndex(0),
    };
    assert!(game.offers(inherited));
    let costs = game.state().observe(YOU);
    let costs = costs.player(YOU).active().unwrap().stats().unwrap();
    assert_eq!(costs.attack_costs(), [3, 1]);
}

/// 2 回連続で使えるワザは、引きついだワザを含む（引きついだワザも、持っているワザ）。
#[test]
fn inherited_attacks_can_be_used_twice() {
    let twice = ContinuousEffect::AttackTwice { own_only: true };
    let mut game = evolved(passive(twice), 2);
    let inherited = Choice::AttackOf {
        card: below(&game),
        attack: AttackIndex(0),
    };
    game.apply(inherited);
    game.apply(inherited);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 10);
}

/// 「エネルギーをつけたとき」の特性は、引きついでも使える。使ったことは、下のカードの特性として知らせる。
#[test]
fn an_inherited_declared_ability_is_used_after_its_action() {
    let mut game = evolved(
        |lower| lower.declared(DeclaredWhen::EnergyAttached, draw(1)),
        0,
    );
    let (to, lower) = (game.active(YOU).card(), below(&game));
    let energy = game.in_hand(YOU, ENERGY);
    game.apply(Choice::Attach { energy, to });
    assert!(game.offers(ability_of(lower)));

    // 書き出した局面から作り直しても、使える。
    let hidden = game.state().information_set(YOU).unwrap();
    let situation = hidden.situation().unwrap();
    let opened = &situation.turn.declarable_abilities;
    assert!(opened.iter().any(|open| open.inherited));
    let again = situation.information_set(game.catalog()).unwrap();
    assert_eq!(again.situation().unwrap(), situation);

    game.apply(ability_of(lower));
    assert!(!game.offers(ability_of(lower)));
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 1);
}

/// 「このカードを手札から出して進化させたとき」は、下のカードのことなので、BREAK進化のカードを出しても働かない。
#[test]
fn evolving_into_a_break_does_not_use_the_lower_cards_entry_ability() {
    let declared = |lower: TestPokemon| lower.declared(DeclaredWhen::Evolved, draw(1));
    let triggered = |lower: TestPokemon| {
        let when = TriggerWhen::EvolvedFromHand(TriggerPokemon::This);
        lower.trigger(when, draw(1))
    };
    let mut game = evolved(declared, 0);
    let lower = below(&game);
    assert!(!game.offers(ability_of(lower)));
    let mut game = evolved(triggered, 0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY]);
}

/// 出来事に合わせて働く特性も引きつぐ。
#[test]
fn an_inherited_trigger_fires() {
    let mut game = evolved(|lower| lower.trigger(TriggerWhen::Damaged, draw(2)), 0);
    game.end_turn();
    game.use_attack(0);
    game.decision();
    // 自分の番のはじめに引く 1 枚も数える
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);
}

/// 起動した特性の知らせは、BREAK進化ポケモンと、特性が書かれているカードを持つ。
#[test]
fn the_event_names_the_lower_card() {
    let mut game = evolved(once(draw(1)), 0);
    let lower = below(&game);
    game.apply(ability_of(lower));
    game.decision();
    let events = game.state_mut().take_events();
    let used = events.events().find_map(|event| {
        if let Event::AbilityUsed { pokemon, of, .. } = event {
            Some((pokemon.card().id(), of))
        } else {
            None
        }
    });
    assert_eq!(used, Some((BREAK, Some(LOWER))));
}

/// 効果でベンチに出すポケモンに、BREAK進化ポケモンは選べない（公式 Q&A のアオギリの切り札、カイリューGX）。M進化
/// ポケモンは選べる。
#[test]
fn a_break_cannot_be_put_onto_the_bench() {
    const MEGA: CardId = CardId(7);
    let grass = || TestPokemon::basic(EnergyType::Grass, 60);
    let cards = TestCatalog::new()
        .add_pokemon(BASIC, grass())
        .add_pokemon(BREAK, grass().evolves_from(Stage::Break, BASIC))
        .add_pokemon(MEGA, grass().evolves_from(Stage::Mega, BASIC))
        .build();
    let side = || Side::new().active(BASIC).prizes([BASIC; 3]);
    for (zone, you) in [
        (CardZone::Deck, side().deck([BREAK, MEGA])),
        (
            CardZone::Discard,
            side().deck([BASIC]).discard([BREAK, MEGA]),
        ),
    ] {
        let mut game = Scenario::new(Arc::clone(&cards))
            .turn(3)
            .you(you)
            .opponent(side().deck([BASIC; 3]))
            .build();
        game.resolve(Effect::take_cards(
            zone,
            CardFilter::Pokemon,
            Selection::AnyNumber,
            Destination::Bench,
            Var(0),
        ));
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        let zones = game.state().zones(YOU);
        let bench: Vec<CardId> = zones.bench().iter().map(|p| game.id_of(p.card())).collect();
        assert_eq!(bench, [MEGA]);
    }
}

/// ワザの効果で場を離れてからダメージを与えても、引きついだ特性を持つポケモンとして計算する。
#[test]
fn a_departed_break_still_counts_as_having_the_inherited_ability() {
    let user = Var(0);
    let leave = Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: user,
        },
        Effect::MoveCards {
            cards: user,
            to: Destination::DeckTop,
        },
    ]);
    let hit = DamageSpec::new(Target::Active(PlayerSpec::Opponent), Expr::Const(60));
    let parts = vec![AttackPart::Effects, AttackPart::Damage];
    let top = TestPokemon::basic(EnergyType::Psychic, 150)
        .evolves_from(Stage::Break, LOWER)
        .tags([CardTag::RuleBox, CardTag::Break])
        .attack_without_damage(&[])
        .effect(leave)
        .damage([hit])
        .order(AttackOrder::Explicit(parts));
    let guard = ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithAbility);
    let foe = TestPokemon::basic(EnergyType::Fire, 300);
    for (lower, expected) in [
        (once(draw(1))(lower()), 0),
        (TestPokemon::basic(EnergyType::Grass, 90), 6),
    ] {
        let cards = TestCatalog::new()
            .add_pokemon(BASIC, TestPokemon::basic(EnergyType::Grass, 60))
            .add_pokemon(LOWER, lower)
            .add_pokemon(BREAK, top.clone())
            .add_pokemon(
                FOE,
                foe.clone().ability([Passive::new(Recipients::This, guard)]),
            )
            .build();
        let side = || Side::new().deck([BASIC; 5]).prizes([BASIC; 3]);
        let mut game = Scenario::new(cards)
            .turn(3)
            .you(
                side()
                    .active(pokemon(BREAK).evolved_from([LOWER]))
                    .bench(BASIC),
            )
            .opponent(side().active(FOE))
            .build();
        game.use_attack(0);
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.damage_counters(OPPONENT).0, expected);
        assert!(game.ids(YOU, Zone::Deck).contains(&BREAK));
    }
}
