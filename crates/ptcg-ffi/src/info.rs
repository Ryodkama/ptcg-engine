//! 1 人のプレイヤーに見えるものだけの情報と、見えないカードの仮定。

use std::ffi::c_char;
use std::sync::{Arc, Mutex};

use ptcg_cards::CardDb;
use ptcg_engine::{
    Assumption, CardId, CardInstance, ChanceMode, Contents, GameConfig, GameRng, InformationSet,
    Situation,
};
use serde::Deserialize;

use crate::cards::check_deck;
use crate::error::{Code, Failure, run};
use crate::game::Match;
use crate::handle::{CARDS, GAMES, INFOS, STATES};
use crate::memory::{self, Buffer, Out};
use crate::state::State;
use crate::status::player;

/// 見えないカードの仮定の JSON。書かない所は無作為に決める。名前は `ptcg-py` と同じ。
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Hypothesis {
    opponent_deck_list: Option<Vec<CardId>>,
    own_deck: Option<Vec<CardId>>,
    own_prizes: Option<Vec<CardId>>,
    opponent_deck: Option<Vec<CardId>>,
    opponent_prizes: Option<Vec<CardId>>,
    opponent_hand: Option<Vec<CardId>>,
    opponent_active: Option<Vec<CardId>>,
    opponent_bench: Option<Vec<CardId>>,
    ordered: Vec<OrderedZone>,
    chance: ChanceMode,
}

/// 並びも書いたとおりにする所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum OrderedZone {
    OwnDeck,
    OwnPrizes,
    OpponentDeck,
    OpponentPrizes,
}

impl Hypothesis {
    fn assumption(&self) -> Assumption<'_> {
        Assumption {
            opponent_deck_list: self.opponent_deck_list.as_deref(),
            own_deck: self.contents(self.own_deck.as_deref(), OrderedZone::OwnDeck),
            own_prizes: self.contents(self.own_prizes.as_deref(), OrderedZone::OwnPrizes),
            opponent_deck: self.contents(self.opponent_deck.as_deref(), OrderedZone::OpponentDeck),
            opponent_prizes: self
                .contents(self.opponent_prizes.as_deref(), OrderedZone::OpponentPrizes),
            opponent_hand: self.opponent_hand.as_deref(),
            opponent_active: self.opponent_active.as_deref(),
            opponent_bench: self.opponent_bench.as_deref(),
        }
    }

    fn contents<'a>(&self, cards: Option<&'a [CardId]>, zone: OrderedZone) -> Contents<'a> {
        match cards {
            None => Contents::Sampled,
            Some(cards) if self.ordered.contains(&zone) => Contents::InOrder(cards),
            Some(cards) => Contents::AnyOrder(cards),
        }
    }
}

/// 見えるものだけの情報と、仮定したデッキを確かめるためのカードの定義。
pub(crate) struct Info {
    cards: Arc<CardDb>,
    set: InformationSet,
}

fn assumption_failure(error: impl std::fmt::Display) -> Failure {
    Failure::new(Code::Assumption, error)
}

/// `me` に見えるものだけを、実際の対戦から取り出す。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_info_from_game(game: u64, me: i32, out: *mut u64) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let me = player(me)?;
        let info = GAMES.read(game, |Match { cards, game }| {
            let set = game.information_set(me).map_err(assumption_failure)?;
            let cards = cards.clone();
            Ok(Info { cards, set })
        })?;
        out.set(INFOS.insert(info));
        Ok(())
    })
}

/// `me` に見えるものだけを、探索の状態から取り出す。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_info_from_state(state: u64, me: i32, out: *mut u64) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let me = player(me)?;
        let info = STATES.read(state, |state| {
            let set = state
                .state
                .information_set(me)
                .map_err(assumption_failure)?;
            let cards = state.cards.clone();
            Ok(Info { cards, set })
        })?;
        out.set(INFOS.insert(info));
        Ok(())
    })
}

/// 番の中の行動を選ぶ場面を書いた JSON（`ptcg_engine::Situation`）から作る。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_info_from_situation(
    cards: u64,
    situation: *const c_char,
    len: usize,
    out: *mut u64,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, json) = unsafe { (Out::new(out)?, memory::text(situation, len)?) };
        let cards = CARDS.get(cards)?;
        let situation: Situation = serde_json::from_str(json).map_err(Failure::data)?;
        check_deck(&cards, "自分のデッキ", &situation.own.deck_list)?;
        let set = situation.information_set(cards.clone());
        let set = set.map_err(assumption_failure)?;
        out.set(INFOS.insert(Info { cards, set }));
        Ok(())
    })
}

/// 解放する。作った状態は残る。
#[unsafe(no_mangle)]
pub extern "C" fn ptcg_info_free(info: u64) -> i32 {
    INFOS.free(info)
}

/// 見ているプレイヤーの観測の JSON。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_info_observe(info: u64, out: *mut Buffer) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        out.set(Buffer::json(&INFOS.get(info)?.set.observe())?);
        Ok(())
    })
}

/// [`ptcg_info_from_situation`] に渡せる JSON。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_info_situation(info: u64, out: *mut Buffer) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let out = unsafe { Out::new(out)? };
        let situation = INFOS.get(info)?.set.situation();
        out.set(Buffer::json(&situation.map_err(assumption_failure)?)?);
        Ok(())
    })
}

/// 見えないカードを仮定で埋めた、探索の状態を作る。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ptcg_info_determinize(
    info: u64,
    assumption: *const c_char,
    assumption_len: usize,
    seed: *const u8,
    out: *mut u64,
) -> i32 {
    run(|| {
        // SAFETY: 呼び出し側が ptcg.h の決まりを守る。
        let (out, json, seed) = unsafe {
            (
                Out::new(out)?,
                memory::text(assumption, assumption_len)?,
                memory::seed(seed)?,
            )
        };
        let info = INFOS.get(info)?;
        let hypothesis: Hypothesis = serde_json::from_str(json).map_err(Failure::data)?;
        let state = info.determinize(&hypothesis, seed)?;
        out.set(STATES.insert(Mutex::new(state)));
        Ok(())
    })
}

impl Info {
    fn determinize(&self, hypothesis: &Hypothesis, seed: [u8; 32]) -> Result<State, Failure> {
        const NAME: &str = "仮定した相手のデッキ";
        if let Some(deck) = &hypothesis.opponent_deck_list {
            check_deck(&self.cards, NAME, deck)?;
        }
        let mut rng = GameRng::from_seed(seed);
        let made = self
            .set
            .determinize_with(&hypothesis.assumption(), &mut rng);
        let state = made.map_err(assumption_failure)?;
        if hypothesis.opponent_deck_list.is_none() {
            let opponent = self.set.me().opponent();
            let theirs = state.cards().iter().filter(|card| card.owner() == opponent);
            let deck: Vec<CardId> = theirs.map(CardInstance::id).collect();
            check_deck(&self.cards, NAME, &deck)?;
        }
        let config = GameConfig {
            chance: hypothesis.chance,
            ..state.config()
        };
        Ok(State::new(self.cards.clone(), state.with_config(config)))
    }
}
