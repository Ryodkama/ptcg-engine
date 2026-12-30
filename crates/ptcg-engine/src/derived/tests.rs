//! 派生値のテスト。根拠は上級ガイド p.17、19〜20、24、30、43、45〜48、58、68 と
//! docs/design-effects.md 8 章。カードは架空のもの。

use std::sync::Arc;

use super::*;
use crate::applied::{AppliedKind, Duration, Exempt, Origin};
use crate::catalog::{CardCatalog, Passive, Provides};
use crate::damage::{DamageCounters, DamageSpec};
use crate::decision::{Choice, DecisionKind};
use crate::effect::{Effect, Expr, PlayerSpec, Purpose, Target, Var};
use crate::ids::OwnerId;
use crate::testing::{
    Game, OPPONENT, PokemonSpec, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon,
};
use crate::zones::{Location, Zone};

mod hindrances;
mod more_effects;
mod opponents_trainers;
mod out_of_play;

const FIRE: EnergyType = EnergyType::Fire;
const WATER: EnergyType = EnergyType::Water;
const COLORLESS: EnergyType = EnergyType::Colorless;

/// 特性の無い炎のたねポケモン。HP 60、弱点は水 ×2、にげるためのエネルギーは 2 個。
/// ワザは【炎】【無】10。
const PLAIN: CardId = CardId(1);
/// 水のたねポケモン。HP 100。ワザは【水】30。
const WATER_MON: CardId = CardId(2);
const FIRE_ENERGY: CardId = CardId(10);
const WATER_ENERGY: CardId = CardId(11);
/// 特性を持つポケモン。中身はテストごとに決める。
const ABILITY_A: CardId = CardId(20);
const ABILITY_B: CardId = CardId(21);
const ABILITY_C: CardId = CardId(22);
const TOOL: CardId = CardId(50);
const STADIUM: CardId = CardId(51);

fn own(position: Position) -> Recipients {
    Recipients::Field(FieldFilter::new(Whose::Own, position))
}

fn opponents(position: Position) -> Recipients {
    Recipients::Field(FieldFilter::new(Whose::Opponent, position))
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn plain() -> TestPokemon {
    TestPokemon::basic(FIRE, 60)
        .weak_to(WATER, 2)
        .retreat(2)
        .attack(&[FIRE, COLORLESS], 10)
}

/// [`plain`] と同じで、特性 `passives` を持つポケモン。
fn with_ability(passives: impl IntoIterator<Item = Passive>) -> TestPokemon {
    plain().ability(passives)
}

fn catalog_with(add: impl FnOnce(TestCatalog) -> TestCatalog) -> Arc<dyn CardCatalog> {
    let catalog = TestCatalog::new()
        .add_pokemon(PLAIN, plain())
        .add_pokemon(
            WATER_MON,
            TestPokemon::basic(WATER, 100).attack(&[WATER], 30),
        )
        .add_energy(FIRE_ENERGY, FIRE)
        .add_energy(WATER_ENERGY, WATER);
    add(catalog).build()
}

fn derived(game: &Game) -> Derived {
    compute_derived(game.state(), Phase::Turn)
}

fn of(derived: &Derived, card: CardIdx) -> &PokemonDerived {
    derived.pokemon(card).expect("場にいる")
}

/// [`YOU`] のバトルポケモンが `active` でベンチに [`PLAIN`]、相手のバトルポケモンが [`WATER_MON`]。
fn duel(catalog: Arc<dyn CardCatalog>, active: CardId) -> Game {
    Scenario::new(catalog)
        .you(Side::new().active(active).bench(PLAIN))
        .opponent(Side::new().active(WATER_MON))
        .build()
}

#[test]
fn cannot_wins_over_no_retreat_cost() {
    // 上級ガイド p.17：「にげるためのエネルギーがなくなる」と「にげられない」が重なったら、にげられない。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                this(ContinuousEffect::NoRetreatCost),
                this(ContinuousEffect::Cannot(PokemonAction::Retreat)),
            ]),
        )
    });
    let mut game = duel(catalog, ABILITY_A);
    let active = game.active(YOU).card();
    let d = derived(&game);
    assert_eq!(of(&d, active).retreat_cost(), Some(RetreatCost(0)));
    assert!(!of(&d, active).may(PokemonAction::Retreat, true));
    assert!(!game.decision().choices().contains(&Choice::Retreat));
}

#[test]
fn can_works_only_where_the_rule_forbids_and_loses_to_cannot() {
    // 上級ガイド p.17：「●●できる」と「●●できない」が重なったら「できない」。
    let can = this(ContinuousEffect::Can(PokemonAction::Attack));
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([can.clone()]))
            .add_pokemon(
                ABILITY_B,
                with_ability([can, this(ContinuousEffect::Cannot(PokemonAction::Attack))]),
            )
    });
    let game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A).bench(ABILITY_B).bench(PLAIN))
        .opponent(Side::new().active(WATER_MON))
        .build();
    let d = derived(&game);
    let a = of(&d, game.active(YOU).card());
    let b = of(&d, game.bench(YOU, 0).card());
    let p = of(&d, game.bench(YOU, 1).card());
    assert!(a.may(PokemonAction::Attack, false));
    assert!(!b.may(PokemonAction::Attack, false));
    assert!(!b.may(PokemonAction::Attack, true));
    assert!(!p.may(PokemonAction::Attack, false));
    assert!(p.may(PokemonAction::Attack, true));
}

#[test]
fn cannot_attack_removes_the_attacks_from_the_choices() {
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([this(ContinuousEffect::Cannot(PokemonAction::Attack))]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(pokemon(ABILITY_A).energies([FIRE_ENERGY, FIRE_ENERGY])))
        .opponent(Side::new().active(WATER_MON))
        .build();
    assert!(game.offered_attacks().is_empty());
}

#[test]
fn increases_and_decreases_add_up() {
    // 上級ガイド p.45〜46：「多くなる」と「少なくなる」は合計する。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                this(ContinuousEffect::RetreatCost(2)),
                this(ContinuousEffect::RetreatCost(-1)),
                this(ContinuousEffect::AttackCost(1)),
                this(ContinuousEffect::MaxHp(30)),
                this(ContinuousEffect::MaxHp(-10)),
            ]),
        )
        .add_pokemon(
            ABILITY_B,
            with_ability([
                this(ContinuousEffect::RetreatCost(-5)),
                this(ContinuousEffect::AttackCost(-3)),
            ]),
        )
    });
    let game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A).bench(ABILITY_B))
        .opponent(Side::new().active(WATER_MON))
        .build();
    let d = derived(&game);
    let a = of(&d, game.active(YOU).card());
    assert_eq!(a.retreat_cost(), Some(RetreatCost(3)));
    assert_eq!(a.max_hp(), Some(Hp(80)));
    assert_eq!(game.state().max_hp(game.active(YOU).card()), Some(Hp(80)));
    let cost = a.attack_cost(
        Some(AttackIndex(0)),
        0,
        &[FIRE, COLORLESS],
        CostBasis::Printed,
    );
    assert_eq!(cost.typed.as_slice(), [FIRE]);
    assert_eq!(cost.colorless, 2);
    // 0 より少なくはならず、タイプの指定は減らない。
    let b = of(&d, game.bench(YOU, 0).card());
    assert_eq!(b.retreat_cost(), Some(RetreatCost(0)));
    let cost = b.attack_cost(
        Some(AttackIndex(0)),
        0,
        &[FIRE, COLORLESS],
        CostBasis::Printed,
    );
    assert_eq!(cost.typed.as_slice(), [FIRE]);
    assert_eq!(cost.colorless, 0);
}

#[test]
fn removal_wins_over_increases() {
    // 上級ガイド p.46〜47：「なくなる」はほかのすべてより優先する。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                this(ContinuousEffect::RetreatCost(2)),
                this(ContinuousEffect::NoRetreatCost),
                this(ContinuousEffect::AttackCost(2)),
                this(ContinuousEffect::NoAttackCost),
                this(ContinuousEffect::NoWeakness),
            ]),
        )
    });
    let mut game = duel(catalog, ABILITY_A);
    let active = game.active(YOU).card();
    let d = derived(&game);
    let a = of(&d, active);
    assert_eq!(a.retreat_cost(), Some(RetreatCost(0)));
    assert_eq!(
        a.attack_cost(
            Some(AttackIndex(0)),
            0,
            &[FIRE, COLORLESS],
            CostBasis::Printed
        ),
        Cost::default()
    );
    assert_eq!(a.weakness(), None);
    // エネルギーが無くてもワザを使え、にげられる。
    assert_eq!(game.offered_attacks(), [0]);
    assert!(game.decision().choices().contains(&Choice::Retreat));
}

#[test]
fn derived_retreat_cost_is_what_the_player_discards() {
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([this(ContinuousEffect::RetreatCost(-1))]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(pokemon(ABILITY_A).energies([FIRE_ENERGY]))
                .bench(PLAIN),
        )
        .opponent(Side::new().active(WATER_MON))
        .build();
    game.apply(Choice::Retreat);
    assert_eq!(
        game.waiting(),
        (YOU, DecisionKind::RetreatEnergy { cost: 1 })
    );
    // にげるためのエネルギーは、ふつうはトラッシュする（上級ガイド p.7〜8）。
    let seen = game.state().observe(YOU);
    let uses = seen.purpose().unwrap().uses().iter();
    let uses: Vec<_> = uses.map(|used| used.purpose()).collect();
    assert_eq!(uses, [Purpose::Discard]);
}

#[test]
fn attacks_and_knock_outs_use_derived_weakness_and_max_hp() {
    // 弱点がなくなったポケモンは、弱点のタイプのワザでダメージが 2 倍にならない（p.46〜47）。
    // 最大 HP が増えたポケモンは、カードの HP ぶんのダメカンではきぜつしない（p.48）。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                this(ContinuousEffect::NoWeakness),
                this(ContinuousEffect::MaxHp(40)),
            ]),
        )
    });
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(
            Side::new()
                .active(pokemon(WATER_MON).energies([WATER_ENERGY]))
                .prizes([PLAIN]),
        )
        .opponent(
            Side::new()
                .active(pokemon(ABILITY_A).counters(4))
                .deck([PLAIN])
                .prizes([PLAIN]),
        )
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    // 30 ダメージで、のっているのは 7 個。カードの HP 60 なら、きぜつしている。
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(7));
    assert_eq!(game.id_of(game.active(OPPONENT).card()), ABILITY_A);
}

#[test]
fn derived_values_are_remembered_until_the_board_changes() {
    let game = duel(catalog_with(|catalog| catalog), PLAIN);
    let mut state = game.state().clone();
    let before = Arc::clone(state.derived());
    assert!(Arc::ptr_eq(&before, state.clone().derived()));
    // 乱数は盤面ではないので、求め直さない。
    state.rng_mut().flip_coin();
    assert!(Arc::ptr_eq(&before, state.derived()));

    let active = state.zones(YOU).active().unwrap().card();
    // ダメカンと番の区切りは盤面を変えるが、派生値が決まるものは同じなので、確かめてから使い直す。
    state
        .put_damage_counters(active, DamageCounters(1), None)
        .unwrap();
    let mut turn = state.turn().unwrap();
    turn.begin_checkup();
    state.set_turn(turn);
    assert!(Arc::ptr_eq(&before, state.derived()));

    let retreat = AppliedKind::Continuous(ContinuousEffect::RetreatCost(1));
    let origin = Origin::Attack(active);
    state
        .apply_owners_effect(active, retreat, Duration::WhileInPlay, origin)
        .unwrap();
    assert!(!Arc::ptr_eq(&before, state.derived()));
    assert_eq!(**state.derived(), compute_derived(&state, Phase::Checkup));
}

/// 派生値が決まるものを 1 つずつ変え、覚えているものを使い続けないことを確かめる。
#[test]
fn every_input_change_is_noticed() {
    let catalog = catalog_with(|catalog| {
        catalog
            .add_tool(TOOL, [this(ContinuousEffect::MaxHp(30))])
            .add_stadium(STADIUM, [])
    });
    let side = || Side::new().prizes([FIRE_ENERGY, FIRE_ENERGY]);
    let game = Scenario::new(catalog)
        .you(
            side()
                .active(PLAIN)
                .bench(PLAIN)
                .hand([FIRE_ENERGY, TOOL, STADIUM, WATER_MON]),
        )
        .opponent(side().active(WATER_MON))
        .build();
    let start = game.state();
    let hand = Location::new(YOU, Zone::Hand);
    let in_hand = |id| {
        let hand = start.zones(YOU).hand().iter().copied();
        hand.into_iter()
            .find(|&card| start.card(card).unwrap().id() == id)
            .unwrap()
    };
    let active = start.zones(YOU).active().unwrap().card();
    let bench = start.zones(YOU).bench()[0].card();
    let prize = start.zones(YOU).prizes()[0];
    let changes: [&dyn Fn(&mut GameState); 7] = [
        &|state| {
            state
                .attach_energy(in_hand(FIRE_ENERGY), hand, active)
                .unwrap()
        },
        &|state| state.attach_tool(in_hand(TOOL), hand, active).unwrap(),
        &|state| {
            let to = Location::new(YOU, Zone::Stadium);
            state.move_card(in_hand(STADIUM), hand, to).unwrap();
        },
        &|state| {
            let to = Location::new(YOU, Zone::Bench);
            state.move_card(in_hand(WATER_MON), hand, to).unwrap();
        },
        &|state| state.switch_active(YOU, bench).unwrap(),
        &|state| {
            let from = Location::new(YOU, Zone::Prizes);
            state.move_card(prize, from, hand).unwrap();
        },
        &|state| {
            let origin = Origin::Attack(active);
            let weaker = Passive::new(own(Position::Any), ContinuousEffect::MaxHp(-10));
            state
                .apply_player_effect(
                    YOU,
                    weaker,
                    Duration::ThisTurn,
                    origin,
                    YOU,
                    Exempt::default(),
                )
                .unwrap();
        },
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut state = start.clone();
        let before = Arc::clone(state.derived());
        change(&mut state);
        assert!(!Arc::ptr_eq(&before, state.derived()), "{i} 番目の変更");
        assert_eq!(**state.derived(), compute_derived(&state, Phase::Turn));
    }
}

#[test]
fn derived_values_follow_effects_on_a_player() {
    let game = duel(catalog_with(|catalog| catalog), PLAIN);
    let mut state = game.state().clone();
    let active = state.zones(YOU).active().unwrap().card();
    let max_hp = |state: &GameState| of(state.derived(), active).max_hp().unwrap();
    let printed = max_hp(&state);

    let effect = Passive::new(own(Position::Any), ContinuousEffect::MaxHp(20));
    let applied = state.apply_player_effect(
        YOU,
        effect,
        Duration::ThisTurn,
        Origin::Attack(active),
        YOU,
        Exempt::default(),
    );
    assert_eq!(applied, Ok(true));
    assert_eq!(max_hp(&state), Hp(printed.0 + 20));

    let turn = state.turn().unwrap().number_nonzero();
    state.end_effects(turn);
    assert_eq!(max_hp(&state), printed);
}

#[test]
fn max_hp_changes_only_pokemon_in_play() {
    // 上級ガイド p.48：最大 HP を変える効果は、場のポケモンにだけ働く。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                own(Position::Any),
                ContinuousEffect::MaxHp(20),
            )]),
        )
    });
    let game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A).bench(PLAIN).hand([PLAIN]))
        .opponent(Side::new().active(WATER_MON))
        .build();
    let d = derived(&game);
    assert_eq!(of(&d, game.bench(YOU, 0).card()).max_hp(), Some(Hp(80)));
    assert_eq!(of(&d, game.active(OPPONENT).card()).max_hp(), Some(Hp(100)));
    assert!(d.pokemon(game.in_hand(YOU, PLAIN)).is_none());
}

#[test]
fn non_stacking_ability_works_once_however_many_are_in_play() {
    // 上級ガイド p.58：「この特性の効果は重ならない」は、場に何匹いても 1 匹ぶんだけ働く。
    let boost = Passive::new(own(Position::Active), ContinuousEffect::MaxHp(20));
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([boost.clone().once()]))
            .add_pokemon(ABILITY_B, with_ability([boost]))
    });
    let once = Scenario::new(Arc::clone(&catalog))
        .you(
            Side::new()
                .active(ABILITY_A)
                .bench(ABILITY_A)
                .bench(ABILITY_A),
        )
        .opponent(Side::new().active(WATER_MON))
        .build();
    let active = once.active(YOU).card();
    assert_eq!(of(&derived(&once), active).max_hp(), Some(Hp(80)));
    let stacks = Scenario::new(catalog)
        .you(
            Side::new()
                .active(ABILITY_B)
                .bench(ABILITY_B)
                .bench(ABILITY_B),
        )
        .opponent(Side::new().active(WATER_MON))
        .build();
    let active = stacks.active(YOU).card();
    assert_eq!(of(&derived(&stacks), active).max_hp(), Some(Hp(120)));
}

#[test]
fn conditional_cost_ignores_increases_and_decreases() {
    // 上級ガイド p.68：条件で必要なエネルギーが決まるワザは、増減の効果を受けない。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([this(ContinuousEffect::AttackCost(1))]),
        )
    });
    let game = duel(catalog, ABILITY_A);
    let d = derived(&game);
    let a = of(&d, game.active(YOU).card());
    assert_eq!(
        a.attack_cost(Some(AttackIndex(0)), 0, &[FIRE], CostBasis::Conditional),
        Cost::printed(&[FIRE])
    );
    assert_eq!(
        a.attack_cost(Some(AttackIndex(0)), 0, &[FIRE], CostBasis::Printed),
        Cost::printed(&[FIRE, COLORLESS])
    );
}

#[test]
fn negated_pokemon_does_not_count_as_having_an_ability() {
    // 上級ガイド p.47：特性がなくなっているポケモンは、「特性を持つポケモン」を条件にする効果の
    // 対象にならない。
    let with_ability_only = Recipients::Field(FieldFilter {
        with_ability: true,
        ..FieldFilter::new(Whose::Opponent, Position::Any)
    });
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                Passive::new(
                    opponents(Position::Active),
                    ContinuousEffect::NegateAbilities,
                ),
                Passive::new(with_ability_only, ContinuousEffect::RetreatCost(1)),
            ]),
        )
        .add_pokemon(ABILITY_B, with_ability([this(ContinuousEffect::MaxHp(30))]))
    });
    let game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A))
        .opponent(Side::new().active(ABILITY_B).bench(ABILITY_B).bench(PLAIN))
        .build();
    let d = derived(&game);
    let active = of(&d, game.active(OPPONENT).card());
    assert!(!active.abilities_active());
    assert_eq!(active.max_hp(), Some(Hp(60)));
    assert_eq!(active.retreat_cost(), Some(RetreatCost(2)));
    let bench = of(&d, game.bench(OPPONENT, 0).card());
    assert!(bench.abilities_active());
    assert_eq!(bench.max_hp(), Some(Hp(90)));
    assert_eq!(bench.retreat_cost(), Some(RetreatCost(3)));
    // 特性を持たないポケモンも対象にならない。
    let no_ability = of(&d, game.bench(OPPONENT, 1).card());
    assert_eq!(no_ability.retreat_cost(), Some(RetreatCost(2)));
}

/// 相手のバトルポケモンの特性をなくし、自分の最大 HP を 10 増やす特性を持つポケモン。
fn negator() -> TestPokemon {
    with_ability([
        Passive::new(
            opponents(Position::Active),
            ContinuousEffect::NegateAbilities,
        ),
        this(ContinuousEffect::MaxHp(10)),
    ])
}

/// [`YOU`]、[`OPPONENT`] の順に、バトルポケモンの特性が働くか。
fn both_active(game: &Game) -> [bool; 2] {
    let d = derived(game);
    [YOU, OPPONENT].map(|player| of(&d, game.active(player).card()).abilities_active())
}

/// 特性で変わったタイプに当たると、特性はなくなり、もとのタイプにもどる（公式 Q&A のカクレオンとブースター）。
/// 「●ポケモンをのぞく」には、先に変わっていたタイプで当たる（公式 Q&A のソーナンスとフーパV）。
#[test]
fn a_negation_by_type_reads_the_changed_type() {
    let any = || FieldFilter::new(Whose::Opponent, Position::Any);
    let (water, fire) = (any().of_type(WATER), any().of_type(FIRE));
    let own = ContinuousEffect::TypesOfOwnBasicEnergy;
    for (effect, filter, turn, works, types) in [
        (own, water, 3, false, vec![COLORLESS]),
        (own, fire, 3, true, vec![WATER]),
        (own, any().except_type(WATER), 3, true, vec![WATER]),
        (own, any().except_type(WATER), 2, false, vec![COLORLESS]),
        // もとのタイプでなくなるので、先に働き始めていれば当たらない。
        (own, any().of_type(COLORLESS), 3, true, vec![WATER]),
        (own, any().of_type(COLORLESS), 2, false, vec![COLORLESS]),
        (
            ContinuousEffect::AddType(WATER),
            water,
            3,
            false,
            vec![COLORLESS],
        ),
    ] {
        let catalog = catalog_with(|c| {
            let changer = TestPokemon::basic(COLORLESS, 60).attack(&[], 10);
            let negates =
                Passive::new(Recipients::Field(filter), ContinuousEffect::NegateAbilities);
            c.add_pokemon(ABILITY_A, changer.ability([this(effect)]))
                .add_pokemon(ABILITY_B, with_ability([negates]))
        });
        let side = |pokemon: PokemonSpec| {
            let side = Side::new().active(pokemon);
            side.deck([PLAIN; 3]).prizes([PLAIN; 6])
        };
        let mut game = Scenario::new(catalog)
            .turn(turn)
            .you(side(pokemon(ABILITY_A).energies([WATER_ENERGY])))
            .opponent(side(ABILITY_B.into()))
            .from_turn_start()
            .build();
        game.waiting();
        let d = derived(&game);
        let found = of(&d, game.active(YOU).card());
        assert_eq!(found.abilities_active(), works, "{filter:?} {turn}");
        assert_eq!(found.types(), types, "{filter:?} {turn}");
    }
}

/// 同時に働き始めたら、先攻プレイヤーの特性が残る（公式 Q&A のエンペルトV とクレッフィ）。
#[test]
fn the_first_players_ability_stays_when_both_start_together() {
    let catalog = catalog_with(|c| c.add_pokemon(ABILITY_A, negator()));
    // 番の数が奇数なら、`YOU` が先攻。
    for (turn, expected) in [(3, [true, false]), (2, [false, true])] {
        let side = || {
            Side::new()
                .active(ABILITY_A)
                .deck([PLAIN; 3])
                .prizes([PLAIN; 6])
        };
        let game = Scenario::new(Arc::clone(&catalog)).turn(turn);
        let mut game = game.you(side()).opponent(side()).from_turn_start().build();
        game.waiting();
        assert_eq!(both_active(&game), expected);
        let working = game.active(if expected[0] { YOU } else { OPPONENT }).card();
        assert_eq!(game.state().ability_order(), [working]);
    }
}

/// 順番で負けて特性がなくなったポケモンも、「特性を持つポケモンをのぞく」に当たらない（公式 Q&A のフルフェイスガード）。
/// 残った特性が、相手の「ツールジャマー」の効果をなくすかも、順番で決まる。
#[test]
fn tools_follow_the_ability_that_stays() {
    const JAMMER: CardId = CardId(62);
    let active = || opponents(Position::Active);
    let catalog = catalog_with(|c| {
        let guard = this(ContinuousEffect::NoRetreatCost);
        c.add_pokemon(ABILITY_A, negator())
            .add_pokemon(
                ABILITY_B,
                with_ability([
                    Passive::new(active(), ContinuousEffect::NegateAbilities),
                    Passive::new(active(), ContinuousEffect::NegateTools),
                ]),
            )
            .add_tool(
                TOOL,
                [guard.only_while(PassiveCondition::HolderWithoutAbility)],
            )
            .add_tool(
                JAMMER,
                [Passive::new(
                    active(),
                    ContinuousEffect::NegateToolsExcept(JAMMER),
                )],
            )
    });
    let free = |rival, tools: [CardId; 2], turn| {
        let side = |id, tool| {
            let side = Side::new().active(pokemon(id).tools([tool]));
            side.deck([PLAIN; 3]).prizes([PLAIN; 6])
        };
        let game = Scenario::new(Arc::clone(&catalog)).turn(turn);
        let game = game
            .you(side(ABILITY_A, tools[0]))
            .opponent(side(rival, tools[1]));
        let mut game = game.from_turn_start().build();
        game.waiting();
        let d = derived(&game);
        let negated =
            of(&d, game.active(OPPONENT).card()).tool_negated(game.active(OPPONENT).tools()[0]);
        let costs = [YOU, OPPONENT].map(|player| of(&d, game.active(player).card()).retreat_cost());
        (costs.map(|cost| cost == Some(RetreatCost(0))), negated)
    };
    // 番の数が奇数なら、`YOU` の特性が残る。
    assert_eq!(free(ABILITY_A, [TOOL; 2], 3), ([false, true], false));
    assert_eq!(free(ABILITY_A, [TOOL; 2], 2), ([true, false], false));
    assert!(free(ABILITY_B, [JAMMER, TOOL], 3).1);
    assert!(!free(ABILITY_B, [JAMMER, TOOL], 2).1);
}

/// 先に働いていた特性が残る。効果の途中で、まだ順の決まっていない特性は、決まっているものより後とする
/// （決めたこと。docs/design-effects.md 8.3）。
#[test]
fn an_ability_that_already_works_stays_even_in_the_middle_of_an_effect() {
    let in_front = FieldFilter::new(Whose::Own, Position::Active);
    let negates = Passive::new(
        opponents(Position::Active),
        ContinuousEffect::NegateAbilities,
    );
    let negates = negates.only_while(PassiveCondition::Holder(in_front));
    let catalog = catalog_with(|c| c.add_pokemon(ABILITY_A, with_ability([negates])));
    let you = Side::new().active(PLAIN).bench(ABILITY_A).bench(PLAIN);
    let you = you.hand([PLAIN]);
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(you)
        .opponent(Side::new().active(ABILITY_A))
        .build();
    let card = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card });
    game.waiting();
    let theirs = game.active(OPPONENT).card();
    assert_eq!(game.state().ability_order(), [theirs]);
    let switch = |var| Effect::switch_own_active(Var(var));
    game.resolve(Effect::seq([switch(0), switch(1)]));
    let mine = game.bench(YOU, 0).card();
    game.choose(mine);
    // 2 回目の入れ替えを選ぶ所で、きぜつの確認はまだ行っていない。
    game.waiting();
    assert_eq!(game.active(YOU).card(), mine);
    assert_eq!(both_active(&game), [false, true]);
}

/// A が B の特性をなくせば、B がなくしていた C の特性は働く（公式 Q&A のアローラベトベトンとソーナンス）。
#[test]
fn abilities_negated_by_a_negated_ability_work_again() {
    let own_bench_but_this = Recipients::Field(FieldFilter {
        exclude_this: true,
        ..FieldFilter::new(Whose::Own, Position::Bench)
    });
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                opponents(Position::Active),
                ContinuousEffect::NegateAbilities,
            )]),
        )
        .add_pokemon(
            ABILITY_B,
            with_ability([Passive::new(
                own_bench_but_this,
                ContinuousEffect::NegateAbilities,
            )]),
        )
        .add_pokemon(ABILITY_C, with_ability([this(ContinuousEffect::MaxHp(10))]))
    });
    let game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A))
        .opponent(Side::new().active(ABILITY_B).bench(ABILITY_C))
        .build();
    let d = derived(&game);
    assert!(of(&d, game.active(YOU).card()).abilities_active());
    assert!(!of(&d, game.active(OPPONENT).card()).abilities_active());
    let c = of(&d, game.bench(OPPONENT, 0).card());
    assert!(c.abilities_active());
    assert_eq!(c.max_hp(), Some(Hp(70)));
}

#[test]
fn stadium_negation_comes_before_abilities() {
    // docs/design-effects.md 8.3：特性以外による無効化を先に適用する。それでなくなった特性は、
    // ほかの特性をなくさない。
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, negator())
            .add_pokemon(ABILITY_B, with_ability([this(ContinuousEffect::MaxHp(30))]))
            .add_stadium(
                STADIUM,
                [Passive::new(
                    opponents(Position::Any),
                    ContinuousEffect::NegateAbilities,
                )],
            )
    });
    let game = Scenario::new(Arc::clone(&catalog))
        .you(Side::new().active(ABILITY_B).stadium(STADIUM))
        .opponent(Side::new().active(ABILITY_A))
        .build();
    let d = derived(&game);
    assert!(!of(&d, game.active(OPPONENT).card()).abilities_active());
    let mine = of(&d, game.active(YOU).card());
    assert!(mine.abilities_active());
    assert_eq!(mine.max_hp(), Some(Hp(90)));
    // スタジアムが無ければ、相手の特性で自分の特性がなくなる。
    let game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_B))
        .opponent(Side::new().active(ABILITY_A))
        .build();
    let without = derived(&game);
    assert!(!of(&without, game.active(YOU).card()).abilities_active());
}

#[test]
fn negated_tools_do_not_work() {
    // 上級ガイド p.46〜47：どうぐの効果がなくなる効果。
    let catalog = catalog_with(|c| {
        c.add_tool(TOOL, [this(ContinuousEffect::MaxHp(50))])
            .add_stadium(
                STADIUM,
                [Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::NegateTools,
                )],
            )
    });
    let game = Scenario::new(Arc::clone(&catalog))
        .you(Side::new().active(pokemon(PLAIN).tools([TOOL])))
        .opponent(Side::new().active(WATER_MON))
        .build();
    let active = game.active(YOU).card();
    let d = derived(&game);
    assert_eq!(of(&d, active).max_hp(), Some(Hp(110)));
    assert!(!of(&d, active).tools_negated());
    let game = Scenario::new(catalog)
        .you(Side::new().active(pokemon(PLAIN).tools([TOOL])))
        .opponent(Side::new().active(WATER_MON).stadium(STADIUM))
        .build();
    let active = game.active(YOU).card();
    let d = derived(&game);
    assert_eq!(of(&d, active).max_hp(), Some(Hp(60)));
    assert!(of(&d, active).tools_negated());
}

#[test]
fn applied_effects_work_while_they_last() {
    let catalog = catalog_with(|c| c);
    let mut game = duel(catalog, PLAIN);
    let active = game.active(YOU).card();
    let origin = Origin::Attack(game.active(OPPONENT).card());
    game.state_mut()
        .apply_owners_effect(
            active,
            AppliedKind::Continuous(ContinuousEffect::RetreatCost(1)),
            Duration::ThisTurn,
            origin,
        )
        .unwrap();
    let d = derived(&game);
    assert_eq!(of(&d, active).retreat_cost(), Some(RetreatCost(3)));
    // 「この番」の効果は、番の後のポケモンチェックでは働かない（p.51、62）。
    let checkup = compute_derived(game.state(), Phase::Checkup);
    assert_eq!(of(&checkup, active).retreat_cost(), Some(RetreatCost(2)));
}

#[test]
fn passive_effects_follow_the_position_not_the_pokemon() {
    // docs/design-effects.md 9.3：場にいるかぎり働く効果は記録せず毎回求めるので、
    // ポケモンが入れ替わると、新しいバトルポケモンに働く。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                own(Position::Active),
                ContinuousEffect::NoRetreatCost,
            )]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(PLAIN).bench(ABILITY_A))
        .opponent(Side::new().active(WATER_MON))
        .build();
    let first = game.active(YOU).card();
    let second = game.bench(YOU, 0).card();
    assert_eq!(
        of(&derived(&game), first).retreat_cost(),
        Some(RetreatCost(0))
    );
    game.apply(Choice::Retreat);
    game.choose(second);
    let d = derived(&game);
    assert_eq!(game.active(YOU).card(), second);
    assert_eq!(of(&d, second).retreat_cost(), Some(RetreatCost(0)));
    assert_eq!(of(&d, first).retreat_cost(), Some(RetreatCost(2)));
}

#[test]
fn damage_modifiers_are_split_by_who_has_them() {
    // 上級ガイド p.19〜20：手順 2 と 5 は、加算か減算かではなく、どちらのポケモンが受けている効果かで決まる。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                this(ContinuousEffect::DamageDealt {
                    amount: -20,
                    when: DamageCondition::Always,
                }),
                Passive::new(
                    opponents(Position::Active),
                    ContinuousEffect::DamageTaken {
                        amount: 30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                ),
            ]),
        )
    });
    let game = duel(catalog, ABILITY_A);
    let mine = game.active(YOU).card();
    let theirs = game.active(OPPONENT).card();
    let source = Source::Ability { pokemon: mine };
    assert_eq!(
        derived(&game).damage_modifiers(),
        [
            DamageModifier {
                holder: mine,
                step: ModifierStep::Attacker,
                amount: -20,
                when: DamageCondition::Always,
                to: Position::Any,
                receiver: None,
                receiver_evolved: false,
                receiver_with_ability: false,
                used_up: None,
                from: None,
                source,
                user_hurt_to: None,
            },
            DamageModifier {
                holder: theirs,
                step: ModifierStep::Defender,
                amount: 30,
                when: DamageCondition::OpponentsPokemon,
                to: Position::Any,
                receiver: None,
                receiver_evolved: false,
                receiver_with_ability: false,
                used_up: None,
                from: None,
                source,
                user_hurt_to: None,
            },
        ]
    );
}

#[test]
fn added_type_keeps_the_printed_type_first() {
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                this(ContinuousEffect::AddType(WATER)),
                this(ContinuousEffect::AddType(FIRE)),
            ]),
        )
    });
    let game = duel(catalog, ABILITY_A);
    let d = derived(&game);
    assert_eq!(of(&d, game.active(YOU).card()).types(), [FIRE, WATER]);
}

#[test]
fn type_filter_uses_added_types() {
    // 上級ガイド p.45〜48（docs/design-effects.md 8.2）：「水ポケモン」の判定は、タイプを足す効果
    // （層 2）を反映したタイプで行う。
    let own_water = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).of_type(WATER));
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(own_water, ContinuousEffect::RetreatCost(1))]),
        )
        .add_pokemon(
            ABILITY_B,
            with_ability([this(ContinuousEffect::AddType(WATER))]),
        )
    });
    let game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(ABILITY_A)
                .bench(ABILITY_B)
                .bench(WATER_MON),
        )
        .opponent(Side::new().active(WATER_MON))
        .build();
    let d = derived(&game);
    let retreat = |card| of(&d, card).retreat_cost();
    assert_eq!(retreat(game.active(YOU).card()), Some(RetreatCost(2)));
    assert_eq!(retreat(game.bench(YOU, 0).card()), Some(RetreatCost(3)));
    assert_eq!(retreat(game.bench(YOU, 1).card()), Some(RetreatCost(2)));
    assert_eq!(retreat(game.active(OPPONENT).card()), Some(RetreatCost(1)));
}

#[test]
fn damage_to_opponents_active_does_not_change_bench_damage() {
    // 「相手のバトルポケモンへのダメージは「+30」される」は、ベンチへのダメージには働かない。
    let bench = DamageSpec::new(Target::Bench(PlayerSpec::Opponent), Expr::Const(10));
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            TestPokemon::basic(FIRE, 60)
                .attack(&[], 10)
                .damage([DamageSpec::to_opponent_active(10), bench])
                .ability([this(ContinuousEffect::DamageToOpponentsActive(30))]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A).prizes([PLAIN]))
        .opponent(
            Side::new()
                .active(WATER_MON)
                .bench(WATER_MON)
                .deck([PLAIN])
                .prizes([PLAIN]),
        )
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(1));
}

#[test]
fn can_attack_overrides_the_first_turn_rule() {
    // 「ルールでできないときでもできる」効果は、先攻の最初の番の制限に働く。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([this(ContinuousEffect::Can(PokemonAction::Attack))]),
        )
    });
    let first_turn = |active| {
        Scenario::new(Arc::clone(&catalog))
            .turn(1)
            .you(Side::new().active(pokemon(active).energies([FIRE_ENERGY, FIRE_ENERGY])))
            .opponent(Side::new().active(WATER_MON))
            .build()
    };
    assert_eq!(first_turn(ABILITY_A).offered_attacks(), [0]);
    assert!(first_turn(PLAIN).offered_attacks().is_empty());
}

/// 自分の場のポケモン全員の最大 HP を 30 増やす特性を持つポケモン。
fn hp_booster() -> TestPokemon {
    with_ability([Passive::new(
        own(Position::Any),
        ContinuousEffect::MaxHp(30),
    )])
}

#[test]
fn losing_a_max_hp_bonus_knocks_out_at_once() {
    // 最大 HP を増やす特性の持ち主がきぜつすると、増えた HP で残っていたポケモンも残り HP がなくなる。
    // 続けてトラッシュし、サイドはまとめてとる（ガイドに記述なし）。
    let catalog = catalog_with(|c| c.add_pokemon(ABILITY_A, hp_booster()));
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(
            Side::new()
                .active(pokemon(WATER_MON).energies([WATER_ENERGY]))
                .prizes([PLAIN, PLAIN, PLAIN]),
        )
        .opponent(
            Side::new()
                .active(pokemon(ABILITY_A).counters(8))
                .bench(pokemon(PLAIN).counters(7))
                .bench(PLAIN)
                .prizes([PLAIN]),
        )
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 2 }));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ABILITY_A, PLAIN]);
    assert_eq!(game.state().zones(OPPONENT).bench().len(), 1);
}

#[test]
fn max_hp_reduced_to_zero_knocks_out_without_counters() {
    // 残り HP がなくなったポケモンは、ダメカンが無くてもきぜつする（上級ガイド p.12）。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                opponents(Position::Bench),
                ContinuousEffect::MaxHp(-60),
            )]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(PLAIN).hand([PLAIN]).prizes([PLAIN]))
        .opponent(Side::new().active(ABILITY_A).prizes([PLAIN]))
        .build();
    let card = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card });
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    assert_eq!(game.ids(YOU, Zone::Discard), [PLAIN]);
}

#[test]
fn moving_out_of_a_boosted_position_can_knock_out() {
    // バトル場のポケモンだけの最大 HP を増やす効果は、にげてベンチに移ると働かなくなる。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                own(Position::Active),
                ContinuousEffect::MaxHp(30),
            )]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(
                    pokemon(PLAIN)
                        .energies([FIRE_ENERGY, WATER_ENERGY])
                        .counters(7),
                )
                .bench(ABILITY_A)
                .prizes([PLAIN]),
        )
        .opponent(Side::new().active(WATER_MON).prizes([PLAIN]))
        .build();
    let energies = game.active(YOU).energies().to_vec();
    let bench = game.bench(YOU, 0).card();
    game.apply(Choice::Retreat);
    for energy in energies {
        game.choose(energy);
    }
    game.choose(bench);
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    assert_eq!(game.id_of(game.active(YOU).card()), ABILITY_A);
}

#[test]
fn pokemon_placed_in_setup_are_checked_before_the_first_draw() {
    // 準備で裏向きに置いたポケモンは、公開してから継続効果が働く。最初の番の山札を引く前に
    // きぜつを確かめる。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                opponents(Position::Bench),
                ContinuousEffect::MaxHp(-60),
            )]),
        )
    });
    let mut game = Scenario::new(catalog)
        .turn(1)
        .from_turn_start()
        .you(
            Side::new()
                .active(PLAIN)
                .bench(PLAIN)
                .deck([PLAIN])
                .prizes([PLAIN]),
        )
        .opponent(Side::new().active(ABILITY_A).prizes([PLAIN, PLAIN]))
        .build();
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    assert_eq!(game.ids(YOU, Zone::Hand), Vec::<CardId>::new());
    game.take_prize(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [PLAIN]);
}

#[test]
fn a_knock_out_while_choosing_new_actives_does_not_ask_twice() {
    // 両者のバトルポケモンが同時にきぜつし、先に選んだ側の新しいバトルポケモンが、ベンチだけの最大 HP の
    // 増加を失ってきぜつする。まだ選んでいない側には、1 度だけ選ばせる。
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Active)),
                ContinuousEffect::MaxHp(30),
            )]),
        )
        .add_pokemon(
            ABILITY_B,
            with_ability([Passive::new(
                own(Position::Bench),
                ContinuousEffect::MaxHp(30),
            )]),
        )
    });
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(
            Side::new()
                .active(pokemon(WATER_MON).energies([WATER_ENERGY]).counters(10))
                .bench(PLAIN)
                .prizes([PLAIN, PLAIN, PLAIN]),
        )
        .opponent(
            Side::new()
                .active(pokemon(ABILITY_A).counters(4))
                .bench(pokemon(PLAIN).counters(7))
                .bench(ABILITY_B)
                .deck([PLAIN])
                .prizes([PLAIN, PLAIN, PLAIN]),
        )
        .build();
    game.use_attack(0);
    // ABILITY_A がきぜつし、増加を失った自分の WATER_MON も続けてきぜつする。
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    game.take_prize(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    game.take_prize(0);
    let new_active = |reason| DecisionKind::NewActive { reason };
    let knocked_out = new_active(crate::decision::NewActiveReason::KnockedOut);
    assert_eq!(game.waiting(), (OPPONENT, knocked_out));
    let weak = game.bench(OPPONENT, 0).card();
    game.choose(weak);
    // 出したポケモンはベンチの増加を失ってきぜつする。
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    game.take_prize(0);
    assert_eq!(game.waiting(), (OPPONENT, knocked_out));
    let last = game.bench(OPPONENT, 0).card();
    game.choose(last);
    assert_eq!(game.waiting(), (YOU, knocked_out));
    let mine = game.bench(YOU, 0).card();
    game.choose(mine);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[test]
fn an_expiring_max_hp_bonus_knocks_out_before_the_next_turn() {
    // 「この番」の効果は番の終わりで消える（p.51、62）。残り HP がなくなったら、次の番の
    // 山札を引く前にきぜつの処理をする。
    let catalog = catalog_with(|c| c);
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(PLAIN).bench(PLAIN).prizes([PLAIN]))
        .opponent(Side::new().active(WATER_MON).prizes([PLAIN]))
        .build();
    let active = game.active(YOU).card();
    let origin = Origin::Attack(game.active(OPPONENT).card());
    game.state_mut()
        .apply_owners_effect(
            active,
            AppliedKind::Continuous(ContinuousEffect::MaxHp(30)),
            Duration::ThisTurn,
            origin,
        )
        .unwrap();
    game.place_damage_counters(active, 7);
    game.end_turn();
    // 相手の山札は空だが、山札切れより先に、きぜつでサイドをとる。
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
}

#[test]
fn compute_derived_does_not_change_the_state() {
    let catalog = catalog_with(|c| c.add_pokemon(ABILITY_A, negator()));
    let game = duel(catalog, ABILITY_A);
    let before = game.state().clone();
    let _ = derived(&game);
    assert_eq!(game.state(), &before);
}

mod energy_units {
    //! エネルギーの数え方。上級ガイド p.24、30、43。

    use super::*;

    const ALL: Provides = Provides::AllTypes;

    fn units(list: &[(Provides, u8)]) -> EnergyUnits {
        (0..)
            .zip(list)
            .map(|(i, &(provides, count))| EnergyUnit {
                card: CardIdx(i),
                provides,
                count,
            })
            .collect()
    }

    fn of_type(energy_type: EnergyType) -> Provides {
        Provides::Type(energy_type)
    }

    #[test]
    fn all_types_energy_counts_as_every_type() {
        // 上級ガイド p.43：すべてのタイプとして働くエネルギーは、一部のタイプだけを働かせられない。
        // 「炎エネルギーをすべてトラッシュする」では一緒にトラッシュする。
        let energy = units(&[(ALL, 1), (of_type(FIRE), 1), (of_type(WATER), 1)]);
        assert_eq!(energy.count_of(FIRE), 2);
        assert_eq!(energy.count_of(WATER), 2);
        assert_eq!(energy.count_of(EnergyType::Grass), 1);
        let fire: Vec<CardIdx> = energy.cards_of(FIRE).collect();
        assert_eq!(fire, [CardIdx(0), CardIdx(1)]);
    }

    #[test]
    fn all_types_energy_pays_any_one_type() {
        let energy = units(&[(ALL, 1), (of_type(FIRE), 1)]);
        assert!(energy.pays(&Cost::printed(&[WATER, FIRE])));
        assert!(!energy.pays(&Cost::printed(&[WATER, WATER])));
        assert!(!energy.pays(&Cost::printed(&[WATER, FIRE, COLORLESS])));
    }

    #[test]
    fn multi_count_energy_counts_by_units() {
        // 上級ガイド p.24、30：1 枚で 2 個ぶんのエネルギーは 2 個として数える。
        let energy = units(&[(of_type(COLORLESS), 2), (of_type(FIRE), 1)]);
        assert_eq!(energy.total(), 3);
        assert!(energy.pays(&Cost::printed(&[FIRE, COLORLESS, COLORLESS])));
        assert!(!energy.pays(&Cost::printed(&[FIRE, FIRE])));
    }

    /// 個数の多いカードから数える。つけた順にはよらない。
    #[test]
    fn fewest_cards_takes_the_largest_first() {
        let colorless = of_type(COLORLESS);
        let energy = units(&[(colorless, 1), (colorless, 1), (colorless, 3)]);
        for (need, cards) in [(0, 0), (1, 1), (3, 1), (4, 2), (5, 3), (9, 3)] {
            assert_eq!(energy.fewest_cards(need), cards, "{need}");
        }
    }

    /// 「超悪の2つのタイプのエネルギー2個ぶん」は、1 個ごとに超か悪のどちらかとして使う。
    #[test]
    fn two_types_energy_pays_one_type_per_unit() {
        const PSYCHIC: EnergyType = EnergyType::Psychic;
        const DARK: EnergyType = EnergyType::Darkness;
        let both = Provides::TwoTypes(PSYCHIC, DARK);
        let energy = units(&[(both, 2)]);
        assert_eq!((energy.count_of(PSYCHIC), energy.count_of(DARK)), (2, 2));
        assert_eq!((energy.count_of(FIRE), energy.total()), (0, 2));
        for cost in [[PSYCHIC, DARK], [PSYCHIC, PSYCHIC], [DARK, COLORLESS]] {
            assert!(energy.pays(&Cost::printed(&cost)), "{cost:?}");
        }
        assert!(!energy.pays(&Cost::printed(&[PSYCHIC, FIRE])));
        assert!(!energy.pays(&Cost::printed(&[PSYCHIC, DARK, DARK])));
        // 1 個を、超と悪の両方には使えない。すべてのタイプとして働くものも同じ。
        for provides in [both, ALL] {
            let one = units(&[(provides, 1), (of_type(FIRE), 1)]);
            assert!(!one.pays(&Cost::printed(&[PSYCHIC, DARK])), "{provides:?}");
            assert!(one.pays(&Cost::printed(&[PSYCHIC, FIRE])), "{provides:?}");
        }
        // 基本超エネルギーを超に使えば、残りの 2 個で悪を満たせる。
        let more = units(&[(both, 2), (of_type(PSYCHIC), 1)]);
        assert!(more.pays(&Cost::printed(&[DARK, DARK, PSYCHIC])));
        assert!(!more.pays(&Cost::printed(&[DARK, DARK, DARK])));
        assert!(!more.pays(&Cost::printed(&[DARK, DARK, COLORLESS, COLORLESS])));
    }
}

/// 特性を持つポケモンが `filter` を満たすあいだだけ働く、にげるためのエネルギーをなくす特性。
fn free_retreat_while(filter: FieldFilter) -> TestPokemon {
    with_ability([
        this(ContinuousEffect::NoRetreatCost).only_while(PassiveCondition::Holder(filter))
    ])
}

fn own_any() -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any)
}

/// 「このポケモンがバトル場にいるかぎり、相手のバトルポケモンが使うワザのダメージは「-20」される。」
/// ベンチにいるあいだは、ほかのポケモンにもプレイヤーにも働かない。
#[test]
fn a_passive_can_depend_on_where_its_holder_is() {
    let active = PassiveCondition::Holder(FieldFilter::new(Whose::Own, Position::Active));
    let weaken = ContinuousEffect::DamageDealt {
        amount: -20,
        when: DamageCondition::Always,
    };
    let lock = ContinuousEffect::CannotPlay(TrainerKind::Item);
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            with_ability([
                Passive::new(opponents(Position::Active), weaken).only_while(active),
                Passive::new(Recipients::Players(Whose::Opponent), lock).only_while(active),
            ]),
        )
    });
    let game = |you: Side| {
        Scenario::new(Arc::clone(&catalog))
            .you(you)
            .opponent(Side::new().active(WATER_MON))
            .build()
    };
    let on = derived(&game(Side::new().active(ABILITY_A)));
    assert_eq!(on.damage_modifiers().len(), 1);
    assert!(!on.may_play(OPPONENT, TrainerKind::Item));
    let off = derived(&game(Side::new().active(PLAIN).bench(ABILITY_A)));
    assert!(off.damage_modifiers().is_empty());
    assert!(off.may_play(OPPONENT, TrainerKind::Item));
}

/// 「このポケモンにエネルギーがついていないなら」「水エネルギーが 2 個以上ついているなら」。
/// すべてのタイプとして働くエネルギーも数える（上級ガイド p.43）。
#[test]
fn a_passive_can_depend_on_the_energy_attached_to_its_holder() {
    const RAINBOW: CardId = CardId(60);
    let two_water = EnergyFilter::AtLeast {
        energy_type: WATER,
        count: 2,
    };
    let cases: [(EnergyFilter, &[CardId], bool); 7] = [
        (EnergyFilter::NotAttached, &[], true),
        (EnergyFilter::NotAttached, &[FIRE_ENERGY], false),
        (EnergyFilter::Attached, &[], false),
        (EnergyFilter::Attached, &[FIRE_ENERGY], true),
        (two_water, &[WATER_ENERGY], false),
        (two_water, &[WATER_ENERGY, FIRE_ENERGY], false),
        (two_water, &[WATER_ENERGY, RAINBOW], true),
    ];
    for (energy, attached, free) in cases {
        let catalog = catalog_with(|c| {
            c.add_pokemon(ABILITY_A, free_retreat_while(own_any().with_energy(energy)))
                .add_special_energy(RAINBOW, Provides::AllTypes, 1)
        });
        let game = Scenario::new(catalog)
            .you(Side::new().active(pokemon(ABILITY_A).energies(attached.to_vec())))
            .opponent(Side::new().active(PLAIN))
            .build();
        let cost = of(&derived(&game), game.active(YOU).card()).retreat_cost();
        let expected = RetreatCost(if free { 0 } else { 2 });
        assert_eq!(cost, Some(expected), "{energy:?} {attached:?}");
    }
}

/// にげるためにエネルギーをすべてトラッシュすると、「エネルギーがついていないなら」が働いて必要な数が
/// 0 個になる。払った分だけで、そのまま入れ替える。
#[test]
fn retreating_can_turn_on_the_ability_that_removes_the_cost() {
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            free_retreat_while(own_any().with_energy(EnergyFilter::NotAttached)),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(pokemon(ABILITY_A).energies([FIRE_ENERGY, WATER_ENERGY]))
                .bench(PLAIN)
                .prizes([PLAIN]),
        )
        .opponent(Side::new().active(PLAIN).prizes([PLAIN]))
        .build();
    game.apply(Choice::Retreat);
    for energy in game.active(YOU).energies().to_vec() {
        game.choose(energy);
    }
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).card(), benched);
    assert_eq!(game.ids(YOU, Zone::Discard).len(), 2);
}

/// 「水エネルギーがついているなら、最大HPは「＋50」」のポケモンが、水エネルギーをトラッシュしてにげる。
/// 残り HP がなくなれば、入れ替えたあとにきぜつする（上級ガイド p.12）。
#[test]
fn retreating_can_knock_out_by_losing_max_hp() {
    let watery = own_any().with_energy(EnergyFilter::AtLeast {
        energy_type: WATER,
        count: 1,
    });
    let bonus = this(ContinuousEffect::MaxHp(50)).only_while(PassiveCondition::Holder(watery));
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            TestPokemon::basic(FIRE, 60).retreat(1).ability([bonus]),
        )
    });
    let active = pokemon(ABILITY_A).energies([WATER_ENERGY]).counters(6);
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(active).bench(PLAIN).prizes([PLAIN; 2]))
        .opponent(Side::new().active(PLAIN).prizes([PLAIN; 2]))
        .build();
    game.apply(Choice::Retreat);
    let energy = game.active(YOU).energies()[0];
    game.choose(energy);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    assert_eq!(game.active(YOU).card(), benched);
    assert!(game.state().zones(YOU).bench().is_empty());
}

/// 「自分のベンチポケモン（「ルールを持つポケモン」をのぞく）全員は」「おたがいの場の「ルールを
/// 持つポケモン」の」。
#[test]
fn recipients_can_be_limited_by_tag() {
    let rule = CardTag::RuleBox;
    for (tag, on_rule_box) in [
        (TagFilter::With(rule), true),
        (TagFilter::Without(rule), false),
    ] {
        let catalog = catalog_with(|c| {
            c.add_pokemon(
                ABILITY_A,
                with_ability([Passive::new(
                    Recipients::Field(own_any().tagged(tag)),
                    ContinuousEffect::NoRetreatCost,
                )])
                .tags([rule]),
            )
        });
        let game = duel(catalog, ABILITY_A);
        let d = derived(&game);
        let free = |card| of(&d, card).retreat_cost() == Some(RetreatCost(0));
        assert_eq!(free(game.active(YOU).card()), on_rule_box);
        assert_eq!(free(game.bench(YOU, 0).card()), !on_rule_box);
    }
}

/// 「おたがいの場の「Nのポケモン」全員のにげるためのエネルギーは、すべてなくなる。」のように、
/// 持ち主と「未来」で受けるポケモンを限る。
#[test]
fn recipients_can_be_limited_by_owner_and_label() {
    let owned = CardTag::OwnedBy(OwnerId(1));
    for (filter, on_own, on_plain) in [
        (TagFilter::With(owned), true, false),
        (TagFilter::Without(owned), false, true),
        (TagFilter::With(CardTag::OwnedBy(OwnerId(2))), false, false),
        (TagFilter::With(CardTag::Future), true, false),
        (TagFilter::With(CardTag::Ancient), false, false),
    ] {
        let catalog = catalog_with(|c| {
            c.add_pokemon(
                ABILITY_A,
                with_ability([Passive::new(
                    Recipients::Field(own_any().tagged(filter)),
                    ContinuousEffect::NoRetreatCost,
                )])
                .tags([CardTag::Future])
                .owned_by(OwnerId(1)),
            )
        });
        let game = duel(catalog, ABILITY_A);
        let d = derived(&game);
        let free = |card| of(&d, card).retreat_cost() == Some(RetreatCost(0));
        assert_eq!(free(game.active(YOU).card()), on_own, "{filter:?}");
        assert_eq!(free(game.bench(YOU, 0).card()), on_plain, "{filter:?}");
    }
}

/// 「このポケモンが使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。」
/// ベンチのポケモンにかかっている効果は計算する（上級ガイド p.20〜21）。
#[test]
fn attacks_can_ignore_effects_on_the_opponents_active() {
    let tough = this(ContinuousEffect::DamageTaken {
        amount: -10,
        when: DamageCondition::Always,
    });
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            TestPokemon::basic(FIRE, 60)
                .attack(&[], 30)
                .damage([
                    DamageSpec::to_opponent_active(30),
                    DamageSpec::new(Target::Bench(PlayerSpec::Opponent), Expr::Const(30)),
                ])
                .ability([this(ContinuousEffect::IgnoresOpponentsActiveEffects)]),
        )
        .add_pokemon(ABILITY_B, with_ability([tough]))
    });
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A).prizes([PLAIN]))
        .opponent(
            Side::new()
                .active(ABILITY_B)
                .bench(ABILITY_B)
                .deck([PLAIN])
                .prizes([PLAIN]),
        )
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(2));
}

/// 計算しないのは相手のバトルポケモンにかかっている効果だけで、自分のバトルポケモンにかかっている
/// 効果は計算する。
#[test]
fn ignoring_the_opponents_active_keeps_effects_on_the_own_active() {
    let tough = this(ContinuousEffect::DamageTaken {
        amount: -10,
        when: DamageCondition::Always,
    });
    let catalog = catalog_with(|c| {
        c.add_pokemon(
            ABILITY_A,
            TestPokemon::basic(FIRE, 60)
                .attack(&[], 30)
                .damage([DamageSpec::new(Target::This, Expr::Const(30))])
                .ability([this(ContinuousEffect::IgnoresOpponentsActiveEffects), tough]),
        )
    });
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(ABILITY_A).prizes([PLAIN]))
        .opponent(Side::new().active(PLAIN).deck([PLAIN]).prizes([PLAIN]))
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
}

/// 「自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら」。同じ枚数では働かない。
#[test]
fn a_passive_can_depend_on_the_prizes_remaining() {
    let catalog = catalog_with(|c| {
        c.add_tool(
            TOOL,
            [this(ContinuousEffect::AttackCost(-1))
                .only_while(PassiveCondition::MorePrizesRemaining)],
        )
    });
    for (own, theirs, colorless) in [(3, 2, 0), (2, 2, 1), (2, 3, 1)] {
        let game = Scenario::new(Arc::clone(&catalog))
            .you(
                Side::new()
                    .active(pokemon(PLAIN).tools([TOOL]))
                    .prizes(vec![PLAIN; own]),
            )
            .opponent(Side::new().active(PLAIN).prizes(vec![PLAIN; theirs]))
            .build();
        let d = derived(&game);
        let cost = of(&d, game.active(YOU).card()).attack_cost(
            Some(AttackIndex(0)),
            0,
            &[FIRE, COLORLESS],
            CostBasis::Printed,
        );
        assert_eq!(cost.colorless, colorless, "{own} {theirs}");
    }
}

/// 「自分の場の「●●」が2匹以上のときにしか」。自分自身も数え（公式 Q&A のロケット団のミュウツーex）、
/// 相手の場は数えない。
#[test]
fn a_passive_can_depend_on_the_number_of_pokemon_in_play() {
    let owned = CardTag::OwnedBy(OwnerId(0));
    let few = PassiveCondition::FewerThan {
        filter: own_any().tagged(TagFilter::With(owned)),
        count: 2,
    };
    let member = |passives: Vec<Passive>| with_ability(passives).owned_by(OwnerId(0));
    let catalog = catalog_with(|c| {
        let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
        c.add_pokemon(ABILITY_A, member(vec![this(cannot).only_while(few)]))
            .add_pokemon(ABILITY_B, member(Vec::new()))
    });
    for (benched, opponent, can_attack) in [
        (PLAIN, ABILITY_B, false),
        (ABILITY_B, PLAIN, true),
        (ABILITY_A, PLAIN, true),
    ] {
        let game = Scenario::new(Arc::clone(&catalog))
            .you(Side::new().active(ABILITY_A).bench(benched))
            .opponent(Side::new().active(opponent))
            .build();
        let d = derived(&game);
        assert_eq!(
            of(&d, game.active(YOU).card()).may(PokemonAction::Attack, true),
            can_attack,
            "{benched:?} {opponent:?}"
        );
    }
}

/// 「このポケモンに「●●」がついているかぎり」。どうぐの効果がなくなっていても働く（公式 Q&A の
/// テツノワダチ「デュアルコア」とツールジャマー）。
#[test]
fn a_passive_can_depend_on_a_named_tool() {
    const OTHER_TOOL: CardId = CardId(62);
    let catalog = catalog_with(|c| {
        let while_attached =
            this(ContinuousEffect::NoRetreatCost).only_while(PassiveCondition::ToolAttached(TOOL));
        c.add_pokemon(
            ABILITY_A,
            with_ability([while_attached, this(ContinuousEffect::NegateTools)]),
        )
        .add_tool(TOOL, [])
        .add_tool(OTHER_TOOL, [])
    });
    for (tools, free) in [
        (vec![TOOL], true),
        (vec![OTHER_TOOL], false),
        (vec![], false),
    ] {
        let game = Scenario::new(Arc::clone(&catalog))
            .you(Side::new().active(pokemon(ABILITY_A).tools(tools)))
            .opponent(Side::new().active(PLAIN))
            .build();
        let cost = of(&derived(&game), game.active(YOU).card()).retreat_cost();
        assert_eq!(cost == Some(RetreatCost(0)), free);
    }
}

/// 「このポケモンに「ポケモンのどうぐ」がついているなら」。どのどうぐでもよく、どうぐの効果がなくなって
/// いても働く。
#[test]
fn a_passive_can_depend_on_any_tool() {
    let catalog = catalog_with(|c| {
        let while_attached =
            this(ContinuousEffect::NoRetreatCost).only_while(PassiveCondition::AnyToolAttached);
        c.add_pokemon(
            ABILITY_A,
            with_ability([while_attached, this(ContinuousEffect::NegateTools)]),
        )
        .add_tool(TOOL, [])
    });
    for (holder, other, free) in [
        (vec![TOOL], vec![], true),
        (vec![], vec![TOOL], false),
        (vec![], vec![], false),
    ] {
        let game = Scenario::new(Arc::clone(&catalog))
            .you(
                Side::new()
                    .active(pokemon(ABILITY_A).tools(holder))
                    .bench(pokemon(PLAIN).tools(other)),
            )
            .opponent(Side::new().active(PLAIN))
            .build();
        let cost = of(&derived(&game), game.active(YOU).card()).retreat_cost();
        assert_eq!(cost == Some(RetreatCost(0)), free);
    }
}

/// 「「ルールを持つポケモン」（「未来」のポケモンをのぞく）」と「（「●●」をのぞく）」。
#[test]
fn recipients_can_exclude_a_tag_or_a_name() {
    const RULE: CardId = CardId(63);
    const FUTURE_RULE: CardId = CardId(64);
    const SAME_NAME: CardId = CardId(65);
    let rule = CardTag::RuleBox;
    let by_tag = own_any().tagged(TagFilter::WithExcept {
        with: rule,
        except: CardTag::Future,
    });
    for (filter, free) in [
        (by_tag, [false, true, false, true]),
        (own_any().except_named(RULE), [true, false, true, false]),
    ] {
        let catalog = catalog_with(|c| {
            let passive = Passive::new(Recipients::Field(filter), ContinuousEffect::NoRetreatCost);
            c.add_pokemon(ABILITY_A, with_ability([passive]))
                .add_pokemon(RULE, plain().tags([rule]))
                .add_pokemon(FUTURE_RULE, plain().tags([rule, CardTag::Future]))
                .add_pokemon(SAME_NAME, plain().tags([rule]).named_as(RULE))
        });
        let game = Scenario::new(catalog)
            .you(
                Side::new()
                    .active(ABILITY_A)
                    .bench(RULE)
                    .bench(FUTURE_RULE)
                    .bench(SAME_NAME),
            )
            .opponent(Side::new().active(PLAIN))
            .build();
        let d = derived(&game);
        let cards = [
            game.active(YOU).card(),
            game.bench(YOU, 0).card(),
            game.bench(YOU, 1).card(),
            game.bench(YOU, 2).card(),
        ];
        let is_free = cards.map(|card| of(&d, card).retreat_cost() == Some(RetreatCost(0)));
        assert_eq!(is_free, free, "{filter:?}");
    }
}

/// 「このカードをつけている水ポケモンが」。タイプを足す効果で水になったポケモンにも働く。
#[test]
fn the_type_of_the_holder_includes_added_types() {
    let catalog = |types: Option<EnergyType>| {
        catalog_with(|c| {
            c.add_pokemon(
                ABILITY_A,
                with_ability(types.map(|t| this(ContinuousEffect::AddType(t)))),
            )
            .add_tool(
                TOOL,
                [this(ContinuousEffect::NoRetreatCost)
                    .only_while(PassiveCondition::Holder(own_any().of_type(WATER)))],
            )
        })
    };
    for (added, cost) in [(Some(WATER), 0), (None, 2)] {
        let game = Scenario::new(catalog(added))
            .you(Side::new().active(pokemon(ABILITY_A).tools([TOOL])))
            .opponent(Side::new().active(PLAIN))
            .build();
        let retreat = of(&derived(&game), game.active(YOU).card()).retreat_cost();
        assert_eq!(retreat, Some(RetreatCost(cost)));
    }
}

/// 「相手のバトル場の「ポケモンex」へのダメージは「+30」される。」
#[test]
fn damage_to_the_opponents_active_can_depend_on_its_tag() {
    const EX: CardId = CardId(61);
    let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
        amount: 30,
        tag: CardTag::Ex,
    };
    for (target, benched, counters) in [(EX, EX, 4), (PLAIN, EX, 1)] {
        let catalog = catalog_with(|c| {
            c.add_pokemon(
                ABILITY_A,
                TestPokemon::basic(FIRE, 60)
                    .attack(&[], 10)
                    .damage([
                        DamageSpec::to_opponent_active(10),
                        DamageSpec::new(Target::Bench(PlayerSpec::Opponent), Expr::Const(10)),
                    ])
                    .ability([this(more)]),
            )
            .add_pokemon(
                EX,
                TestPokemon::basic(FIRE, 200).tags([CardTag::RuleBox, CardTag::Ex]),
            )
        });
        let mut game = Scenario::new(catalog)
            .you(Side::new().active(ABILITY_A).prizes([PLAIN]))
            .opponent(
                Side::new()
                    .active(target)
                    .bench(benched)
                    .deck([PLAIN])
                    .prizes([PLAIN]),
            )
            .build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(1));
    }
}

/// 「どのタイプのエネルギーでも 1 個ぶん少なくなる」。増えるぶんとは打ち消し合う（公式 Q&A のドラパルトexと
/// 夜の鉱山）。
#[test]
fn a_cost_can_be_less_by_an_energy_of_any_type() {
    let less = |effects: &[ContinuousEffect]| {
        let passives: Vec<Passive> = effects.iter().map(|&effect| this(effect)).collect();
        let pokemon = plain()
            .attack(&[FIRE, WATER, COLORLESS], 30)
            .ability(passives);
        catalog_with(|c| c.add_pokemon(ABILITY_A, pokemon))
    };
    let usable = |catalog: &Arc<dyn CardCatalog>, energies: &[CardId]| {
        let active = pokemon(ABILITY_A).energies(energies.iter().copied());
        let mut game = Scenario::new(Arc::clone(catalog))
            .you(Side::new().active(active))
            .opponent(Side::new().active(WATER_MON))
            .build();
        game.offered_attacks().contains(&1)
    };
    let (fire, water) = (FIRE_ENERGY, WATER_ENERGY);
    let once = less(&[ContinuousEffect::AttackCostLess(1)]);
    assert!(usable(&once, &[fire, water]));
    assert!(usable(&once, &[fire, fire]));
    assert!(usable(&once, &[water, water]));
    assert!(!usable(&once, &[fire]));
    let twice = less(&[ContinuousEffect::AttackCostLess(1); 2]);
    assert!(usable(&twice, &[water]));
    let more = [
        ContinuousEffect::AttackCostLess(1),
        ContinuousEffect::AttackCost(1),
    ];
    let even = less(&more);
    assert!(!usable(&even, &[fire, water]));
    assert!(usable(&even, &[fire, fire, fire]));
    let game = duel(once, ABILITY_A);
    let view = game.state().observe(YOU);
    let stats = view.player(YOU).active().unwrap().stats().unwrap();
    assert_eq!(stats.attack_costs(), [1, 2]);
}

/// おいしげる：1 枚が 2 個ぶんになり、重ならない。数える効果にも、選ぶ個数にも働く（公式 Q&A のアローラ
/// ナッシー「スケールアップ」）。
#[test]
fn basic_energy_can_count_as_two() {
    let double = Passive::new(
        own(Position::Any),
        ContinuousEffect::BasicEnergyUnits {
            energy_type: FIRE,
            units: 2,
        },
    );
    let grows = this(ContinuousEffect::MaxHp(20)).per(PassiveCount::EnergiesOnThis(FIRE));
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([double]))
            .add_pokemon(ABILITY_B, with_ability([grows]))
    });
    let active = pokemon(ABILITY_B).energies([FIRE_ENERGY, WATER_ENERGY]);
    for (doublers, fire) in [(0, 1), (1, 2), (2, 2)] {
        let you = (0..doublers).fold(Side::new().active(active.clone()), |side, _| {
            side.bench(ABILITY_A)
        });
        let mut game = Scenario::new(Arc::clone(&catalog))
            .you(you)
            .opponent(Side::new().active(pokemon(WATER_MON).energies([FIRE_ENERGY])))
            .build();
        let d = derived(&game);
        let mine = of(&d, game.active(YOU).card());
        assert_eq!(mine.energy().count_of(FIRE), fire);
        assert_eq!(mine.energy().total(), fire + 1);
        let hp = 60 + 20 * u16::try_from(fire).unwrap();
        assert_eq!(mine.max_hp(), Some(Hp(hp)));
        let theirs = of(&d, game.active(OPPONENT).card());
        assert_eq!(theirs.energy().total(), 1);
        // にげるためのエネルギー 2 個は、2 個ぶんの 1 枚で払える。
        if doublers > 0 {
            game.apply(Choice::Retreat);
            let fire = game.active(YOU).energies()[0];
            game.choose(fire);
            game.done();
            assert!(matches!(
                game.waiting(),
                (YOU, DecisionKind::NewActive { .. }) | (YOU, DecisionKind::MainAction)
            ));
        }
    }
}

/// 特殊エネルギーの効果をなくす特性は、特性をなくす効果を先に受ける。特性の効果を受けなくする特殊エネルギーは、
/// 相手の特性から守るが、自分の特性でなくなれば守らない（公式 Q&A の「フュージョンエネルギー」と
/// プテラVSTAR、ヨノワール）。
#[test]
fn abilities_that_negate_special_energies_and_abilities_that_negate_abilities() {
    const GUARD: CardId = CardId(60);
    let negates_energy = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        ContinuousEffect::NegateSpecialEnergy(1),
    );
    let negates_abilities =
        Passive::new(opponents(Position::Any), ContinuousEffect::NegateAbilities);
    let mut guard = crate::catalog::SpecialEnergyDef::new(Provides::AllTypes, 1);
    guard.passives = vec![this(ContinuousEffect::NoOpponentsAbilityEffects)];
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([this(ContinuousEffect::MaxHp(50))]))
            .add_pokemon(ABILITY_B, with_ability([negates_energy]))
            .add_pokemon(ABILITY_C, with_ability([negates_abilities]))
            .add_special_energy_def(GUARD, guard)
    });
    // 自分のベンチ、相手のバトルポケモン、自分の特性が働くか、特殊エネルギーの効果がなくなるか。
    let cases = [
        (PLAIN, PLAIN, true, false),
        // 相手の特性は、どちらも届かない。
        (PLAIN, ABILITY_B, true, false),
        (PLAIN, ABILITY_C, true, false),
        // 自分の特性は届く。
        (ABILITY_B, PLAIN, true, true),
        // 自分の特性が先になくなるので、特殊エネルギーの効果は残る。
        (ABILITY_B, ABILITY_C, true, false),
    ];
    for (bench, theirs, active, negated) in cases {
        let game = Scenario::new(Arc::clone(&catalog))
            .you(
                Side::new()
                    .active(pokemon(ABILITY_A).energies([GUARD]))
                    .bench(bench),
            )
            .opponent(Side::new().active(theirs))
            .build();
        let d = derived(&game);
        let own = of(&d, game.active(YOU).card());
        assert_eq!(own.abilities_active(), active, "{bench:?} {theirs:?}");
        assert_eq!(
            own.special_energy_negated(),
            negated,
            "{bench:?} {theirs:?}"
        );
    }
}

/// 守っていた特殊エネルギーの効果がなくなると、ほかの相手の特性が届くようになる。
#[test]
fn losing_the_guard_lets_the_other_abilities_reach() {
    const GUARD: CardId = CardId(60);
    let basic = FieldFilter::new(Whose::Opponent, Position::Active);
    let negates_active = Passive::new(Recipients::Field(basic), ContinuousEffect::NegateAbilities);
    let negates_energy = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        ContinuousEffect::NegateSpecialEnergy(1),
    );
    let mut guard = crate::catalog::SpecialEnergyDef::new(Provides::AllTypes, 1);
    guard.passives = vec![this(ContinuousEffect::NoOpponentsAbilityEffects)];
    let catalog = catalog_with(|c| {
        c.add_pokemon(ABILITY_A, with_ability([this(ContinuousEffect::MaxHp(50))]))
            .add_pokemon(ABILITY_B, with_ability([negates_energy]))
            .add_pokemon(ABILITY_C, with_ability([negates_active]))
            .add_special_energy_def(GUARD, guard)
    });
    let game = Scenario::new(catalog)
        .you(
            Side::new()
                .active(pokemon(ABILITY_A).energies([GUARD]))
                .bench(ABILITY_B),
        )
        .opponent(Side::new().active(ABILITY_C))
        .build();
    let d = derived(&game);
    let own = of(&d, game.active(YOU).card());
    assert!(own.special_energy_negated());
    assert!(!own.abilities_active());
    assert_eq!(own.max_hp(), Some(Hp(60)));
}
