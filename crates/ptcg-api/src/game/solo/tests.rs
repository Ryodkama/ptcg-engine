use ptcg_engine::ChanceMode;

use super::super::tests::{BASIC, CALL, DRAW, FIRE, Player, answer, apply, catalog, deck, hand};
use super::*;
use crate::{Event, Refusal, ReplayError, SaveError, Waiting, Zone};

const ME: PlayerId = PlayerId::P0;
const RIVAL: PlayerId = PlayerId::P1;

fn setup(seed: u8) -> GameSetup {
    let own = deck(&[(12, BASIC), (30, FIRE), (18, DRAW)]);
    let other = deck(&[(16, BASIC), (34, FIRE), (6, DRAW), (4, CALL)]);
    GameSetup::new([own, other], [seed; 32])
}

fn solo_game(seed: u8, solo: SoloSetup) -> Game {
    Game::new(catalog(), setup(seed).with_solo(solo)).unwrap()
}

fn idle() -> SoloSetup {
    SoloSetup::new().with_first(ME)
}

fn step(game: &Game) -> usize {
    game.solo().unwrap().step
}

fn kind(game: &Game) -> Option<DecisionKind> {
    game.observe(ME).decision().map(PendingDecision::kind)
}

/// 番号と戻した回数のほかが同じか。
fn assert_same_game(ours: &Game, other: &Game) {
    assert_eq!(ours.state, other.state);
    assert_eq!(ours.result, other.result);
    assert_eq!(ours.session.events, other.session.events);
    let (ours, other) = (ours.solo().unwrap(), other.solo().unwrap());
    assert_eq!((ours.step, ours.turns), (other.step, other.turns));
}

/// 本人の最初の番の中の行動まで進める。
fn until_main_action(game: &mut Game) {
    while kind(game) != Some(DecisionKind::MainAction) {
        Player(1).play(game, 1);
    }
}

#[test]
fn an_idle_opponent_never_acts_until_the_end() {
    let mut ends = Vec::new();
    for seed in 0..8 {
        // 決めないときは、コインと本人の判断で決まる。
        let mut game = solo_game(seed, SoloSetup::new());
        let mut player = Player(usize::from(seed));
        while !matches!(game.waiting(), Waiting::Finished(_)) {
            assert_eq!(game.waiting(), Waiting::Decision(ME));
            player.play(&mut game, 1);
        }
        let Waiting::Finished(end) = game.waiting() else {
            panic!("終わっていない");
        };
        ends.push(end);
        let events = game.view(RIVAL, 0).events;
        let own_hand = |event: &Event| {
            if let Event::CardMoved { from, to, .. } = event {
                (from.player == RIVAL && from.zone == Zone::Hand).then_some(to.zone)
            } else {
                None
            }
        };
        let turns = |player| {
            let started = move |event: &&Event| matches!(event, Event::TurnStarted { player: p, .. } if *p == player);
            events.iter().filter(started).count()
        };
        assert!(turns(ME) > 1 && turns(RIVAL) > 1);
        // 手札から出すのは、準備のポケモンだけ。
        assert!(
            events
                .iter()
                .filter_map(own_hand)
                .all(|to| { matches!(to, Zone::Active | Zone::Bench | Zone::Deck) })
        );
        assert!(!events.iter().any(|event| {
            matches!(event, Event::AttackUsed { pokemon, .. } if game.state.card(pokemon.card().idx()).unwrap().owner() == RIVAL)
        }));
    }
    let ruled = |end: &crate::End| matches!(end, crate::End::Win(_) | crate::End::Draw);
    assert!(ends.iter().all(ruled), "{ends:?}");
}

#[test]
fn a_manual_opponent_is_played_by_hand() {
    let solo = idle().with_opponent(SoloOpponent::Manual);
    let mut game = solo_game(1, solo);
    let mut answered = [0, 0];
    let mut player = Player(1);
    while let Waiting::Decision(me) = game.waiting() {
        answered[usize::from(me == RIVAL)] += 1;
        player.play(&mut game, 1);
    }
    assert!(answered.iter().all(|&count| count > 5), "{answered:?}");
    // 番の始めは、両者の番ごとに残る。
    let turns: Vec<u32> = game.solo().unwrap().turns.iter().map(|t| t.turn).collect();
    assert_eq!(turns[..4], [1, 2, 3, 4]);
}

#[test]
fn the_first_player_can_be_named() {
    for chance in [ChanceMode::Internal, ChanceMode::External] {
        for first in PlayerId::ALL {
            for seed in 0..6 {
                let config = GameConfig {
                    chance,
                    ..GameConfig::default()
                };
                let solo = SoloSetup::new().with_first(first);
                let setup = setup(seed).with_config(config).with_solo(solo);
                let mut game = Game::new(catalog(), setup).unwrap();
                assert_ne!(kind(&game), Some(DecisionKind::ChooseTurnOrder));
                until_main_action(&mut game);
                assert_eq!(game.state.turn().unwrap().first_player(), first);
            }
        }
    }
}

#[test]
fn named_cards_start_in_the_hand() {
    for seed in 0..20 {
        let named = vec![DRAW, DRAW, FIRE];
        let solo = idle().with_opening_hand(ME, named);
        let game = solo_game(seed, solo);
        let hand = |id| hand(&game, id).len();
        assert!(hand(DRAW) >= 2 && hand(FIRE) >= 1 && hand(BASIC) >= 1);
        assert_eq!(hand(DRAW) + hand(FIRE) + hand(BASIC), 7);
        let mut owned: Vec<CardId> = game.state.cards().iter().take(60).map(|c| c.id()).collect();
        owned.sort_unstable();
        let mut deck = setup(seed).decks[0].clone();
        deck.sort_unstable();
        assert_eq!(owned, deck);
    }
    let start = |cards| {
        let setup = setup(0).with_solo(idle().with_opening_hand(ME, cards));
        Game::new(catalog(), setup).unwrap_err()
    };
    assert_eq!(
        start(vec![FIRE; 7]),
        NewGameError::OpeningHandWithoutBasic(ME)
    );
    let lacking = NewGameError::OpeningHandNotInDeck {
        player: ME,
        id: CALL,
    };
    assert_eq!(start(vec![CALL]), lacking);
}

/// ドローのあとも、コインのあとも、戻して同じ手を選べば同じ結果になる。
#[test]
fn the_same_choices_after_a_rewind_give_the_same_game() {
    for (seed, chance) in [(3, ChanceMode::Internal), (4, ChanceMode::External)] {
        let config = GameConfig {
            chance,
            ..GameConfig::default()
        };
        let solo = SoloSetup::new().with_opponent(SoloOpponent::Manual);
        let setup = setup(seed).with_config(config).with_solo(solo);
        let mut game = Game::new(catalog(), setup).unwrap();
        let mut player = Player(usize::from(seed));
        // 行ったことを 1 つずつ覚えながら、終わりまで進める。
        let mut points = vec![game.clone()];
        for turn in 0..3000 {
            match game.waiting() {
                Waiting::Decision(_) => player.play(&mut game, 1),
                Waiting::Chance(node) => {
                    let outcomes = node.outcomes();
                    game.apply_chance(outcomes[turn % outcomes.len()]).unwrap();
                }
                Waiting::Finished(_) => break,
            }
            points.push(game.clone());
        }
        assert!(matches!(game.waiting(), Waiting::Finished(_)));
        let last = points.len() - 1;
        assert_eq!(step(&game), last);

        for to in (0..last).step_by(last / 12 + 1) {
            let mut back = game.clone();
            back.rewind(Rewind::To(to)).unwrap();
            assert_same_game(&back, &points[to]);
            let next = &points[to + 1].session.solo.as_ref().unwrap().steps[to];
            back.repeat(next).unwrap();
            assert_same_game(&back, &points[to + 1]);
        }
        // 1 つずつ戻す。終わった対戦からでも戻せる。
        for to in (last - 5..last).rev() {
            game.rewind(Rewind::Step).unwrap();
            assert_same_game(&game, &points[to]);
        }
        assert_eq!(game.solo().unwrap().rewinds, 5);
    }
}

#[test]
fn a_draw_can_be_undone_and_repeated() {
    let mut game = solo_game(2, idle().with_opening_hand(ME, vec![DRAW]));
    until_main_action(&mut game);
    // 先攻の最初の番は、サポートを使えない。
    apply(&mut game, ME, &[Choice::EndTurn]).unwrap();
    let before = game.clone();
    let card = hand(&game, DRAW)[0];
    apply(&mut game, ME, &[Choice::Play { card }]).unwrap();
    let after = game.clone();
    assert_ne!(
        after.observe(ME).player(ME).hand(),
        before.observe(ME).player(ME).hand()
    );
    game.rewind(Rewind::Step).unwrap();
    assert_same_game(&game, &before);
    apply(&mut game, ME, &[Choice::Play { card }]).unwrap();
    assert_same_game(&game, &after);
}

#[test]
fn rewinding_by_turns_skips_the_idle_opponent() {
    let mut game = solo_game(5, idle());
    assert_eq!(game.rewind(Rewind::Turn), Err(SoloError::NoSuchPoint));
    assert_eq!(game.rewind(Rewind::Step), Err(SoloError::NoSuchPoint));
    until_main_action(&mut game);
    let first = game.clone();
    apply(&mut game, ME, &[Choice::EndTurn]).unwrap();
    let third = game.clone();
    assert_eq!(game.solo().unwrap().turns.last().unwrap().turn, 3);
    let choices = game.view(ME, 0).choices;
    let mut choices = choices.iter().map(crate::ChoiceCopies::choice);
    let action = choices.find(|&choice| choice != Choice::EndTurn);
    apply(&mut game, ME, &[action.unwrap()]).unwrap();
    // 番の途中なら番の始め、番の始めなら前の番の始め。
    for point in [&third, &first] {
        game.rewind(Rewind::Turn).unwrap();
        assert_same_game(&game, point);
    }
    let now = step(&game);
    let before = game.clone();
    assert_eq!(game.rewind(Rewind::To(now)), Err(SoloError::NoSuchPoint));
    assert_eq!(game, before);
}

/// 山札を引けずに終わった番は、判断が出ていないので、番の始めに数えない。
#[test]
fn every_listed_turn_can_be_returned_to_after_a_deck_out() {
    for first in PlayerId::ALL {
        let mut game = solo_game(5, SoloSetup::new().with_first(first));
        until_main_action(&mut game);
        while game.waiting() == Waiting::Decision(ME) {
            apply(&mut game, ME, &[Choice::EndTurn]).unwrap();
        }
        // 先に引くプレイヤーの山札が、先に無くなる。
        let end = Waiting::Finished(crate::End::Win(first.opponent()));
        assert_eq!(game.waiting(), end);
        let last_turn = game.state.turn().unwrap().number();
        let turns = game.solo().unwrap().turns;
        assert!(turns.last().unwrap().turn < last_turn);
        for turn in turns.iter().rev().take(3) {
            let mut back = game.clone();
            back.rewind(Rewind::To(turn.step)).unwrap();
            assert_eq!(back.state.turn().unwrap().number(), turn.turn);
        }
    }
}

/// 戻す前に見た画面からの答えは、同じ判断にもどっても受け付けない。
#[test]
fn answers_from_before_a_rewind_are_stale() {
    let mut game = solo_game(6, idle());
    until_main_action(&mut game);
    let old = answer(&game, ME, &[Choice::EndTurn]);
    game.apply(ME, &old).unwrap();
    let undone = answer(&game, ME, &[Choice::EndTurn]);
    let events = game.view(ME, 0).events;
    let revisions = PlayerId::ALL.map(|me| game.revision(me));
    game.rewind(Rewind::Step).unwrap();
    for (me, before) in PlayerId::ALL.into_iter().zip(revisions) {
        assert!(game.revision(me) > before);
    }
    let current = game.revision(ME);
    for answer in [&old, &undone] {
        let reason = Refusal::Stale { current };
        assert_eq!(game.apply(ME, answer).unwrap_err().reason, reason);
    }
    let view = game.view(ME, 0);
    assert!(view.next_event < events.len());
    assert_eq!(view.events, events[..view.next_event]);

    // 捨てた出来事は、戻しても捨てたまま。
    apply(&mut game, ME, &[Choice::EndTurn]).unwrap();
    game.forget_events(ME, 10);
    game.rewind(Rewind::Step).unwrap();
    assert_eq!(game.view(ME, 0).events_from, 10);
}

#[test]
fn unseen_cards_can_be_shuffled_and_restored() {
    let mut game = solo_game(7, idle());
    assert_eq!(game.shuffle_unseen([1; 32]), Err(SoloError::NotMainAction));
    until_main_action(&mut game);
    let before = game.clone();
    let old = answer(&game, ME, &[Choice::EndTurn]);
    let mut drawn = Vec::new();
    for seed in 0..12 {
        let mut game = before.clone();
        game.shuffle_unseen([seed; 32]).unwrap();
        assert_eq!(game.observe(ME), before.observe(ME));
        assert!(matches!(
            game.apply(ME, &old).unwrap_err().reason,
            Refusal::Stale { .. }
        ));
        let mut undone = game.clone();
        undone.rewind(Rewind::Step).unwrap();
        assert_same_game(&undone, &before);

        // 並びを変えたことも記録に残り、保存と、その先から戻すときに使う。
        let shuffled = game.clone();
        apply(&mut game, ME, &[Choice::EndTurn]).unwrap();
        drawn.push(game.observe(ME).player(ME).hand().known().last().copied());
        game.rewind(Rewind::Step).unwrap();
        assert_same_game(&game, &shuffled);
    }
    drawn.sort_unstable_by_key(|card| card.map(|card| card.idx()));
    drawn.dedup();
    assert!(drawn.len() > 3, "{drawn:?}");
}

/// 指定した手札や引き直しは対戦の記録に書けないので、一人回しの記録は作らない。
#[test]
fn a_solo_game_has_no_replay() {
    let mut game = solo_game(8, idle());
    let not_recorded =
        |game: &Game| matches!(game.replay(catalog()), Err(ReplayError::NotRecorded));
    assert!(not_recorded(&game));
    until_main_action_of_anyone(&mut game);
    game.rewind(Rewind::Step).unwrap();
    assert!(not_recorded(&game));
    let saved = game.save().unwrap();
    assert!(not_recorded(&Game::restore(catalog(), &saved).unwrap()));
}

/// ふつうの対戦では、保存して再開しても、一人回しの操作は断る。
#[test]
fn an_ordinary_game_refuses_every_solo_operation() {
    let mut game = Game::new(catalog(), setup(8)).unwrap();
    until_main_action_of_anyone(&mut game);
    let saved = game.save().unwrap();
    assert!(!String::from_utf8(saved.clone()).unwrap().contains("solo"));
    for mut game in [game, Game::restore(catalog(), &saved).unwrap()] {
        let before = game.clone();
        assert_eq!(game.solo(), None);
        for to in [Rewind::Step, Rewind::Turn, Rewind::To(0)] {
            assert_eq!(game.rewind(to), Err(SoloError::NotSolo));
        }
        assert_eq!(game.shuffle_unseen([0; 32]), Err(SoloError::NotSolo));
        assert_eq!(game.view_both([0, 0]), Err(SoloError::NotSolo));
        assert_eq!(game, before);
    }
}

fn until_main_action_of_anyone(game: &mut Game) {
    while game.state.turn().is_none() {
        Player(1).play(game, 1);
    }
}

#[test]
fn both_seats_are_seen_in_a_solo_game() {
    let mut game = solo_game(9, idle());
    until_main_action(&mut game);
    let [own, other] = game.view_both([3, 5]).unwrap();
    assert_eq!(
        (own, other.clone()),
        (game.view(ME, 3), game.view(RIVAL, 5))
    );
    let hand = other.observation.player(RIVAL).hand();
    assert_eq!(usize::try_from(hand.count()).unwrap(), hand.known().len());
}

#[test]
fn a_saved_solo_game_can_still_be_rewound() {
    let mut game = solo_game(10, idle().with_opening_hand(ME, vec![DRAW]));
    until_main_action(&mut game);
    game.shuffle_unseen([3; 32]).unwrap();
    Player(3).play(&mut game, 12);
    game.forfeit(ME, ForfeitReason::Conceded);
    game.rewind(Rewind::Step).unwrap();
    let saved = game.save().unwrap();
    let mut restored = Game::restore(catalog(), &saved).unwrap();
    assert_eq!(restored, game);
    for to in [Rewind::Step, Rewind::Turn, Rewind::To(0)] {
        for game in [&mut game, &mut restored] {
            game.rewind(to).unwrap();
        }
        assert_eq!(restored, game);
    }

    // 記録が書き換えられていれば、戻せないだけで、対戦は変わらない。
    let text = String::from_utf8(saved).unwrap();
    let broken = text.replacen(r#"{"Shuffle""#, r#"{"Chance":"Heads"},{"Shuffle""#, 1);
    let mut broken = Game::restore(catalog(), broken.as_bytes()).unwrap();
    let before = broken.clone();
    assert_eq!(broken.rewind(Rewind::Step), Err(SoloError::BrokenRecord));
    assert_eq!(broken, before);
    let broken = text.replacen(r#""decks":[["#, r#""decks":[[999,"#, 1);
    let error = Game::restore(catalog(), broken.as_bytes()).unwrap_err();
    assert!(matches!(error, SaveError::State(_)), "{error}");
}
