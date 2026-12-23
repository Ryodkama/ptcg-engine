//! テラスタルのポケモンの「このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。」の
//! テスト（ダメージ計算の手順 6、上級ガイド p.6）。

use super::*;
use crate::applied::{AppliedKind, Duration, Origin};
use crate::catalog::{ContinuousEffect, PokemonTag};
use crate::damage::DamageSpec;
use crate::effect::{Effect, Expr, PlayerSpec, Target};

/// ワザを使う炎のポケモン。ワザはテストごとに決める。
const USER: CardId = CardId(1);
/// テラスタルのポケモン ex。無色、HP 200。
const TERASTAL: CardId = CardId(2);
/// タグの無いポケモン。無色、HP 200。
const PLAIN_MON: CardId = CardId(3);
const FILL: CardId = CardId(4);

/// ワザを使うポケモンが `user` で、自分のベンチが `own_bench`、相手の場が `opponent` の場面。
fn game_with(user: TestPokemon, own_bench: &[CardId], opponent: Side) -> Game {
    let terastal = TestPokemon::basic(COLORLESS, 200).tags([
        PokemonTag::Ex,
        PokemonTag::Terastal,
        PokemonTag::RuleBox,
    ]);
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TERASTAL, terastal)
        .add_pokemon(PLAIN_MON, TestPokemon::basic(COLORLESS, 200))
        .add_pokemon(FILL, TestPokemon::basic(COLORLESS, 50).stage(Stage::Stage1))
        .build();
    let mut you = Side::new().active(USER).deck([FILL; 3]).prizes([FILL]);
    for &bench in own_bench {
        you = you.bench(bench);
    }
    Scenario::new(cards)
        .you(you)
        .opponent(opponent.deck([FILL; 3]).prizes([FILL]))
        .build()
}

/// 相手のバトルポケモンとベンチポケモン全員に `damage` を与えるワザを持つポケモン。
fn hitting_all(damage: u16) -> TestPokemon {
    TestPokemon::basic(FIRE, 100).attack(&[], damage).damage([
        DamageSpec::to_opponent_active(damage),
        DamageSpec::new(Target::Bench(PlayerSpec::Opponent), Expr::Const(damage)),
    ])
}

fn attack_and_pass(game: &mut Game) {
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[test]
fn a_benched_terastal_pokemon_takes_no_attack_damage() {
    // ベンチのテラスタルは受けず、ほかのベンチポケモンとバトル場のテラスタルは受ける。
    let opponent = Side::new()
        .active(TERASTAL)
        .bench(TERASTAL)
        .bench(PLAIN_MON);
    let mut game = game_with(hitting_all(30), &[], opponent);
    attack_and_pass(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
    assert_eq!(game.bench(OPPONENT, 1).damage_counters(), DamageCounters(3));
}

#[test]
fn damage_counters_are_still_placed_on_a_benched_terastal_pokemon() {
    // 効果文はワザのダメージだけを防ぐので、ダメカンをのせる効果（ドラパルトex「ファントムダイブ」の
    // ような）は防がない。
    let user = TestPokemon::basic(FIRE, 100)
        .attack_without_damage(&[])
        .effect(Effect::PlaceDamageCounters {
            target: Target::Bench(PlayerSpec::Opponent),
            count: Expr::Const(6),
        });
    let mut game = game_with(user, &[], Side::new().active(PLAIN_MON).bench(TERASTAL));
    attack_and_pass(&mut game);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(6));
}

#[test]
fn a_benched_terastal_pokemon_takes_no_damage_from_its_own_side() {
    // 効果文に「相手の」が無いので、自分のワザのダメージも受けない（C++ 版と同じ）。
    let user = TestPokemon::basic(FIRE, 100).attack(&[], 30).damage([
        DamageSpec::to_opponent_active(30),
        DamageSpec::new(Target::Bench(PlayerSpec::You), Expr::Const(20)),
    ]);
    let mut game = game_with(user, &[TERASTAL, PLAIN_MON], Side::new().active(PLAIN_MON));
    attack_and_pass(&mut game);
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(0));
    assert_eq!(game.bench(YOU, 1).damage_counters(), DamageCounters(2));
}

#[test]
fn the_protection_is_not_an_ability() {
    // 特性ではないので、特性がなくなっても働く。
    let mut game = game_with(
        hitting_all(30),
        &[],
        Side::new().active(PLAIN_MON).bench(TERASTAL),
    );
    let benched = game.bench(OPPONENT, 0).card();
    let source = game.active(YOU).card();
    game.state_mut()
        .apply_owners_effect(
            benched,
            AppliedKind::Continuous(ContinuousEffect::NegateAbilities),
            Duration::WhileInPlay,
            Origin::Attack(source),
        )
        .unwrap();
    attack_and_pass(&mut game);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(0));
}

#[test]
fn an_attack_ignoring_effects_on_the_target_hits_a_benched_terastal_pokemon() {
    // 「ダメージを受けるポケモンにかかっている効果を計算しない」ワザは、手順 6 も行わない
    // （上級ガイド p.20〜21）。ガイドはテラスタルに触れていないので、C++ 版に合わせて受ける。
    let user = TestPokemon::basic(FIRE, 100).attack(&[], 30).damage([
        DamageSpec::to_opponent_active(30),
        DamageSpec::new(Target::Bench(PlayerSpec::Opponent), Expr::Const(30)).ignoring_effects(),
    ]);
    let mut game = game_with(user, &[], Side::new().active(PLAIN_MON).bench(TERASTAL));
    attack_and_pass(&mut game);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(3));
}
