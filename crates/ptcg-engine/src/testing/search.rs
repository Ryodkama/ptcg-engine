//! 探索のための仕組み（コインを外から決めるモードと、状態の作り直し）を、無作為な対戦で確かめる
//! （docs/design-decisions.md 6 章、7.3）。

use std::sync::Arc;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use super::random_battle::{catalog, deck};
use super::{
    Checked, Game, PokemonSpec, Scenario, Side, TestCatalog, TestPokemon, YOU,
    check_information_set, check_lockstep, pokemon,
};
use crate::applied::Duration;
use crate::catalog::{CardCatalog, ContinuousEffect, EnergyType};
use crate::condition::SpecialCondition;
use crate::config::{ChanceMode, GameConfig, RuleSet};
use crate::damage::DamageCounters;
use crate::decision::{ChanceKind, ChanceOutcome, Choice, ChoiceError, Outcome, StepResult};
use crate::effect::{Effect, Expr, Flips, PlayerSpec, Target, Var};
use crate::ids::{AttackIndex, CardId, PlayerId};
use crate::rng::{CoinFace, GameRng};
use crate::state::GameState;

const COINS: [(ChanceOutcome, CoinFace); 2] = [
    (ChanceOutcome::Heads, CoinFace::Heads),
    (ChanceOutcome::Tails, CoinFace::Tails),
];

fn external(rules: RuleSet) -> GameConfig {
    GameConfig {
        rules,
        chance: ChanceMode::External,
        ..GameConfig::default()
    }
}

fn below(rng: &mut ChaCha8Rng, n: usize) -> usize {
    usize::try_from(rng.next_u64() % u64::try_from(n).unwrap()).unwrap()
}

fn start(catalog: &Arc<dyn CardCatalog>, rng: &mut ChaCha8Rng, config: GameConfig) -> GameState {
    let decks = [deck(rng), deck(rng)];
    let mut seed = [0; 32];
    rng.fill_bytes(&mut seed);
    GameState::new(Arc::clone(catalog), decks, seed)
        .unwrap()
        .with_config(config)
}

/// 保存して読み込み直した状態。
fn saved_and_restored(state: &GameState, catalog: &Arc<dyn CardCatalog>) -> GameState {
    let saved = serde_json::to_value(state).unwrap();
    GameState::restore(saved, Arc::clone(catalog)).unwrap()
}

/// 外から与えたコインで進めた状態は、中の乱数の代わりに同じ結果のコインを使って進めた状態と、
/// どの判断でも同じになる。投げる所で止めて保存し、読み込み直しても変わらない。
#[test]
fn coins_given_from_outside_play_the_same_game_as_coins_flipped_inside() {
    let catalog = catalog();
    let mut chances = 0;
    for (index, rules) in [RuleSet::Official, RuleSet::CabtCompatible]
        .into_iter()
        .cycle()
        .take(18)
        .enumerate()
    {
        let mut rng = ChaCha8Rng::seed_from_u64(u64::try_from(index).unwrap());
        let config = external(rules);
        let mut outside = start(&catalog, &mut rng, config);
        loop {
            let mut inside = outside.clone().with_config(GameConfig {
                chance: ChanceMode::Internal,
                ..config
            });
            let mut faces = Vec::new();
            let result = loop {
                let result = outside.step();
                let StepResult::Chance(node) = &result else {
                    break result;
                };
                assert_eq!(node.kind(), ChanceKind::Coin);
                assert_eq!(outside.check_invariants(), Ok(()));
                assert_eq!(outside.step(), result, "待っている間は同じ分岐を返す");
                if below(&mut rng, 8) == 0 {
                    outside = saved_and_restored(&outside, &catalog);
                }
                let (outcome, face) = COINS[below(&mut rng, 2)];
                outside.apply_chance(outcome).unwrap();
                if below(&mut rng, 8) == 0 {
                    outside = saved_and_restored(&outside, &catalog);
                }
                faces.push(face);
                chances += 1;
            };
            inside.rng_mut().force_coins(faces.iter().copied());
            assert_eq!(inside.step(), result);
            assert_eq!(inside.rng_mut().forced_coins_left(), 0);
            assert_eq!(inside.with_config(config), outside);
            let StepResult::Decision(decision) = result else {
                assert!(!matches!(result, StepResult::Finished(Outcome::Aborted(_))));
                break;
            };
            let choice = decision.choices()[below(&mut rng, decision.choices().len())];
            outside.apply(choice).unwrap();
        }
    }
    assert!(chances > 100, "{chances}");
}

const FLIPPER: CardId = CardId(1);
const ENERGY: CardId = CardId(2);
const V0: Var = Var(0);

/// 両者のバトル場に、コインを投げるワザを持つポケモンがいる盤面。コインは外から決める。
/// 1 つ目のワザは、ウラが出るまで投げ、オモテの数だけ相手にダメカンをのせる。
/// 2 つ目は 2 回投げ、オモテの数だけのせる。
fn flipping_game(conditions: [Option<SpecialCondition>; 2]) -> Game {
    let counters = |flips| {
        Effect::seq([
            Effect::FlipCoins {
                player: PlayerSpec::You,
                flips,
                store: V0,
            },
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Heads(V0),
            },
        ])
    };
    let catalog = TestCatalog::new()
        .add_pokemon(
            FLIPPER,
            TestPokemon::basic(EnergyType::Fire, 200)
                .attack(&[], 0)
                .effect(counters(Flips::UntilTails))
                .attack(&[], 0)
                .effect(counters(Flips::Times(Expr::Const(2)))),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .build();
    let [yours, theirs] = conditions.map(|condition| {
        let active = pokemon(FLIPPER);
        condition.into_iter().fold(active, PokemonSpec::condition)
    });
    let side = || {
        Side::new()
            .bench(FLIPPER)
            .deck([ENERGY; 5])
            .prizes([ENERGY; 6])
    };
    Scenario::new(catalog)
        .you(side().active(yours))
        .opponent(side().active(theirs))
        .config(external(RuleSet::Official))
        .build()
}

/// `outcomes` を順に与えて次の判断まで進め、与えた数がちょうど足りることを確かめる。
fn give(state: &mut GameState, outcomes: &[ChanceOutcome]) {
    for &outcome in outcomes {
        assert!(matches!(state.step(), StepResult::Chance(_)));
        state.apply_chance(outcome).unwrap();
    }
    assert!(matches!(state.step(), StepResult::Decision(_)));
}

fn declare(state: &mut GameState, attack: u8) {
    let attack = AttackIndex(attack);
    assert!(matches!(state.step(), StepResult::Decision(_)));
    state.apply(Choice::Attack { attack }).unwrap();
}

fn opponents_counters(state: &GameState) -> DamageCounters {
    let active = state.zones(YOU.opponent()).active().unwrap();
    active.damage_counters()
}

#[test]
fn both_branches_of_a_coin_can_be_explored_from_the_same_state() {
    use ChanceOutcome::{Heads, Tails};
    let mut game = flipping_game([None; 2]);
    let state = game.state_mut();
    declare(state, 1);
    let StepResult::Chance(node) = state.step() else {
        panic!("コインを投げる所で止まらない");
    };
    assert_eq!(node.outcomes(), [Heads, Tails]);
    let total: f64 = node.outcomes().iter().map(|&o| node.probability(o)).sum();
    assert!((total - 1.0).abs() < f64::EPSILON);
    for (outcomes, counters) in [
        ([Heads, Heads], 2),
        ([Heads, Tails], 1),
        ([Tails, Heads], 1),
        ([Tails, Tails], 0),
    ] {
        let mut branch = state.clone();
        give(&mut branch, &outcomes);
        assert_eq!(opponents_counters(&branch), DamageCounters(counters));
    }
}

#[test]
fn flipping_until_tails_stops_at_the_tails_given_from_outside() {
    use ChanceOutcome::{Heads, Tails};
    let mut game = flipping_game([None; 2]);
    declare(game.state_mut(), 0);
    give(game.state_mut(), &[Heads, Heads, Heads, Tails]);
    assert_eq!(opponents_counters(game.state()), DamageCounters(3));
}

/// 「ワザを使うとき、コインを投げ、ウラならそのワザは失敗」を 2 つ受けていれば、1 つずつ投げる
/// （上級ガイド p.4〜5）。そのあと、こんらんのコインを投げる。
#[test]
fn coins_before_the_attack_are_given_one_at_a_time() {
    use ChanceOutcome::{Heads, Tails};
    let mut game = flipping_game([Some(SpecialCondition::Confused), None]);
    for _ in 0..2 {
        game.resolve(Effect::ApplyContinuous {
            target: Target::Active(PlayerSpec::You),
            effect: ContinuousEffect::AttackNeedsHeads,
            duration: Duration::ThisTurn,
        });
    }
    declare(game.state_mut(), 1);
    for (outcomes, counters) in [
        (vec![Tails], 0),
        (vec![Heads, Tails], 0),
        (vec![Heads, Heads, Tails], 0),
        (vec![Heads, Heads, Heads, Heads, Tails], 1),
    ] {
        let mut branch = game.state().clone();
        give(&mut branch, &outcomes);
        assert_eq!(opponents_counters(&branch), DamageCounters(counters));
    }
}

/// ポケモンチェックでは、番を行ったプレイヤー、相手の順にコインを投げる。待ったあとの続きで、もう
/// 確かめたプレイヤーを確かめ直さない（docs/design-effects.md 7.1）。
#[test]
fn waiting_for_a_checkup_coin_does_not_check_the_first_player_again() {
    use ChanceOutcome::{Heads, Tails};
    // やけどは、コインの前にダメカンを 2 個のせる。
    for (condition, burned) in [(SpecialCondition::Burned, 2), (SpecialCondition::Asleep, 0)] {
        for outcomes in [
            [Heads, Heads],
            [Heads, Tails],
            [Tails, Heads],
            [Tails, Tails],
        ] {
            let mut game = flipping_game([Some(condition); 2]);
            game.decision();
            game.apply(Choice::EndTurn);
            // ちょうど 2 回で足りる。
            give(game.state_mut(), &outcomes);
            for (player, outcome) in [YOU, YOU.opponent()].into_iter().zip(outcomes) {
                let active = game.active(player);
                assert_eq!(active.damage_counters(), DamageCounters(burned));
                assert_eq!(active.conditions().has(condition), outcome == Tails);
            }
        }
    }
}

#[test]
fn a_chance_is_answered_only_while_waiting_for_it() {
    let mut game = flipping_game([None; 2]);
    let state = game.state_mut();
    declare(state, 1);
    let not_waiting = Err(ChoiceError::NotWaiting);
    assert_eq!(state.apply_chance(ChanceOutcome::Heads), not_waiting);
    assert!(matches!(state.step(), StepResult::Chance(_)));
    let before = state.clone();
    assert_eq!(state.apply(Choice::EndTurn), not_waiting);
    assert_eq!(
        state.apply_many(&[Choice::EndTurn]),
        Err((0, ChoiceError::NotWaiting))
    );
    assert_eq!(*state, before);
    // 待っている間に中で投げるモードにもどすと、中の乱数で続ける。
    let mut inside = before.with_config(GameConfig::default());
    assert!(matches!(inside.step(), StepResult::Decision(_)));
}

/// 見えないものだけが違う 2 つの状態は、見える出来事が同じである間、見えるものも同じであり続ける。
#[test]
fn hidden_differences_never_show_before_an_event_tells_them() {
    let catalog = catalog();
    let mut sampler = GameRng::from_seed([8; 32]);
    let mut compared = 0;
    for index in 0..8 {
        let mut rng = ChaCha8Rng::seed_from_u64(2000 + index);
        let rules = [RuleSet::Official, RuleSet::CabtCompatible][below(&mut rng, 2)];
        let mut state = start(&catalog, &mut rng, external(rules));
        loop {
            let result = state.step();
            if below(&mut rng, 6) == 0 {
                for viewer in PlayerId::ALL {
                    compared += check_lockstep(&state, viewer, &mut sampler, 12);
                }
            }
            match result {
                StepResult::Decision(decision) => {
                    let choice = decision.choices()[below(&mut rng, decision.choices().len())];
                    state.apply(choice).unwrap();
                }
                StepResult::Chance(_) => {
                    state.apply_chance(COINS[below(&mut rng, 2)].0).unwrap();
                }
                StepResult::Finished(_) => break,
            }
        }
    }
    assert!(compared > 1000, "{compared}");
}

/// `player` のデッキ。
fn deck_of(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let cards = state.cards().iter().filter(|card| card.owner() == player);
    cards.map(|card| card.id()).collect()
}

/// 無作為な対戦のいろいろな判断で、作り直した状態の観測と判断が元と同じで、見えないものだけが違う状態
/// からは同じ状態ができる。自分の判断では、効果の途中でも必ず作れる。
#[test]
fn rebuilt_states_keep_what_is_seen_and_leak_nothing() {
    let catalog = catalog();
    let mut sampler = GameRng::from_seed([5; 32]);
    let (mut compared, mut unsupported) = (0, 0);
    for index in 0..12 {
        let mut rng = ChaCha8Rng::seed_from_u64(1000 + index);
        let rules = [RuleSet::Official, RuleSet::CabtCompatible][below(&mut rng, 2)];
        let config = GameConfig {
            chance: [ChanceMode::Internal, ChanceMode::External][below(&mut rng, 2)],
            ..external(rules)
        };
        let mut state = start(&catalog, &mut rng, config);
        loop {
            let result = state.step();
            if below(&mut rng, 3) == 0 {
                for viewer in PlayerId::ALL {
                    let theirs = deck_of(&state, viewer.opponent());
                    match check_information_set(&state, viewer, &theirs, &mut sampler) {
                        Checked::Ok => compared += 1,
                        Checked::Unsupported(error) => {
                            assert_eq!(state.observe(viewer).decision(), None, "{error}");
                            unsupported += 1;
                        }
                    }
                }
            }
            match result {
                StepResult::Decision(decision) => {
                    let choice = decision.choices()[below(&mut rng, decision.choices().len())];
                    state.apply(choice).unwrap();
                }
                StepResult::Chance(_) => {
                    state.apply_chance(COINS[below(&mut rng, 2)].0).unwrap();
                }
                StepResult::Finished(_) => break,
            }
        }
    }
    assert!(compared > 500, "{compared}");
    // 相手が手札や山札から選んでいる途中だけなので、少ない。
    assert!(
        unsupported > 0 && unsupported < compared / 5,
        "{unsupported}"
    );
}
