//! 特殊状態の重なり、番の中の制限、回復、こんらんのコインのテスト。カードは架空のもの。
//! 根拠は公式の遊びかたのページ「特殊状態」と、上級ガイドのページ。

use std::sync::Arc;

use super::*;
use crate::applied::{AppliedKind, Duration, Origin};
use crate::catalog::{
    CardCatalog, ConditionImmunity, ContinuousEffect, DamageCondition, EnergyFilter, EnergyType,
    FieldFilter, Passive, Position, Recipients, Stage, Whose,
};
use crate::damage::DamageCounters;
use crate::decision::{Choice, DecisionKind};
use crate::effect::{Effect, PlayerSpec, Target};
use crate::event::Event;
use crate::ids::CardId;
use crate::rng::CoinFace::{Heads, Tails};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};

use SpecialCondition::{Asleep, Burned, Confused, Paralyzed, Poisoned};

/// HP 100 のたねポケモン。ワザは【無】なしで 30 ダメージ。にげるためのエネルギーは 0 個。
const MON: CardId = CardId(1);
/// [`MON`] から進化する 1 進化ポケモン。
const EVOLVED: CardId = CardId(2);
/// 山札とサイドを埋めるポケモン。
const FILL: CardId = CardId(3);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || {
        TestPokemon::basic(EnergyType::Colorless, 100)
            .attack(&[], 30)
            .retreat(0)
    };
    TestCatalog::new()
        .add_pokemon(MON, basic())
        .add_pokemon(EVOLVED, basic().evolves_from(Stage::Stage1, MON))
        .add_pokemon(FILL, basic().stage(Stage::Stage1))
        .build()
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    let side = |side: Side| side.deck([FILL; 3]).prizes([FILL; 2]);
    Scenario::new(cards())
        .you(side(you))
        .opponent(side(opponent))
}

fn game() -> Game {
    scenario(
        Side::new().active(MON).bench(MON),
        Side::new().active(MON).bench(MON),
    )
    .build()
}

fn conditions(game: &Game, player: crate::ids::PlayerId) -> Vec<SpecialCondition> {
    game.active(player).conditions().iter().collect()
}

/// [`YOU`] のバトルポケモンのワザの効果として、`target` を `condition` にする。
fn inflict(game: &mut Game, target: Target, condition: SpecialCondition) {
    game.resolve(Effect::apply_condition(target, condition));
    game.decision();
}

fn opponent_active() -> Target {
    Target::Active(PlayerSpec::Opponent)
}

fn can_retreat(game: &mut Game) -> bool {
    game.decision().offers(Choice::Retreat)
}

/// どく・やけどはほかの特殊状態と重なり、ねむり・マヒ・こんらんは新しく受けたほうになる。
#[test]
fn poison_and_burn_stack_and_the_others_replace_each_other() {
    let mut game = game();
    for condition in [Poisoned, Burned, Asleep] {
        inflict(&mut game, opponent_active(), condition);
    }
    assert_eq!(conditions(&game, OPPONENT), [Poisoned, Burned, Asleep]);
    inflict(&mut game, opponent_active(), Paralyzed);
    assert_eq!(conditions(&game, OPPONENT), [Poisoned, Burned, Paralyzed]);
    inflict(&mut game, opponent_active(), Confused);
    assert_eq!(conditions(&game, OPPONENT), [Poisoned, Burned, Confused]);
    inflict(&mut game, opponent_active(), Asleep);
    assert_eq!(conditions(&game, OPPONENT), [Poisoned, Burned, Asleep]);
}

/// 特殊状態になるのはバトルポケモンだけ。
#[test]
fn benched_pokemon_do_not_get_special_conditions() {
    let mut game = game();
    inflict(&mut game, Target::Bench(PlayerSpec::Opponent), Poisoned);
    assert!(game.bench(OPPONENT, 0).conditions().is_empty());
    assert!(game.active(OPPONENT).conditions().is_empty());
}

/// 上級ガイド p.34〜35：ワザの効果を受けないポケモンは、ワザで特殊状態にならない。
#[test]
fn pokemon_protected_from_attack_effects_do_not_get_conditions() {
    let mut game = game();
    let target = game.active(OPPONENT).card();
    let source = game.active(YOU).card();
    game.state_mut()
        .apply_owners_effect(
            target,
            AppliedKind::Continuous(ContinuousEffect::NoAttackEffects(DamageCondition::Always)),
            Duration::WhileInPlay,
            Origin::Attack(source),
        )
        .unwrap();
    inflict(&mut game, opponent_active(), Paralyzed);
    assert!(game.active(OPPONENT).conditions().is_empty());
}

/// 「特殊状態にならない」「マヒにならない」効果を受けているポケモンは、その特殊状態にならない。
/// すでになっている特殊状態は回復しない（ガイドに記述なし。C++ 版も特殊状態にするときにだけ判定する）。
#[test]
fn pokemon_immune_to_conditions_do_not_get_them() {
    let immune = |game: &mut Game, immunity| {
        let target = game.active(OPPONENT).card();
        game.state_mut()
            .apply_owners_effect(
                target,
                AppliedKind::Continuous(ContinuousEffect::NoCondition(immunity)),
                Duration::WhileInPlay,
                Origin::Ability(target),
            )
            .unwrap();
    };
    let mut game = game();
    inflict(&mut game, opponent_active(), Poisoned);
    immune(&mut game, ConditionImmunity::Only(Paralyzed));
    inflict(&mut game, opponent_active(), Paralyzed);
    inflict(&mut game, opponent_active(), Burned);
    assert_eq!(conditions(&game, OPPONENT), [Poisoned, Burned]);
    immune(&mut game, ConditionImmunity::All);
    inflict(&mut game, opponent_active(), Asleep);
    assert_eq!(conditions(&game, OPPONENT), [Poisoned, Burned]);
}

/// 上級ガイド p.4、7〜8：ねむり・マヒのポケモンは、ワザを宣言できず、にげられない。
#[test]
fn asleep_or_paralyzed_pokemon_cannot_attack_or_retreat() {
    for condition in [Asleep, Paralyzed] {
        let mut game = scenario(
            Side::new()
                .active(pokemon(MON).condition(condition))
                .bench(MON),
            Side::new().active(MON),
        )
        .build();
        assert!(game.offered_attacks().is_empty(), "{condition:?}");
        assert!(!can_retreat(&mut game), "{condition:?}");
    }
}

/// どく・やけど・こんらんは、ワザもにげるも禁じない。
#[test]
fn other_conditions_do_not_restrict_attacks_or_retreat() {
    for condition in [Poisoned, Burned, Confused] {
        let mut game = scenario(
            Side::new()
                .active(pokemon(MON).condition(condition))
                .bench(MON),
            Side::new().active(MON),
        )
        .build();
        assert_eq!(game.offered_attacks(), [0], "{condition:?}");
        assert!(can_retreat(&mut game), "{condition:?}");
    }
}

/// 「できる」効果は、特殊状態によるルールの制限を越える。「できない」効果には負ける（上級ガイド p.17）。
#[test]
fn an_effect_that_allows_attacking_overrides_sleep() {
    let mut game = scenario(
        Side::new().active(pokemon(MON).condition(Asleep)),
        Side::new().active(MON),
    )
    .build();
    let active = game.active(YOU).card();
    let source = game.active(OPPONENT).card();
    game.state_mut()
        .apply_owners_effect(
            active,
            AppliedKind::Continuous(ContinuousEffect::Can(crate::catalog::PokemonAction::Attack)),
            Duration::WhileInPlay,
            Origin::Attack(source),
        )
        .unwrap();
    assert_eq!(game.offered_attacks(), [0]);
}

/// にげてベンチにもどると、特殊状態はすべて回復する。
#[test]
fn retreating_recovers_from_all_conditions() {
    let mut game = scenario(
        Side::new()
            .active(pokemon(MON).condition(Poisoned).condition(Confused))
            .bench(MON),
        Side::new().active(MON),
    )
    .build();
    let benched = game.active(YOU).card();
    let promoted = game.bench(YOU, 0).card();
    game.state_mut().take_events();
    game.apply(Choice::Retreat);
    game.choose(promoted);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.bench(YOU, 0).card(), benched);
    assert!(game.bench(YOU, 0).conditions().is_empty());
    let recovered: Vec<SpecialCondition> = game
        .state_mut()
        .take_events()
        .events()
        .filter_map(|event| {
            if let Event::ConditionRecovered { condition, .. } = event {
                Some(condition)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(recovered, [Poisoned, Confused]);
}

/// 進化すると、特殊状態はすべて回復する。
#[test]
fn evolving_recovers_from_all_conditions() {
    let mut game = scenario(
        Side::new()
            .active(pokemon(MON).condition(Burned).condition(Paralyzed))
            .hand([EVOLVED]),
        Side::new().active(MON),
    )
    .turn(3)
    .build();
    let card = game.in_hand(YOU, EVOLVED);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    assert_eq!(game.id_of(game.active(YOU).card()), EVOLVED);
    assert!(game.active(YOU).conditions().is_empty());
    assert_eq!(game.offered_attacks(), [0]);
}

/// 上級ガイド p.5：こんらんでウラなら、ワザを使おうとしたポケモンにダメカンを 3 個のせ、
/// ワザは失敗して番が終わる。
#[test]
fn confusion_tails_puts_three_counters_and_ends_the_turn() {
    let mut game = scenario(
        Side::new().active(pokemon(MON).condition(Confused)),
        Side::new().active(MON),
    )
    .coins([Tails])
    .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).damage_counters(), DamageCounters(3));
    assert_eq!(game.active(OPPONENT).damage_counters(), DamageCounters(0));
    assert_eq!(game.coins_left(), 0);
    // ワザを使ったことにならない。
    assert_eq!(game.state().history().last_attack(YOU), None);
}

/// 「このこんらんでのせるダメカンの数は{n}個になる」。受け直したら、あとのほうの数になる。
#[test]
fn an_effect_can_set_the_counters_of_confusion() {
    let confuse = |counters| Effect::ApplyCondition {
        target: Target::Active(PlayerSpec::Opponent),
        condition: Confused,
        counters,
    };
    for (second, expected) in [
        (None, 8),
        (Some(confuse(None)), 3),
        (Some(confuse(Some(5))), 5),
    ] {
        let mut game = game();
        game.resolve(confuse(Some(8)));
        game.decision();
        if let Some(second) = second {
            game.resolve(second);
            game.decision();
        }
        assert!(game.active(OPPONENT).conditions().has(Confused));
        let json = serde_json::to_value(game.state()).unwrap();
        assert_eq!(&GameState::restore(json, cards()).unwrap(), game.state());
        game.end_turn();
        game.state_mut().rng_mut().force_coins([Tails]);
        game.use_attack(0);
        game.step();
        assert_eq!(
            game.active(OPPONENT).damage_counters(),
            DamageCounters(expected)
        );
    }
}

/// こんらんでオモテなら、ワザをそのまま使う。
#[test]
fn confusion_heads_attacks_as_usual() {
    let mut game = scenario(
        Side::new().active(pokemon(MON).condition(Confused)),
        Side::new().active(MON),
    )
    .coins([Heads])
    .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).damage_counters(), DamageCounters(0));
    assert_eq!(game.active(OPPONENT).damage_counters(), DamageCounters(3));
    assert!(game.active(YOU).conditions().has(Confused));
    assert!(game.state().history().last_attack(YOU).is_some());
}

/// ベンチのポケモンの特殊状態は、不変条件の違反にする（保存データを書き換えたときなど）。
#[test]
fn conditions_on_the_bench_violate_the_invariants() {
    let mut game = game();
    let benched = game.bench(OPPONENT, 0).card();
    let turn = game.state().turn().unwrap().number_nonzero();
    game.state_mut()
        .zones_mut(OPPONENT)
        .pokemon_mut(benched)
        .unwrap()
        .conditions_mut()
        .inflict(Poisoned, None, turn);
    let violations = game.state().check_invariants().unwrap_err();
    assert!(
        violations
            .contains(&crate::state::InvariantViolation::ConditionOnBench { pokemon: benched })
    );
}

/// 効果でバトル場からベンチへ直接動かしても、特殊状態は回復する。
#[test]
fn moving_the_active_to_the_bench_recovers_from_all_conditions() {
    use crate::zones::{Location, Zone};
    let mut game = scenario(
        Side::new().active(pokemon(MON).condition(Asleep)),
        Side::new().active(MON),
    )
    .build();
    let active = game.active(YOU).card();
    game.state_mut()
        .move_card(
            active,
            Location::new(YOU, Zone::Active),
            Location::new(YOU, Zone::Bench),
        )
        .unwrap();
    assert!(game.bench(YOU, 0).conditions().is_empty());
}

/// マヒを受けた番が今の番より後なら、不変条件の違反にする。
#[test]
fn paralysis_from_a_later_turn_violates_the_invariants() {
    let mut game = game();
    let active = game.active(OPPONENT).card();
    let later = game
        .state()
        .turn()
        .unwrap()
        .number_nonzero()
        .saturating_add(1);
    game.state_mut()
        .zones_mut(OPPONENT)
        .pokemon_mut(active)
        .unwrap()
        .conditions_mut()
        .inflict(Paralyzed, None, later);
    let violations = game.state().check_invariants().unwrap_err();
    assert!(
        violations.contains(&crate::state::InvariantViolation::ConditionLater { pokemon: active })
    );
}

/// 「エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する」。
/// 場に出したときと、あとからエネルギーをつけたときに回復する。
#[test]
fn conditions_are_recovered_while_an_effect_says_so() {
    const FESTIVAL: CardId = CardId(10);
    const ENERGY: CardId = CardId(11);
    let field = FieldFilter::new(Whose::Both, Position::Any);
    let recipients = Recipients::Field(field.with_energy(EnergyFilter::Attached));
    let effects = [
        ContinuousEffect::NoCondition(ConditionImmunity::All),
        ContinuousEffect::RecoversFrom(ConditionImmunity::All),
    ];
    let catalog = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Colorless, 100))
        .add_stadium(
            FESTIVAL,
            effects.map(|effect| Passive::new(recipients, effect)),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .build();
    let ill = || pokemon(MON).condition(Poisoned).condition(Confused);
    let side = |side: Side| side.deck([MON; 3]).prizes([MON; 2]);
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(side(Side::new().active(ill()).hand([FESTIVAL, ENERGY])))
        .opponent(side(Side::new().active(ill().energies([ENERGY]))))
        .build();
    game.play(FESTIVAL);
    game.decision();
    assert!(conditions(&game, OPPONENT).is_empty());
    assert_eq!(conditions(&game, YOU).len(), 2);
    let attach = Choice::Attach {
        energy: game.in_hand(YOU, ENERGY),
        to: game.active(YOU).card(),
    };
    game.apply(attach);
    game.decision();
    assert!(conditions(&game, YOU).is_empty());
    let recovered = game
        .state_mut()
        .take_events()
        .events()
        .filter(|event| matches!(event, Event::ConditionRecovered { .. }))
        .count();
    assert_eq!(recovered, 4);
}

/// ねむりで投げるコインの数は、保存しても残る。決めていないねむりの形は、前の版と同じ。
#[test]
fn sleep_coins_survive_saving() {
    let turn = NonZeroU32::MIN;
    for (coins, json) in [
        (None, r#""Asleep""#),
        (Some(2), r#"{"AsleepWith":{"coins":2}}"#),
    ] {
        let asleep = SpecialConditions::default().with(Asleep, coins, turn);
        let saved = serde_json::to_string(&asleep).unwrap();
        assert!(saved.contains(json), "{saved}");
        assert_eq!(
            serde_json::from_str::<SpecialConditions>(&saved).unwrap(),
            asleep
        );
        assert_eq!(asleep.sleep_coins(), coins);
        assert!(asleep.has(Asleep));
    }
}
