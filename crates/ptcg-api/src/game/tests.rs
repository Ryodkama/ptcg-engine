use std::sync::Arc;

use ptcg_cards::CardDb;
use ptcg_engine::{Assumption, GameRng};
use serde_json::{Value, json};

use super::*;
use crate::{CardIdx, ChanceMode, DecisionKind, Zone};

pub(super) const BASIC: CardId = CardId(1);
pub(super) const FIRE: CardId = CardId(101);
const WATER: CardId = CardId(102);
pub(super) const CALL: CardId = CardId(201);
pub(super) const DRAW: CardId = CardId(202);
const BALL: CardId = CardId(203);

pub(super) fn catalog() -> Arc<dyn CardCatalog> {
    let json = include_str!("../../examples/json_table/cards.json");
    Arc::new(CardDb::from_json(json).unwrap())
}

pub(super) fn deck(cards: &[(usize, CardId)]) -> Vec<CardId> {
    let copies = |&(count, id): &(usize, CardId)| std::iter::repeat_n(id, count);
    cards.iter().flat_map(copies).collect()
}

pub(super) fn new_game(seed: u8, config: GameConfig) -> Game {
    let own = deck(&[(16, BASIC), (14, FIRE), (14, WATER), (6, DRAW), (10, BALL)]);
    let other = deck(&[(16, BASIC), (34, FIRE), (6, DRAW), (4, CALL)]);
    let setup = GameSetup::new([own, other], [seed; 32]).with_config(config);
    Game::new(catalog(), setup).unwrap()
}

/// 今の判断への答え。
pub(super) fn answer(game: &Game, me: PlayerId, choices: &[Choice]) -> Answer {
    Answer::new(game.revision(me), choices.to_vec())
}

pub(super) fn apply(game: &mut Game, me: PlayerId, choices: &[Choice]) -> Result<(), ApplyError> {
    game.apply(me, &answer(game, me, choices))
}

fn preview(game: &Game, me: PlayerId, choices: &[Choice]) -> Result<Preview, ApplyError> {
    game.preview(me, &answer(game, me, choices))
}

fn refused(index: usize, reason: Refusal) -> ApplyError {
    ApplyError { index, reason }
}

fn not_offered(choice: Choice) -> Refusal {
    Refusal::Choice(ChoiceError::NotOffered(choice))
}

/// 決まった順で答えを選ぶ。どの環境でも同じになる。
pub(super) struct Player(pub(super) usize);

impl Player {
    pub(super) fn pick(&mut self, game: &Game, me: PlayerId) -> Choice {
        let all = listed(&game.view(me, usize::MAX).choices);
        self.0 = self.0.wrapping_mul(6_364_136_223).wrapping_add(1_013_904);
        all[(self.0 >> 16) % all.len()]
    }

    /// 終わりまでか、`limit` 回答えるまで進める。
    pub(super) fn play(&mut self, game: &mut Game, limit: usize) {
        for _ in 0..limit {
            let Waiting::Decision(me) = game.waiting() else {
                return;
            };
            let choice = self.pick(game, me);
            apply(game, me, &[choice]).unwrap();
        }
    }
}

/// プレイヤー 0 が `card` を手札から使え、`also` が成り立つ、番の中の判断まで進める。
fn until_playable(card: CardId, also: impl Fn(&Game) -> bool) -> (Game, Choice) {
    for seed in 0..=u8::MAX {
        let mut game = new_game(seed, GameConfig::default());
        let mut player = Player(usize::from(seed));
        for _ in 0..60 {
            if let Some(choice) = playable(&game, card).filter(|_| also(&game)) {
                return (game, choice);
            }
            player.play(&mut game, 1);
        }
    }
    panic!("{card:?} を使える所が無い");
}

fn playable(game: &Game, id: CardId) -> Option<Choice> {
    let hand = hand(game, id);
    let decision = game.observe(PlayerId::P0).decision()?.clone();
    let mut choices = decision.choices().iter().copied();
    choices.find(|&choice| matches!(choice, Choice::Play { card } if hand.contains(&card)))
}

/// プレイヤー 0 の手札にある `id` のカード。
pub(super) fn hand(game: &Game, id: CardId) -> Vec<CardIdx> {
    let seen = game.observe(PlayerId::P0);
    let known = seen.player(PlayerId::P0).hand().known().iter();
    let same = known.filter(|card| card.id() == id);
    same.map(|card| card.idx()).collect()
}

fn listed(choices: &[ChoiceCopies]) -> Vec<Choice> {
    choices.iter().flat_map(|c| c.copies().to_vec()).collect()
}

/// 「ひきかえのボール」を使えて、水エネルギーが `waters` 枚以上手札にある対戦。
fn ball_game(waters: usize) -> (Game, Choice, Vec<Choice>) {
    let (game, play) = until_playable(BALL, |game| hand(game, WATER).len() >= waters);
    let cost = hand(&game, WATER).into_iter().map(Choice::Card).collect();
    (game, play, cost)
}

const ME: PlayerId = PlayerId::P0;

#[test]
fn a_whole_payment_is_applied_at_once() {
    let (mut game, play, waters) = ball_game(3);
    let before = game.clone();
    let from = game.view(ME, 0).next_event;
    let (first, last) = (waters[0], *waters.last().unwrap());

    // 1 つでも誤りがあれば、どれも行わない。
    for (choices, error) in [
        (vec![play, last, last], refused(2, not_offered(last))),
        (vec![play, last, play], refused(2, not_offered(play))),
        (vec![last], refused(0, not_offered(last))),
        (vec![], refused(0, Refusal::Empty)),
    ] {
        assert_eq!(apply(&mut game, ME, &choices), Err(error));
    }
    let error = apply(&mut game, ME.opponent(), &[play]).unwrap_err();
    assert_eq!(error, refused(0, Refusal::NotYourDecision));
    assert_eq!(game, before);

    apply(&mut game, ME, &[play, last, first]).unwrap();
    let left: Vec<Choice> = hand(&game, WATER).into_iter().map(Choice::Card).collect();
    assert_eq!(left, waters[1..waters.len() - 1]);
    let discarded = game.view(ME, from).events.into_iter().filter_map(|event| {
        let Event::CardMoved { card, to, .. } = event else {
            return None;
        };
        (to.zone == Zone::Discard).then_some(Choice::Card(card.idx()))
    });
    assert_eq!(discarded.collect::<Vec<_>>(), [last, first]);

    // 1 つずつ答えたときと、番号のほかは同じ対戦になる。
    let mut single = before;
    for choice in [play, last, first] {
        apply(&mut single, ME, &[choice]).unwrap();
    }
    assert_eq!(single.state, game.state);
    assert_eq!(single.session.events, game.session.events);
}

/// 選んだ列から途中の 1 枚を外しても、あとから選んだ 1 枚と順番が残る。
#[test]
fn a_draft_can_drop_any_of_its_picks() {
    let (game, play, waters) = ball_game(3);
    let before = game.clone();
    let shown = preview(&game, ME, &[play, waters[0]]).unwrap();
    let decision = shown.observation.decision().unwrap();
    assert!(matches!(decision.kind(), DecisionKind::UseCost { .. }));
    let picks = decision.picks();
    assert_eq!((picks.picked(), picks.min(), picks.max()), (1, 2, 2));
    assert!(!listed(&shown.choices).contains(&waters[0]));

    let shown = preview(&game, ME, &[play, waters[2]]).unwrap();
    let left = listed(&shown.choices);
    assert!(left.contains(&waters[0]) && left.contains(&waters[1]));
    assert!(!left.contains(&waters[2]) && !left.contains(&Choice::Done));
    // 空の列は、今の様子と同じ。
    let now = preview(&game, ME, &[]).unwrap();
    assert_eq!(now.observation, game.observe(ME));
    assert_eq!(game, before);
}

/// 引くカードや山札の中身を、確定せずには調べられない。
#[test]
fn nothing_new_is_shown_before_the_answers_are_final() {
    let (mut game, draw) = until_playable(DRAW, |_| true);
    let before = game.clone();
    let revealed = Err(refused(0, Refusal::CommitRequired));
    assert_eq!(preview(&game, ME, &[draw]).map(|_| ()), revealed);
    let more = [draw, Choice::EndTurn];
    assert_eq!(apply(&mut game, ME, &more), revealed);
    assert_eq!(game, before);
    // 最後の答えなら、引いてよい。
    apply(&mut game, ME, &[draw]).unwrap();

    let (game, play, cost) = ball_game(2);
    let error = preview(&game, ME, &[play, cost[0], cost[1]]).unwrap_err();
    assert_eq!(error, refused(2, Refusal::CommitRequired));
}

/// 山札の並びだけが違うとき、画面に出すものは、山札を見て選ぶ間も同じになる。
#[test]
fn a_searched_deck_is_listed_without_its_order() {
    let (mut game, play, cost) = ball_game(2);
    let mut other = reverse_deck(&game);
    assert_ne!(other, game);
    for game in [&mut game, &mut other] {
        apply(game, ME, &[play, cost[0], cost[1]]).unwrap();
    }
    assert_ne!(other, game);
    let shown = game.view(ME, 0);
    assert_eq!(other.view(ME, 0), shown);
    let copies = shown.choices.iter().map(ChoiceCopies::copies);
    let basics = copies.max_by_key(|c| c.len()).unwrap().to_vec();
    assert!(basics.len() > 1, "{basics:?}");

    // 相手には、選んでいることしか分からない。
    let rival = game.view(ME.opponent(), 0);
    assert!(rival.choices.is_empty() && rival.observation.decision().is_none());
    assert!(rival.observation.player(ME).deck().known().is_empty());

    // 選んだ 1 枚が手札に入る。
    let wanted = *basics.last().unwrap();
    apply(&mut game, ME, &[wanted]).unwrap();
    let basics = hand(&game, BASIC).into_iter().map(Choice::Card);
    assert!(basics.collect::<Vec<_>>().contains(&wanted));
}

/// プレイヤー 0 の山札を逆の順にした対戦。
fn reverse_deck(game: &Game) -> Game {
    let saved = String::from_utf8(game.save().unwrap()).unwrap();
    let (header, state) = saved.rsplit_once('\n').unwrap();
    let mut state: Value = serde_json::from_str(state).unwrap();
    let deck = state.pointer_mut("/players/0/deck").unwrap();
    let deck = deck.as_array_mut().unwrap();
    assert!(deck.len() > 1);
    deck.reverse();
    Game::restore(catalog(), format!("{header}\n{state}").as_bytes()).unwrap()
}

/// 相手だけが知ることを変えても、画面に出す JSON、先に試した結果、誤りは変わらない。
#[test]
fn what_only_the_opponent_knows_never_reaches_the_json() {
    let mut compared = 0;
    for seed in 0..12 {
        let mut game = new_game(seed, GameConfig::default());
        let mut player = Player(usize::from(seed));
        let mut rng = GameRng::from_seed([seed; 32]);
        for _ in 0..60 {
            for me in PlayerId::ALL {
                let Ok(set) = game.state.information_set(me) else {
                    continue;
                };
                // 相手が持ちうるカードを、本当のデッキとは違うものにする。
                let deck = deck(&[(16, BASIC), (20, FIRE), (14, WATER), (10, DRAW)]);
                let assumption = Assumption {
                    opponent_deck_list: Some(&deck),
                    ..Assumption::default()
                };
                let Ok(state) = set.determinize_with(&assumption, &mut rng) else {
                    continue;
                };
                let mut other = game.clone();
                other.state = state;
                other.result = other.state.step();
                assert_eq!(json(&other.view(me, 0)), json(&game.view(me, 0)));
                for choice in listed(&game.view(me, 0).choices) {
                    let ours = preview(&game, me, &[choice]);
                    assert_eq!(json(&preview(&other, me, &[choice])), json(&ours));
                    compared += 1;
                }
            }
            player.play(&mut game, 1);
        }
    }
    assert!(compared > 1000, "{compared}");
}

/// ベンチに出せるたねポケモンが残っていないと、その判断は飛ばす。どちらだったかは、相手には分からない。
#[test]
fn the_revision_does_not_count_the_opponents_decisions() {
    let decision = |game: &Game| {
        let Waiting::Decision(me) = game.waiting() else {
            panic!("{:?}", game.waiting());
        };
        (me, game.observe(me).decision().unwrap().kind())
    };
    let first = |game: &Game, me| [game.view(me, 0).choices[0].choice()];
    let mut answers = [0, 0];
    for seed in 0..40 {
        let mut game = new_game(seed, GameConfig::default());
        while decision(&game).1 != DecisionKind::SetupActive {
            let (me, _) = decision(&game);
            let choice = first(&game, me);
            apply(&mut game, me, &choice).unwrap();
        }
        // 両者がバトルポケモンを出す。引き直しで片方だけのときは、見たい場面にならない。
        let (me, _) = decision(&game);
        let choice = first(&game, me);
        apply(&mut game, me, &choice).unwrap();
        let (rival, kind) = decision(&game);
        if rival == me || kind != DecisionKind::SetupActive {
            continue;
        }
        let choice = first(&game, rival);
        apply(&mut game, rival, &choice).unwrap();

        let before = game.revision(rival);
        let asked = decision(&game) == (me, DecisionKind::SetupBench);
        if asked {
            apply(&mut game, me, &[Choice::Done]).unwrap();
        }
        answers[usize::from(asked)] += 1;
        assert_eq!(game.view(rival, 0).revision, before);
    }
    // 残っていたときも、いなかったときも試した。
    assert!(answers.iter().all(|&count| count > 0), "{answers:?}");
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap()
}

/// 相手が引いたカードは、枚数だけが分かる。
#[test]
fn the_opponents_draws_are_hidden_in_events() {
    let mut game = new_game(4, GameConfig::default());
    Player(4).play(&mut game, 80);
    let rival = ME.opponent();
    let events = game.view(ME, 0).events;
    let drawn = |event: &&Event| {
        if let Event::CardMoved { from, to, .. } | Event::HiddenCardMoved { from, to } = event {
            from.player == rival && from.zone == Zone::Deck && to.zone == Zone::Hand
        } else {
            false
        }
    };
    let drawn: Vec<&Event> = events.iter().filter(drawn).collect();
    assert!(drawn.len() > 7);
    let hidden = |event: &&Event| matches!(event, Event::HiddenCardMoved { .. });
    assert!(drawn.iter().all(hidden));
}

/// 画面が途中で落ちても、つなぎ直して、出来事を失わず、重ねずに読める。
#[test]
fn a_reconnected_screen_misses_nothing() {
    let mut game = new_game(5, GameConfig::default());
    let mut player = Player(5);
    let mut read: [Vec<Event>; 2] = Default::default();
    for turn in 0..200 {
        for (me, read) in PlayerId::ALL.into_iter().zip(&mut read) {
            // プレイヤー 1 は、ときどきしかつながらない。
            if me == PlayerId::P0 || turn % 7 == 0 {
                let view = game.view(me, read.len());
                assert_eq!(view, game.view(me, read.len()));
                assert_eq!(view.events_from, read.len());
                read.extend(view.events);
                assert_eq!(view.next_event, read.len());
            }
        }
        player.play(&mut game, 1);
    }
    for (me, mut read) in PlayerId::ALL.into_iter().zip(read) {
        read.extend(game.view(me, read.len()).events);
        assert_eq!(game.view(me, 0).events, read);
        // 捨てたことは、最初の番号で分かる。
        game.forget_events(me, 50);
        game.forget_events(me, 20);
        let view = game.view(me, 0);
        assert_eq!((view.events_from, view.next_event), (50, read.len()));
        assert_eq!(view.events, read[50..]);
        assert!(game.view(me, usize::MAX).events.is_empty());
    }
}

#[test]
fn only_an_answer_to_the_current_decision_is_accepted() {
    let mut game = new_game(1, GameConfig::default());
    let Waiting::Decision(me) = game.waiting() else {
        panic!("{:?}", game.waiting());
    };
    let first = answer(&game, me, &[game.view(me, 0).choices[0].choice()]);
    let before = game.clone();
    let mut old_screen = first.clone();
    old_screen.format = VIEW_FORMAT + 1;
    let format = Refusal::Format {
        expected: VIEW_FORMAT,
    };
    assert_eq!(game.apply(me, &old_screen), Err(refused(0, format)));
    let rival = apply(&mut game, me.opponent(), &first.choices);
    assert_eq!(rival, Err(refused(0, Refusal::NotYourDecision)));
    let wrong = apply(&mut game, me, &[Choice::EndTurn]);
    assert_eq!(wrong, Err(refused(0, not_offered(Choice::EndTurn))));
    let coin = game.apply_chance(ChanceOutcome::Heads);
    assert_eq!(coin, Err(ChoiceError::NotWaiting));
    assert_eq!(game, before);

    // 同じ答えが 2 度届いても、2 度目は行わない。
    game.apply(me, &first).unwrap();
    let after = game.clone();
    let stale = Refusal::Stale {
        current: game.revision(me),
    };
    assert_eq!(game.apply(me, &first), Err(refused(0, stale)));
    assert_eq!(game.preview(me, &first).unwrap_err(), refused(0, stale));
    assert_eq!(game, after);

    Player(1).play(&mut game, usize::MAX);
    assert!(matches!(game.waiting(), Waiting::Finished(_)));
    let late = apply(&mut game, me, &first.choices);
    assert_eq!(late, Err(refused(0, Refusal::NotYourDecision)));
}

#[test]
fn a_player_can_lose_outside_the_rules() {
    for (loser, reason) in [
        (PlayerId::P0, ForfeitReason::Conceded),
        (PlayerId::P1, ForfeitReason::TimeOut),
    ] {
        let mut game = new_game(2, GameConfig::default());
        Player(2).play(&mut game, 30);
        let revisions = PlayerId::ALL.map(|me| game.revision(me));
        assert!(game.forfeit(loser, reason));
        for (me, before) in PlayerId::ALL.into_iter().zip(revisions) {
            assert!(game.revision(me) > before);
        }
        let end = Waiting::Finished(End::Forfeit { loser, reason });
        for game in [
            &game,
            &Game::restore(catalog(), &game.save().unwrap()).unwrap(),
        ] {
            for me in PlayerId::ALL {
                let view = game.view(me, 0);
                assert_eq!(view.waiting, end);
                assert!(view.choices.is_empty() && view.observation.decision().is_none());
                let ended = Event::GameEnded {
                    outcome: Outcome::Win(loser.opponent()),
                };
                assert_eq!(view.events.last(), Some(&ended));
            }
        }
        let before = game.clone();
        assert!(!game.forfeit(loser.opponent(), ForfeitReason::Other));
        assert_eq!(game, before);
    }
}

/// 不具合の理由は、隠れたカードを指すことがあるので、画面には出さない。
#[test]
fn a_fault_is_shown_without_its_details() {
    let mut game = new_game(2, GameConfig::default());
    let reason = AbortReason::Internal(crate::InternalError::NoPokemonStats(DRAW));
    game.result = StepResult::Finished(Outcome::Aborted(reason));
    assert_eq!(game.view(ME, 0).waiting, Waiting::Finished(End::Fault));
    assert_eq!(game.fault(), Some(reason));
    game.result = StepResult::Finished(Outcome::Aborted(AbortReason::DecisionLimit));
    assert_eq!(game.waiting(), Waiting::Finished(End::LimitReached));
    assert_eq!(game.fault(), None);
}

#[test]
fn an_external_coin_is_waited_for() {
    let config = GameConfig {
        chance: ChanceMode::External,
        ..GameConfig::default()
    };
    let mut game = new_game(1, config);
    let Waiting::Chance(node) = game.waiting() else {
        panic!("{:?}", game.waiting());
    };
    game.apply_chance(node.outcomes()[0]).unwrap();
    assert!(matches!(game.waiting(), Waiting::Decision(_)));
}

#[test]
fn a_restored_game_continues_the_same_way() {
    let (mut searching, play, cost) = ball_game(2);
    apply(&mut searching, ME, &[play, cost[0]]).unwrap();
    let mut games = vec![searching];
    for answered in [0, 3, 40] {
        let mut game = new_game(9, GameConfig::default());
        Player(9).play(&mut game, answered);
        games.push(game);
    }
    for mut game in games {
        let mut restored = Game::restore(catalog(), &game.save().unwrap()).unwrap();
        for me in PlayerId::ALL {
            assert_eq!(restored.view(me, 0), game.view(me, 0));
        }
        Player(2).play(&mut game, usize::MAX);
        Player(2).play(&mut restored, usize::MAX);
        assert_eq!(restored, game);
    }
}

/// 手札で使う特性：使ったことは両者の [`View`] に出て、見た山札のカードは使った側にだけ出る。保存しても変わらない。
#[test]
fn an_ability_used_in_the_hand_is_seen_by_both_and_can_be_saved() {
    const WING: CardId = CardId(5);
    let json = include_str!("../../examples/json_table/cards.json");
    let wing = r#"{"v": 14, "cards": [
  {"kind": "pokemon", "id": 5, "name": "テストどり", "expansion": "SV1S", "regulations": [], "stage": "basic",
   "hp": 60, "type": "colorless", "weakness": null, "resistance": null, "retreat": 1, "attacks": [],
   "abilities": [{"name": "のぞき見", "text": "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。自分の山札を上から1枚見て、もとにもどす。"}],
   "evolves_from": null, "prizes": 1},"#;
    let json = json.replacen(r#"{"v": 14, "cards": ["#, wing, 1);
    let catalog: Arc<dyn CardCatalog> = Arc::new(CardDb::from_json(&json).unwrap());
    let decks = [
        deck(&[(20, BASIC), (20, WING), (20, FIRE)]),
        deck(&[(60, BASIC)]),
    ];
    let mut game = Game::new(catalog.clone(), GameSetup::new(decks, [3; 32])).unwrap();
    let choice = loop {
        let choices = listed(&game.view(ME, usize::MAX).choices);
        let mut uses = choices.into_iter();
        if let Some(choice) = uses.find(|choice| matches!(choice, Choice::UseAbility { .. })) {
            break choice;
        }
        Player(1).play(&mut game, 1);
    };
    let from = PlayerId::ALL.map(|me| game.view(me, 0).next_event);
    apply(&mut game, ME, &[choice]).unwrap();

    let restored = Game::restore(catalog, &game.save().unwrap()).unwrap();
    assert_eq!(restored, game);
    for (me, from) in PlayerId::ALL.into_iter().zip(from) {
        let view = restored.view(me, from);
        assert_eq!(view, game.view(me, from));
        let used = |event: &Event| matches!(event, Event::HandAbilityUsed { .. });
        assert_eq!(view.events.iter().filter(|event| used(event)).count(), 1);
        let shown = |event: &Event| matches!(event, Event::CardRevealed { .. });
        assert_eq!(view.events.iter().any(shown), me == ME);
        let known = view.observation.player(ME).deck().known();
        assert_eq!(known.len(), usize::from(me == ME));
    }
}

/// 前の形で保存した対戦も読める。
#[test]
fn saves_in_earlier_formats_can_be_read() {
    let mut game = new_game(9, GameConfig::default());
    Player(9).play(&mut game, 10);
    let saved = String::from_utf8(game.save().unwrap()).unwrap();
    assert!(saved.starts_with(r#"{"format":15"#) && !saved.contains("solo"));
    for format in 1..=14 {
        let old = saved.replacen(r#""format":15"#, &format!(r#""format":{format}"#), 1);
        assert_eq!(Game::restore(catalog(), old.as_bytes()).unwrap(), game);
    }
}

/// 今は出さない出来事と、今は無い項目を含む、前の形の保存も読める。
#[test]
fn a_save_with_abilities_that_negated_each_other_can_be_read() {
    let mut game = new_game(9, GameConfig::default());
    Player(9).play(&mut game, 60);
    let saved = String::from_utf8(game.save().unwrap()).unwrap();
    let mut lines: Vec<String> = saved.split('\n').map(str::to_owned).collect();
    let mut session: Value = serde_json::from_str(&lines[1]).unwrap();
    let kept = session["events"][0]["kept"].as_array_mut().unwrap();
    let attached = kept
        .iter()
        .find_map(|event| event.pointer("/EnergyAttached/pokemon"));
    let pokemon = attached.unwrap().clone();
    kept.push(json!({"AbilitiesNegatedEachOther": {"pokemon": [pokemon, pokemon]}}));
    session["reported_negations"] = json!([[0, 60]]);
    lines[0] = lines[0].replacen(r#""format":15"#, r#""format":8"#, 1);
    lines[1] = session.to_string();
    let restored = Game::restore(catalog(), lines.join("\n").as_bytes()).unwrap();
    let view = restored.view(PlayerId::P0, 0);
    let last = view.events.last().unwrap();
    assert!(matches!(last, Event::AbilitiesNegatedEachOther { .. }));
}

#[test]
fn a_save_that_does_not_fit_is_an_error() {
    let saved = new_game(1, GameConfig::default()).save().unwrap();
    let text = String::from_utf8(saved.clone()).unwrap();
    let version = format!(r#""version":"{}""#, env!("CARGO_PKG_VERSION"));
    for (from, to) in [
        (version.as_str(), r#""version":"0.0.0""#),
        (r#""format":15"#, r#""format":0"#),
        (r#""format":15"#, r#""format":16"#),
    ] {
        assert!(text.contains(from));
        let error = Game::restore(catalog(), text.replacen(from, to, 1).as_bytes()).unwrap_err();
        assert!(matches!(error, SaveError::Version { .. }), "{error}");
    }

    // HP が 1 枚だけ違う定義。
    let json = include_str!("../../examples/json_table/cards.json");
    let changed = json.replacen(r#""hp": 70"#, r#""hp": 80"#, 1);
    let changed = Arc::new(CardDb::from_json(&changed).unwrap());
    let error = Game::restore(changed, &saved).unwrap_err();
    assert!(matches!(error, SaveError::Cards), "{error}");

    let header = text.lines().next().unwrap();
    for bytes in ["", "{}", "{}\n{}", header] {
        let error = Game::restore(catalog(), bytes.as_bytes()).unwrap_err();
        assert!(matches!(error, SaveError::NotASave), "{error}");
    }
    let mut trailing = saved.clone();
    trailing.extend(b"{}");
    for bytes in [&saved[..saved.len() / 2], &trailing] {
        let error = Game::restore(catalog(), bytes).unwrap_err();
        assert!(matches!(error, SaveError::State(_)), "{error}");
    }
}
