//! C 言語から呼ぶ口。使い方と各関数の決まりは `include/ptcg.h` に書く。
//!
//! 状態は番号（ハンドル）で渡し、実体はこのクレートの表に置く。間違った番号や解放済みの番号を渡されても、
//! メモリには触れずにエラーにできる。panic は外に出さず、エラーコードにする。
//!
//! 1 つの対戦は両者の見えない情報を持つので、観測を返す関数は必ず見るプレイヤーを受け取る。両者のすべてが
//! 入るのは [`ptcg_game_save`] だけにする。

#![allow(
    clippy::missing_safety_doc,
    reason = "ポインターの決まりはどの関数も同じで、ptcg.h の先頭に書いた"
)]

mod cards;
mod error;
mod game;
mod handle;
mod info;
mod memory;
mod state;
mod status;

pub use cards::{
    ptcg_cards_deck_problems, ptcg_cards_free, ptcg_cards_from_json, ptcg_cards_is_supported,
    ptcg_cards_list,
};
pub use error::{Code, ptcg_last_error, ptcg_last_refusal};
pub use game::{
    ptcg_game_apply, ptcg_game_apply_chance, ptcg_game_choice_count, ptcg_game_choose,
    ptcg_game_forfeit, ptcg_game_forget_events, ptcg_game_free, ptcg_game_new, ptcg_game_observe,
    ptcg_game_preview, ptcg_game_restore, ptcg_game_save, ptcg_game_status, ptcg_game_view,
};
pub use handle::ptcg_live_objects;
pub use info::{
    ptcg_info_determinize, ptcg_info_free, ptcg_info_from_game, ptcg_info_from_situation,
    ptcg_info_from_state, ptcg_info_observe, ptcg_info_situation,
};
pub use memory::{Buffer, ptcg_buffer_free};
pub use state::{
    ptcg_state_apply_chance, ptcg_state_choose, ptcg_state_clone, ptcg_state_free, ptcg_state_new,
    ptcg_state_observe, ptcg_state_reseed, ptcg_state_status,
};
pub use status::{EndCode, Status, WaitingCode};

/// 関数と構造体の版。前の版を使うプログラムが動かなくなる変更をしたら上げる。
const ABI_VERSION: u32 = 1;

/// 関数と構造体の版。`ptcg.h` の `PTCG_ABI_VERSION` と比べる。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_abi_version() -> u32 {
    ABI_VERSION
}
