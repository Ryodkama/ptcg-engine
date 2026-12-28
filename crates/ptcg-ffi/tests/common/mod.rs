//! C から呼ぶのと同じ関数を、テストで使いやすくする。

#![allow(dead_code, reason = "テストのファイルごとに、使うものが違う")]

use std::ffi::c_char;
use std::ptr;

use ptcg_ffi::*;
use serde_json::Value;

pub const CARDS: &str = include_str!("../../../ptcg-api/examples/json_table/cards.json");
pub const SEED: [u8; 32] = [7; 32];
/// `Buffer` の既定の値。`ptcg_buffer` を 0 で初期化したものに当たる。
pub const EMPTY: Buffer = Buffer {
    data: ptr::null(),
    len: 0,
    id: 0,
};

pub fn deck() -> Vec<u32> {
    deck_with(101)
}

/// 基本エネルギーが `energy` のデッキ。
pub fn deck_with(energy: u32) -> Vec<u32> {
    let cards = [
        (4, 1),
        (4, 2),
        (4, 4),
        (36, energy),
        (4, 201),
        (4, 202),
        (4, 203),
    ];
    let copies = cards.iter().flat_map(|&(n, id)| std::iter::repeat_n(id, n));
    copies.collect()
}

pub fn chars(text: &[u8]) -> *const c_char {
    text.as_ptr().cast()
}

/// バッファを写して、解放する。
pub fn take(mut buffer: Buffer) -> Vec<u8> {
    // SAFETY: 成功した関数が書いたバッファ。
    unsafe {
        let bytes = std::slice::from_raw_parts(buffer.data.cast::<u8>(), buffer.len).to_vec();
        assert_eq!(*buffer.data.add(buffer.len), 0);
        assert_eq!(ptcg_buffer_free(&raw mut buffer), 0);
        assert!(buffer.data.is_null());
        bytes
    }
}

/// `call` が書いた文字列。失敗したら、コード。
pub fn text(call: impl FnOnce(*mut Buffer) -> i32) -> Result<String, i32> {
    let mut out = EMPTY;
    match call(&raw mut out) {
        0 => Ok(String::from_utf8(take(out)).unwrap()),
        code => {
            assert!(out.data.is_null());
            Err(code)
        }
    }
}

pub fn json(call: impl FnOnce(*mut Buffer) -> i32) -> Value {
    let text = text(call).unwrap_or_else(|code| panic!("{code}: {}", last_error()));
    serde_json::from_str(&text).unwrap()
}

/// `call` が書いたハンドル。失敗したら、コード。
pub fn handle(call: impl FnOnce(*mut u64) -> i32) -> Result<u64, i32> {
    // 失敗したら 0 に書き直されることも確かめる。
    let mut out = u64::MAX;
    let code = call(&raw mut out);
    assert_eq!(code == 0, out != 0);
    if code == 0 { Ok(out) } else { Err(code) }
}

pub fn status(call: impl FnOnce(*mut Status) -> i32) -> Result<Status, i32> {
    let mut out = Status::default();
    match call(&raw mut out) {
        0 => Ok(out),
        code => Err(code),
    }
}

pub fn last_error() -> String {
    // SAFETY: `text` が、書ける場所を渡す。
    text(|out| unsafe { ptcg_last_error(out) }).unwrap()
}

pub fn last_refusal() -> String {
    // SAFETY: 同上。
    text(|out| unsafe { ptcg_last_refusal(out) }).unwrap()
}

pub fn cards() -> u64 {
    // SAFETY: 文字列と長さが合っている。
    handle(|out| unsafe { ptcg_cards_from_json(chars(CARDS.as_bytes()), CARDS.len(), out) })
        .unwrap()
}

pub type Start = unsafe extern "C" fn(
    u64,
    *const u32,
    usize,
    *const u32,
    usize,
    *const u8,
    *const c_char,
    usize,
    *mut u64,
) -> i32;

/// `ptcg_game_new` か `ptcg_state_new` で始める。
pub fn start(new: Start, cards: u64, decks: [&[u32]; 2], options: &str) -> Result<u64, i32> {
    let [deck0, deck1] = decks;
    let (json, json_len) = (chars(options.as_bytes()), options.len());
    // SAFETY: どのポインターも、長さと合っている。
    handle(|out| unsafe {
        new(
            cards,
            deck0.as_ptr(),
            deck0.len(),
            deck1.as_ptr(),
            deck1.len(),
            SEED.as_ptr(),
            json,
            json_len,
            out,
        )
    })
}

pub fn game(cards: u64, options: &str) -> u64 {
    start(ptcg_game_new, cards, [&deck(), &deck()], options).unwrap()
}

pub fn state(cards: u64, options: &str) -> u64 {
    start(ptcg_state_new, cards, [&deck(), &deck()], options).unwrap()
}

pub fn game_status(game: u64) -> Result<Status, i32> {
    // SAFETY: `status` が、書ける場所を渡す。
    status(|out| unsafe { ptcg_game_status(game, out) })
}

pub fn state_status(state: u64) -> Result<Status, i32> {
    // SAFETY: 同上。
    status(|out| unsafe { ptcg_state_status(state, out) })
}

pub fn view(game: u64, me: i32, from: usize) -> Value {
    // SAFETY: `json` が、書ける場所を渡す。
    json(|out| unsafe { ptcg_game_view(game, me, from, out) })
}

pub fn determinize(info: u64, assumption: &str, seed: [u8; 32]) -> Result<u64, i32> {
    let (data, len) = (chars(assumption.as_bytes()), assumption.len());
    // SAFETY: どのポインターも、長さと合っている。
    handle(|out| unsafe { ptcg_info_determinize(info, data, len, seed.as_ptr(), out) })
}

/// いつも同じように選ぶ番号。
pub fn pick(turn: usize, count: i32) -> i32 {
    i32::try_from(turn * 7 + 3).unwrap() % count
}

/// 状態を、番号だけで最後まで進める。
pub fn play_out(state: u64) -> Status {
    let mut now = state_status(state).unwrap();
    for turn in 0.. {
        let index = match now.waiting {
            3 => break,
            _ => pick(turn, now.count),
        };
        let step = match now.waiting {
            1 => ptcg_state_choose,
            _ => ptcg_state_apply_chance,
        };
        // SAFETY: `status` が、書ける場所を渡す。
        now = status(|out| unsafe { step(state, index, out) }).unwrap();
    }
    now
}
