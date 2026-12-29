//! ベンチから使えるワザのテスト。根拠は公式 Q&A のフーディンex「ディメンションハンド」。

use super::*;
use crate::catalog::{
    AttackLender, ContinuousEffect, FieldFilter, Passive, PokemonAction, Position, Recipients,
    TriggerWhen, Whose,
};
use crate::condition::SpecialCondition;
use crate::effect::{Expr, Target};
use crate::testing::PokemonSpec;

/// 1 つ目のワザは、ベンチからも使える【炎】60 ダメージ。2 つ目は、バトル場からだけ使える 10 ダメージ。
const SNIPER: CardId = CardId(1);
/// HP 200 で、炎が弱点。
const TARGET: CardId = CardId(2);
/// HP 200。相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを 2 個のせる。
const THORNY: CardId = CardId(3);
/// HP 100。ワザは無い。
const ACTIVE: CardId = CardId(4);
/// [`SNIPER`] から進化し、進化前のワザも使える。
const EVOLVED: CardId = CardId(5);
/// 相手のポケモンは、ワザが使えない。
const SEALER: CardId = CardId(6);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(COLORLESS, hp);
    let theirs = FieldFilter::new(Whose::Opponent, Position::Any);
    let seal = ContinuousEffect::Cannot(PokemonAction::Attack);
    let hurt = Effect::PlaceDamageCounters {
        target: Target::AttackUser,
        count: Expr::Const(2),
    };
    let below = ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom);
    TestCatalog::new()
        .add_pokemon(
            SNIPER,
            TestPokemon::basic(FIRE, 100)
                .attack(&[FIRE], 60)
                .usable_from_bench()
                .attack(&[], 10),
        )
        .add_pokemon(TARGET, basic(200).weak_to(FIRE, 2))
        .add_pokemon(
            THORNY,
            basic(200).trigger(TriggerWhen::DamagedByOpponent, hurt),
        )
        .add_pokemon(ACTIVE, basic(100))
        .add_pokemon(
            EVOLVED,
            TestPokemon::basic(FIRE, 120)
                .evolves_from(Stage::Stage1, SNIPER)
                .ability([Passive::new(Recipients::This, below)]),
        )
        .add_pokemon(
            SEALER,
            basic(200).ability([Passive::new(Recipients::Field(theirs), seal)]),
        )
        .add_energy(FIRE_ENERGY, FIRE)
        .build()
}

fn game(active: impl Into<PokemonSpec>, bench: PokemonSpec, target: CardId) -> Game {
    let fill = |side: Side| side.prizes([ACTIVE; 3]).deck([ACTIVE; 3]);
    let you = Side::new().active(active).bench(bench).hand([EVOLVED]);
    Scenario::new(cards())
        .turn(3)
        .you(fill(you))
        .opponent(fill(Side::new().active(target).bench(ACTIVE)))
        .build()
}

fn armed(id: CardId) -> PokemonSpec {
    pokemon(id).energies([FIRE_ENERGY])
}

/// ベンチの最初のポケモンが使えるワザ。
fn from_bench(game: &mut Game) -> Vec<Choice> {
    let choices = game.decision().choices().to_vec();
    let user = game.bench(YOU, 0).card();
    choices
        .into_iter()
        .filter(|choice| matches!(choice, Choice::BenchAttack { pokemon, .. } if *pokemon == user))
        .collect()
}

/// 弱点を計算し、番が終わる。使ったポケモンはベンチのまま。バトルポケモンのねむりは関わらない。
#[test]
fn a_benched_pokemon_attacks_the_opponents_active_pokemon() {
    let sleeper = pokemon(ACTIVE).condition(SpecialCondition::Asleep);
    let mut game = game(sleeper, armed(SNIPER), TARGET);
    let user = game.bench(YOU, 0).card();
    let choice = Choice::BenchAttack {
        pokemon: user,
        of: None,
        attack: AttackIndex(0),
    };
    assert_eq!(from_bench(&mut game), [choice]);
    game.apply(choice);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT).0, 12);
    assert_eq!(game.bench(YOU, 0).card(), user);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

/// エネルギーが足りないとき、バトル場にいるとき、「ワザが使えない」効果を受けているときは選べない。
#[test]
fn the_bench_attack_follows_the_usual_conditions() {
    let mut poor = game(ACTIVE, pokemon(SNIPER), TARGET);
    assert!(from_bench(&mut poor).is_empty());
    let mut sealed = game(ACTIVE, armed(SNIPER), SEALER);
    assert!(from_bench(&mut sealed).is_empty());
    let mut front = game(armed(SNIPER), pokemon(ACTIVE), TARGET);
    assert!(from_bench(&mut front).is_empty());
    assert_eq!(front.offered_attacks(), [0, 1]);
}

/// 「ワザを使ったポケモンに」の効果は、ベンチのそのポケモンに働く。
#[test]
fn the_effect_on_the_attacker_hits_the_benched_user() {
    let mut game = game(ACTIVE, armed(SNIPER), THORNY);
    let choice = from_bench(&mut game)[0];
    game.apply(choice);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 6);
    assert_eq!(game.bench(YOU, 0).damage_counters().0, 2);
    assert_eq!(game.damage_counters(YOU).0, 0);
}

/// 効果で使えるほかのカードのワザも、ベンチから使える（公式 Q&A のミュウex「きおくのらせん」）。
#[test]
fn a_borrowed_attack_is_used_from_the_bench() {
    let mut game = game(ACTIVE, armed(SNIPER), TARGET);
    let card = game.in_hand(YOU, EVOLVED);
    let target = game.bench(YOU, 0).card();
    game.apply(Choice::Evolve { card, target });
    let choices = from_bench(&mut game);
    assert!(
        matches!(choices[..], [Choice::BenchAttack { of: Some(_), .. }]),
        "{choices:?}"
    );
    game.apply(choices[0]);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT).0, 12);
}
