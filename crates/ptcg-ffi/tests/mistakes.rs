//! 誤った引数とハンドルが、異常終了でなくエラーになるかを確かめる。

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "テストだけで使う関数にも許す"
)]

mod common;

use std::ptr;
use std::thread;

use common::*;
use ptcg_ffi::*;

const ARGUMENT: i32 = Code::Argument as i32;
const HANDLE: i32 = Code::Handle as i32;
const DATA: i32 = Code::Data as i32;
const DECK: i32 = Code::Deck as i32;

/// ハンドルを使うすべての関数を `handle` で呼び、コードを集める。
fn call_all(handle: u64) -> Vec<(&'static str, i32)> {
    let (mut buffer, mut other, mut number) = (EMPTY, 0, 0);
    let (buffer, other, number) = (&raw mut buffer, &raw mut other, &raw mut number);
    let mut status = Status::default();
    let status = &raw mut status;
    let deck = deck();
    let (deck, count) = (deck.as_ptr(), deck.len());
    let (seed, none) = (SEED.as_ptr(), ptr::null());
    let answer = r#"{"format":15,"revision":0,"choices":[]}"#;
    let (json, len) = (chars(answer.as_bytes()), answer.len());
    let object = chars(b"{}");
    // SAFETY: どのポインターも、長さと合っている。
    unsafe {
        vec![
            ("cards_list", ptcg_cards_list(handle, buffer)),
            (
                "cards_is_supported",
                ptcg_cards_is_supported(handle, 1, number),
            ),
            (
                "cards_deck_problems",
                ptcg_cards_deck_problems(handle, deck, count, buffer),
            ),
            (
                "game_new",
                ptcg_game_new(handle, deck, count, deck, count, seed, none, 0, other),
            ),
            ("game_status", ptcg_game_status(handle, status)),
            ("game_view", ptcg_game_view(handle, 0, 0, buffer)),
            ("game_observe", ptcg_game_observe(handle, 0, buffer)),
            (
                "game_preview",
                ptcg_game_preview(handle, 0, json, len, buffer),
            ),
            ("game_apply", ptcg_game_apply(handle, 0, json, len)),
            (
                "game_choice_count",
                ptcg_game_choice_count(handle, 0, number),
            ),
            ("game_choose", ptcg_game_choose(handle, 0, 0)),
            ("game_apply_chance", ptcg_game_apply_chance(handle, 0)),
            ("game_forfeit", ptcg_game_forfeit(handle, 0, 0)),
            ("game_forget_events", ptcg_game_forget_events(handle, 0, 0)),
            ("game_save", ptcg_game_save(handle, buffer)),
            ("game_restore", ptcg_game_restore(handle, json, len, other)),
            ("info_from_game", ptcg_info_from_game(handle, 0, other)),
            ("info_from_state", ptcg_info_from_state(handle, 0, other)),
            (
                "info_from_situation",
                ptcg_info_from_situation(handle, object, 2, other),
            ),
            ("info_observe", ptcg_info_observe(handle, buffer)),
            ("info_situation", ptcg_info_situation(handle, buffer)),
            (
                "info_determinize",
                ptcg_info_determinize(handle, object, 2, seed, other),
            ),
            (
                "state_new",
                ptcg_state_new(handle, deck, count, deck, count, seed, none, 0, other),
            ),
            ("state_clone", ptcg_state_clone(handle, other)),
            ("state_status", ptcg_state_status(handle, status)),
            ("state_choose", ptcg_state_choose(handle, 0, status)),
            (
                "state_apply_chance",
                ptcg_state_apply_chance(handle, 0, status),
            ),
            ("state_reseed", ptcg_state_reseed(handle, seed)),
            ("state_observe", ptcg_state_observe(handle, 0, buffer)),
        ]
    }
}

type Free = extern "C" fn(u64) -> i32;
const FREES: [Free; 4] = [
    ptcg_cards_free,
    ptcg_game_free,
    ptcg_info_free,
    ptcg_state_free,
];

#[test]
fn unknown_and_freed_handles_are_errors() {
    let cards = cards();
    let state = state(cards, "");
    for handle in [0, u64::MAX, state] {
        if handle == state {
            assert_eq!(ptcg_state_free(state), 0);
        }
        for (name, code) in call_all(handle) {
            assert_eq!(code, HANDLE, "{name}");
        }
        for free in FREES {
            // 0 の解放は、何もしない。
            assert_eq!(free(handle), if handle == 0 { 0 } else { HANDLE });
        }
    }
    assert!(last_error().contains("ハンドル"));
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn a_handle_of_another_kind_is_an_error() {
    let cards = cards();
    let game = game(cards, "");
    let state = state(cards, "");
    // SAFETY: `handle` が、書ける場所を渡す。
    let info = handle(|out| unsafe { ptcg_info_from_state(state, 0, out) }).unwrap();
    for (index, right) in [cards, game, info, state].into_iter().enumerate() {
        for (other, free) in FREES.into_iter().enumerate() {
            if index != other {
                assert_eq!(free(right), HANDLE);
            }
        }
    }
    assert_eq!(state_status(game), Err(HANDLE));
    for (handle, free) in [cards, game, info, state].into_iter().zip(FREES) {
        assert_eq!(free(handle), 0);
        assert_eq!(free(handle), HANDLE);
    }
}

#[test]
fn null_and_bad_text_are_errors() {
    let cards = cards();
    let game = game(cards, "");
    let state = state(cards, "");
    let deck = deck();
    let (data, count) = (deck.as_ptr(), deck.len());
    let null = ptr::null_mut();
    let mut out = 0;
    let out = &raw mut out;
    // SAFETY: NULL のほかのポインターは、長さと合っている。
    unsafe {
        assert_eq!(ptcg_last_error(null), ARGUMENT);
        assert_eq!(ptcg_cards_from_json(ptr::null(), 5, out), ARGUMENT);
        assert_eq!(ptcg_cards_from_json(ptr::null(), 0, out), DATA);
        assert_eq!(ptcg_cards_from_json(chars(b"\xff"), 1, out), ARGUMENT);
        assert_eq!(
            ptcg_cards_from_json(chars(b"{}"), 2, ptr::null_mut()),
            ARGUMENT
        );
        assert_eq!(ptcg_cards_list(cards, null), ARGUMENT);
        assert_eq!(
            ptcg_cards_deck_problems(cards, data, usize::MAX, null),
            ARGUMENT
        );
        let mut problems = EMPTY;
        let huge = ptcg_cards_deck_problems(cards, data, usize::MAX, &raw mut problems);
        assert_eq!(huge, ARGUMENT);
        let seed = SEED.as_ptr();
        let none = ptr::null();
        let odd = data.cast::<u8>().add(1).cast::<u32>();
        for (deck0, count0, seed, options, code) in [
            (none, 60, seed, "", ARGUMENT),
            (none, 0, seed, "", DECK),
            (odd, 59, seed, "", ARGUMENT),
            (data, 59, seed, "", DECK),
            (data, count, ptr::null(), "", ARGUMENT),
            (data, count, seed, "{", DATA),
            (data, count, seed, r#"{"max_decisions":0}"#, DATA),
            (data, count, seed, r#"{"max_decision":1}"#, DATA),
        ] {
            let (json, len) = (chars(options.as_bytes()), options.len());
            for new in [ptcg_game_new, ptcg_state_new] {
                let made = new(cards, deck0, count0, data, count, seed, json, len, out);
                assert_eq!(made, code, "{options}");
                assert_eq!(*out, 0);
            }
        }
        assert_eq!(ptcg_game_status(game, ptr::null_mut()), ARGUMENT);
        assert_eq!(ptcg_state_clone(state, ptr::null_mut()), ARGUMENT);
        assert_eq!(ptcg_state_reseed(state, ptr::null()), ARGUMENT);
        for player in [-1, 2] {
            let mut buffer = EMPTY;
            assert_eq!(ptcg_game_view(game, player, 0, &raw mut buffer), ARGUMENT);
            assert_eq!(ptcg_state_observe(state, player, &raw mut buffer), ARGUMENT);
            assert_eq!(ptcg_game_choose(game, player, 0), ARGUMENT);
        }
        for index in [-1, i32::MAX] {
            assert_eq!(ptcg_state_choose(state, index, ptr::null_mut()), ARGUMENT);
        }
    }
    // 誤って呼んだあとも、続けて使える。
    assert_eq!(
        state_status(state).unwrap().waiting,
        WaitingCode::Decision as i32
    );
    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_state_free(state), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

#[test]
fn freeing_a_buffer_twice_or_a_foreign_one_is_harmless() {
    let cards = cards();
    let mut buffer = EMPTY;
    let mut local = Buffer {
        data: chars(b"mine"),
        len: 4,
        id: 0,
    };
    // SAFETY: 書ける場所を渡している。
    unsafe {
        assert_eq!(ptcg_last_error(&raw mut buffer), 0);
        assert_eq!(ptcg_buffer_free(&raw mut buffer), 0);
        // 1 度目で空になっている。
        assert_eq!(ptcg_buffer_free(&raw mut buffer), 0);
        assert_eq!(ptcg_buffer_free(&raw mut local), HANDLE);
        // ハンドルの番号とも重ならない。
        local.id = cards;
        assert_eq!(ptcg_buffer_free(&raw mut local), HANDLE);
        assert_eq!(ptcg_cards_free(cards), 0);
        assert_eq!(ptcg_buffer_free(ptr::null_mut()), 0);
    }
}

#[test]
fn an_old_copy_never_frees_a_newer_buffer() {
    let mut old = EMPTY;
    // SAFETY: 書ける場所を渡している。
    unsafe {
        assert_eq!(ptcg_last_error(&raw mut old), 0);
        let copy = old;
        assert_eq!(ptcg_buffer_free(&raw mut old), 0);
        let mut newer = [EMPTY; 32];
        for buffer in &mut newer {
            assert_eq!(ptcg_last_error(buffer), 0);
            // 新しいバッファが、古い写しと同じ場所を使い直しているとき。
            let mut same_place = Buffer {
                data: buffer.data,
                ..copy
            };
            assert_eq!(ptcg_buffer_free(&raw mut same_place), HANDLE);
        }
        for buffer in &mut newer {
            assert_eq!(ptcg_buffer_free(buffer), 0);
        }
    }
}

#[test]
fn threads_share_a_game_and_free_it_once() {
    let cards = cards();
    let state = state(cards, r#"{"max_decisions":2000}"#);
    let freed = thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|worker| {
                scope.spawn(move || {
                    for turn in 0..200 {
                        let Ok(now) = state_status(state) else {
                            break;
                        };
                        // 間に別のスレッドが進めて、番号が無くなることもある。
                        let index = pick(turn, now.count.max(1));
                        // SAFETY: NULL を渡してよい。
                        let code = unsafe { ptcg_state_choose(state, index, ptr::null_mut()) };
                        assert_ne!(code, Code::Internal as i32);
                        if turn == 150 + worker {
                            break;
                        }
                    }
                    i32::from(ptcg_state_free(state) == 0)
                })
            })
            .collect();
        workers.into_iter().map(|w| w.join().unwrap()).sum::<i32>()
    });
    assert_eq!(freed, 1);
    assert_eq!(ptcg_cards_free(cards), 0);
}
