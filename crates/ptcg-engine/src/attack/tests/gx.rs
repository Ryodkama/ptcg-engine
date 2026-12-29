//! GX ワザのテスト。根拠は、カードに書かれている「対戦中、自分は GX ワザを1回しか使えない」と公式 Q&A。

use super::*;
use crate::condition::SpecialCondition;
use crate::effect::{AttackSource, Effect, PlayerSpec, PokemonFilter, PokemonGroup, Var};
use crate::rng::CoinFace::{Heads, Tails};
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};

/// ワザは、0：GX ワザ 50 ダメージ、1：VSTAR パワー 30 ダメージ、2：10 ダメージ。
const GX: CardId = CardId(1);
/// 相手のバトルポケモンのワザを使う。
const COPIER: CardId = CardId(2);
const BENCH: CardId = CardId(3);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(FIRE, 300);
    let copy = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: Var(0),
        },
        Effect::UseAttack(Var(0)),
    ]);
    let gx = basic().attack(&[], 50).gx_attack();
    let gx = gx.attack(&[], 30).vstar_power().attack(&[], 10);
    TestCatalog::new()
        .add_pokemon(GX, gx)
        .add_pokemon(COPIER, basic().attack_without_damage(&[]).effect(copy))
        .add_pokemon(BENCH, basic())
        .build()
}

fn scenario(you: CardId) -> Scenario {
    let side = |active| {
        let side = Side::new().active(active).bench(BENCH);
        side.prizes([BENCH; 3]).deck([BENCH; 6])
    };
    Scenario::new(cards())
        .turn(3)
        .you(side(you))
        .opponent(side(GX))
}

fn used(game: &Game) -> [bool; 2] {
    let seen = game.state().observe(YOU);
    [YOU, OPPONENT].map(|player| seen.player(player).gx_attack_used())
}

/// VSTAR パワーとは別に数え、相手の GX ワザは残る。
#[test]
fn a_gx_attack_is_used_once_per_game() {
    let mut game = scenario(GX).build();
    let before = serde_json::to_value(game.state()).unwrap();
    // 使っていないうちは、この記録が無かった版と同じ保存データになる
    assert!(!before.to_string().contains("gx_attack"));
    assert_eq!(game.offered_attacks(), [0, 1, 2]);
    game.use_attack(0);
    assert_eq!(game.offered_attacks(), [0, 1, 2]);
    assert_eq!(used(&game), [true, false]);
    game.end_turn();
    assert_eq!(game.offered_attacks(), [1, 2]);

    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    let deck: Vec<CardId> = [GX].into_iter().chain([BENCH; 10]).collect();
    let mut rng = GameRng::from_seed([5; 32]);
    let checked = check_information_set(game.state(), YOU, &deck, &mut rng);
    assert_eq!(checked, Checked::Ok);
}

/// こんらんで失敗したなら、使ったことにならない。
#[test]
fn a_failed_gx_attack_is_kept() {
    for (coin, spent) in [(Tails, false), (Heads, true)] {
        let mut game = scenario(GX).coins([coin]).build();
        let attacker = game.active(YOU).card();
        let confused = SpecialCondition::Confused;
        let state = game.state_mut();
        state.apply_condition(attacker, confused, None).unwrap();
        game.use_attack(0);
        game.decision();
        assert_eq!(used(&game), [spent, false]);
    }
}

/// 写した GX ワザは、使ったプレイヤーの 1 回に数える。すでに使っていれば選べない。
#[test]
fn a_borrowed_gx_attack_counts_for_its_user() {
    let mut game = scenario(COPIER).build();
    game.use_attack(0);
    assert_eq!(game.decision().choices().len(), 3);
    let gx = game.decision().choices()[0];
    game.apply(gx);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(used(&game), [true, false]);
    game.end_turn();
    game.use_attack(0);
    assert_eq!(game.decision().choices().len(), 2);
}
