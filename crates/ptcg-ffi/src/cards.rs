//! カードの定義。

use std::ffi::c_char;
use std::sync::Arc;

use ptcg_cards::{CardDb, DeckError};
use ptcg_engine::CardId;

use crate::error::{Code, Failure, run};
use crate::handle::CARDS;
use crate::memory::{self, Buffer, Out};

/// `deck` を対戦に使えるかを確かめる。`name` はエラーに書くデッキの呼び方。
pub(crate) fn check_deck(cards: &CardDb, name: &str, deck: &[CardId]) -> Result<(), Failure> {
    let checked = cards.check_deck(deck);
    checked.map_err(|error| Failure::new(Code::Deck, format!("{name}：{error}")))
}

/// carddata が書いた JSON を読む。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_cards_from_json(
    json: *const c_char,
    len: usize,
    out: *mut u64,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, json) = unsafe { (Out::new(out)?, memory::text(json, len)?) };
        let cards = CardDb::from_json(json).map_err(Failure::data)?;
        out.set(CARDS.insert(cards));
        Ok(())
    })
}

/// 解放する。このカードで始めた対戦は、続けて使える。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_cards_free(cards: u64) -> i32 {
    CARDS.free(cards)
}

/// すべてのカードの基本データを、ID の昇順の JSON の配列にする。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_cards_list(cards: u64, out: *mut Buffer) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        out.set(Buffer::json(&CARDS.get(cards)?.cards())?);
        Ok(())
    })
}

/// カードの効果がすべて書いてあれば 1、無いカードか、書いていない効果があれば 0。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_cards_is_supported(cards: u64, card_id: u32, out: *mut i32) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let supported = CARDS.get(cards)?.is_supported(CardId(card_id));
        out.set(i32::from(supported));
        Ok(())
    })
}

/// デッキの問題を、文の JSON の配列にする。対戦に使えるなら空の配列。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_cards_deck_problems(
    cards: u64,
    deck: *const u32,
    count: usize,
    out: *mut Buffer,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, deck) = unsafe { (Out::new(out)?, memory::deck(deck, count)?) };
        let cards: Arc<CardDb> = CARDS.get(cards)?;
        let problems = match cards.check_deck(&deck) {
            Ok(()) => Vec::new(),
            Err(DeckError(problems)) => problems.iter().map(ToString::to_string).collect(),
        };
        out.set(Buffer::json(&problems)?);
        Ok(())
    })
}
