//! ジャンケンをする命令のテスト（#294）。根拠は公式 Q&A のバリヤード「トリックビンタ」とダンペイ。

use crate::{GameState, StepResult};
use std::collections::BTreeSet;

use super::*;
use crate::decision::HandSign::{self, Paper, Rock, Scissors};
use crate::rng::GameRng;
use crate::testing::{Checked, OPPONENT, check_information_set};

/// ジャンケンをし、勝ったなら相手のバトルポケモンにダメカンを 1 個、負けたなら自身に 1 個のせる。
fn duel() -> Effect {
    let mark = |target| Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(1),
    };
    Effect::seq([
        Effect::PlayRockPaperScissors { store: V0 },
        Effect::If {
            cond: Cond::Compare(Expr::Count(V0), Cmp::Ge, Expr::Const(1)),
            then: Box::new(mark(Target::Active(PlayerSpec::Opponent))),
            otherwise: Some(Box::new(mark(Target::Active(PlayerSpec::You)))),
        },
    ])
}

fn game() -> Game {
    let you = Side::new().active(MON).deck([FIRE_ENERGY]).prizes([OTHER]);
    let opponent = Side::new().active(MON).deck([FILLER]).prizes([OTHER]);
    let scenario = Scenario::new(catalog().build());
    let mut game = scenario.you(you).opponent(opponent).build();
    game.resolve(duel());
    game
}

fn throw(game: &mut Game, player: PlayerId, round: u32, sign: HandSign) {
    let decision = game.decision();
    assert_eq!(decision.player(), player);
    let DecisionKind::EffectChoice { prompt, .. } = decision.kind() else {
        panic!("効果の判断ではない：{decision:?}");
    };
    assert_eq!(prompt, EffectPrompt::RockPaperScissors { round });
    let signs = [Rock, Scissors, Paper].map(Choice::HandSign);
    assert_eq!(decision.choices(), signs);
    game.apply(Choice::HandSign(sign));
}

fn counters(game: &Game) -> [u16; 2] {
    [YOU, OPPONENT].map(|player| game.damage_counters(player).0)
}

/// 勝敗が決まるまで続ける。
#[test]
fn ties_are_played_again() {
    let wins = [(Rock, Scissors), (Scissors, Paper), (Paper, Rock)];
    for (winner, loser) in wins {
        for (signs, expected) in [([winner, loser], [0, 1]), ([loser, winner], [1, 0])] {
            let mut game = game();
            for round in 1..=2 {
                throw(&mut game, YOU, round, winner);
                throw(&mut game, OPPONENT, round, winner);
            }
            game.state_mut().take_events();
            throw(&mut game, YOU, 3, signs[0]);
            throw(&mut game, OPPONENT, 3, signs[1]);
            assert_resolved(&mut game);
            assert_eq!(counters(&game), expected);
        }
    }
}

/// 先に選んだ手は、両者が選び終えるまで、相手の観測、出来事、探索用の状態のどれからも分からない。
#[test]
fn the_first_sign_is_hidden_until_both_have_chosen() {
    let seen = HandSign::ALL.map(|sign| {
        let mut game = game();
        game.decision();
        game.state_mut().take_events();
        throw(&mut game, YOU, 1, sign);
        assert_eq!(game.decision().player(), OPPONENT);
        let events = game.state_mut().take_events().view(OPPONENT);
        assert_eq!(events, []);
        let state = game.state();
        let info = state.information_set(OPPONENT).unwrap();
        (state.observe(OPPONENT), info)
    });
    assert_eq!(seen[0], seen[1]);
    assert_eq!(seen[0], seen[2]);

    let mut game = game();
    throw(&mut game, YOU, 1, Rock);
    game.decision();
    game.state_mut().take_events();
    let before = game.state().clone();
    assert!(!game.state().reveals_since(&before, OPPONENT));
    throw(&mut game, OPPONENT, 1, Paper);
    assert_resolved(&mut game);
    assert!(game.state().reveals_since(&before, OPPONENT));
    let shown = Event::HandSignsShown {
        player: YOU,
        sign: Rock,
        opponents: Paper,
    };
    let events = game.state_mut().take_events();
    for viewer in PlayerId::ALL {
        assert_eq!(events.view(viewer).first(), Some(&shown));
    }
}

/// 後に選ぶプレイヤーから見て作り直した状態では、先の手は 3 つのどれもありうる。先に選んだプレイヤーから見ると、
/// 選んだ手のまま。
#[test]
fn rebuilt_states_draw_the_first_sign_again() {
    let mut game = game();
    throw(&mut game, YOU, 1, Rock);
    game.decision();
    let state = game.state();
    let deck_of = |player| -> Vec<CardId> {
        let cards = state.cards().iter().filter(|card| card.owner() == player);
        cards.map(|card| card.id()).collect()
    };
    let mut rng = GameRng::from_seed([7; 32]);
    for (viewer, expected) in [(OPPONENT, 3), (YOU, 1)] {
        let theirs = deck_of(viewer.opponent());
        let checked = check_information_set(state, viewer, &theirs, &mut rng);
        assert_eq!(checked, Checked::Ok);
        let info = state.information_set(viewer).unwrap();
        let mut found = BTreeSet::new();
        for _ in 0..40 {
            let mut built = info.determinize(&theirs, &mut rng).unwrap();
            built.step();
            built.apply(Choice::HandSign(Paper)).unwrap();
            built.step();
            for event in built.take_events().view(viewer) {
                if let Event::HandSignsShown { sign, .. } = event {
                    found.insert(sign);
                }
            }
        }
        assert_eq!(found.len(), expected, "{viewer:?}");
    }
}

/// 後のプレイヤーが選ぶ所で保存して読み込んでも、先に選んだ手で勝ち負けが決まる。
#[test]
fn a_game_saved_between_the_two_signs_goes_on() {
    for (sign, expected) in [(Rock, [1, 0]), (Scissors, [0, 1])] {
        let mut game = game();
        throw(&mut game, YOU, 1, sign);
        let decision = game.decision();
        let saved = serde_json::to_value(game.state()).unwrap();
        let mut restored = GameState::restore(saved, catalog().build()).unwrap();
        assert_eq!(&restored, game.state());
        assert_eq!(restored.step(), StepResult::Decision(decision));
        restored.apply(Choice::HandSign(Paper)).unwrap();
        restored.step();
        let counters = [YOU, OPPONENT].map(|player| {
            let active = restored.zones(player).active().unwrap();
            active.damage_counters().0
        });
        assert_eq!(counters, expected);
    }
}
