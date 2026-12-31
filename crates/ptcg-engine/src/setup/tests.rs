//! 対戦の準備のテスト。根拠は上級ガイド p.14〜15「G 対戦準備」。

use super::*;
use crate::card::CardInstance;
use crate::catalog::testing::{BASIC, ENERGY, OTHER_BASIC, STAGE1, sample};
use crate::config::GameConfig;
use crate::decision::StepResult;
use crate::observe::{CardView, PokemonView};
use crate::rng::GameRng;

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

fn copies(id: CardId, count: usize) -> Vec<CardId> {
    vec![id; count]
}

fn seed(n: u8) -> [u8; 32] {
    [n; 32]
}

/// 判断待ちの判断。対戦が終わっていたら（打ち切りを含めて）失敗にする。
fn decision(state: &mut GameState) -> PendingDecision {
    match state.step() {
        StepResult::Decision(decision) => decision,
        other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
            panic!("判断待ちではない：{other:?}")
        }
    }
}

/// 準備の判断の答え方。先攻を選び、最初の選択肢を出し、ベンチには出さず、追加で引けるだけ引く。
fn simple(decision: &PendingDecision) -> Choice {
    let choices = decision.choices();
    match decision.kind() {
        DecisionKind::SetupBench => Choice::Done,
        DecisionKind::MulliganExtraDraw { .. } => *choices.last().unwrap(),
        DecisionKind::ChooseTurnOrder
        | DecisionKind::FirstTurnCard
        | DecisionKind::Mulligan
        | DecisionKind::SetupActive
        | DecisionKind::MainAction
        | DecisionKind::RetreatEnergy { .. }
        | DecisionKind::UseCost { .. }
        | DecisionKind::NewActive { .. }
        | DecisionKind::TakePrize { .. }
        | DecisionKind::TrimBench { .. }
        | DecisionKind::TrimTools { .. }
        | DecisionKind::TriggerOrder { .. }
        | DecisionKind::CheckupBefore
        | DecisionKind::DeclaredAbility
        | DecisionKind::DrawnCard { .. }
        | DecisionKind::TakenPrizes
        | DecisionKind::SecondAttack
        | DecisionKind::EffectChoice { .. } => choices[0],
    }
}

/// 準備の終わりまで `choose` で答え、来た判断の順（答えるプレイヤーと種類）を返す。
///
/// 先攻の最初の番の行動を選ぶ判断か、対戦の終わりで止まる。そのため先攻は、番の最初に 1 枚引いている。
fn play(
    state: &mut GameState,
    mut choose: impl FnMut(&GameState, &PendingDecision) -> Choice,
) -> Vec<(PlayerId, DecisionKind)> {
    let mut trace = Vec::new();
    loop {
        match state.step() {
            StepResult::Decision(decision) if decision.kind() == DecisionKind::MainAction => {
                return trace;
            }
            StepResult::Decision(decision) => {
                trace.push((decision.player(), decision.kind()));
                let choice = choose(state, &decision);
                state.apply(choice).unwrap();
            }
            StepResult::Finished(Outcome::Win(_) | Outcome::Draw) => return trace,
            other @ (StepResult::Chance(_) | StepResult::Finished(Outcome::Aborted(_))) => {
                panic!("準備の途中で止まった：{other:?}")
            }
        }
    }
}

/// たねポケモンだけの 20 枚のデッキどうしで始めた状態。引き直しは起きない。
fn all_basic_game(seed_byte: u8) -> GameState {
    GameState::new(
        sample(),
        [copies(BASIC, 20), copies(BASIC, 20)],
        seed(seed_byte),
    )
    .unwrap()
}

/// 手札を配り終えた状態。山札は切らず、`hands` のカードがそのまま手札に、`rests` が山札に残る。
/// 次の `step` で、上級ガイド p.14 の 5.（たねポケモンがあるかを伝える）から進む。先攻はプレイヤー 0。
fn dealt(hands: [Vec<CardId>; 2], rests: [Vec<CardId>; 2], seed_byte: u8) -> GameState {
    let [hand0, hand1] = hands;
    let [rest0, rest1] = rests;
    // 末尾が山札の上なので、手札にするカードを後ろに置く。
    let deck0: Vec<CardId> = rest0.into_iter().chain(hand0).collect();
    let deck1: Vec<CardId> = rest1.into_iter().chain(hand1).collect();
    let mut state = GameState::with_decks(sample(), [deck0, deck1], seed(seed_byte)).unwrap();
    for player in PlayerId::ALL {
        draw(&mut state, player, HAND_SIZE).unwrap();
    }
    state.push_frame(Frame::Setup(SetupFrame::CheckBasics { first: P0 }));
    state
}

fn hand_len(state: &GameState, player: PlayerId) -> usize {
    state.zones(player).hand().len()
}

fn prize_len(state: &GameState, player: PlayerId) -> usize {
    state.zones(player).prizes().len()
}

#[test]
fn coin_decides_who_chooses_the_turn_order() {
    // 上級ガイド p.14 の 2.：じゃんけん（Rust 版ではコイン）に勝ったプレイヤーが選ぶ。
    // docs/design.md 7 章「先攻・後攻」。
    let mut choosers = Vec::new();
    for n in 0..16 {
        let mut state = all_basic_game(n);
        let pending = decision(&mut state);
        assert_eq!(pending.kind(), DecisionKind::ChooseTurnOrder);
        assert_eq!(pending.choices(), [Choice::GoFirst, Choice::GoSecond]);
        let expected = match GameRng::from_seed(seed(n)).flip_coin() {
            CoinFace::Heads => P0,
            CoinFace::Tails => P1,
        };
        assert_eq!(pending.player(), expected);
        // 同じシードなら同じプレイヤーが選ぶ。
        assert_eq!(decision(&mut all_basic_game(n)).player(), expected);
        choosers.push(expected);
    }
    assert!(choosers.contains(&P0) && choosers.contains(&P1));
}

#[test]
fn an_injected_coin_decides_who_chooses_whatever_the_seed() {
    // 上級ガイド p.14 の 2.：コインの結果をテストから与え、オモテならプレイヤー 0 が選ぶ。
    for (face, chooser) in [(CoinFace::Heads, P0), (CoinFace::Tails, P1)] {
        for n in 0..4 {
            let mut state = all_basic_game(n);
            state.rng_mut().force_coins([face]);
            assert_eq!(decision(&mut state).player(), chooser, "{face:?} {n}");
        }
    }
}

#[test]
fn chooser_decides_who_goes_first() {
    for (choice, first_is_chooser) in [(Choice::GoFirst, true), (Choice::GoSecond, false)] {
        let mut state = all_basic_game(0);
        let chooser = decision(&mut state).player();
        state.apply(choice).unwrap();
        let first = if first_is_chooser {
            chooser
        } else {
            chooser.opponent()
        };
        // 上級ガイド p.14 の 5.：先攻のプレイヤーから、バトル場に出す。
        let pending = decision(&mut state);
        assert_eq!(pending.kind(), DecisionKind::SetupActive);
        assert_eq!(pending.player(), first);
    }
}

#[test]
fn both_players_draw_seven_from_a_shuffled_deck() {
    // 上級ガイド p.14〜15 の 3.〜4.：デッキをよく切り、7 枚引く。
    let mut state = all_basic_game(0);
    decision(&mut state);
    state.apply(Choice::GoFirst).unwrap();
    decision(&mut state);
    for player in PlayerId::ALL {
        assert_eq!(hand_len(&state, player), 7);
        assert_eq!(state.zones(player).deck().len(), 13);
    }
    // 切らずに引くと、山札の上の 7 枚（最後に置いた 7 枚）になる。
    let unshuffled: Vec<CardIdx> = (13..20).rev().map(CardIdx).collect();
    assert_ne!(state.zones(P0).hand(), unshuffled.as_slice());
}

#[test]
fn setup_without_mulligan_follows_the_official_order() {
    // 上級ガイド p.14〜15 の 5.〜8.：バトル場 → ベンチ → サイド → オモテにする。
    // docs/design.md 7 章「マリガンの手順」。
    let mut state = all_basic_game(0);
    let trace = play(&mut state, |_, d| simple(d));
    let chooser = trace[0].0;
    let (first, second) = (chooser, chooser.opponent());
    assert_eq!(
        trace,
        [
            (chooser, DecisionKind::ChooseTurnOrder),
            (first, DecisionKind::SetupActive),
            (second, DecisionKind::SetupActive),
            (first, DecisionKind::SetupBench),
            (second, DecisionKind::SetupBench),
        ]
    );
    for player in PlayerId::ALL {
        let zones = state.zones(player);
        // 先攻は、最初の番に 1 枚引いている。
        let drawn = usize::from(player == first);
        assert!(zones.active().is_some());
        assert_eq!(zones.prizes().len(), 6);
        assert_eq!(zones.hand().len(), 6 + drawn);
        assert_eq!(zones.deck().len(), 7 - drawn);
    }
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn pokemon_stay_face_down_until_prizes_are_set() {
    // 上級ガイド p.14〜15：ウラにして出し、サイドを置いたあとでオモテにする。
    let mut state = all_basic_game(0);
    decision(&mut state);
    state.apply(Choice::GoFirst).unwrap();
    let pending = decision(&mut state);
    let first = pending.player();
    let second = first.opponent();
    state.apply(pending.choices()[0]).unwrap();

    let active = |state: &GameState, viewer, owner| {
        state
            .observe(viewer)
            .player(owner)
            .active()
            .map(PokemonView::card)
    };
    // 出した本人には見え、相手にはいることだけが見える。
    assert!(matches!(active(&state, first, first), Some(Some(_))));
    assert_eq!(active(&state, second, first), Some(None));

    // 後攻のバトル場と、ベンチ 1 匹も出す。
    let pending = decision(&mut state);
    state.apply(pending.choices()[0]).unwrap();
    let pending = decision(&mut state);
    assert_eq!(pending.kind(), DecisionKind::SetupBench);
    state.apply(pending.choices()[0]).unwrap();
    let bench = state.zones(first).bench()[0].card();
    let bench_seen_by =
        |state: &GameState, viewer| state.observe(viewer).player(first).bench()[0].card();
    assert!(bench_seen_by(&state, first).is_some());
    assert_eq!(bench_seen_by(&state, second), None);

    play(&mut state, |_, d| simple(d));
    for viewer in PlayerId::ALL {
        for owner in PlayerId::ALL {
            assert!(matches!(active(&state, viewer, owner), Some(Some(_))));
            // サイドはだれも知らない。
            assert_eq!(state.observe(viewer).player(owner).prizes().known(), []);
        }
        assert_eq!(
            bench_seen_by(&state, viewer).map(CardView::idx),
            Some(bench)
        );
    }
}

#[test]
fn setup_active_offers_each_basic_pokemon_once() {
    // docs/design-decisions.md 5 章：同じカードは、CardIdx の最も小さい 1 枚にまとめる。
    let hand = vec![BASIC, STAGE1, BASIC, ENERGY, OTHER_BASIC, BASIC, ENERGY];
    let mut state = dealt(
        [hand, copies(BASIC, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    let pending = decision(&mut state);
    assert_eq!(pending.kind(), DecisionKind::SetupActive);
    let id_of = |card: CardIdx| state.card(card).unwrap().id();
    let hand = state.zones(P0).hand();
    let smallest = |id| {
        hand.iter()
            .copied()
            .filter(|&card| id_of(card) == id)
            .min()
            .unwrap()
    };
    let offered: Vec<CardIdx> = pending
        .choices()
        .iter()
        .map(|&choice| {
            let Choice::Card(card) = choice else {
                panic!("カード以外の選択肢 {choice:?}");
            };
            card
        })
        .collect();
    let mut expected = vec![smallest(BASIC), smallest(OTHER_BASIC)];
    // 選択肢の並びは手札の順。
    expected.sort_by_key(|card| hand.iter().position(|c| c == card));
    assert_eq!(offered, expected);
    // 1 進化とエネルギーは選べない。
    let stage1 = hand.iter().copied().find(|&c| id_of(c) == STAGE1).unwrap();
    assert!(state.apply(Choice::Card(stage1)).is_err());
}

#[test]
fn bench_is_filled_one_at_a_time_up_to_the_free_slots() {
    // 上級ガイド p.15 の 6.：出さなくてもよい。ベンチは 5 匹まで。
    let mut state = dealt(
        [
            vec![
                BASIC,
                OTHER_BASIC,
                BASIC,
                OTHER_BASIC,
                BASIC,
                OTHER_BASIC,
                BASIC,
            ],
            copies(BASIC, 7),
        ],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    for _ in 0..2 {
        let pending = decision(&mut state);
        state.apply(pending.choices()[0]).unwrap();
    }
    for picked in 0..5 {
        let pending = decision(&mut state);
        assert_eq!(
            (pending.player(), pending.kind()),
            (P0, DecisionKind::SetupBench)
        );
        assert_eq!(pending.picks().picked(), picked);
        assert_eq!(pending.picks().max(), 5);
        assert_eq!(pending.choices().last(), Some(&Choice::Done));
        state.apply(pending.choices()[0]).unwrap();
    }
    assert_eq!(state.zones(P0).bench().len(), 5);
    // 5 匹出したので、終わりを選ばなくても後攻のベンチに進む。
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P1, DecisionKind::SetupBench)
    );
}

#[test]
fn one_players_mulligan_lets_the_opponent_draw_after_prizes() {
    // 上級ガイド p.15 の 5.a.〜d.、7.：自分だけ無いときは、相手が先にサイドを置くまで進める。
    // 相手は、引き直しの回数ぶんまで枚数を選んで引き、引いたたねポケモンをベンチに出せる。
    // docs/design.md 7 章「マリガンの手順」：サイドはバトル場とベンチのあとに置く。
    let mut state = dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    let mut snapshots = Vec::new();
    let trace = play(&mut state, |state, d| {
        snapshots.push((
            d.kind(),
            prize_len(state, P0),
            prize_len(state, P1),
            hand_len(state, P0),
        ));
        if let DecisionKind::MulliganExtraDraw { .. } = d.kind() {
            assert_eq!(d.choices(), [Choice::Count(0), Choice::Count(1)]);
            return Choice::Count(1);
        }
        let after_extra_draw = d.player() == P0 && prize_len(state, P1) == 6;
        if d.kind() == DecisionKind::SetupBench && after_extra_draw && d.picks().picked() == 0 {
            // 追加で引いたあとのベンチ。前のベンチでは出していないので、1 枠目から。
            assert_eq!(d.picks().max(), 5);
            return d.choices()[0];
        }
        simple(d)
    });
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::SetupActive),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupActive),
            (P1, DecisionKind::SetupBench),
            (P0, DecisionKind::MulliganExtraDraw { max: 1 }),
            (P0, DecisionKind::SetupBench),
            (P0, DecisionKind::SetupBench),
        ]
    );
    // プレイヤー 1 がバトル場に出すときには、プレイヤー 0 はサイドを置き終えている。
    assert_eq!(snapshots[2], (DecisionKind::SetupActive, 6, 0, 6));
    // 追加で引くのは、プレイヤー 1 がサイドを置いたあと。
    assert_eq!((snapshots[4].1, snapshots[4].2), (6, 6));
    // 1 枚引いて 7 枚になり、1 匹ベンチに出して 6 枚。先攻なので、最初の番にもう 1 枚引く。
    assert_eq!(snapshots[5].3, 7);
    assert_eq!(state.zones(P0).bench().len(), 1);
    assert_eq!(hand_len(&state, P0), 7);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn drawing_no_extra_cards_skips_the_extra_bench() {
    let mut state = dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    let trace = play(&mut state, |_, d| {
        if let DecisionKind::MulliganExtraDraw { .. } = d.kind() {
            return Choice::Count(0);
        }
        simple(d)
    });
    assert_eq!(
        trace.last(),
        Some(&(P0, DecisionKind::MulliganExtraDraw { max: 1 }))
    );
    // 先攻なので、最初の番に 1 枚引いている。
    assert_eq!(hand_len(&state, P0), 7);
}

#[test]
fn simultaneous_mulligans_give_no_extra_draw() {
    // 上級ガイド p.15 の 5.a.：おたがいに無いときは見せ合ってやり直し、5.d. の回数に数えない。
    let mut state = dealt(
        [copies(ENERGY, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    let trace = play(&mut state, |_, d| simple(d));
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::SetupActive),
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
    // 先攻のプレイヤー 0 は、最初の番に 1 枚引いている。
    assert_eq!(hand_len(&state, P0), 7);
    assert_eq!(hand_len(&state, P1), 6);
    for player in PlayerId::ALL {
        assert_eq!(prize_len(&state, player), 6);
    }
}

#[test]
fn repeated_mulligans_raise_the_extra_draw_limit() {
    // たねポケモンが 1 枚だけのデッキは、何度も引き直しやすい。2 回引き直したシードを探す。
    let found = (0..64).find_map(|n| {
        let mut state = dealt(
            [copies(BASIC, 7), copies(ENERGY, 7)],
            [
                copies(BASIC, 13),
                [copies(ENERGY, 12), vec![BASIC]].concat(),
            ],
            n,
        );
        let mut max = None;
        let mut hand_before = 0;
        play(&mut state, |state, d| {
            if let DecisionKind::MulliganExtraDraw { max: m } = d.kind() {
                max = Some(m);
                hand_before = hand_len(state, P0);
            }
            simple(d)
        });
        (max == Some(2)).then_some((state, hand_before))
    });
    let (state, hand_before) = found.expect("2 回引き直すシードが無い");
    // 引けるだけ（2 枚）引いた。先攻なので、最初の番にもう 1 枚引いている。
    assert_eq!(hand_len(&state, P0), hand_before + 3);
}

#[test]
fn extra_draw_is_limited_by_the_cards_left_in_the_deck() {
    // 13 枚のデッキは、手札とサイドを置くと山札が残らない。
    let mut state = dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 6), copies(BASIC, 13)],
        0,
    );
    let trace = play(&mut state, |_, d| simple(d));
    assert_eq!(
        trace.last(),
        Some(&(P0, DecisionKind::MulliganExtraDraw { max: 0 }))
    );
}

#[test]
fn new_rejects_decks_that_cannot_finish_setup() {
    let ok = copies(BASIC, 20);
    let no_basic = [copies(ENERGY, 19), vec![STAGE1]].concat();
    assert_eq!(
        GameState::new(sample(), [ok.clone(), no_basic], seed(0)).unwrap_err(),
        NewGameError::NoBasicPokemon(P1)
    );
    assert_eq!(
        GameState::new(sample(), [copies(BASIC, 12), ok.clone()], seed(0)).unwrap_err(),
        NewGameError::DeckTooSmall {
            player: P0,
            len: 12
        }
    );
    let undefined = [copies(BASIC, 19), vec![CardId(999)]].concat();
    assert_eq!(
        GameState::new(sample(), [undefined, ok.clone()], seed(0)).unwrap_err(),
        NewGameError::UndefinedCard {
            player: P0,
            id: CardId(999)
        }
    );
    assert!(GameState::new(sample(), [copies(BASIC, 13), ok], seed(0)).is_ok());
}

#[test]
fn same_seed_and_choices_give_the_same_setup() {
    let deck = [copies(BASIC, 4), copies(ENERGY, 16)].concat();
    let run = |n| {
        let mut state = GameState::new(sample(), [deck.clone(), deck.clone()], seed(n)).unwrap();
        let trace = play(&mut state, |_, d| simple(d));
        (state, trace)
    };
    assert_eq!(run(3), run(3));
    assert_ne!(run(3).0, run(4).0);
}

#[test]
fn setup_continues_the_same_after_save_and_restore() {
    let deck = [copies(BASIC, 4), copies(ENERGY, 16)].concat();
    let mut state = GameState::new(sample(), [deck.clone(), deck], seed(5)).unwrap();
    decision(&mut state);
    state.apply(Choice::GoFirst).unwrap();
    decision(&mut state);
    let json = serde_json::to_string(&state).unwrap();
    let mut restored =
        GameState::restore(&mut serde_json::Deserializer::from_str(&json), sample()).unwrap();
    assert_eq!(restored, state);
    let trace = play(&mut state, |_, d| simple(d));
    assert_eq!(play(&mut restored, |_, d| simple(d)), trace);
    assert_eq!(restored, state);
}

#[test]
fn restoring_with_definitions_lacking_a_card_fails() {
    let state = all_basic_game(0);
    let value = serde_json::to_value(&state).unwrap();
    assert!(GameState::restore(value.clone(), sample()).is_ok());
    // 1 枚目のカードを、定義に無い ID に書き換える。
    let mut broken = value;
    broken["cards"][0]["id"] = serde_json::json!(999);
    let error = GameState::restore(broken, sample()).unwrap_err();
    assert!(error.to_string().contains("UndefinedCard"), "{error}");
}

#[test]
fn missing_cards_during_setup_abort_instead_of_panicking() {
    // 確かめずに作った、サイドを置けない 7 枚のデッキ。ルールの処理から見ると状態の食い違い。
    let mut state =
        GameState::with_decks(sample(), [copies(BASIC, 7), copies(BASIC, 7)], seed(0)).unwrap();
    state.push_frame(Frame::Setup(SetupFrame::Deal { first: P0 }));
    let trace_end = loop {
        match state.step() {
            StepResult::Decision(d) => state.apply(simple(&d)).unwrap(),
            other @ (StepResult::Chance(_) | StepResult::Finished(_)) => break other,
        }
    };
    assert_eq!(
        trace_end,
        StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
            InternalError::Zone(ZoneError::EmptyLocation(Location::new(P0, Zone::Deck)))
        )))
    );
}

#[test]
fn deck_without_basic_aborts_instead_of_mulliganing_forever() {
    // 確かめずに作った、エネルギーだけのデッキ。引き直しの前に止まる。
    let mut state =
        GameState::with_decks(sample(), [copies(BASIC, 20), copies(ENERGY, 20)], seed(0)).unwrap();
    state.push_frame(Frame::Setup(SetupFrame::Deal { first: P0 }));
    let end = loop {
        match state.step() {
            StepResult::Decision(d) => state.apply(simple(&d)).unwrap(),
            other @ (StepResult::Chance(_) | StepResult::Finished(_)) => break other,
        }
    };
    assert_eq!(
        end,
        StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
            InternalError::NoBasicPokemon(P1)
        )))
    );

    // おたがいに無いときも、配り直しを繰り返さない。
    let mut state =
        GameState::with_decks(sample(), [copies(ENERGY, 20), copies(ENERGY, 20)], seed(0)).unwrap();
    state.push_frame(Frame::Setup(SetupFrame::Deal { first: P0 }));
    assert_eq!(
        state.step(),
        StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
            InternalError::NoBasicPokemon(P0)
        )))
    );
}

#[test]
fn restoring_a_setup_without_basic_pokemon_fails() {
    let mut state = all_basic_game(0);
    decision(&mut state);
    let mut value = serde_json::to_value(&state).unwrap();
    // プレイヤー 1 のカード（後ろの 20 枚）を、すべてエネルギーにする。
    for card in value["cards"].as_array_mut().unwrap().iter_mut().skip(20) {
        card["id"] = serde_json::json!(ENERGY.0);
    }
    let error = GameState::restore(value, sample()).unwrap_err();
    assert!(
        error.to_string().contains("NoBasicPokemonInSetup"),
        "{error}"
    );
}

#[test]
fn whether_each_player_has_basic_pokemon_is_announced_before_placing() {
    // 上級ガイド p.14 の 5.：ポケモンを出す前に、たねポケモンがあるかを相手に伝える。
    let mut state = dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    let report = |state: &GameState, viewer, owner| state.observe(viewer).player(owner).setup();
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P0, DecisionKind::SetupActive)
    );
    // 先攻がバトル場に出すときには、後攻が引き直すことが分かる。
    for viewer in PlayerId::ALL {
        assert_eq!(report(&state, viewer, P1).has_basic(), Some(false));
        assert_eq!(report(&state, viewer, P1).mulligans(), 0);
        assert_eq!(report(&state, viewer, P0).has_basic(), Some(true));
    }
    let trace = play(&mut state, |state, d| {
        if d.player() == P1 && d.kind() == DecisionKind::SetupActive {
            assert_eq!(report(state, P0, P1).has_basic(), Some(true));
            assert_eq!(report(state, P0, P1).mulligans(), 1);
        }
        simple(d)
    });
    assert!(trace.contains(&(P1, DecisionKind::SetupActive)));
}

#[test]
fn simultaneous_mulligans_are_announced_for_both() {
    let mut state = dealt(
        [copies(ENERGY, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    );
    decision(&mut state);
    for player in PlayerId::ALL {
        let report = state.observe(player.opponent()).player(player).setup();
        assert_eq!(report.mulligans(), 1);
        assert_eq!(report.has_basic(), Some(true));
    }
}

#[test]
fn bench_choices_follow_a_bench_capacity_reduced_while_waiting() {
    let start = || {
        let mut state = dealt(
            [copies(BASIC, 7), copies(BASIC, 7)],
            [copies(BASIC, 13), copies(BASIC, 13)],
            0,
        );
        for _ in 0..2 {
            let pending = decision(&mut state);
            state.apply(pending.choices()[0]).unwrap();
        }
        let pending = decision(&mut state);
        state.apply(pending.choices()[0]).unwrap();
        decision(&mut state);
        assert_eq!(state.zones(P0).bench().len(), 1);
        state
    };

    let with_capacity = |capacity: u8| {
        let mut value = serde_json::to_value(start()).unwrap();
        value["players"][0]["bench_capacity"] = serde_json::json!(capacity);
        GameState::restore(value, sample())
    };

    // 保存データで枠が 3 に減っていたら、あと 2 匹まで。
    let mut state = with_capacity(3).unwrap();
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P0, DecisionKind::SetupBench)
    );
    assert_eq!((pending.picks().picked(), pending.picks().max()), (1, 3));
    state.apply(pending.choices()[0]).unwrap();
    let pending = decision(&mut state);
    state.apply(pending.choices()[0]).unwrap();
    // 3 匹で満杯なので、終わりを選ばなくても後攻のベンチへ進む。
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P1, DecisionKind::SetupBench)
    );

    // 満杯（枠 1）になる保存データは、出せる判断が無いので復元で拒む。
    let error = with_capacity(1).unwrap_err();
    assert!(error.to_string().contains("NoDecision"), "{error}");
}

/// C++ 版の手順に合わせる設定（docs/design.md 7 章「C++ 版との互換モード」）。
fn cabt(state: GameState) -> GameState {
    state.with_config(GameConfig {
        rules: RuleSet::CabtCompatible,
        ..GameConfig::default()
    })
}

/// 判断のときの、両者のサイドとベンチの数。
fn placed(state: &GameState) -> [(usize, usize); 2] {
    PlayerId::ALL.map(|player| (prize_len(state, player), state.zones(player).bench().len()))
}

#[test]
fn player_zero_chooses_the_turn_order_in_compat_mode() {
    // C++ 版は、常にプレイヤー 0 が選び、コインを投げない。公式は `coin_decides_who_chooses_the_turn_order`。
    for n in 0..16 {
        let mut state = cabt(all_basic_game(n));
        let pending = decision(&mut state);
        assert_eq!(
            (pending.player(), pending.kind()),
            (P0, DecisionKind::ChooseTurnOrder)
        );
        let events: Vec<Event> = state.take_events().events().collect();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::CoinFlipped { .. }))
        );
        // 後攻を選べば、プレイヤー 1 が先攻になる。
        state.apply(Choice::GoSecond).unwrap();
        assert_eq!(decision(&mut state).player(), P1);
    }
}

#[test]
fn compat_setup_without_mulligan_sets_prizes_before_bench() {
    // C++ 版は、両者がバトル場に出したらサイドを置き、そのあとでベンチに出す。
    // 公式は `setup_without_mulligan_follows_the_official_order`。
    let mut state = cabt(all_basic_game(0));
    let mut snapshots = Vec::new();
    let trace = play(&mut state, |state, d| {
        snapshots.push(placed(state));
        if d.kind() == DecisionKind::SetupBench && d.picks().picked() == 0 {
            return d.choices()[0];
        }
        simple(d)
    });
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::ChooseTurnOrder),
            (P0, DecisionKind::SetupActive),
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::SetupBench),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
    // 先攻がベンチに出すときには、両者ともサイドを置き終えている。
    assert_eq!(snapshots[3], [(6, 0), (6, 0)]);
    for player in PlayerId::ALL {
        let drawn = usize::from(player == P0);
        let zones = state.zones(player);
        assert_eq!((zones.prizes().len(), zones.bench().len()), (6, 1));
        assert_eq!(zones.hand().len(), 5 + drawn);
        assert_eq!(zones.deck().len(), 7 - drawn);
    }
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn compat_mulligan_lets_the_opponent_draw_before_both_benches() {
    // C++ 版は、引き直しが終わってサイドを置いたあと、相手が追加で引く枚数を選び、
    // それから先攻、後攻の順にベンチに出す。追加で引いた分だけのベンチは無い。
    // 公式は `one_players_mulligan_lets_the_opponent_draw_after_prizes`。
    let mut state = cabt(dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    ));
    let mut snapshots = Vec::new();
    let trace = play(&mut state, |state, d| {
        snapshots.push((placed(state), hand_len(state, P0)));
        if let DecisionKind::MulliganExtraDraw { .. } = d.kind() {
            assert_eq!(d.choices(), [Choice::Count(0), Choice::Count(1)]);
            return Choice::Count(1);
        }
        if d.kind() == DecisionKind::SetupBench && d.player() == P0 && d.picks().picked() == 0 {
            return d.choices()[0];
        }
        simple(d)
    });
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::SetupActive),
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::MulliganExtraDraw { max: 1 }),
            (P0, DecisionKind::SetupBench),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
    // プレイヤー 1 がバトル場に出すときには、プレイヤー 0 はサイドを置き、ベンチには出していない。
    assert_eq!(snapshots[1].0, [(6, 0), (0, 0)]);
    // 追加で引くのは、両者がサイドを置いたあとで、ベンチに出す前。
    assert_eq!(snapshots[2], ([(6, 0), (6, 0)], 6));
    // 1 枚引いて 7 枚になってから、ベンチに出す。
    assert_eq!(snapshots[3].1, 7);
    assert_eq!(state.zones(P0).bench().len(), 1);
    // 1 匹出して 6 枚。先攻なので、最初の番にもう 1 枚引いている。
    assert_eq!(hand_len(&state, P0), 7);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn compat_mulligan_of_the_first_player_keeps_the_bench_order() {
    // 先攻が引き直しても、ベンチは先攻、後攻の順に出す。
    let mut state = cabt(dealt(
        [copies(ENERGY, 7), copies(BASIC, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    ));
    let trace = play(&mut state, |_, d| simple(d));
    assert_eq!(
        trace,
        [
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::SetupActive),
            (P1, DecisionKind::MulliganExtraDraw { max: 1 }),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
}

#[test]
fn compat_simultaneous_mulligans_give_no_extra_draw() {
    // おたがいに無いときの配り直しは、C++ 版も引き直しの回数に数えない。
    let mut state = cabt(dealt(
        [copies(ENERGY, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    ));
    let trace = play(&mut state, |_, d| simple(d));
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::SetupActive),
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
}

#[test]
fn compat_repeated_mulligans_raise_the_extra_draw_limit() {
    // C++ 版も、相手だけで引き直した回数まで選べる。
    let found = (0..64).find_map(|n| {
        let mut state = cabt(dealt(
            [copies(BASIC, 7), copies(ENERGY, 7)],
            [
                copies(BASIC, 13),
                [copies(ENERGY, 12), vec![BASIC]].concat(),
            ],
            n,
        ));
        let trace = play(&mut state, |_, d| simple(d));
        trace
            .contains(&(P0, DecisionKind::MulliganExtraDraw { max: 2 }))
            .then_some(trace)
    });
    let trace = found.expect("2 回引き直すシードが無い");
    // プレイヤー 1 の手札のたねポケモンはバトル場に出した 1 枚だけなので、ベンチの判断は来ない。
    assert_eq!(
        trace[trace.len() - 3..],
        [
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::MulliganExtraDraw { max: 2 }),
            (P0, DecisionKind::SetupBench),
        ]
    );
}

#[test]
fn extra_draw_keeps_the_procedure_chosen_when_it_was_set() {
    // 追加で引く判断を待つ間に設定を公式へ変えても、積んだ互換モードの手順のまま進む。
    let mut state = cabt(dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    ));
    for _ in 0..2 {
        let pending = decision(&mut state);
        state.apply(pending.choices()[0]).unwrap();
    }
    assert_eq!(
        decision(&mut state).kind(),
        DecisionKind::MulliganExtraDraw { max: 1 }
    );
    let mut state = state.with_config(GameConfig::default());
    state.apply(Choice::Count(1)).unwrap();
    let trace = play(&mut state, |_, d| simple(d));
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
}

#[test]
fn mulligan_keeps_the_procedure_chosen_when_it_started() {
    // 準備のできた側がバトル場に出す前に設定を公式へ変えても、引き直しは互換モードの手順のまま進む。
    let mut state = cabt(dealt(
        [copies(BASIC, 7), copies(ENERGY, 7)],
        [copies(BASIC, 13), copies(BASIC, 13)],
        0,
    ));
    assert_eq!(decision(&mut state).kind(), DecisionKind::SetupActive);
    let mut state = state.with_config(GameConfig::default());
    let trace = play(&mut state, |_, d| {
        if let DecisionKind::MulliganExtraDraw { .. } = d.kind() {
            return Choice::Count(0);
        }
        simple(d)
    });
    assert_eq!(
        trace,
        [
            (P0, DecisionKind::SetupActive),
            (P1, DecisionKind::SetupActive),
            (P0, DecisionKind::MulliganExtraDraw { max: 1 }),
            (P0, DecisionKind::SetupBench),
            (P1, DecisionKind::SetupBench),
        ]
    );
}

/// デッキの中の並びを変えても、対戦は何も変わらない。相手から見た観測も変わらない（#210）。
#[test]
fn the_order_written_in_the_deck_does_not_matter() {
    let deck: Vec<CardId> = [vec![BASIC; 12], vec![STAGE1; 8], vec![OTHER_BASIC; 10]].concat();
    let mut reversed = deck.clone();
    reversed.reverse();
    let new =
        |own: &[CardId]| GameState::new(sample(), [own.to_vec(), deck.clone()], [3; 32]).unwrap();
    let (mut one, mut other) = (new(&deck), new(&reversed));
    assert_eq!(one, other);
    while let StepResult::Decision(decision) = one.step() {
        assert_eq!(other.step(), StepResult::Decision(decision.clone()));
        assert_eq!(one.observe(PlayerId::P1), other.observe(PlayerId::P1));
        if !one.in_setup() {
            break;
        }
        for state in [&mut one, &mut other] {
            state.apply(decision.choices()[0]).unwrap();
        }
    }
}

/// カードの番号は無作為で、近い番号が同じカードだとは限らない。番号を振り直しても、対戦の中身は
/// 変わらない。
#[test]
fn card_numbers_tell_nothing_about_the_deck() {
    let deck: Vec<CardId> = [vec![BASIC; 15], vec![STAGE1; 15]].concat();
    let contents = |state: &GameState| {
        PlayerId::ALL.map(|player| {
            let cards = state.zones(player).deck().iter();
            cards
                .map(|&card| state.card(card).unwrap().id())
                .collect::<Vec<_>>()
        })
    };
    let mut same_as_next = 0;
    let mut first = std::collections::BTreeMap::new();
    for seed in 0..100 {
        let seed = [seed; 32];
        let decks = [deck.clone(), deck.clone()];
        let plain = GameState::with_decks(sample(), decks.clone(), seed).unwrap();
        let mut numbered = GameState::new(sample(), decks, seed).unwrap();
        assert_eq!(contents(&plain), contents(&numbered));
        // 対戦の中の偶然は、番号の振り方に影響されない。
        assert_eq!(plain.clone().rng_mut().fork(), numbered.rng_mut().fork());
        let own = &numbered.cards()[..30];
        assert!(own.iter().all(|card| card.owner() == PlayerId::P0));
        same_as_next += own.windows(2).filter(|w| w[0].id() == w[1].id()).count();
        *first.entry(own[0].id()).or_insert(0) += 1;
    }
    // 並びの順なら 29 組のうち 28 組。無作為なら 14 組。
    assert!((1200..1600).contains(&same_as_next), "{same_as_next}");
    assert!(first.values().all(|&count| count > 30), "{first:?}");
}

/// 引き直しで見せる手札の順から、引いた順は分からない。
#[test]
fn a_mulligan_shows_the_hand_in_an_order_that_tells_nothing() {
    let deck: Vec<CardId> = [vec![STAGE1; 4], vec![ENERGY; 4]].concat();
    let mut state = GameState::with_decks(sample(), [deck.clone(), deck], [0; 32]).unwrap();
    draw(&mut state, P0, 7).unwrap();
    let mut seen = Vec::new();
    for seed in 0..10 {
        let (_, zones) = state.cards_and_zones_mut();
        GameRng::from_seed([seed; 32]).shuffle(zones[0].hand_mut());
        let mut branch = state.clone();
        branch.take_events();
        return_hand_revealed(&mut branch, P0).unwrap();
        seen.push(branch.take_events().view(P1));
    }
    assert!(seen.iter().all(|view| *view == seen[0]));
}

/// 対戦準備でバトル場にだけ出せる 1 進化ポケモン。
const STARTER: CardId = CardId(900);
/// たねポケモン。
const SEED: CardId = CardId(901);
const FIRE: CardId = CardId(902);

fn starter_cards() -> Arc<dyn CardCatalog> {
    let basic = crate::testing::TestPokemon::basic;
    let kind = crate::catalog::EnergyType::Fire;
    crate::testing::TestCatalog::new()
        .add_pokemon(SEED, basic(kind, 60))
        .add_pokemon(
            STARTER,
            basic(kind, 90)
                .stage(crate::catalog::Stage::Stage1)
                .active_in_setup(),
        )
        .add_energy(FIRE, kind)
        .build()
}

/// [`dealt`] と同じ。手札の残りは [`FIRE`]。
fn starter_dealt(hands: [&[CardId]; 2]) -> GameState {
    let decks = hands.map(|hand| {
        let mut deck = vec![SEED; 13];
        deck.resize(20 - hand.len(), FIRE);
        deck.extend(hand);
        deck
    });
    let mut state = GameState::with_decks(starter_cards(), decks, seed(3)).unwrap();
    for player in PlayerId::ALL {
        draw(&mut state, player, HAND_SIZE).unwrap();
    }
    state.push_frame(Frame::Setup(SetupFrame::CheckBasics { first: P0 }));
    state
}

/// しゅんぱつりょく：手札にたねポケモンが無くても、出して始めるか、引き直すかを選べる（公式 Q&A の
/// エースバーンとレントラー）。
#[test]
fn a_starter_without_basics_may_start_or_mulligan() {
    let only = [STARTER, FIRE, FIRE, FIRE, FIRE, FIRE, FIRE];
    let with_basic = [SEED, STARTER, FIRE, FIRE, FIRE, FIRE, FIRE];
    // 出して始める。
    let mut state = starter_dealt([&only, &with_basic]);
    let mulligan = decision(&mut state);
    assert_eq!(
        (mulligan.player(), mulligan.kind()),
        (P0, DecisionKind::Mulligan)
    );
    // 相手には、まだ何も伝えていない。判断の中身は、たねポケモンが無いと教えるので、仮定できない。
    assert_eq!(state.setup_report(P0).has_basic(), None);
    assert!(state.information_set(P1).is_err());
    assert!(state.information_set(P0).is_ok());
    let saved = serde_json::to_value(&state).unwrap();
    assert_eq!(GameState::restore(saved, starter_cards()).unwrap(), state);
    state.apply(Choice::No).unwrap();
    let active = decision(&mut state);
    assert_eq!(
        (active.player(), active.kind()),
        (P0, DecisionKind::SetupActive)
    );
    assert_eq!(active.choices().len(), 1);
    for player in PlayerId::ALL {
        assert_eq!(state.setup_report(player).has_basic(), Some(true));
    }
    state.apply(active.choices()[0]).unwrap();
    // たねポケモンがあっても、バトル場にはどちらも出せる。ベンチには、たねポケモンだけを出せる。
    let active = decision(&mut state);
    assert_eq!(
        (active.player(), active.kind()),
        (P1, DecisionKind::SetupActive)
    );
    assert_eq!(active.choices().len(), 2);
    let id = |state: &GameState, choice| {
        let Choice::Card(card) = choice else {
            panic!("カードではない：{choice:?}");
        };
        state.card(card).unwrap().id()
    };
    let starter = active.choices().iter().copied();
    let starter = starter.filter(|&choice| id(&state, choice) == STARTER);
    state.apply(starter.last().unwrap()).unwrap();
    let bench = decision(&mut state);
    assert_eq!(
        (bench.player(), bench.kind()),
        (P1, DecisionKind::SetupBench)
    );
    let mut cards = bench
        .choices()
        .iter()
        .filter(|c| matches!(c, Choice::Card(_)));
    assert!(cards.all(|&choice| id(&state, choice) == SEED));

    // 引き直す。引き直したあとの手札については、もう一度伝える。
    let mut state = starter_dealt([&only, &with_basic]);
    decision(&mut state);
    state.apply(Choice::Yes).unwrap();
    let next = decision(&mut state);
    assert_eq!(
        (next.player(), next.kind()),
        (P1, DecisionKind::SetupActive)
    );
    assert_eq!(state.setup_report(P0).has_basic(), Some(false));
    let trace = play(&mut state, |_, decision| simple(decision));
    assert!(trace.contains(&(P1, DecisionKind::MulliganExtraDraw { max: 1 })));
    assert!(state.setup_report(P0).mulligans() >= 1);
}

/// 裏向きのバトルポケモンは、たねポケモンでないかもしれない。ベンチは、たねポケモンだけ。
#[test]
fn a_face_down_active_pokemon_may_be_a_starter() {
    let hand = [SEED, SEED, STARTER, FIRE, FIRE, FIRE, FIRE];
    let mut state = starter_dealt([&hand, &hand]);
    for _ in 0..3 {
        let decision = decision(&mut state);
        state.apply(simple(&decision)).unwrap();
    }
    decision(&mut state);
    let zones = state.zones(P0);
    let mut deck: Vec<CardId> = state
        .cards()
        .iter()
        .filter(|c| c.owner() == P0)
        .map(|c| c.id())
        .collect();
    deck.sort_unstable();
    assert_eq!(zones.field().count(), 1);
    let info = state.information_set(P1).unwrap();
    let mut rng = GameRng::from_seed(seed(5));
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..200 {
        let built = info.determinize(&deck, &mut rng).unwrap();
        let active = built.zones(P0).active().unwrap().card();
        seen.insert(built.card(active).unwrap().id());
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [STARTER, SEED]);
}

fn hand_ids(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let hand = state.zones(player).hand().iter();
    let mut ids: Vec<CardId> = hand.map(|&card| state.card(card).unwrap().id()).collect();
    ids.sort_unstable();
    ids
}

/// 先攻を選び、両者に手札を配った状態。
fn dealt_with(
    decks: [Vec<CardId>; 2],
    hands: [Vec<CardId>; 2],
    seed: [u8; 32],
) -> Result<GameState, NewGameError> {
    let mut state = GameState::with_opening_hands(sample(), decks, seed, hands)?;
    // 始める前に保存しても、指定は残る。
    let saved = serde_json::to_value(&state).unwrap();
    assert_eq!(GameState::restore(saved, sample()).unwrap(), state);
    assert_eq!(decision(&mut state).kind(), DecisionKind::ChooseTurnOrder);
    state.apply(Choice::GoFirst).unwrap();
    decision(&mut state);
    Ok(state)
}

/// 指定したカードが最初の手札に入り、残りはデッキのどのカードにもなる。
#[test]
fn named_cards_are_in_the_opening_hand() {
    let deck: Vec<CardId> = [copies(BASIC, 4), copies(STAGE1, 6), copies(ENERGY, 50)].concat();
    let named = vec![STAGE1, BASIC, STAGE1];
    let mut stage1_in_rest = 0;
    let mut basics_in_rest = 0;
    for n in 0..200 {
        let hands = [named.clone(), vec![]];
        let state = dealt_with([deck.clone(), copies(BASIC, 20)], hands, seed(n)).unwrap();
        let hand = hand_ids(&state, P0);
        assert_eq!(hand.len(), HAND_SIZE);
        let count = |id| hand.iter().filter(|&&card| card == id).count();
        assert!(count(STAGE1) >= 2 && count(BASIC) >= 1, "{hand:?}");
        stage1_in_rest += count(STAGE1) - 2;
        basics_in_rest += count(BASIC) - 1;
        assert_eq!(state.setup_report(P0).mulligans(), 0);
        assert_eq!(state.check_invariants(), Ok(()));

        let mut owned: Vec<CardId> = state
            .cards()
            .iter()
            .take(60)
            .map(CardInstance::id)
            .collect();
        owned.sort_unstable();
        assert_eq!(owned, deck);
    }
    // 残り 4 枚は、57 枚から偏りなく来る。期待値はどちらも 200 * 4 * (4, 3) / 57 で、56 と 42。
    assert!((30..=85).contains(&stage1_in_rest), "{stage1_in_rest}");
    assert!((20..=70).contains(&basics_in_rest), "{basics_in_rest}");
}

/// 指定した手札にたねポケモンが無ければ、残りに入れる。引き直さないので、指定した手札は残る。
#[test]
fn a_named_hand_without_a_basic_gets_one_among_the_rest() {
    let deck: Vec<CardId> = [copies(BASIC, 1), copies(STAGE1, 9), copies(ENERGY, 50)].concat();
    let large = [copies(BASIC, 1), copies(ENERGY, 20_000)].concat();
    for (deck, named, seeds) in [
        (&deck, copies(STAGE1, 6), 20),
        (&deck, vec![ENERGY], 20),
        (&large, copies(ENERGY, 6), 1),
    ] {
        for n in 0..seeds {
            let hands = [vec![], named.clone()];
            let state = dealt_with([copies(BASIC, 20), deck.clone()], hands, seed(n)).unwrap();
            let hand = hand_ids(&state, P1);
            assert!(hand.contains(&BASIC), "{hand:?}");
            let kept = hand.iter().filter(|&&card| card == named[0]).count();
            assert!(kept >= named.len(), "{hand:?}");
            assert_eq!(state.setup_report(P1).mulligans(), 0);
        }
    }
}

#[test]
fn an_impossible_opening_hand_is_an_error() {
    let deck: Vec<CardId> = [copies(BASIC, 2), copies(ENERGY, 58)].concat();
    let start = |hand| {
        let decks = [deck.clone(), deck.clone()];
        GameState::with_opening_hands(sample(), decks, seed(0), [vec![], hand]).map(|_| ())
    };
    let lacking = NewGameError::OpeningHandNotInDeck {
        player: P1,
        id: BASIC,
    };
    assert_eq!(start(copies(BASIC, 3)), Err(lacking));
    let len = 8;
    let large = NewGameError::OpeningHandTooLarge { player: P1, len };
    assert_eq!(start(copies(ENERGY, len)), Err(large));
    let without_basic = NewGameError::OpeningHandWithoutBasic(P1);
    assert_eq!(start(copies(ENERGY, 7)), Err(without_basic));
    assert_eq!(
        start([copies(BASIC, 1), copies(ENERGY, 6)].concat()),
        Ok(())
    );
}

/// 相手が指定した手札は、配る前でも分からない。
#[test]
fn the_opponents_named_hand_is_not_in_the_information_set() {
    let deck: Vec<CardId> = [copies(BASIC, 4), copies(ENERGY, 56)].concat();
    let seen_with = |named| {
        let decks = [deck.clone(), deck.clone()];
        let hands = [vec![ENERGY], named];
        let mut state = GameState::with_opening_hands(sample(), decks, seed(0), hands).unwrap();
        decision(&mut state);
        state.information_set(P0).unwrap()
    };
    assert_eq!(seen_with(vec![BASIC, BASIC]), seen_with(vec![]));
}
