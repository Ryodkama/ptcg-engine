//! 探索用の状態の作り直し（docs/design-decisions.md 7.3）が、見えるものを残し、見えないものを漏らさない
//! ことを確かめる道具。
//!
//! 見えないものだけが違う状態を、作り直しとは別のやり方で作り（[`scramble`]）、どちらからも同じものが
//! できることを確かめる。

#![allow(
    clippy::indexing_slicing,
    reason = "テストの道具なので、範囲の外は panic でテストを失敗にする"
)]

use std::collections::BTreeMap;
use std::num::NonZeroU8;

use crate::card::CardInstance;
use crate::config::{ChanceMode, GameConfig};
use crate::decision::{ChanceOutcome, Choice, StepResult};
use crate::determinize::DeterminizeError;
use crate::event::EventRecording;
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

    let other = scramble(state, viewer, Rival::Random, rng);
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

/// `state` と、`viewer` に見えないものだけが違う状態を、`viewer` に見える出来事が同じである間、並べて
/// 進める。1 歩ごとに、`viewer` の観測と、残した情報が同じことを確かめ、確かめた回数を返す。
///
/// 動かしたあとの知識に、見えないものの違いが漏れないことを確かめる。コインには同じ結果を与える。相手の
/// 判断には、どちらの状態でも選べるものを答える。
///
/// # Panics
///
/// 見える出来事が同じなのに、観測か残した情報が違うとき。
pub fn check_lockstep(
    state: &GameState,
    viewer: PlayerId,
    rng: &mut GameRng,
    steps: usize,
) -> usize {
    let config = GameConfig {
        chance: ChanceMode::External,
        ..state.config()
    };
    // 相手だけが位置を知っている山札に、自分が位置を知らないカードもあると、並べ替えで相手の知識が変わる。
    let mixed = PlayerId::ALL.into_iter().any(|owner| {
        let deck = state.zones(owner).deck().iter();
        let cards: Vec<&CardInstance> = deck.filter_map(|&card| state.card(card)).collect();
        cards
            .iter()
            .any(|card| card.is_anchored_by(viewer.opponent()))
            && cards
                .iter()
                .any(|card| card.is_known_by(viewer) && !card.is_anchored_by(viewer))
    });
    // 処理の途中が見えないカードを指していれば、入れ替えると処理が変わってしまう。
    if mixed || state.information_set(viewer).is_err() {
        return 0;
    }
    let other = scramble(state, viewer, Rival::KeepsPositions, rng);
    let mut pair = [state.clone(), other].map(|state| {
        let mut state = state.with_config(config);
        state.set_event_recording(EventRecording::On);
        state
    });
    for compared in 0..steps {
        let [one, other] = pair.each_mut().map(|state| {
            let result = state.step();
            let seen = state.take_events().view(viewer);
            (result, seen)
        });
        // 相手が、どのカードの効果で何を聞かれているかは、見えている。選択肢の中身は見えない。
        let asked = |result: &StepResult| match result {
            StepResult::Decision(decision) => Some((decision.player(), decision.kind())),
            StepResult::Chance(_) | StepResult::Finished(_) => None,
        };
        if one.1 != other.1 || asked(&one.0) != asked(&other.0) {
            return compared;
        }
        // 山札から選ぶときの選択肢は、山札の並びの順に出る。並びの違いは、ここで初めて見える。
        let in_order = |result: &StepResult| match result {
            StepResult::Decision(decision) if decision.player() == viewer => {
                let mut choices = decision.choices().to_vec();
                choices.sort_unstable_by_key(|choice| format!("{choice:?}"));
                (decision.choices().to_vec(), choices)
            }
            StepResult::Decision(_) | StepResult::Chance(_) | StepResult::Finished(_) => {
                (Vec::new(), Vec::new())
            }
        };
        let (shown, other_shown) = (in_order(&one.0), in_order(&other.0));
        if shown.0 != other_shown.0 && shown.1 == other_shown.1 {
            return compared;
        }
        let [first, second] = pair.each_ref();
        assert_eq!(
            first.observe(viewer),
            second.observe(viewer),
            "見える出来事が同じなのに、観測が違う：{:?}",
            one.1
        );
        assert_eq!(
            first.information_set(viewer),
            second.information_set(viewer),
            "見える出来事が同じなのに、残した情報が違う：{:?}",
            one.1
        );
        match (one.0, other.0) {
            (StepResult::Decision(one), StepResult::Decision(other)) => {
                let mut common = one.choices().to_vec();
                common.retain(|choice| other.choices().contains(choice));
                rng.shuffle(&mut common);
                let Some(&choice) = common.first() else {
                    return compared;
                };
                for state in &mut pair {
                    state.apply(choice).expect("どちらでも選べる");
                }
            }
            (StepResult::Chance(_), StepResult::Chance(_)) => {
                let outcome = match rng.flip_coin() {
                    CoinFace::Heads => ChanceOutcome::Heads,
                    CoinFace::Tails => ChanceOutcome::Tails,
                };
                for state in &mut pair {
                    state.apply_chance(outcome).expect("コインを待っている");
                }
            }
            _ => return compared,
        }
    }
    steps
}

/// 相手の知識を、どう変えるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rival {
    /// `viewer` の知らないカードについて、無作為に変える。
    Random,
    /// 山札のどの位置を知っているかは変えない。相手が山札の上から何枚を見たかなどは、`viewer` にも
    /// 見えているので、進めたあとの違いを比べるときに使う。
    KeepsPositions,
}

/// `viewer` に見えないものだけを変えた状態を作る。
///
/// 見えないカードを領域の間で入れ替え、相手の見えないカードの中身を入れ替え、位置を知らない山札の
/// カードを、選択肢に出ているカードどうしの順は変えずに並べ替え、乱数と、`viewer` の知らないカードについての相手の知識を変える。
fn scramble(state: &GameState, viewer: PlayerId, rival: Rival, rng: &mut GameRng) -> GameState {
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
                card.forget_position(opponent);
            }
        }
        for slot in zones.prizes_mut() {
            if !known(cards, *slot) {
                *slot = hidden.next().unwrap();
                let knows = rng.flip_coin() == CoinFace::Heads;
                cards[slot.as_usize()].set_known(opponent, knows);
            }
        }
        let anchors: Vec<_> = zones
            .deck()
            .iter()
            .map(|card| {
                let card = &cards[card.as_usize()];
                (card.is_placed_by(opponent), card.group_of(opponent))
            })
            .collect();
        for slot in zones.deck_mut() {
            if !known(cards, *slot) {
                *slot = hidden.next().unwrap();
                let knows = rival == Rival::Random && rng.flip_coin() == CoinFace::Heads;
                let card = &mut cards[slot.as_usize()];
                card.forget_position(opponent);
                card.set_known(opponent, knows);
                card.set_placed(opponent, knows);
            }
        }
        assert_eq!(hidden.next(), None);
        // サイドの、どの位置に何があるかは、だれも知らない。
        rng.shuffle(zones.prizes_mut());
        // 相手の手札のどこにあるかは、手札から選ぶときのほかは見えない。
        if owner == opponent && !zones.hand().iter().any(|card| offered.contains(card)) {
            rng.shuffle(zones.hand_mut());
        }
        // 位置を知らないカードどうしは、山札の中で並べ替えられる。
        let slots: Vec<usize> = (0..zones.deck().len())
            .filter(|&i| !cards[zones.deck()[i].as_usize()].is_anchored_by(viewer))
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
        // 位置の組だけを知っているカードは、組の中で並べ替えられる。
        let mut groups: BTreeMap<NonZeroU8, Vec<usize>> = BTreeMap::new();
        for (slot, card) in zones.deck().iter().enumerate() {
            if let Some(group) = cards[card.as_usize()].group_of(viewer) {
                groups.entry(group).or_default().push(slot);
            }
        }
        for slots in groups.into_values() {
            let mut members: Vec<CardIdx> = slots.iter().map(|&i| zones.deck()[i]).collect();
            rng.shuffle(&mut members);
            for (slot, card) in slots.into_iter().zip(members) {
                zones.deck_mut()[slot] = card;
            }
        }
        if rival == Rival::KeepsPositions {
            for (slot, (placed, group)) in zones.deck().iter().zip(anchors) {
                let card = &mut cards[slot.as_usize()];
                if !card.is_known_by(viewer) {
                    card.set_known(opponent, placed || group.is_some());
                    card.set_placed(opponent, placed);
                    if !placed {
                        card.set_group(opponent, group);
                    }
                }
            }
        }
    }
    *state.rng_mut() = rng.fork();
    state
}
