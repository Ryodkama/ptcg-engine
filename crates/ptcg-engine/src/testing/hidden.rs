//! 探索用の状態の作り直し（docs/design-decisions.md 7.3）が、見えるものを残し、見えないものを漏らさない
//! ことを確かめる道具。
//!
//! 見えないものだけが違う状態を、作り直しとは別のやり方で作り（[`scramble`]）、どちらからも同じものが
//! できることを確かめる。

#![allow(
    clippy::indexing_slicing,
    reason = "テストの道具なので、範囲の外は panic でテストを失敗にする"
)]

use crate::card::CardInstance;
use crate::decision::{Choice, StepResult};
use crate::determinize::DeterminizeError;
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::rng::{CoinFace, GameRng};
use crate::state::GameState;
use crate::zones::Zone;

/// 確かめた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// 作り直した状態は正しく、見えないものは漏れていない。`compared` は、見えないものだけが違う状態を
    /// 作れて、比べられたか。
    Ok {
        /// 比べられたか。
        compared: bool,
    },
    /// 作り直しを扱わない場面。
    Unsupported(DeterminizeError),
}

/// `state` を `viewer` から見て作り直し、次を確かめる。
///
/// - 観測と、次の `step` が返すもの（自分の判断のとき）が、元と同じ。不変条件を満たす。
/// - 見えないものだけが違う状態から、同じ乱数で、同じ状態ができる。
///
/// `opponent_deck` は相手の本当のデッキ。
///
/// # Panics
///
/// 上のどれかが成り立たないとき。
pub fn check_information_set(
    state: &GameState,
    viewer: PlayerId,
    opponent_deck: &[CardId],
    rng: &mut GameRng,
) -> Checked {
    let info = match state.information_set(viewer) {
        Ok(info) => info,
        Err(error) => return Checked::Unsupported(error),
    };
    let sampler = rng.fork();
    let built = info
        .determinize(opponent_deck, &mut sampler.clone())
        .expect("本当のデッキは見えているものと合う");
    let observation = state.observe(viewer);
    assert_eq!(built.observe(viewer), observation, "観測が元と違う");
    assert_eq!(built.check_invariants(), Ok(()));
    if let Some(decision) = observation.decision() {
        let decision = StepResult::Decision(decision.clone());
        assert_eq!(built.clone().step(), decision, "判断が元と違う");
    }

    let other = scramble(state, viewer, rng);
    if other.observe(viewer) != observation {
        // 選択肢に出ている山札のカードの間に、位置を知っているカードがあるときは、並びを変えると
        // 選択肢も変わることがある。
        return Checked::Ok { compared: false };
    }
    let other = other.information_set(viewer).expect("見えるものは同じ");
    assert_eq!(other, info, "見えないものが漏れている");
    let from_other = other.determinize(opponent_deck, &mut sampler.clone());
    assert_eq!(from_other.as_ref(), Ok(&built), "見えないものが漏れている");
    Checked::Ok { compared: true }
}

/// `viewer` に見えないものだけを変えた状態を作る。
///
/// 見えないカードを領域の間で入れ替え、相手の見えないカードの中身を入れ替え、位置を知らない山札の
/// カードを、選択肢に出ているカードどうしの順は変えずに並べ替え、乱数と、`viewer` の知らないカードについての相手の知識を変える。
fn scramble(state: &GameState, viewer: PlayerId, rng: &mut GameRng) -> GameState {
    let mut state = state.clone();
    let opponent = viewer.opponent();
    // 記録や処理の途中から指されているカードは、中身が見えている。
    let saved = state.identified_cards();
    let offered: Vec<CardIdx> = state
        .observe(viewer)
        .decision()
        .map(|decision| {
            let choices = decision.choices().iter();
            choices
                .filter_map(|&choice| {
                    let Choice::Card(card) = choice else {
                        return None;
                    };
                    Some(card)
                })
                .collect()
        })
        .unwrap_or_default();
    let (cards, zones) = state.cards_and_zones_mut();
    let known = |cards: &[CardInstance], card: CardIdx| cards[card.as_usize()].is_known_by(viewer);
    for (owner, zones) in PlayerId::ALL.into_iter().zip(zones.iter_mut()) {
        // 見えないカードのある場所を集め、入れるカードを切り直す。
        let mut hidden: Vec<CardIdx> = Zone::ALL
            .into_iter()
            .flat_map(|zone| zones.cards(zone))
            .filter(|&card| !known(cards, card))
            .collect();
        if owner == opponent {
            let swappable: Vec<CardIdx> = hidden
                .iter()
                .copied()
                .filter(|card| !saved.contains(card))
                .collect();
            let mut ids: Vec<CardId> = swappable
                .iter()
                .map(|card| cards[card.as_usize()].id())
                .collect();
            rng.shuffle(&mut ids);
            for (card, id) in swappable.iter().zip(ids) {
                cards[card.as_usize()].assume(id);
            }
        }
        rng.shuffle(&mut hidden);
        let mut hidden = hidden.into_iter();
        for slot in zones.field_cards_mut() {
            if !known(cards, *slot) {
                *slot = hidden.next().unwrap();
                let card = &mut cards[slot.as_usize()];
                card.set_known(owner, true);
            }
        }
        for slot in zones.hand_mut() {
            if !known(cards, *slot) {
                *slot = hidden.next().unwrap();
                let card = &mut cards[slot.as_usize()];
                card.set_known(owner, true);
                card.set_placed(opponent, false);
            }
        }
        for slot in zones.prizes_mut() {
            if !known(cards, *slot) {
                *slot = hidden.next().unwrap();
                let knows = rng.flip_coin() == CoinFace::Heads;
                cards[slot.as_usize()].set_known(opponent, knows);
            }
        }
        for slot in zones.deck_mut() {
            if !known(cards, *slot) {
                *slot = hidden.next().unwrap();
                let knows = rng.flip_coin() == CoinFace::Heads;
                cards[slot.as_usize()].set_known(opponent, knows);
                cards[slot.as_usize()].set_placed(opponent, knows);
            }
        }
        assert_eq!(hidden.next(), None);
        // 相手の手札のどこにあるかは、手札から選ぶときのほかは見えない。
        if owner == opponent && !zones.hand().iter().any(|card| offered.contains(card)) {
            rng.shuffle(zones.hand_mut());
        }
        // 位置を知らないカードどうしは、山札の中で並べ替えられる。
        let slots: Vec<usize> = (0..zones.deck().len())
            .filter(|&i| !cards[zones.deck()[i].as_usize()].is_placed_by(viewer))
            .collect();
        let mut pile: Vec<CardIdx> = slots.iter().map(|&i| zones.deck()[i]).collect();
        let is_offered = |card: &CardIdx| offered.contains(card);
        let in_order: Vec<CardIdx> = pile.iter().copied().filter(is_offered).collect();
        rng.shuffle(&mut pile);
        let shuffled = pile.iter_mut().filter(|card| is_offered(card));
        for (card, ordered) in shuffled.zip(in_order) {
            *card = ordered;
        }
        for (slot, card) in slots.into_iter().zip(pile) {
            zones.deck_mut()[slot] = card;
        }
    }
    *state.rng_mut() = rng.fork();
    state
}
