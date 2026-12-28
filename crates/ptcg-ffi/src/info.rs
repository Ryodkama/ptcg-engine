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

#[cfg(test)]
mod tests {
    use ptcg_engine::{CardIdx, GameState, PlayerId, StepResult};
    use serde_json::{Value, json};

    use super::*;

    const ME: PlayerId = PlayerId::P0;
    const SEED: [u8; 32] = [7; 32];

    fn cards() -> Arc<CardDb> {
        let json = include_str!("../../ptcg-api/examples/json_table/cards.json");
        Arc::new(CardDb::from_json(json).unwrap())
    }

    /// `ME` が、初めて番の中の行動を選ぶ場面。山札をまだ見ていないので、サイドの中身を知らない。
    fn in_turn(cards: &Arc<CardDb>) -> GameState {
        let list = [
            (4, 1),
            (4, 2),
            (4, 4),
            (36, 101),
            (4, 201),
            (4, 202),
            (4, 203),
        ];
        let copies = list
            .iter()
            .flat_map(|&(n, id)| std::iter::repeat_n(CardId(id), n));
        let deck: Vec<_> = copies.collect();
        let mut state = GameState::new(cards.clone(), [deck.clone(), deck], SEED).unwrap();
        for count in 0.. {
            let StepResult::Decision(decision) = state.step() else {
                panic!("場面の前に終わった");
            };
            let info = state.information_set(ME);
            if info.is_ok_and(|info| info.situation().is_ok()) {
                break;
            }
            let index = (count * 7 + 3) % decision.choices().len();
            state.apply(decision.choices()[index]).unwrap();
        }
        state
    }

    fn ids(state: &GameState, cards: &[CardIdx]) -> Vec<u32> {
        let id = |&card| state.card(card).unwrap().id().0;
        cards.iter().map(id).collect()
    }

    /// 仮定で書ける順（山札は上から）にした中身。
    fn zone(state: &GameState, name: &str) -> Vec<u32> {
        let opponent = state.zones(ME.opponent());
        match name {
            "own_deck" => ids(state, state.zones(ME).deck())
                .into_iter()
                .rev()
                .collect(),
            "own_prizes" => ids(state, state.zones(ME).prizes()),
            "opponent_deck" => ids(state, opponent.deck()).into_iter().rev().collect(),
            "opponent_prizes" => ids(state, opponent.prizes()),
            "opponent_hand" => ids(state, opponent.hand()),
            other => panic!("{other}"),
        }
    }

    fn sorted(mut cards: Vec<u32>) -> Vec<u32> {
        cards.sort_unstable();
        cards
    }

    #[test]
    fn assumed_cards_go_where_they_are_named() {
        const DECKS: [&str; 2] = ["own_deck", "opponent_deck"];
        const ORDERED: [&str; 4] = ["own_deck", "own_prizes", "opponent_deck", "opponent_prizes"];
        let cards = cards();
        let state = in_turn(&cards);
        // 見えないカードを ID の順に並べて、頭から分ける。元の中身とは違うものになる。
        let mut assumed: Vec<(&str, Vec<u32>)> = Vec::new();
        for names in [
            &["own_prizes", "own_deck"][..],
            &["opponent_hand", "opponent_prizes", "opponent_deck"],
        ] {
            let mut pool = sorted(names.iter().flat_map(|name| zone(&state, name)).collect());
            for name in names {
                let rest = pool.split_off(zone(&state, name).len());
                assumed.push((name, pool));
                pool = rest;
            }
        }
        let changed = |(name, cards): &(&str, Vec<u32>)| sorted(zone(&state, name)) != *cards;
        assert!(assumed.iter().all(changed), "{assumed:?}");

        let set = state.information_set(ME).unwrap();
        let info = Info { cards, set };
        let make = |ordered: &[&str]| {
            let mut json = json!({ "ordered": ordered });
            for (name, cards) in &assumed {
                json[*name] = json!(cards);
            }
            let hypothesis = serde_json::from_value::<Hypothesis>(json).unwrap();
            info.determinize(&hypothesis, SEED).unwrap().state
        };
        for ordered in [
            &[][..],
            &ORDERED,
            &ORDERED[..1],
            &ORDERED[1..2],
            &ORDERED[2..3],
            &ORDERED[3..],
        ] {
            let made = make(ordered);
            for (name, cards) in &assumed {
                let actual = zone(&made, name);
                if ordered.contains(name) {
                    assert_eq!(&actual, cards, "{name}");
                } else {
                    assert!(!DECKS.contains(name) || &actual != cards, "{name}");
                    assert_eq!(&sorted(actual), cards, "{name}");
                }
            }
            let seen = |state: &GameState| -> Value { json!(state.observe(ME)) };
            assert_eq!(seen(&made), seen(&state));
        }
    }
}
