//! 実際の対戦。`ptcg_api::Game` をそのまま使う。

use std::ffi::c_char;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};

use ptcg_api::{Answer, ForfeitReason, Game, GameSetup, Waiting};
use ptcg_cards::CardDb;
use ptcg_engine::{CardId, ChanceMode, GameConfig, RuleSet};
use serde::Deserialize;

use crate::cards::check_deck;
use crate::error::{Code, Failure, run};
use crate::handle::{CARDS, GAMES};
use crate::memory::{self, Buffer, Out};
use crate::status::{Status, count, pick, player};

/// 始めるときに渡す JSON。書かない項目は既定の値になる。
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Options {
    max_decisions: Option<NonZeroU32>,
    tiebreak: bool,
    rules: RuleSet,
    chance: ChanceMode,
}

/// 1 つの対戦と、そのカードの定義。
pub(crate) struct Match {
    pub(crate) cards: Arc<CardDb>,
    pub(crate) game: Game,
}

/// 確かめ終えた対戦の始め方。
pub(crate) struct Start {
    pub(crate) cards: Arc<CardDb>,
    pub(crate) decks: [Vec<CardId>; 2],
    pub(crate) seed: [u8; 32],
    pub(crate) config: GameConfig,
}

impl Start {
    pub(crate) fn new(
        cards: u64,
        decks: [Vec<CardId>; 2],
        seed: [u8; 32],
        options: &str,
    ) -> Result<Self, Failure> {
        let cards = CARDS.get(cards)?;
        for (name, deck) in ["プレイヤー 0 のデッキ", "プレイヤー 1 のデッキ"]
            .iter()
            .zip(&decks)
        {
            check_deck(&cards, name, deck)?;
        }
        let options = match options {
            "" => Options::default(),
            json => serde_json::from_str(json).map_err(Failure::data)?,
        };
        let config = GameConfig {
            max_decisions: options.max_decisions.map(NonZeroU32::get),
            tiebreak: options.tiebreak,
            rules: options.rules,
            chance: options.chance,
        };
        Ok(Self {
            cards,
            decks,
            seed,
            config,
        })
    }
}

/// デッキを確かめて対戦を始め、最初の判断まで進める。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_new(
    cards: u64,
    deck0: *const u32,
    count0: usize,
    deck1: *const u32,
    count1: usize,
    seed: *const u8,
    options: *const c_char,
    options_len: usize,
    out: *mut u64,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, decks, seed, options) = unsafe {
            (
                Out::new(out)?,
                [memory::deck(deck0, count0)?, memory::deck(deck1, count1)?],
                memory::seed(seed)?,
                memory::text(options, options_len)?,
            )
        };
        let start = Start::new(cards, decks, seed, options)?;
        let setup = GameSetup::new(start.decks, start.seed).with_config(start.config);
        let cards = start.cards;
        let game = Game::new(cards.clone(), setup).map_err(|e| Failure::new(Code::Deck, e))?;
        out.set(GAMES.insert(Mutex::new(Match { cards, game })));
        Ok(())
    })
}

/// 終える。途中でもよい。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_game_free(game: u64) -> i32 {
    GAMES.free(game)
}

/// 何を待っているか。両者に見せてよいことだけ。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_status(game: u64, out: *mut Status) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let status = GAMES.read(game, |Match { game, .. }| {
            Ok(Status::new(&game.waiting(), None))
        })?;
        out.set(status);
        Ok(())
    })
}

/// `me` の画面に出すもの（`ptcg_api::View`）の JSON。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_view(
    game: u64,
    me: i32,
    from_event: usize,
    out: *mut Buffer,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let me = player(me)?;
        let view = GAMES.read(game, |Match { game, .. }| Ok(game.view(me, from_event)))?;
        out.set(Buffer::json(&view)?);
        Ok(())
    })
}

/// `me` の観測の JSON。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_observe(game: u64, me: i32, out: *mut Buffer) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let me = player(me)?;
        let observation = GAMES.read(game, |Match { game, .. }| Ok(game.observe(me)))?;
        out.set(Buffer::json(&observation)?);
        Ok(())
    })
}

fn parse_answer(json: &str) -> Result<Answer, Failure> {
    serde_json::from_str(json).map_err(Failure::data)
}

/// `me` が答えたあとの様子（`ptcg_api::Preview`）の JSON。対戦は変えない。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_preview(
    game: u64,
    me: i32,
    answer: *const c_char,
    answer_len: usize,
    out: *mut Buffer,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, answer) = unsafe { (Out::new(out)?, memory::text(answer, answer_len)?) };
        let (me, answer) = (player(me)?, parse_answer(answer)?);
        let preview = GAMES.read(game, |Match { game, .. }| Ok(game.preview(me, &answer)?))?;
        out.set(Buffer::json(&preview)?);
        Ok(())
    })
}

/// `me` の答え（`ptcg_api::Answer` の JSON）で進める。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_apply(
    game: u64,
    me: i32,
    answer: *const c_char,
    answer_len: usize,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let answer = unsafe { memory::text(answer, answer_len)? };
        let (me, answer) = (player(me)?, parse_answer(answer)?);
        GAMES.write(game, |Match { game, .. }| Ok(game.apply(me, &answer)?))
    })
}

/// `me` が今選べる答えの数。`me` の判断でなければ 0。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_choice_count(game: u64, me: i32, out: *mut i32) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let me = player(me)?;
        let observation = GAMES.read(game, |Match { game, .. }| Ok(game.observe(me)))?;
        let choices = observation.decision().map_or(0, |d| d.choices().len());
        out.set(count(choices));
        Ok(())
    })
}

/// `me` が、選択肢の番号で答える。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_game_choose(game: u64, me: i32, index: i32) -> i32 {
    run(|| {
        let me = player(me)?;
        GAMES.write(game, |Match { game, .. }| {
            let observation = game.observe(me);
            let choices = match observation.decision() {
                Some(decision) => vec![pick(decision.choices(), index)?],
                None => Vec::new(),
            };
            Ok(game.apply(me, &Answer::new(game.revision(me), choices))?)
        })
    })
}

/// コインの結果を、番号で与える。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_game_apply_chance(game: u64, outcome: i32) -> i32 {
    run(|| {
        GAMES.write(game, |Match { game, .. }| {
            let Waiting::Chance(node) = game.waiting() else {
                return Err(Failure::new(Code::Refused, "コインの結果を待っていない"));
            };
            let outcome = pick(node.outcomes(), outcome)?;
            game.apply_chance(outcome).map_err(Failure::internal)
        })
    })
}

/// ルールの外の理由で、`loser` の負けにする。もう終わっていれば何もしない。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_game_forfeit(game: u64, loser: i32, reason: i32) -> i32 {
    run(|| {
        let loser = player(loser)?;
        let reason = match reason {
            0 => ForfeitReason::Conceded,
            1 => ForfeitReason::TimeOut,
            2 => ForfeitReason::Other,
            other => return Err(Failure::argument(format!("理由 {other} は無い"))),
        };
        GAMES.write(game, |Match { game, .. }| {
            game.forfeit(loser, reason);
            Ok(())
        })
    })
}

/// `me` の出来事のうち、`before` 番目より前のものを捨てる。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_game_forget_events(game: u64, me: i32, before: usize) -> i32 {
    run(|| {
        let me = player(me)?;
        GAMES.write(game, |Match { game, .. }| {
            game.forget_events(me, before);
            Ok(())
        })
    })
}

/// 保存する。両者の見えない情報も入るので、プレイヤーに渡さない。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_save(game: u64, out: *mut Buffer) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let saved = GAMES.read(game, |Match { game, .. }| {
            game.save().map_err(Failure::internal)
        })?;
        out.set(Buffer::new(saved));
        Ok(())
    })
}

/// 保存した対戦の続きを始める。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_game_restore(
    cards: u64,
    saved: *const c_char,
    len: usize,
    out: *mut u64,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, saved) = unsafe { (Out::new(out)?, memory::bytes(saved, len)?) };
        let cards = CARDS.get(cards)?;
        let game = Game::restore(cards.clone(), saved).map_err(Failure::data)?;
        out.set(GAMES.insert(Mutex::new(Match { cards, game })));
        Ok(())
    })
}
