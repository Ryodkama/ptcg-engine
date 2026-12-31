//! GX ワザのテスト。根拠は、カードに書かれている「対戦中、自分は GX ワザを1回しか使えない」と公式 Q&A。

use super::*;
use crate::applied::{AppliedKind, Duration, Origin};
use crate::catalog::{AttackerKind, ContinuousEffect, Passive, Recipients};
use crate::condition::SpecialCondition;
use crate::effect::{
    AttackSource, Cond, Expr, PlayerSpec, PokemonFilter, PokemonGroup, Target, Var,
};
use crate::rng::CoinFace::{Heads, Tails};
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};

/// ワザは、0：GX ワザ 50 ダメージ、1：VSTAR パワー 20 ダメージ、2：10 ダメージ。
const HOLDER: CardId = CardId(1);
/// 相手のバトルポケモンのワザを使う。
const COPIER: CardId = CardId(2);
/// 相手のたねポケモンのワザのダメージを受けない。
const WALL: CardId = CardId(3);
const BENCH: CardId = CardId(4);
/// 0：相手のバトルポケモンのワザを使う GX ワザ、1：10 ダメージ。
const TRICKSTER: CardId = CardId(5);

const GX: u8 = 0;
const POWER: u8 = 1;
const PLAIN_ATTACK: u8 = 2;

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(FIRE, hp);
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
    let safe = ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::Basic);
    TestCatalog::new()
        .add_pokemon(
            HOLDER,
            basic(300)
                .attack(&[], 50)
                .gx_attack()
                .attack(&[], 20)
                .vstar_power()
                .attack(&[], 10),
        )
        .add_pokemon(
            COPIER,
            basic(300).attack_without_damage(&[]).effect(copy.clone()),
        )
        .add_pokemon(
            TRICKSTER,
            basic(300)
                .attack_without_damage(&[])
                .effect(copy)
                .gx_attack()
                .attack(&[], 10),
        )
        .add_pokemon(
            WALL,
            basic(300).ability([Passive::new(Recipients::This, safe)]),
        )
        .add_pokemon(BENCH, basic(60))
        .build()
}

fn scenario(you: CardId, opponent: CardId) -> Scenario {
    let side = |active| {
        Side::new()
            .active(active)
            .bench(BENCH)
            .prizes([BENCH; 3])
            .deck([BENCH; 6])
    };
    Scenario::new(cards())
        .turn(3)
        .you(side(you))
        .opponent(side(opponent))
}

fn attacks(game: &mut Game) -> Vec<u8> {
    let choices = game.decision().choices().to_vec();
    choices
        .into_iter()
        .filter_map(|choice| {
            if let Choice::Attack { attack } | Choice::AttackOf { attack, .. } = choice {
                Some(attack.0)
            } else {
                None
            }
        })
        .collect()
}

fn used(game: &Game) -> [bool; 2] {
    [YOU, OPPONENT].map(|player| game.state().history().gx_attack_used(player))
}

fn pass(game: &mut Game) {
    game.apply(Choice::EndTurn);
    game.decision();
}

/// 相手の 1 回と、VSTAR パワーの 1 回は、別に数える（公式 Q&A のアルセウスVSTAR）。
#[test]
fn a_gx_attack_is_used_once_per_player_and_apart_from_the_vstar_power() {
    let mut game = scenario(HOLDER, HOLDER).build();
    assert_eq!(attacks(&mut game), [GX, POWER, PLAIN_ATTACK]);
    game.use_attack(GX);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(used(&game), [true, false]);
    assert_eq!(attacks(&mut game), [GX, POWER, PLAIN_ATTACK]);
    pass(&mut game);
    assert_eq!(attacks(&mut game), [POWER, PLAIN_ATTACK]);
    game.use_attack(POWER);
    assert_eq!(used(&game), [true, false]);
    game.decision();
    pass(&mut game);
    assert_eq!(attacks(&mut game), [PLAIN_ATTACK]);

    // VSTAR パワーを先に使っても、GX ワザは残る。
    let mut game = scenario(HOLDER, HOLDER).build();
    game.use_attack(POWER);
    game.decision();
    pass(&mut game);
    assert_eq!(attacks(&mut game), [GX, PLAIN_ATTACK]);
}

/// コインやこんらんで失敗したなら、使っていない（公式 Q&A の「すなかけ」、上級ガイド p.4）。
#[test]
fn a_failed_gx_attack_is_not_used_up() {
    for (confused, face, spent) in [
        (false, Tails, false),
        (false, Heads, true),
        (true, Tails, false),
        (true, Heads, true),
    ] {
        let mut game = scenario(HOLDER, HOLDER).coins([face]).build();
        let attacker = game.active(YOU).card();
        let source = game.active(OPPONENT).card();
        if confused {
            game.state_mut()
                .apply_condition(attacker, SpecialCondition::Confused, None)
                .unwrap();
        } else {
            game.state_mut()
                .apply_owners_effect(
                    attacker,
                    AppliedKind::Continuous(ContinuousEffect::AttackNeedsHeads),
                    Duration::WhileInPlay,
                    Origin::Attack(source),
                )
                .unwrap();
        }
        game.use_attack(GX);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.coins_left(), 0);
        assert_eq!(used(&game), [spent, false], "{confused} {face:?}");
    }
}

/// ダメージを防がれても、使ったことになる（公式 Q&A のオンバーン）。
#[test]
fn a_gx_attack_without_effect_is_used_up() {
    let mut game = scenario(HOLDER, WALL).build();
    game.use_attack(GX);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(used(&game), [true, false]);
}

/// 写して使った GX ワザは、使ったプレイヤーの 1 回に数える（公式 Q&A の「イカサマ」）。
#[test]
fn a_borrowed_gx_attack_counts_for_the_player_who_used_it() {
    let mut game = scenario(COPIER, HOLDER).build();
    game.state_mut().history_mut().record_gx_attack(OPPONENT);
    game.use_attack(0);
    assert_eq!(attacks(&mut game), [GX, POWER, PLAIN_ATTACK]);
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(used(&game), [true, true]);

    // 自分がすでに使っていたなら、選べない。
    let mut game = scenario(COPIER, HOLDER).build();
    game.state_mut().history_mut().record_gx_attack(YOU);
    game.use_attack(0);
    assert_eq!(attacks(&mut game), [POWER, PLAIN_ATTACK]);
}

/// GX ワザの効果でも、相手の GX ワザを選べる（公式 Q&A のゾロアークGX「トリックスターGX」）。
#[test]
fn a_gx_attack_can_borrow_a_gx_attack_and_is_used_up() {
    let mut game = scenario(TRICKSTER, HOLDER).build();
    game.use_attack(0);
    assert_eq!(attacks(&mut game), [GX, POWER, PLAIN_ATTACK]);
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(used(&game), [true, false]);
    pass(&mut game);
    assert_eq!(attacks(&mut game), [1]);

    // VSTAR パワーの 1 回は、別に数える。
    let mut game = scenario(TRICKSTER, HOLDER).build();
    game.state_mut().history_mut().record_vstar_power(YOU);
    game.use_attack(0);
    assert_eq!(attacks(&mut game), [GX, PLAIN_ATTACK]);
}

#[test]
fn both_players_see_the_used_gx_attack_and_it_is_saved() {
    let mut game = scenario(HOLDER, HOLDER).build();
    let before = serde_json::to_value(game.state()).unwrap();
    // 使っていないうちは、この記録が無かった版と同じ保存データになる。
    assert!(!before.to_string().contains("gx_attack"));
    game.use_attack(GX);
    game.decision();
    for viewer in PlayerId::ALL {
        let observed = game.state().observe(viewer);
        assert!(observed.player(YOU).gx_attack_used(), "{viewer:?}");
        assert!(!observed.player(YOU).vstar_power_used());
        assert!(!observed.player(OPPONENT).gx_attack_used());
    }
    let saved = serde_json::to_value(game.state()).unwrap();
    assert_eq!(
        &GameState::restore(saved, game.catalog()).unwrap(),
        game.state()
    );
    let mut sampler = GameRng::from_seed([5; 32]);
    for viewer in PlayerId::ALL {
        let cards = game.state().cards().iter();
        let deck: Vec<CardId> = cards
            .filter(|card| card.owner() != viewer)
            .map(|card| card.id())
            .collect();
        assert!(matches!(
            check_information_set(game.state(), viewer, &deck, &mut sampler),
            Checked::Ok
        ));
    }
}

/// 前の相手の番に使われた GX ワザ。2 回連続で使った番はどちらかが、効果で使ったときも数える。見えるものからの
/// 作り直しでも残る。
#[test]
fn a_gx_attack_of_the_last_turn_is_known() {
    let mut sampler = GameRng::from_seed([5; 32]);
    for (active, gx) in [
        (HOLDER, true),
        (HOLDER, false),
        (COPIER, true),
        (COPIER, false),
    ] {
        let mut game = scenario(active, HOLDER).build();
        game.resolve(Effect::ApplyContinuous {
            target: Target::Active(PlayerSpec::You),
            effect: ContinuousEffect::AttackTwice { own_only: false },
            duration: Duration::WhileInPlay,
        });
        game.decision();
        for uses_gx in [gx, false] {
            let attack = if uses_gx { GX } else { PLAIN_ATTACK };
            if active == COPIER {
                game.use_attack(0);
                let index = attacks(&mut game).iter().position(|&of| of == attack);
                let choice = game.decision().choices()[index.unwrap()];
                game.apply(choice);
            } else {
                game.use_attack(attack);
            }
            game.decision();
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        for viewer in PlayerId::ALL {
            let cards = game.state().cards().iter();
            let theirs = cards.filter(|card| card.owner() != viewer);
            let deck: Vec<CardId> = theirs.map(|card| card.id()).collect();
            let checked = check_information_set(game.state(), viewer, &deck, &mut sampler);
            assert!(matches!(checked, Checked::Ok));
        }
        let before = game.damage_counters(OPPONENT);
        // [`Game::resolve`] の「自分」は、いつも [`YOU`]。
        game.resolve(Effect::when(
            Cond::GxAttackedLastTurn(PlayerSpec::You),
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(1),
            },
        ));
        game.decision();
        let placed = game.damage_counters(OPPONENT).0 - before.0;
        assert_eq!(placed, u16::from(gx), "{active:?} {gx}");
    }
}
