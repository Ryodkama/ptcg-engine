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
use crate::decision::{ChanceOutcome, HandSign, StepResult};
use crate::determinize::{Assumption, Contents, DeterminizeError, InformationSet};
use crate::event::{Event, EventRecording};
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::observe::PickedView;
use crate::rng::{CoinFace, GameRng};
use crate::state::GameState;
use crate::zones::{PlayerZones, Zone};

/// 確かめた結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// 作り直した状態は正しく、見えないものは漏れていない。
    Ok,
    /// 作り直しを扱わない場面。
    Unsupported(DeterminizeError),
}

/// `state` を `viewer` から見て作り直し、次を確かめる。
///
/// - 観測と、次の `step` が返すもの（自分の判断のとき）が、元と同じ。不変条件を満たす。
/// - 見えないものだけが違う状態から、同じ乱数で、同じ状態ができる。
/// - 見えない所の一部か全部に本当の中身を指定すると、そのとおりの状態ができる。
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
    assert_eq!(info.observe(), observation, "観測が元と違う");
    assert_eq!(built.observe(viewer), observation, "観測が元と違う");
    assert_eq!(built.check_invariants(), Ok(()));
    if let Some(decision) = observation.decision() {
        let decision = StepResult::Decision(decision.clone());
        assert_eq!(built.clone().step(), decision, "判断が元と違う");
    }

    let other = scramble(state, viewer, Rival::Random, rng);
    assert_eq!(
        other.observe(viewer),
        observation,
        "見えないものが観測に漏れている"
    );
    let other = other.information_set(viewer).expect("見えるものは同じ");
    assert_eq!(other, info, "見えないものが漏れている");
    let from_other = other.determinize(opponent_deck, &mut sampler.clone());
    assert_eq!(from_other.as_ref(), Ok(&built), "見えないものが漏れている");
    check_true_contents(state, &info, opponent_deck, rng);
    Checked::Ok
}

/// 見えない所の本当の中身を、無作為に選んだ所だけ指定して作り直し、指定どおりになることを確かめる。
fn check_true_contents(
    state: &GameState,
    info: &InformationSet,
    opponent_deck: &[CardId],
    rng: &mut GameRng,
) {
    let (me, them) = (info.me(), info.me().opponent());
    let ids = |state: &GameState, cards: &[CardIdx]| -> Vec<CardId> {
        let id = |&card| state.card(card).expect("領域のカードはある").id();
        cards.iter().map(id).collect()
    };
    let mut coin = || rng.flip_coin() == CoinFace::Heads;
    let everything = coin();
    let mut given = || everything || coin();
    // どのプレイヤーの、どの領域か。山札は上から順。
    let piles = |state: &GameState| {
        [me, them].map(|owner| {
            let zones = state.zones(owner);
            let mut deck = ids(state, zones.deck());
            deck.reverse();
            [deck, ids(state, zones.prizes())]
        })
    };
    let [own, theirs] = piles(state);
    let mut contents = |cards| match (given(), given()) {
        (false, _) => Contents::Sampled,
        (true, false) => Contents::AnyOrder(cards),
        (true, true) => Contents::InOrder(cards),
    };
    let piles_given = [&own, &theirs].map(|[deck, prizes]| [contents(deck), contents(prizes)]);
    let hand = ids(state, state.zones(them).hand());
    let face_down = |state: &GameState, active: bool| {
        let zones = state.zones(them);
        let pokemon = if active {
            zones.active().into_iter().collect::<Vec<_>>()
        } else {
            zones.bench().iter().collect()
        };
        let cards = pokemon.iter().map(|pokemon| pokemon.card());
        let cards = cards.filter(|&card| !state.is_known(card, me));
        ids(state, &cards.collect::<Vec<_>>())
    };
    let [active, bench] = [true, false].map(|active| face_down(state, active));
    let [[own_deck, own_prizes], [their_deck, their_prizes]] = piles_given;
    let assumption = Assumption {
        opponent_deck_list: (!everything).then_some(opponent_deck),
        own_deck,
        own_prizes,
        opponent_deck: their_deck,
        opponent_prizes: their_prizes,
        opponent_hand: given().then_some(&*hand),
        opponent_active: given().then_some(&*active),
        opponent_bench: given().then_some(&*bench),
    };
    let built = info
        .determinize_with(&assumption, rng)
        .expect("本当の中身は見えているものと合う");
    assert_eq!(built.observe(me), state.observe(me), "観測が元と違う");
    assert_eq!(built.check_invariants(), Ok(()));
    let sorted = |mut cards: Vec<CardId>| {
        cards.sort_unstable();
        cards
    };
    for (made, given) in piles(&built).into_iter().zip(piles_given) {
        for (made, given) in made.into_iter().zip(given) {
            match given {
                Contents::Sampled => {}
                Contents::AnyOrder(cards) => assert_eq!(sorted(made), sorted(cards.to_vec())),
                Contents::InOrder(cards) => assert_eq!(made, cards),
            }
        }
    }
    if assumption.opponent_hand.is_some() {
        let made = ids(&built, built.zones(them).hand());
        assert_eq!(sorted(made), sorted(hand.clone()));
    }
    for (given, active) in [
        (assumption.opponent_active, true),
        (assumption.opponent_bench, false),
    ] {
        if let Some(given) = given {
            assert_eq!(face_down(&built, active), given);
        }
    }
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
    // 相手だけが位置を知っている山札とサイドに、自分が位置を知らないカードもあると、並べ替えで相手の知識が
    // 変わる。
    let piles = PlayerId::ALL.map(|owner| {
        let zones = state.zones(owner);
        [zones.deck(), zones.prizes()]
    });
    let mixed = piles.as_flattened().iter().any(|pile| {
        let cards: Vec<&CardInstance> = pile.iter().filter_map(|&card| state.card(card)).collect();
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
    let rival = match rng.flip_coin() {
        CoinFace::Heads => Rival::KeepsPositions,
        CoinFace::Tails => Rival::OnlyOrder,
    };
    let other = scramble(state, viewer, rival, rng);
    let mut pair = [state.clone(), other].map(|state| {
        let mut state = state.with_config(config);
        state.set_event_recording(EventRecording::On);
        state
    });
    for compared in 0..steps {
        let before = pair.each_ref().map(|state| HiddenHands::of(state, viewer));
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
        // 相手が伏せて選んでいるときも、いくつ選んだかは見える。
        let picked = pair.each_ref().map(|state| {
            let seen = state.observe(viewer);
            seen.picked().map(PickedView::count)
        });
        let same_question = asked(&one.0) == asked(&other.0) && picked[0] == picked[1];
        if one.1 != other.1 || !same_question {
            assert_no_order_leak(&before, &one.1, &other.1);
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

/// 進める前に、`viewer` に見えない手札にあったカード。
struct HiddenHands(Vec<CardIdx>);

impl HiddenHands {
    fn of(state: &GameState, viewer: PlayerId) -> Self {
        Self(state.zones(viewer.opponent()).hand().to_vec())
    }

    /// `events` のうち、手札にあったカードを見せるか、手札から動かす出来事。順は、どの手札を見せるかだけで
    /// 決まらなければならない。
    fn shown<'a>(&self, events: &'a [Event]) -> Vec<&'a Event> {
        let shows = |event: &&Event| {
            let card = if let Event::CardRevealed { card, .. } = event {
                card
            } else if let Event::CardMoved { card, from, .. } = event
                && from.zone == Zone::Hand
            {
                card
            } else {
                return false;
            };
            self.0.contains(&card.idx())
        };
        events.iter().filter(shows).collect()
    }
}

/// 見えない手札の、同じカードを見せる出来事の順だけが違えば、手札の並びが漏れている。
///
/// 山札の上から引く、見る順は、並びそのものが見えるので比べない。
fn assert_no_order_leak(hands: &[HiddenHands; 2], one: &[Event], other: &[Event]) {
    let [first, second] = hands;
    let (one, other) = (first.shown(one), second.shown(other));
    let sorted = |events: &[&Event]| {
        let mut texts: Vec<String> = events.iter().map(|event| format!("{event:?}")).collect();
        texts.sort_unstable();
        texts
    };
    assert!(
        one == other || sorted(&one) != sorted(&other),
        "出来事の順だけが違う：{one:?} と {other:?}"
    );
}

/// 相手の知識を、どう変えるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rival {
    /// `viewer` の知らないカードについて、無作為に変える。
    Random,
    /// 山札のどの位置を知っているかは変えない。相手が山札の上から何枚を見たかなどは、`viewer` にも
    /// 見えているので、進めたあとの違いを比べるときに使う。
    KeepsPositions,
    /// [`Rival::KeepsPositions`] と同じで、領域の中の並びだけを変え、どの領域に何があるかは変えない。同じ
    /// カードを違う順に見せていないかを比べられる。
    OnlyOrder,
}

/// `viewer` に見えないものだけを変えた状態を作る。
///
/// 見えないカードを領域の間で入れ替え、相手の見えないカードの中身を入れ替え、位置を知らない山札の
/// カードを並べ替え、乱数と、`viewer` の知らないカードについての相手の知識を変える。
fn scramble(state: &GameState, viewer: PlayerId, rival: Rival, rng: &mut GameRng) -> GameState {
    let mut state = state.clone();
    let opponent = viewer.opponent();
    // 記録や処理の途中から指されているカードは、中身が見えている。
    let saved = state.identified_cards();
    // 名前だけを伝えられたカードは、手札から動かさず、あとで別のカードと入れ替える。
    let told = state
        .told_card()
        .filter(|&card| state.zones(opponent).hand().contains(&card));
    let hidden_told = told.filter(|&card| !state.is_known(card, viewer));
    if let Some(card) = hidden_told {
        state.cards_and_zones_mut().0[card.as_usize()].set_known(viewer, true);
    }
    let (cards, zones) = state.cards_and_zones_mut();
    for (owner, zones) in PlayerId::ALL.into_iter().zip(zones.iter_mut()) {
        let anchors: Vec<_> = zones
            .deck()
            .iter()
            .chain(zones.prizes())
            .map(|card| {
                let card = &cards[card.as_usize()];
                (card.is_placed_by(opponent), card.group_of(opponent))
            })
            .collect();
        if rival != Rival::OnlyOrder {
            swap_hidden(cards, zones, owner, [viewer, opponent], &saved, rival, rng);
        }
        // 位置を知らないサイドどうしは、並べ替えられる。
        let slots: Vec<usize> = (0..zones.prizes().len())
            .filter(|&i| !cards[zones.prizes()[i].as_usize()].is_anchored_by(viewer))
            .collect();
        let mut pile: Vec<CardIdx> = slots.iter().map(|&i| zones.prizes()[i]).collect();
        rng.shuffle(&mut pile);
        for (slot, card) in slots.into_iter().zip(pile) {
            zones.prizes_mut()[slot] = card;
        }
        // 相手の手札のどこにあるかは見えない。
        if owner == opponent {
            rng.shuffle(zones.hand_mut());
        }
        // 位置を知らないカードどうしは、山札の中で並べ替えられる。
        let slots: Vec<usize> = (0..zones.deck().len())
            .filter(|&i| !cards[zones.deck()[i].as_usize()].is_anchored_by(viewer))
            .collect();
        let mut pile: Vec<CardIdx> = slots.iter().map(|&i| zones.deck()[i]).collect();
        rng.shuffle(&mut pile);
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
        if rival != Rival::Random {
            let deck = zones.deck().iter().map(|card| (card, true));
            let prizes = zones.prizes().iter().map(|card| (card, false));
            for ((slot, in_deck), (placed, group)) in deck.chain(prizes).zip(anchors) {
                let card = &mut cards[slot.as_usize()];
                if !card.is_known_by(viewer) {
                    // サイドのカードは、位置を知らなくても、山札を見て分かることがある。
                    if in_deck || placed {
                        card.set_known(opponent, placed || group.is_some());
                    }
                    card.set_placed(opponent, placed);
                    if !placed {
                        card.set_group(opponent, group);
                    }
                }
            }
        }
    }
    if let Some(card) = hidden_told {
        state.cards_and_zones_mut().0[card.as_usize()].set_known(viewer, false);
    }
    if let Some(told) = told
        && rival != Rival::OnlyOrder
    {
        retell(&mut state, viewer, told, &saved, rng);
    }
    if state.assume_first_sign(viewer, None) {
        let mut signs = HandSign::ALL;
        rng.shuffle(&mut signs);
        state.assume_first_sign(viewer, Some(signs[0]));
    }
    *state.rng_mut() = rng.fork();
    // 相手が聞かれた回数からも、見えないカードが分かる。
    if state.config().max_decisions.is_none() {
        state.stack_mut().add_answered(1);
    }
    state
}

/// 名前だけを伝えられたカード `told` を、伝えられた名前が合うまま、別のカードにする。
fn retell(
    state: &mut GameState,
    viewer: PlayerId,
    told: CardIdx,
    saved: &[CardIdx],
    rng: &mut GameRng,
) {
    let owner = viewer.opponent();
    let named = |state: &GameState, card: CardIdx| {
        let id = state.card(card).unwrap().id();
        state.catalog().named_pokemon(id).map(|named| named.name)
    };
    let name = named(state, told).unwrap();
    let may_change =
        |state: &GameState, card: &CardIdx| !state.is_known(*card, viewer) && !saved.contains(card);
    let mut swap = |state: &mut GameState, mut cards: Vec<CardIdx>| {
        cards.retain(|card| may_change(state, card));
        rng.shuffle(&mut cards);
        if let Some(&other) = cards.first()
            && may_change(state, &told)
        {
            let cards = state.cards_and_zones_mut().0;
            let ids = [told, other].map(|card| cards[card.as_usize()].id());
            cards[told.as_usize()].assume(ids[1]);
            cards[other.as_usize()].assume(ids[0]);
        }
    };
    // 同じ名前の別のカードにする。
    let zones = state.zones(owner);
    let all = Zone::ALL.into_iter().flat_map(|zone| zones.cards(zone));
    let same_name = all.filter(|&card| named(state, card) == Some(name));
    let same_name = same_name.collect();
    swap(state, same_name);
    // 手札の別の 1 枚と中身を入れ替え、番号を変える。
    let hand = state.zones(owner).hand().to_vec();
    swap(state, hand);
    let mut candidates = state.named_in_hand(owner, name);
    rng.shuffle(&mut candidates);
    state.set_told_card(candidates[0]);
}

/// `owner` の見えないカードを領域の間で入れ替え、相手のものなら中身も入れ替える。`saved` のカードは、中身を
/// 変えない。
fn swap_hidden(
    cards: &mut [CardInstance],
    zones: &mut PlayerZones,
    owner: PlayerId,
    [viewer, opponent]: [PlayerId; 2],
    saved: &[CardIdx],
    rival: Rival,
    rng: &mut GameRng,
) {
    let known = |cards: &[CardInstance], card: CardIdx| cards[card.as_usize()].is_known_by(viewer);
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
            card.forget_position(opponent);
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
            let places = knows && rng.flip_coin() == CoinFace::Heads;
            let card = &mut cards[slot.as_usize()];
            card.forget_position(opponent);
            card.set_known(opponent, knows);
            card.set_placed(opponent, places);
        }
    }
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
}
