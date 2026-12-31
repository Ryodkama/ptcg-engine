//! 次に投げるコインの結果を選ぶ効果のテスト。根拠は公式 Q&A のイツキ。

use super::*;
use crate::applied::Duration;
use crate::catalog::{ContinuousEffect, Recipients, Whose};
use crate::config::{ChanceMode, GameConfig};
use crate::decision::{ChanceOutcome, StepResult};
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::{Checked, check_information_set};

fn will() -> Effect {
    Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::You,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::ChoosesNextCoin,
        duration: Duration::ThisTurn,
        per: None,
    }
}

fn check(game: &Game) {
    let state = game.state();
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
    let mut sampler = GameRng::from_seed([5; 32]);
    for viewer in PlayerId::ALL {
        let cards = state.cards().iter();
        let theirs = cards.filter(|card| card.owner() != viewer);
        let deck: Vec<CardId> = theirs.map(|card| card.id()).collect();
        let checked = check_information_set(state, viewer, &deck, &mut sampler);
        assert!(matches!(checked, Checked::Ok));
    }
}

/// 受けていることも、選んで使ったことも、両者に見え、保存と、見えるものからの作り直しで残る。
#[test]
fn the_choice_is_public_and_saved() {
    let side = || Side::new().active(MON).prizes([MON; 2]).deck([MON; 3]);
    let scenario = Scenario::new(catalog().build());
    let mut game = scenario.turn(3).you(side()).opponent(side()).build();
    let seen = |game: &Game| {
        PlayerId::ALL.map(|viewer| game.state().observe(viewer).player(YOU).effects().len())
    };
    game.resolve(will());
    game.decision();
    assert_eq!(seen(&game), [1, 1]);
    check(&game);
    game.resolve(Effect::FlipCoins {
        player: PlayerSpec::You,
        flips: Flips::Times(Expr::Const(1)),
        store: V0,
    });
    assert_eq!(prompt(&mut game), EffectPrompt::CoinFace);
    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    game.choose_option(0);
    game.decision();
    assert_eq!(seen(&game), [0, 0]);
    check(&game);
}

/// コインの結果を外から与えるときも、選んだコインの分は待たない。
#[test]
fn a_chosen_coin_needs_no_outside_result() {
    let side = || Side::new().active(MON).prizes([MON; 2]).deck([MON; 3]);
    let config = GameConfig {
        chance: ChanceMode::External,
        ..GameConfig::default()
    };
    let scenario = Scenario::new(catalog().build()).config(config);
    let mut game = scenario.turn(3).you(side()).opponent(side()).build();
    game.resolve(will());
    game.decision();
    game.resolve(Effect::FlipCoins {
        player: PlayerSpec::You,
        flips: Flips::Times(Expr::Const(2)),
        store: V0,
    });
    game.decision();
    game.choose_option(1);
    let state = game.state_mut();
    assert!(matches!(state.step(), StepResult::Chance(_)));
    state.apply_chance(ChanceOutcome::Heads).unwrap();
    assert!(matches!(state.step(), StepResult::Decision(_)));
}
