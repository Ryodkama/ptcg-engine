//! 対戦と探索を、C から呼ぶ関数だけで進める。

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "テストだけで使う関数にも許す"
)]

mod common;

use common::*;
use ptcg_ffi::*;
use serde_json::{Value, json};

const FINISHED: i32 = WaitingCode::Finished as i32;
const LIMIT: &str = r#"{"max_decisions":2000}"#;

fn save(game: u64) -> String {
    // SAFETY: `text` が、書ける場所を渡す。
    text(|out| unsafe { ptcg_game_save(game, out) }).unwrap()
}

fn restore(cards: u64, saved: &str) -> Result<u64, i32> {
    // SAFETY: 文字列と長さが合っている。
    handle(|out| unsafe { ptcg_game_restore(cards, chars(saved.as_bytes()), saved.len(), out) })
}

fn apply(game: u64, me: i32, answer: &Value) -> i32 {
    let answer = answer.to_string();
    // SAFETY: 文字列と長さが合っている。
    unsafe { ptcg_game_apply(game, me, chars(answer.as_bytes()), answer.len()) }
}

fn preview(game: u64, me: i32, answer: &Value) -> Result<String, i32> {
    let answer = answer.to_string();
    // SAFETY: 文字列と長さが合っている。
    text(|out| unsafe { ptcg_game_preview(game, me, chars(answer.as_bytes()), answer.len(), out) })
}

/// 画面が受け取る JSON から作った答え。
fn answer(view: &Value, turn: usize) -> Value {
    let choices = view["observation"]["decision"]["choices"]
        .as_array()
        .unwrap();
    let index = pick(turn, i32::try_from(choices.len()).unwrap());
    let choice = &choices[usize::try_from(index).unwrap()];
    json!({ "format": 16, "revision": view["revision"], "choices": [choice] })
}

#[test]
fn json_and_numbers_play_the_same_game() {
    let cards = cards();
    let (by_json, by_number) = (game(cards, LIMIT), game(cards, LIMIT));
    let fast = state(cards, LIMIT);
    // 始めた対戦は、カードの定義を解放しても続けられる。
    assert_eq!(ptcg_cards_free(cards), 0);
    for turn in 0.. {
        let now = game_status(by_json).unwrap();
        assert_eq!(now, game_status(by_number).unwrap());
        let quick = state_status(fast).unwrap();
        assert_eq!(
            Status {
                count: now.count,
                ..quick
            },
            now
        );
        if now.waiting == FINISHED {
            break;
        }
        let me = now.player;
        assert_eq!(now.count, -1);
        let mut count = -1;
        // SAFETY: 書ける場所を渡している。
        unsafe {
            assert_eq!(ptcg_game_choice_count(by_number, me, &raw mut count), 0);
            assert_eq!(count, quick.count);
            assert_eq!(ptcg_game_choice_count(by_number, 1 - me, &raw mut count), 0);
            assert_eq!(count, 0);
        }
        let seen = view(by_json, me, 0);
        assert_eq!(
            view(by_json, 1 - me, 0)["observation"]["decision"],
            Value::Null
        );
        for player in [0, 1] {
            let seen = view(by_json, player, 0);
            // SAFETY: `json` が、書ける場所を渡す。
            let observed = json(|out| unsafe { ptcg_game_observe(by_json, player, out) });
            assert_eq!(observed, seen["observation"]);
            assert_eq!(observe_state(fast, player), observed);
        }
        let index = pick(turn, count_of(&seen));
        assert_eq!(apply(by_json, me, &answer(&seen, turn)), 0);
        assert_eq!(ptcg_game_choose(by_number, me, index), 0);
        // SAFETY: NULL を渡してよい。
        let code = unsafe { ptcg_state_choose(fast, index, std::ptr::null_mut()) };
        assert_eq!(code, 0);
    }
    assert_eq!(save(by_json), save(by_number));
    assert_ne!(game_status(by_json).unwrap().end, 0);
    for game in [by_json, by_number] {
        assert_eq!(ptcg_game_free(game), 0);
    }
    assert_eq!(ptcg_state_free(fast), 0);
}

fn observe_state(state: u64, me: i32) -> Value {
    // SAFETY: `json` が、書ける場所を渡す。
    json(|out| unsafe { ptcg_state_observe(state, me, out) })
}

fn count_of(view: &Value) -> i32 {
    let choices = view["observation"]["decision"]["choices"].as_array();
    i32::try_from(choices.unwrap().len()).unwrap()
}

#[test]
fn a_refused_answer_tells_the_reason() {
    let cards = cards();
    let game = game(cards, "");
    let me = game_status(game).unwrap().player;
    let before = save(game);
    let seen = view(game, me, 0);
    let good = answer(&seen, 0);
    let refused = Code::Refused as i32;

    let mut stale = good.clone();
    stale["revision"] = json!(99);
    assert_eq!(apply(game, me, &stale), refused);
    let refusal: Value = serde_json::from_str(&last_refusal()).unwrap();
    let current = &seen["revision"];
    let expected = json!({ "index": 0, "reason": { "Stale": { "current": current } } });
    assert_eq!(refusal, expected);

    assert_eq!(ptcg_game_choose(game, 1 - me, 0), refused);
    assert!(last_refusal().contains("NotYourDecision"));
    assert_eq!(
        preview(
            game,
            me,
            &json!({ "format": 16, "revision": current, "choices": [] })
        )
        .map(|_| ()),
        Ok(())
    );
    assert_eq!(apply(game, me, &json!({ "choices": 1 })), Code::Data as i32);
    assert_eq!(last_refusal(), "");
    assert_eq!(ptcg_game_choose(game, me, 1000), Code::Argument as i32);
    assert_eq!(ptcg_game_choose(game, me, -1), Code::Argument as i32);
    assert_eq!(ptcg_game_apply_chance(game, 0), refused);
    assert_eq!(save(game), before);

    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_preview_shows_what_the_answer_will_do() {
    let cards = cards();
    let game = game(cards, "");
    let mut shown = 0;
    for turn in 0..60 {
        let now = game_status(game).unwrap();
        if now.waiting == FINISHED {
            break;
        }
        let me = now.player;
        let answer = answer(&view(game, me, 0), turn);
        let before = save(game);
        let preview = preview(game, me, &answer);
        assert_eq!(save(game), before);
        if preview.is_err() {
            assert_eq!(preview, Err(Code::Refused as i32));
            assert!(last_refusal().contains("CommitRequired"));
        }
        assert_eq!(apply(game, me, &answer), 0);
        if let Ok(preview) = preview {
            let preview: Value = serde_json::from_str(&preview).unwrap();
            let after = view(game, me, 0);
            assert_eq!(preview["observation"], after["observation"]);
            assert_eq!(preview["choices"], after["choices"]);
            shown += 1;
        }
    }
    assert!(shown > 0);
    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

type InfoFrom = unsafe extern "C" fn(u64, i32, *mut u64) -> i32;

#[test]
fn each_player_uses_their_own_deck() {
    let cards = cards();
    let decks = [deck_with(101), deck_with(102)];
    let start_both = |new: Start| start(new, cards, [&decks[0], &decks[1]], LIMIT).unwrap();
    let (game, state) = (start_both(ptcg_game_new), start_both(ptcg_state_new));
    let from: [(InfoFrom, u64); 2] = [(ptcg_info_from_game, game), (ptcg_info_from_state, state)];
    let mut checked = [0, 0];
    for turn in 0..100 {
        let now = state_status(state).unwrap();
        if now.waiting == FINISHED {
            break;
        }
        let me = now.player;
        let seat = usize::try_from(me).unwrap();
        for (info_from, handle_of) in from {
            // SAFETY: `handle` が、書ける場所を渡す。
            let Ok(info) = handle(|out| unsafe { info_from(handle_of, me, out) }) else {
                continue;
            };
            // SAFETY: `text` が、書ける場所を渡す。
            if let Ok(situation) = text(|out| unsafe { ptcg_info_situation(info, out) }) {
                let situation: Value = serde_json::from_str(&situation).unwrap();
                let list = situation["own"]["deck_list"].as_array().unwrap();
                let mut list: Vec<_> = list.iter().map(|id| id.as_u64().unwrap()).collect();
                list.sort_unstable();
                let mut own: Vec<_> = decks[seat].iter().copied().map(u64::from).collect();
                own.sort_unstable();
                assert_eq!(list, own);
                checked[seat] += 1;
            }
            assert_eq!(ptcg_info_free(info), 0);
        }
        let index = pick(turn, now.count);
        assert_eq!(ptcg_game_choose(game, me, index), 0);
        // SAFETY: NULL を渡してよい。
        let code = unsafe { ptcg_state_choose(state, index, std::ptr::null_mut()) };
        assert_eq!(code, 0);
    }
    assert!(checked.iter().all(|&count| count > 0), "{checked:?}");
    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_state_free(state), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_new_seed_changes_what_happens_next() {
    let cards = cards();
    let state = state(cards, LIMIT);
    // SAFETY: `handle` が、書ける場所を渡す。
    let info = handle(|out| unsafe { ptcg_info_from_state(state, 0, out) }).unwrap();
    let assumption = json!({ "opponent_deck_list": deck() }).to_string();
    let root = determinize(info, &assumption, SEED).unwrap();
    // 同じ番号を選び続けた、終わりの様子。
    let end = |seed: Option<u8>| {
        // SAFETY: `handle` が、書ける場所を渡す。
        let child = handle(|out| unsafe { ptcg_state_clone(root, out) }).unwrap();
        if let Some(seed) = seed {
            // SAFETY: 32 バイトを渡している。
            assert_eq!(unsafe { ptcg_state_reseed(child, [seed; 32].as_ptr()) }, 0);
        }
        play_out(child);
        let seen = [0, 1].map(|player| observe_state(child, player));
        assert_eq!(ptcg_state_free(child), 0);
        seen
    };
    assert_eq!(end(None), end(None));
    assert_eq!(end(Some(1)), end(Some(1)));
    assert_ne!(end(Some(1)), end(Some(2)));
    assert_ne!(end(Some(1)), end(None));
    assert_eq!(ptcg_info_free(info), 0);
    assert_eq!(ptcg_state_free(root), 0);
    assert_eq!(ptcg_state_free(state), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_saved_game_continues_and_can_be_given_up() {
    let cards = cards();
    let first = game(cards, "");
    for turn in 0..20 {
        let now = game_status(first).unwrap();
        let count = count_of(&view(first, now.player, 0));
        assert_eq!(ptcg_game_choose(first, now.player, pick(turn, count)), 0);
    }
    let saved = save(first);
    let second = restore(cards, &saved).unwrap();
    assert_eq!(save(second), saved);
    assert_eq!(restore(cards, "{}"), Err(Code::Data as i32));

    let events = view(second, 0, 0)["next_event"].as_u64().unwrap();
    assert!(events > 0);
    let events = usize::try_from(events).unwrap();
    assert_eq!(ptcg_game_forget_events(second, 0, events), 0);
    assert_eq!(view(second, 0, 0)["events_from"], json!(events));

    for (reason, name) in [(0, "Conceded"), (1, "TimeOut"), (2, "Other")] {
        let game = restore(cards, &saved).unwrap();
        assert_eq!(ptcg_game_forfeit(game, 1, 3), Code::Argument as i32);
        assert_eq!(ptcg_game_forfeit(game, 1, reason), 0);
        let now = game_status(game).unwrap();
        assert_eq!((now.end, now.winner), (EndCode::Forfeit as i32, 0));
        let waiting = &view(game, 0, 0)["waiting"];
        assert_eq!(waiting["Finished"]["Forfeit"]["reason"], json!(name));
        // 終わったあとは変わらない。
        assert_eq!(ptcg_game_forfeit(game, 0, 0), 0);
        assert_eq!(game_status(game).unwrap(), now);
        assert_eq!(ptcg_game_free(game), 0);
    }
    assert_eq!(ptcg_game_free(first), 0);
    assert_eq!(ptcg_game_free(second), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_search_uses_only_what_the_player_sees() {
    let cards = cards();
    let game = game(cards, "");
    let (mut searched, mut watched) = (0, 0);
    for turn in 0..60 {
        let now = game_status(game).unwrap();
        if now.waiting == FINISHED {
            break;
        }
        let me = now.player;
        let info_of = |player| {
            // SAFETY: `handle` が、書ける場所を渡す。
            handle(|out| unsafe { ptcg_info_from_game(game, player, out) })
        };
        // 答える番でないプレイヤーにも、本人に見えるものだけを渡す。
        if let Ok(info) = info_of(1 - me) {
            // SAFETY: `json` が、書ける場所を渡す。
            let observed = json(|out| unsafe { ptcg_info_observe(info, out) });
            assert_eq!(observed, view(game, 1 - me, 0)["observation"]);
            assert_eq!(ptcg_info_free(info), 0);
            watched += 1;
        }
        let info = info_of(me);
        if let Ok(info) = info {
            search(info, &view(game, me, 0)["observation"], me);
            searched += 1;
        } else {
            assert_eq!(info, Err(Code::Assumption as i32));
        }
        let count = count_of(&view(game, me, 0));
        assert_eq!(ptcg_game_choose(game, me, pick(turn, count)), 0);
    }
    assert!(searched > 10 && watched > 10, "{searched} {watched}");
    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

/// 1 つの判断で、すべての選択肢を複製して試す。
fn search(info: u64, seen: &Value, me: i32) {
    // SAFETY: `json` が、書ける場所を渡す。
    let observed = json(|out| unsafe { ptcg_info_observe(info, out) });
    assert_eq!(&observed, seen);
    let assumption = json!({ "opponent_deck_list": deck(), "chance": "external" }).to_string();
    let root = determinize(info, &assumption, SEED).unwrap();
    assert_eq!(ptcg_info_free(info), 0);
    let now = state_status(root).unwrap();
    assert_eq!(
        (now.player, now.count),
        (me, count_of(&json!({ "observation": seen })))
    );
    for index in 0..now.count {
        // SAFETY: `handle` が、書ける場所を渡す。
        let child = handle(|out| unsafe { ptcg_state_clone(root, out) }).unwrap();
        // SAFETY: 32 バイトを渡している。
        assert_eq!(unsafe { ptcg_state_reseed(child, [9; 32].as_ptr()) }, 0);
        // SAFETY: `status` が、書ける場所を渡す。
        let next = status(|out| unsafe { ptcg_state_choose(child, index, out) }).unwrap();
        assert_eq!(state_status(child).unwrap(), next);
        assert_eq!(ptcg_state_free(child), 0);
    }
    assert_eq!(state_status(root).unwrap(), now);
    assert_eq!(ptcg_state_free(root), 0);
}

#[test]
fn coins_come_from_outside_when_asked() {
    let cards = cards();
    let options = r#"{"max_decisions":2000,"chance":"external"}"#;
    let state = state(cards, options);
    // 準備のコインから、外で決める。
    let mut now = state_status(state).unwrap();
    let mut coins = 0;
    for turn in 0..2000 {
        if now.waiting == FINISHED {
            break;
        }
        let coin = now.waiting == WaitingCode::Chance as i32;
        let (step, wrong) = if coin {
            coins += 1;
            assert_eq!((now.player, now.count), (-1, 2));
            (
                ptcg_state_apply_chance as unsafe extern "C" fn(_, _, _) -> _,
                ptcg_state_choose as unsafe extern "C" fn(_, _, _) -> _,
            )
        } else {
            (ptcg_state_choose as _, ptcg_state_apply_chance as _)
        };
        let refused = Err(Code::Refused as i32);
        // SAFETY: `status` が、書ける場所を渡す。
        assert_eq!(status(|out| unsafe { wrong(state, 0, out) }), refused);
        let index = pick(turn, now.count);
        // SAFETY: 同上。
        now = status(|out| unsafe { step(state, index, out) }).unwrap();
    }
    assert!(coins > 0);
    // 本物の対戦として始めたものは、種だけで決まる。
    // SAFETY: 32 バイトを渡している。
    let code = unsafe { ptcg_state_reseed(state, SEED.as_ptr()) };
    assert_eq!(code, Code::Refused as i32);
    assert_eq!(ptcg_state_free(state), 0);

    let game = game(cards, options);
    assert_eq!(
        game_status(game).unwrap().waiting,
        WaitingCode::Chance as i32
    );
    assert_eq!(ptcg_game_apply_chance(game, 2), Code::Argument as i32);
    assert_eq!(ptcg_game_apply_chance(game, 0), 0);
    let waiting = &view(game, 0, 0)["events"];
    assert!(waiting.to_string().contains("Heads"), "{waiting}");
    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_situation_starts_a_search_without_the_game() {
    let cards = cards();
    let state = state(cards, "");
    let mut written = 0;
    for turn in 0..60 {
        let now = state_status(state).unwrap();
        if now.waiting == FINISHED {
            break;
        }
        // SAFETY: `handle` と `text` が、書ける場所を渡す。
        if let Ok(info) = handle(|out| unsafe { ptcg_info_from_state(state, now.player, out) }) {
            // SAFETY: 同上。
            let situation = text(|out| unsafe { ptcg_info_situation(info, out) });
            if let Ok(situation) = situation {
                written += 1;
                let (data, len) = (chars(situation.as_bytes()), situation.len());
                // SAFETY: 文字列と長さが合っている。
                let copy = handle(|out| unsafe { ptcg_info_from_situation(cards, data, len, out) });
                let copy = copy.unwrap();
                // SAFETY: `text` が、書ける場所を渡す。
                let again = text(|out| unsafe { ptcg_info_situation(copy, out) });
                assert_eq!(again.unwrap(), situation);
                assert_eq!(ptcg_info_free(copy), 0);
            } else {
                assert_eq!(situation, Err(Code::Assumption as i32));
            }
            assert_eq!(ptcg_info_free(info), 0);
        }
        let index = pick(turn, now.count);
        // SAFETY: NULL を渡してよい。
        let code = unsafe { ptcg_state_choose(state, index, std::ptr::null_mut()) };
        assert_eq!(code, 0);
    }
    assert!(written > 0);
    assert_eq!(ptcg_state_free(state), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_wrong_assumption_is_refused() {
    let cards = cards();
    let state = state(cards, "");
    // SAFETY: `handle` が、書ける場所を渡す。
    let info = handle(|out| unsafe { ptcg_info_from_state(state, 0, out) }).unwrap();
    let bad = [
        (json!({ "opponent_deck_list": [1, 2] }), Code::Deck),
        (json!({}), Code::Assumption),
        (
            json!({ "opponent_deck_list": deck(), "opponent_hand": [1] }),
            Code::Assumption,
        ),
        (json!({ "opponents_deck": deck() }), Code::Data),
    ];
    for (assumption, code) in bad {
        let made = determinize(info, &assumption.to_string(), SEED);
        assert_eq!(made, Err(code as i32), "{assumption}: {}", last_error());
    }
    assert_eq!(ptcg_info_free(info), 0);
    assert_eq!(ptcg_state_free(state), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn cards_are_listed_with_their_attacks() {
    let cards = cards();
    // SAFETY: `json` が、書ける場所を渡す。
    let list = json(|out| unsafe { ptcg_cards_list(cards, out) });
    let list = list.as_array().unwrap();
    let ids: Vec<_> = list
        .iter()
        .map(|card| card["id"].as_u64().unwrap())
        .collect();
    assert!(ids.is_sorted() && ids.contains(&1));
    assert_eq!(list[0]["name"], json!("ヒノコグマ"));
    let attack = &list[0]["attacks"][0];
    assert!(attack["name"].is_string() && attack["damage"].is_object());
    for (id, expected) in [(1, 1), (999_999, 0)] {
        let mut supported = -1;
        // SAFETY: 書ける場所を渡している。
        let code = unsafe { ptcg_cards_is_supported(cards, id, &raw mut supported) };
        assert_eq!(code, 0);
        assert_eq!(supported, expected);
    }
    let problems = |deck: &[u32]| {
        // SAFETY: デッキと枚数が合っている。
        json(|out| unsafe { ptcg_cards_deck_problems(cards, deck.as_ptr(), deck.len(), out) })
    };
    assert_eq!(problems(&deck()), json!([]));
    assert_eq!(
        problems(&deck()[1..]),
        json!(["デッキが 59 枚（60 枚にする）"])
    );
    assert_eq!(ptcg_cards_free(cards), 0);
}
