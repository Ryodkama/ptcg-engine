use super::*;
use crate::game::tests::{Player, catalog, new_game};
use crate::{ChanceMode, ChoiceError};

const ME: PlayerId = PlayerId::P0;

fn replay(game: &Game) -> Replay {
    game.replay(catalog()).unwrap()
}

/// 記録と、再生した対戦が、元と同じか。判断の番号は、まとめて送った答えの数え方が違うので比べない。
fn assert_same_game(game: &Game) -> Replay {
    let written = replay(game).to_json().unwrap();
    assert!(!written.contains('\n'));
    let read = Replay::from_json(&written).unwrap();
    assert_eq!(read, replay(game));
    let played = read.play(catalog()).unwrap();
    assert_eq!((played.mismatch, played.changed_cards), (None, vec![]));
    assert_eq!(played.game.state, game.state);
    assert_eq!(played.game.waiting(), game.waiting());
    for player in PlayerId::ALL {
        let events = |game: &Game| game.view(player, 0).events;
        assert_eq!(events(&played.game), events(game));
    }
    read
}

#[test]
fn random_games_replay_to_the_same_game() {
    for seed in 0..30 {
        let mut game = new_game(seed, GameConfig::default());
        assert_same_game(&game);
        let mut player = Player(usize::from(seed));
        player.play(&mut game, 60);
        assert_same_game(&game);
        player.play(&mut game, usize::MAX);
        let read = assert_same_game(&game);
        assert_eq!(read.end, game.end());
        assert!(read.end.is_some());
        assert_eq!(read.steps.len(), game.state.decisions() as usize);
        assert_eq!(read.checkpoints.len(), read.steps.len().div_ceil(50));
        assert_eq!(read.checkpoints.last().unwrap().steps, read.steps.len());
    }
}

/// まとめて送った答え、外から与えたコイン、投了、保存と再開をはさんでも、記録は続く。
#[test]
fn every_way_to_advance_is_recorded() {
    let config = GameConfig {
        chance: ChanceMode::External,
        max_decisions: Some(1000),
        ..GameConfig::default()
    };
    let mut game = new_game(7, config);
    let mut player = Player(7);
    let mut coins = 0;
    while game.state.decisions() < 40 {
        if let Waiting::Chance(_) = game.waiting() {
            game.apply_chance(ChanceOutcome::Tails).unwrap();
            coins += 1;
        }
        player.play(&mut game, 1);
    }
    assert!(coins > 0);
    let mut game = Game::restore(catalog(), &game.save().unwrap()).unwrap();
    player.play(&mut game, 1);
    game.forfeit(ME, ForfeitReason::TimeOut);
    let read = assert_same_game(&game);
    assert_eq!(read.config, config);
    assert_eq!(read.steps.len(), 41 + coins + 1);
    let reason = ForfeitReason::TimeOut;
    assert_eq!(read.end, Some(End::Forfeit { loser: ME, reason }));
}

#[test]
fn answers_sent_together_are_separate_steps() {
    for seed in 0..=u8::MAX {
        let mut game = new_game(seed, GameConfig::default());
        let mut player = Player(usize::from(seed));
        for _ in 0..80 {
            let Waiting::Decision(me) = game.waiting() else {
                break;
            };
            let before = game.state.decisions();
            let first = game.view(me, 0).choices.into_iter().find_map(|copies| {
                let answer = Answer::new(game.revision(me), vec![copies.choice()]);
                let next = game.preview(me, &answer).ok()?;
                Some(vec![copies.choice(), next.choices.first()?.choice()])
            });
            if let Some(choices) = first {
                let answer = Answer::new(game.revision(me), choices);
                game.apply(me, &answer).unwrap();
                assert_eq!(game.state.decisions(), before + 2);
                assert_same_game(&game);
                return;
            }
            player.play(&mut game, 1);
        }
    }
    panic!("続けて選べる判断が無い");
}

/// 断られた答えは記録しない。
#[test]
fn refused_answers_leave_no_trace() {
    let mut game = new_game(1, GameConfig::default());
    let before = replay(&game);
    let answer = Answer::new(game.revision(ME), vec![Choice::EndTurn]);
    for player in PlayerId::ALL {
        assert!(game.apply(player, &answer).is_err());
    }
    let coin = game.apply_chance(ChanceOutcome::Heads);
    assert_eq!(coin, Err(ChoiceError::NotWaiting));
    assert_eq!(replay(&game), before);
}

#[test]
fn a_changed_record_is_stopped_at_the_first_difference() {
    let mut game = new_game(3, GameConfig::default());
    Player(3).play(&mut game, usize::MAX);
    let good = replay(&game);
    let total = good.steps.len();
    assert!(total > 100);
    let mismatch = |replay: &Replay| replay.play(catalog()).unwrap().mismatch;
    let found = |steps, kind| Some(Mismatch { steps, kind });

    let mut seed = good.clone();
    seed.seed.0[0] ^= 1;
    assert!(mismatch(&seed).unwrap().steps <= 50);

    let mut state = good.clone();
    state.checkpoints[1].state.0 ^= 1;
    assert_eq!(mismatch(&state), found(100, MismatchKind::State));
    let label = |_| None;
    let full = state.full_timeline(catalog(), label).unwrap();
    assert_eq!(full.mismatch, found(100, MismatchKind::State));
    assert_eq!(full.frames.len(), 101);
    let player = state.player_timeline(catalog(), ME, label);
    assert!(matches!(player, Err(ReplayError::Diverged(_))));

    let mut repeated = good.clone();
    repeated.checkpoints.insert(1, good.checkpoints[0]);
    let mut swapped = good.clone();
    swapped.checkpoints.swap(0, 1);
    let mut beyond = good.clone();
    beyond.checkpoints.last_mut().unwrap().steps = total + 1;
    for wrong in [repeated, swapped, beyond] {
        let played = wrong.play(catalog());
        assert!(matches!(played, Err(ReplayError::Checkpoints)));
    }

    let mut refused = good.clone();
    refused.steps[60] = ReplayStep::Chance(ChanceOutcome::Heads);
    assert_eq!(mismatch(&refused), found(60, MismatchKind::Refused));
    let mut longer = good.clone();
    longer.steps.push(ReplayStep::Choice(Choice::EndTurn));
    assert_eq!(mismatch(&longer), found(total, MismatchKind::Refused));

    let mut end = good.clone();
    end.end = Some(End::Draw);
    assert_ne!(good.end, end.end);
    assert_eq!(mismatch(&end), found(total, MismatchKind::End));
}

/// 今の状態が選択の列からできないときは、間違った記録を返さない。
#[test]
fn a_state_from_elsewhere_has_no_replay() {
    let mut game = new_game(2, GameConfig::default());
    Player(2).play(&mut game, 30);
    let mut other = game.clone();
    other.session.replay.as_mut().unwrap().steps.pop();
    assert!(matches!(
        other.replay(catalog()),
        Err(ReplayError::Diverged(_))
    ));
    game.session.replay = None;
    assert!(matches!(
        game.replay(catalog()),
        Err(ReplayError::NotRecorded)
    ));
}

/// 項目が無かった版の保存も読め、記録だけが作れない。
#[test]
fn a_save_without_a_record_can_still_be_continued() {
    let game = new_game(2, GameConfig::default());
    let saved = String::from_utf8(game.save().unwrap()).unwrap();
    let mut lines: Vec<&str> = saved.splitn(3, '\n').collect();
    let mut session: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert!(session.as_object_mut().unwrap().remove("replay").is_some());
    let session = session.to_string();
    lines[1] = &session;
    let mut old = Game::restore(catalog(), lines.join("\n").as_bytes()).unwrap();
    Player(2).play(&mut old, 10);
    assert!(matches!(
        old.replay(catalog()),
        Err(ReplayError::NotRecorded)
    ));
}

/// カードの定義が変わると、どのカードかが分かる。使われ方が同じなら、同じ対戦になる。
#[test]
fn changed_cards_are_reported() {
    let game = new_game(2, GameConfig::default());
    let mut replay = replay(&game);
    assert_eq!(replay.card_hashes.len(), 6);
    let (&id, hash) = replay.card_hashes.iter_mut().next().unwrap();
    hash.0 ^= 1;
    let played = replay.play(catalog()).unwrap();
    assert_eq!((played.changed_cards, played.mismatch), (vec![id], None));
}

#[test]
fn broken_records_are_errors() {
    let game = new_game(2, GameConfig::default());
    let json = replay(&game).to_json().unwrap();
    let error = |json: &str| Replay::from_json(json).unwrap_err();
    let newer = json.replacen(r#""format_version":1"#, r#""format_version":2"#, 1);
    assert!(matches!(error(&newer), ReplayError::Format(2)));
    let seed = "02".repeat(32);
    for bad in [
        "0",
        "zz",
        &"0".repeat(63),
        &"é".repeat(32),
        &"+2".repeat(32),
    ] {
        assert!(json.contains(&seed));
        let error = error(&json.replacen(&seed, bad, 1));
        assert!(matches!(error, ReplayError::Json(_)), "{error}");
    }
    for bad in ["", "{}", "[]"] {
        assert!(matches!(error(bad), ReplayError::Json(_)));
    }
}
