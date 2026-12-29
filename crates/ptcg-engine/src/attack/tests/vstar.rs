//! VSTAR パワーのワザと特性のテスト。根拠は、カードに書かれている「対戦中、自分は VSTAR パワーを1回しか
//! 使えない」と公式 Q&A。

use super::*;
use crate::applied::{AppliedKind, Duration, Origin};
use crate::catalog::{
    AbilityLimit, ContinuousEffect, FieldFilter, PokemonAction, Position, Recipients, Trigger,
    TriggerWhen, UseEffect, Whose,
};
use crate::condition::SpecialCondition;
use crate::effect::{
    AttackSource, Cond, Expr, PlayerSpec, PokemonFilter, PokemonGroup, Target, Var,
};
use crate::rng::CoinFace::{Heads, Tails};
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};

/// ワザは、0：VSTAR パワー 50 ダメージ、1：10 ダメージ。特性も VSTAR パワーで、自分にダメカンを 1 個のせる。
const VSTAR: CardId = CardId(1);
/// 相手のバトルポケモンのワザを使う。
const COPIER: CardId = CardId(2);
/// 相手が VSTAR パワーを使っていたなら 100 ダメージ、使っていないなら 10 ダメージ。
const ASKER: CardId = CardId(3);
const BENCH: CardId = CardId(4);
/// 0：10 ダメージ。このあと、もう 1 回番を行う。1：相手の前の番のワザのダメージぶんのダメカンを、相手にのせる。
/// 2：0 と同じで、自分にもダメカンを 1 個のせる。3：前の相手の番に自分のポケモンがきぜつしていたなら、相手にダメカンを
/// 1 個のせる。4：10 ダメージ。自分にもダメカンを 1 個のせる。
const LOOPER: CardId = CardId(5);

const V0: Var = Var(0);
const POWER: u8 = 0;
const PLAIN_ATTACK: u8 = 1;

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(FIRE, hp);
    let counter = |target| Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(1),
    };
    let copy = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: V0,
        },
        Effect::UseAttack(V0),
    ]);
    TestCatalog::new()
        .add_pokemon(
            VSTAR,
            basic(300)
                .attack(&[], 50)
                .vstar_power()
                .attack(&[], 10)
                .activated_ability(
                    "スター",
                    AbilityLimit::VstarPower,
                    UseEffect::new(counter(Target::This)),
                ),
        )
        .add_pokemon(COPIER, basic(300).attack_without_damage(&[]).effect(copy))
        .add_pokemon(
            ASKER,
            basic(300).attack_without_damage(&[]).effect(Effect::when(
                Cond::VstarPowerUsed(PlayerSpec::Opponent),
                counter(Target::Active(PlayerSpec::Opponent)),
            )),
        )
        .add_pokemon(BENCH, basic(60))
        .add_pokemon(
            LOOPER,
            basic(300)
                .attack(&[], 10)
                .effect(Effect::ExtraTurn)
                .attack_without_damage(&[])
                .effect(Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::AttackDamageTaken(Target::This),
                })
                .attack(&[], 10)
                .effect(Effect::seq([counter(Target::This), Effect::ExtraTurn]))
                .attack_without_damage(&[])
                .effect(Effect::when(
                    Cond::KnockedOutLastTurn(PlayerSpec::You),
                    counter(Target::Active(PlayerSpec::Opponent)),
                ))
                .attack(&[], 10)
                .effect(counter(Target::This)),
        )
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

fn ability(game: &mut Game) -> Option<Choice> {
    let choices = game.decision().choices().to_vec();
    choices
        .into_iter()
        .find(|choice| matches!(choice, Choice::UseAbility { .. }))
}

fn used(game: &Game) -> [bool; 2] {
    [YOU, OPPONENT].map(|player| game.state().history().vstar_power_used(player))
}

/// 何もせずに番を終える。
fn pass(game: &mut Game) {
    game.apply(Choice::EndTurn);
    game.decision();
}

#[test]
fn an_attack_uses_up_the_only_vstar_power_of_the_game() {
    let mut game = scenario(VSTAR, VSTAR).build();
    assert_eq!(attacks(&mut game), [POWER, PLAIN_ATTACK]);
    assert!(ability(&mut game).is_some());
    game.use_attack(POWER);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(used(&game), [true, false]);
    // 相手の VSTAR パワーは残っている。
    assert_eq!(attacks(&mut game), [POWER, PLAIN_ATTACK]);
    pass(&mut game);
    assert_eq!(attacks(&mut game), [PLAIN_ATTACK]);
    assert_eq!(ability(&mut game), None);
}

#[test]
fn an_ability_uses_up_the_vstar_power_of_attacks() {
    let mut game = scenario(VSTAR, VSTAR).build();
    let choice = ability(&mut game).unwrap();
    game.apply(choice);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    assert_eq!(used(&game), [true, false]);
    assert_eq!(attacks(&mut game), [PLAIN_ATTACK]);
    assert_eq!(ability(&mut game), None);
}

#[test]
fn an_attack_failing_before_it_is_used_keeps_the_vstar_power() {
    // 公式 Q&A のオイルかけ、ブラインドインク：コインがウラで失敗したなら、VSTAR パワーは使っていない。
    // こんらんで失敗したときも、同じくワザを使ったことにならない（上級ガイド p.4）。
    for (confused, face, spent) in [
        (false, Tails, false),
        (false, Heads, true),
        (true, Tails, false),
        (true, Heads, true),
    ] {
        let mut game = scenario(VSTAR, VSTAR).coins([face]).build();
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
        game.use_attack(POWER);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.coins_left(), 0);
        assert_eq!(used(&game), [spent, false], "{confused} {face:?}");
    }
}

#[test]
fn a_borrowed_attack_counts_for_the_player_who_used_it() {
    // 公式 Q&A のキュウコンV「きゅうびへんげ」：相手が使ったあとでも、自分の VSTAR パワーとして使える。
    let mut game = scenario(COPIER, VSTAR).build();
    game.state_mut().history_mut().record_vstar_power(OPPONENT);
    game.use_attack(0);
    assert_eq!(attacks(&mut game), [POWER, PLAIN_ATTACK]);
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert_eq!(used(&game), [true, true]);

    // 自分がすでに使っていたなら、選べない。
    let mut game = scenario(COPIER, VSTAR).build();
    game.state_mut().history_mut().record_vstar_power(YOU);
    game.use_attack(0);
    assert_eq!(attacks(&mut game), [PLAIN_ATTACK]);
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    assert_eq!(used(&game), [true, false]);
}

#[test]
fn effects_can_ask_whether_the_vstar_power_was_used() {
    for (spent, counters) in [(false, 0), (true, 1)] {
        let mut game = scenario(ASKER, VSTAR).build();
        if spent {
            game.state_mut().history_mut().record_vstar_power(OPPONENT);
        }
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

#[test]
fn both_players_see_the_used_vstar_power_and_it_is_saved() {
    let mut game = scenario(VSTAR, VSTAR).build();
    let before = serde_json::to_value(game.state()).unwrap();
    // 使っていないうちは、この記録が無かった版と同じ保存データになる。
    assert!(!before.to_string().contains("vstar_power"));
    assert!(GameState::restore(before, game.catalog()).is_ok());
    game.use_attack(POWER);
    game.decision();
    for viewer in PlayerId::ALL {
        let observed = game.state().observe(viewer);
        assert!(observed.player(YOU).vstar_power_used(), "{viewer:?}");
        assert!(!observed.player(OPPONENT).vstar_power_used());
    }
    let saved = serde_json::to_value(game.state()).unwrap();
    assert_eq!(
        &GameState::restore(saved, game.catalog()).unwrap(),
        game.state()
    );
    let mut sampler = GameRng::from_seed([5; 32]);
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

/// 公式 Q&A のチャーレムV「ヨガループ」：間のポケモンチェックは行わない。
#[test]
fn an_extra_turn_starts_without_a_checkup() {
    let mut game = scenario(LOOPER, VSTAR).build();
    let defender = game.active(OPPONENT).card();
    game.state_mut()
        .apply_condition(defender, SpecialCondition::Poisoned, None)
        .unwrap();
    // 相手の次の番に働く効果は、もう 1 回行う番のあとの番に働く。
    game.state_mut()
        .apply_owners_effect(
            defender,
            AppliedKind::Continuous(ContinuousEffect::Cannot(PokemonAction::Retreat)),
            Duration::OwnNextTurn,
            Origin::Attack(defender),
        )
        .unwrap();
    let applied = game.state().effects().len();
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let turn = game.state().turn().unwrap();
    assert_eq!((turn.number(), turn.player()), (5, YOU));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 1);
    assert_eq!(game.state().effects().len(), applied);
    assert_eq!(game.state().check_invariants(), Ok(()));
    pass(&mut game);
    let turn = game.state().turn().unwrap();
    assert_eq!((turn.number(), turn.player()), (6, OPPONENT));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    assert_eq!(game.state().effects().len(), applied);
    pass(&mut game);
    assert_eq!(game.state().turn().unwrap().number(), 7);
    assert_eq!(game.state().effects().len(), applied - 1);
}

/// 公式 Q&A のチャーレムVとミミッキュ「まねっこ」：もう 1 回の番の「前の相手の番」は、最後に行われた相手の番。
#[test]
fn the_opponents_last_turn_is_the_one_really_played() {
    let mut game = scenario(VSTAR, LOOPER).build();
    game.use_attack(PLAIN_ATTACK);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    assert_eq!(
        game.state().history().last_attack(YOU).unwrap().turn.get(),
        5
    );
    let mut sampler = GameRng::from_seed([5; 32]);
    let deck: Vec<CardId> = [VSTAR].into_iter().chain([BENCH; 10]).collect();
    assert!(matches!(
        check_information_set(game.state(), OPPONENT, &deck, &mut sampler),
        Checked::Ok
    ));
    // 相手が前の番に受けた 10 ダメージぶん。
    game.use_attack(1);
    game.decision();
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
}

/// 公式 Q&A のディアルガGX「タイムレスGX」とアローラ サンドパン：もう 1 回番を行うプレイヤーから、サイドをとり、
/// 新しいバトルポケモンを出す。
#[test]
fn the_player_of_the_extra_turn_goes_first_after_both_are_knocked_out() {
    let side = || Side::new().bench(BENCH).prizes([BENCH; 3]).deck([BENCH; 6]);
    for (attack, first) in [(2, YOU), (4, OPPONENT)] {
        let mut game = Scenario::new(cards())
            .turn(3)
            .you(side().active(pokemon(LOOPER).counters(29)))
            .opponent(side().active(pokemon(VSTAR).counters(29)))
            .build();
        game.state_mut().take_events();
        game.use_attack(attack);
        let take = DecisionKind::TakePrize { count: 1 };
        for player in [first, first.opponent()] {
            assert_eq!(game.waiting(), (player, take));
            game.take_prize(0);
        }
        for player in [first, first.opponent()] {
            let (waiting, kind) = game.waiting();
            assert_eq!(waiting, player);
            assert!(matches!(kind, DecisionKind::NewActive { .. }));
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        assert_eq!(game.waiting(), (first, DecisionKind::MainAction));
        let events = game.state_mut().take_events();
        let mut owners = Vec::new();
        for event in events.events() {
            if let Event::KnockedOut { location, .. } = event {
                owners.push(location.player);
            }
        }
        assert_eq!(owners, [first, first.opponent()]);
    }
}

/// おたがいのポケモンの特性を、次の相手の番の終わりまでなくす（オカルトマニア）。
fn negate_abilities() -> Effect {
    Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::You,
        recipients: Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        effect: ContinuousEffect::NegateAbilities,
        duration: Duration::UntilEndOfOpponentsNextTurn,
        per: None,
    }
}

fn side_with_an_ability(active: CardId) -> Side {
    let side = Side::new().active(active).bench(VSTAR);
    side.prizes([BENCH; 3]).deck([BENCH; 6])
}

/// 公式 Q&A のオカルトマニアとチャーレムV：もう 1 回の番も、そのあとの相手の番も働く。
#[test]
fn an_effect_until_the_opponents_next_turn_lasts_through_the_extra_turn() {
    let mut game = Scenario::new(cards())
        .turn(3)
        .you(side_with_an_ability(LOOPER))
        .opponent(side_with_an_ability(VSTAR))
        .build();
    game.resolve(negate_abilities());
    game.use_attack(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(ability(&mut game), None);
    pass(&mut game);
    assert_eq!(ability(&mut game), None);
    pass(&mut game);
    assert!(ability(&mut game).is_some());
}

/// 公式 Q&A のオカルトマニアとチャーレムV：相手が前の番に使っていたなら、もう 1 回の番では働かない。
#[test]
fn an_effect_of_the_opponent_ends_before_the_extra_turn() {
    let mut game = Scenario::new(cards())
        .turn(3)
        .you(side_with_an_ability(VSTAR))
        .opponent(side_with_an_ability(LOOPER))
        .build();
    game.resolve(negate_abilities());
    pass(&mut game);
    assert_eq!(ability(&mut game), None);
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(ability(&mut game).is_some());
}

/// プレイヤーが待つ「次の相手の番の終わり」も、もう 1 回の番のあとの、相手の番になる。
#[test]
fn a_listener_waits_for_the_turn_after_the_extra_one() {
    let mut game = scenario(LOOPER, VSTAR).build();
    game.resolve(Effect::ListenForYou {
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Opponent),
            effect: Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(5),
            },
        }),
        duration: Duration::UntilEndOfOpponentsNextTurn,
    });
    game.use_attack(0);
    pass(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    pass(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(6));
}

/// もう 1 回の番でも、前の相手の番のきぜつととられたサイドが分かる。そのあとの相手の番には残らない。
#[test]
fn the_knock_outs_of_the_opponents_last_turn_are_kept_for_the_extra_turn() {
    let mut game = Scenario::new(cards())
        .turn(3)
        .you(side_with_an_ability(VSTAR))
        .opponent(
            Side::new()
                .active(pokemon(BENCH).counters(5))
                .bench(LOOPER)
                .prizes([BENCH; 3])
                .deck([BENCH; 6]),
        )
        .build();
    let last_turn = |game: &Game| {
        let (history, turn) = (game.state().history(), game.state().turn());
        (
            history.knocked_out_last_turn(turn, OPPONENT),
            history.knock_outs_last_turn(turn, OPPONENT).count(),
            history.prizes_taken_last_turn(turn, YOU),
        )
    };
    game.use_attack(PLAIN_ATTACK);
    game.take_prize(0);
    let promote = game.decision().choices()[0];
    game.apply(promote);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(last_turn(&game), (true, 1, 1));
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(last_turn(&game), (true, 1, 1));
    game.use_attack(3);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
    assert_eq!(last_turn(&game), (false, 0, 0));
}
