//! 使い終えたメモリが、すべて返っているかを確かめる。ほかのテストと混ざらないよう、1 つだけ置く。

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "テストだけで使う関数にも許す"
)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use common::*;
use ptcg_ffi::*;

/// 使っている量を数えて、中身は標準のものに任せる。
struct Counting;

static USED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: どの操作も、そのまま `System` に任せる。
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USED.fetch_add(layout.size(), Ordering::Relaxed);
        // SAFETY: 呼び出し側が、同じ決まりを守る。
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, data: *mut u8, layout: Layout) {
        USED.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: 同上。
        unsafe { System.dealloc(data, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// 始めてから終えるまでと、失敗する呼び出しを 1 回ずつ。
fn everything_once() {
    let cards = cards();
    let game = game(cards, "");
    assert!(ptcg_live_objects() >= 2);
    let me = game_status(game).unwrap().player;
    view(game, me, 0);
    // SAFETY: `text` と `handle` が、書ける場所を渡す。
    let saved = text(|out| unsafe { ptcg_game_save(game, out) }).unwrap();
    let (data, len) = (chars(saved.as_bytes()), saved.len());
    // SAFETY: 同上。文字列と長さが合っている。
    let restored = handle(|out| unsafe { ptcg_game_restore(cards, data, len, out) }).unwrap();
    // SAFETY: 同上。
    let info = handle(|out| unsafe { ptcg_info_from_game(game, me, out) }).unwrap();
    let assumption = serde_json::json!({ "opponent_deck_list": deck() }).to_string();
    let root = determinize(info, &assumption, SEED).unwrap();
    // SAFETY: 同上。
    let child = handle(|out| unsafe { ptcg_state_clone(root, out) }).unwrap();
    play_out(child);
    assert!(determinize(info, "{}", SEED).is_err());
    assert!(ptcg_game_choose(game, 1 - me, 0) != 0);
    assert!(!last_refusal().is_empty());
    free_a_copied_buffer_twice();
    assert_eq!(ptcg_info_free(info), 0);
    assert_eq!(ptcg_state_free(root), 0);
    assert_eq!(ptcg_state_free(child), 0);
    assert_eq!(ptcg_game_free(restored), 0);
    assert_eq!(ptcg_game_free(game), 0);
    assert_eq!(ptcg_cards_free(cards), 0);
}

/// 解放した場所を別のバッファが使い直すと見分けられないので、ほかのテストと並ばないここで確かめる。
fn free_a_copied_buffer_twice() {
    let mut buffer = EMPTY;
    // SAFETY: 書ける場所を渡している。
    unsafe {
        assert_eq!(ptcg_last_error(&raw mut buffer), 0);
        let mut copy = buffer;
        assert_eq!(ptcg_buffer_free(&raw mut buffer), 0);
        assert_eq!(ptcg_buffer_free(&raw mut copy), Code::Handle as i32);
    }
}

#[test]
fn everything_is_given_back() {
    // 1 回目に、使い続けるもの（最後のエラー、表など）がそろう。
    everything_once();
    assert_eq!(ptcg_live_objects(), 0);
    let used = USED.load(Ordering::Relaxed);
    for _ in 0..5 {
        everything_once();
    }
    assert_eq!(ptcg_live_objects(), 0);
    // テストの仕組みが別のスレッドで使う分だけは、違ってもよい。1 回分の漏れは、これより多い。
    let after = USED.load(Ordering::Relaxed);
    assert!(after.abs_diff(used) < 1024, "{used} -> {after}");
}
