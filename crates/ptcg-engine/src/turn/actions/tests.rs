//! 番の中の行動のテスト。根拠は上級ガイド p.7〜11（エネルギーをつける、にげる）。
//! カードは架空のもの（`catalog::testing`）。

use super::*;
use crate::catalog::testing::{BASIC, ENERGY, OTHER_BASIC, OTHER_ENERGY, STAGE1, sample};
use crate::decision::{
    AbortReason, ChoiceError, DecisionKind, Outcome, PendingDecision, StepResult,
};
use crate::ids::{CardId, CardIdx};
use crate::zones::FieldPokemon;

mod evolve;

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

/// 手札にあっても行動に関係しないカード。山札を埋め、番の最初に引くのはこれ。
const FILLER: CardId = STAGE1;

/// プレイヤー 0 の場と手札。
#[derive(Default)]
struct Board {
    active: Vec<CardId>,
    /// バトルポケモンに付けておくエネルギー。
    active_energies: Vec<CardId>,
    bench: Vec<CardId>,
    hand: Vec<CardId>,
}

/// 山札から `id` のカードを 1 枚探して `to` へ動かす。
fn take(state: &mut GameState, player: PlayerId, id: CardId, to: Location) -> CardIdx {
    let card = *state
        .zones(player)
        .deck()
        .iter()
        .rev()
        .find(|&&card| state.card(card).unwrap().id() == id)
        .unwrap();
    state
        .move_card(card, Location::new(player, Zone::Deck), to)
        .unwrap();
    card
}

/// プレイヤー 0 の場と手札を `board` にし、プレイヤー 0 の最初の番の行動を待つ状態。
/// 番の最初に、手札に [`FILLER`] を 1 枚引いている。プレイヤー 1 はバトル場にたねポケモンが 1 匹。
fn start(board: Board) -> GameState {
    let mut deck0 = vec![FILLER; 6];
    deck0.extend(
        board
            .active
            .iter()
            .chain(&board.active_energies)
            .chain(&board.bench)
            .chain(&board.hand),
    );
    let deck1 = vec![BASIC, FILLER, FILLER, FILLER, FILLER, FILLER];
    let mut state = GameState::with_decks(sample(), [deck0, deck1], [0; 32]).unwrap();
    let loc = Location::new;
    for &id in &board.active {
        take(&mut state, P0, id, loc(P0, Zone::Active));
    }
    let active = state.zones(P0).active().map(FieldPokemon::card);
    for &id in &board.active_energies {
        let energy = take(&mut state, P0, id, loc(P0, Zone::Hand));
        state
            .attach_energy(energy, loc(P0, Zone::Hand), active.unwrap())
            .unwrap();
    }
    for &id in &board.bench {
        take(&mut state, P0, id, loc(P0, Zone::Bench));
    }
    for &id in &board.hand {
        take(&mut state, P0, id, loc(P0, Zone::Hand));
    }
    take(&mut state, P1, BASIC, loc(P1, Zone::Active));
    for player in PlayerId::ALL {
        state
            .move_deck_top(player, loc(player, Zone::Prizes))
            .unwrap();
    }
    state.start_first_turn(P0);
    assert_eq!(decision(&mut state).kind(), DecisionKind::MainAction);
    assert_eq!(state.check_invariants(), Ok(()));
    state
}

fn decision(state: &mut GameState) -> PendingDecision {
    match state.step() {
        StepResult::Decision(decision) => decision,
        other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
            panic!("判断待ちではない：{other:?}")
        }
    }
}

/// 手札の、`id` のカード。
fn in_hand(state: &GameState, id: CardId) -> Vec<CardIdx> {
    cards_with_id(state, state.zones(P0).hand(), id)
}

fn cards_with_id(state: &GameState, cards: &[CardIdx], id: CardId) -> Vec<CardIdx> {
    cards
        .iter()
        .copied()
        .filter(|&card| state.card(card).unwrap().id() == id)
        .collect()
}

fn active(state: &GameState) -> &FieldPokemon {
    state.zones(P0).active().unwrap()
}

fn bench_cards(state: &GameState) -> Vec<CardIdx> {
    state
        .zones(P0)
        .bench()
        .iter()
        .map(FieldPokemon::card)
        .collect()
}

fn knowers(state: &GameState, card: CardIdx) -> Vec<PlayerId> {
    PlayerId::ALL
        .into_iter()
        .filter(|&player| state.card(card).unwrap().is_known_by(player))
        .collect()
}

/// 両者が番を終え、プレイヤー 0 の次の番の行動を待つ。
fn pass_round(state: &mut GameState) {
    state.apply(Choice::EndTurn).unwrap();
    assert_eq!(decision(state).player(), P1);
    state.apply(Choice::EndTurn).unwrap();
    let pending = decision(state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P0, DecisionKind::MainAction)
    );
}

#[test]
fn basic_pokemon_from_hand_can_be_put_on_the_bench_face_up() {
    // あそびかた「自分の番にできること」：手札のたねポケモンをベンチに出す。番に何回でも出せる。
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![BASIC, ENERGY, BASIC, OTHER_BASIC],
        ..Board::default()
    });
    let basics = in_hand(&state, BASIC);
    let other = in_hand(&state, OTHER_BASIC)[0];
    let smallest = *basics.iter().min().unwrap();
    let play: Vec<Choice> = decision(&mut state)
        .choices()
        .iter()
        .copied()
        .filter(|choice| matches!(choice, Choice::PlayBasic { .. }))
        .collect();
    // 同じカードはまとめる（docs/design-decisions.md 5 章）。
    assert_eq!(
        play,
        [
            Choice::PlayBasic { card: smallest },
            Choice::PlayBasic { card: other }
        ]
    );

    state.apply(Choice::PlayBasic { card: smallest }).unwrap();
    assert_eq!(bench_cards(&state), [smallest]);
    assert_eq!(knowers(&state, smallest), PlayerId::ALL);
    let pending = decision(&mut state);
    assert_eq!(pending.kind(), DecisionKind::MainAction);
    assert!(pending.offers(Choice::PlayBasic { card: other }));
    state.apply(Choice::PlayBasic { card: other }).unwrap();
    assert_eq!(bench_cards(&state), [smallest, other]);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn basic_pokemon_is_not_offered_when_the_bench_is_full() {
    let mut state = start(Board {
        active: vec![BASIC],
        bench: vec![BASIC; 5],
        hand: vec![OTHER_BASIC],
        ..Board::default()
    });
    let other = in_hand(&state, OTHER_BASIC)[0];
    let choice = Choice::PlayBasic { card: other };
    assert!(!decision(&mut state).offers(choice));
    assert_eq!(state.apply(choice), Err(ChoiceError::NotOffered(choice)));

    // スタジアムで枠が増えれば出せる。
    state.set_bench_capacity(P0, 8).unwrap();
    assert!(decision(&mut state).offers(choice));
}

#[test]
fn energy_is_attached_to_any_own_pokemon_once_per_turn() {
    // 上級ガイド p.7〜11：手札のエネルギーをつけられるのは、1 つの番に 1 回。
    let mut state = start(Board {
        active: vec![BASIC],
        bench: vec![OTHER_BASIC],
        hand: vec![ENERGY, ENERGY, OTHER_ENERGY],
        ..Board::default()
    });
    let fire = *in_hand(&state, ENERGY).iter().min().unwrap();
    let water = in_hand(&state, OTHER_ENERGY)[0];
    let active_card = active(&state).card();
    let bench = bench_cards(&state)[0];
    let attach: Vec<Choice> = decision(&mut state)
        .choices()
        .iter()
        .copied()
        .filter(|choice| matches!(choice, Choice::Attach { .. }))
        .collect();
    // 同じエネルギーはまとめ、つける先のポケモンはまとめない。
    assert_eq!(
        attach,
        [
            Choice::Attach {
                energy: fire,
                to: active_card
            },
            Choice::Attach {
                energy: fire,
                to: bench
            },
            Choice::Attach {
                energy: water,
                to: active_card
            },
            Choice::Attach {
                energy: water,
                to: bench
            },
        ]
    );
    // 相手のポケモンにはつけられない。
    let theirs = state.zones(P1).active().unwrap().card();
    assert!(
        !attach
            .iter()
            .any(|choice| matches!(choice, Choice::Attach { to, .. } if *to == theirs))
    );

    state
        .apply(Choice::Attach {
            energy: fire,
            to: bench,
        })
        .unwrap();
    assert_eq!(state.zones(P0).bench()[0].energies(), [fire]);
    assert!(!state.zones(P0).hand().contains(&fire));
    assert_eq!(knowers(&state, fire), PlayerId::ALL);
    assert!(state.turn().unwrap().has_used(OncePerTurn::AttachEnergy));

    // 同じ番には、もうつけられない。
    let pending = decision(&mut state);
    assert_eq!(pending.kind(), DecisionKind::MainAction);
    assert!(
        !pending
            .choices()
            .iter()
            .any(|choice| matches!(choice, Choice::Attach { .. }))
    );
    let again = Choice::Attach {
        energy: water,
        to: active_card,
    };
    assert_eq!(state.apply(again), Err(ChoiceError::NotOffered(again)));

    // 次の自分の番には、またつけられる。番の記録は番の終わりで消える。
    pass_round(&mut state);
    assert!(!state.turn().unwrap().has_used(OncePerTurn::AttachEnergy));
    assert!(decision(&mut state).offers(again));
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn what_was_used_this_turn_is_observed_by_both_players() {
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![ENERGY],
        ..Board::default()
    });
    let energy = in_hand(&state, ENERGY)[0];
    let to = active(&state).card();
    state.apply(Choice::Attach { energy, to }).unwrap();
    for viewer in PlayerId::ALL {
        let observation = state.observe(viewer);
        let turn = observation.turn().unwrap();
        assert!(turn.has_used(OncePerTurn::AttachEnergy));
        assert!(!turn.has_used(OncePerTurn::Retreat));
        let energies = observation.player(P0).active().unwrap().energies();
        assert_eq!(
            energies.iter().map(|card| card.idx()).collect::<Vec<_>>(),
            [energy]
        );
        let json = serde_json::to_value(&observation).unwrap();
        assert_eq!(json["turn"]["used"]["attach_energy"], true);
        assert_eq!(json["players"][0]["active"]["energies"][0]["id"], ENERGY.0);
    }
}

#[test]
fn retreat_discards_the_energy_and_switches_with_a_bench_pokemon() {
    // 上級ガイド p.7〜8：にげるためのエネルギーぶんトラッシュし、ベンチのポケモンと入れ替える。
    // 付いているカードは、入れ替えても残る（docs/design-effects.md 9.3）。
    let mut state = start(Board {
        active: vec![BASIC],
        active_energies: vec![ENERGY, OTHER_ENERGY],
        bench: vec![OTHER_BASIC, BASIC],
        ..Board::default()
    });
    let old_active = active(&state).clone();
    let [fire, water] = [old_active.energies()[0], old_active.energies()[1]];
    let bench = bench_cards(&state);
    assert!(decision(&mut state).offers(Choice::Retreat));

    state.apply(Choice::Retreat).unwrap();
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P0, DecisionKind::RetreatEnergy { cost: 1 })
    );
    // ちょうどコストの数を選ぶので、終わりは選べない。
    assert_eq!(pending.choices(), [Choice::Card(fire), Choice::Card(water)]);
    assert_eq!((pending.picks().min(), pending.picks().max()), (1, 1));

    state.apply(Choice::Card(water)).unwrap();
    assert_eq!(state.zones(P0).discard(), [water]);
    assert_eq!(knowers(&state, water), PlayerId::ALL);
    let pending = decision(&mut state);
    assert_eq!(
        pending.kind(),
        DecisionKind::NewActive {
            reason: NewActiveReason::Retreat
        }
    );
    assert_eq!(
        pending.choices(),
        [Choice::Card(bench[0]), Choice::Card(bench[1])]
    );

    state.apply(Choice::Card(bench[1])).unwrap();
    assert_eq!(active(&state).card(), bench[1]);
    // にげたポケモンは、入れ替えた相手の位置に、残ったエネルギーと一緒に入る。
    assert_eq!(bench_cards(&state), [bench[0], old_active.card()]);
    assert_eq!(state.zones(P0).bench()[1].energies(), [fire]);

    // 同じ番には、もうにげられない。エネルギーはまだつけられる。
    let pending = decision(&mut state);
    assert_eq!(pending.kind(), DecisionKind::MainAction);
    assert!(!pending.offers(Choice::Retreat));
    assert_eq!(
        state.apply(Choice::Retreat),
        Err(ChoiceError::NotOffered(Choice::Retreat))
    );
    assert!(state.turn().unwrap().has_used(OncePerTurn::Retreat));
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn retreat_is_not_offered_without_enough_energy_or_a_bench_pokemon() {
    // 上級ガイド p.7〜8：にげるためのエネルギーが足りないときと、ベンチにポケモンがいないときは、にげられない。
    let mut no_energy = start(Board {
        active: vec![BASIC],
        bench: vec![OTHER_BASIC],
        hand: vec![ENERGY],
        ..Board::default()
    });
    assert!(!decision(&mut no_energy).offers(Choice::Retreat));
    // エネルギーをつければ、にげられる。
    let energy = in_hand(&no_energy, ENERGY)[0];
    let to = active(&no_energy).card();
    no_energy.apply(Choice::Attach { energy, to }).unwrap();
    assert!(decision(&mut no_energy).offers(Choice::Retreat));

    let mut short = start(Board {
        active: vec![STAGE1],
        active_energies: vec![ENERGY],
        bench: vec![BASIC],
        ..Board::default()
    });
    assert!(!decision(&mut short).offers(Choice::Retreat));

    let mut no_bench = start(Board {
        active: vec![BASIC],
        active_energies: vec![ENERGY],
        ..Board::default()
    });
    assert!(!decision(&mut no_bench).offers(Choice::Retreat));
}

#[test]
fn pokemon_without_retreat_cost_retreats_without_discarding() {
    let mut state = start(Board {
        active: vec![OTHER_BASIC],
        bench: vec![BASIC],
        ..Board::default()
    });
    let bench = bench_cards(&state)[0];
    assert!(decision(&mut state).offers(Choice::Retreat));
    state.apply(Choice::Retreat).unwrap();
    // トラッシュするエネルギーが無いので、新しいバトルポケモンを選ぶ判断から来る。
    assert_eq!(
        decision(&mut state).kind(),
        DecisionKind::NewActive {
            reason: NewActiveReason::Retreat
        }
    );
    state.apply(Choice::Card(bench)).unwrap();
    assert_eq!(active(&state).card(), bench);
    assert!(state.zones(P0).discard().is_empty());
}

#[test]
fn retreat_works_with_a_full_bench() {
    // 上級ガイド p.7〜8：ベンチが満員でも、にげられる。
    let mut state = start(Board {
        active: vec![BASIC],
        active_energies: vec![ENERGY],
        bench: vec![OTHER_BASIC; 5],
        ..Board::default()
    });
    let old_active = active(&state).card();
    let bench = bench_cards(&state);
    assert_eq!(state.zones(P0).bench_room(), 0);
    let energy = active(&state).energies()[0];
    state
        .apply_many(&[
            Choice::Retreat,
            Choice::Card(energy),
            Choice::Card(bench[4]),
        ])
        .unwrap();
    assert_eq!(active(&state).card(), bench[4]);
    assert_eq!(state.zones(P0).bench().len(), 5);
    assert_eq!(bench_cards(&state)[4], old_active);
    assert_eq!(decision(&mut state).kind(), DecisionKind::MainAction);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn same_energies_are_one_choice_when_retreating() {
    // にげるコスト 2 のポケモンに、同じエネルギーが 3 枚付いている。
    let mut state = start(Board {
        active: vec![STAGE1],
        active_energies: vec![ENERGY; 3],
        bench: vec![BASIC],
        ..Board::default()
    });
    state.apply(Choice::Retreat).unwrap();
    for picked in 0..2 {
        let pending = decision(&mut state);
        assert_eq!(pending.kind(), DecisionKind::RetreatEnergy { cost: 2 });
        assert_eq!(pending.picks().picked(), picked);
        let smallest = *active(&state).energies().iter().min().unwrap();
        assert_eq!(pending.choices(), [Choice::Card(smallest)]);
        state.apply(Choice::Card(smallest)).unwrap();
    }
    assert!(matches!(
        decision(&mut state).kind(),
        DecisionKind::NewActive { .. }
    ));
    assert_eq!(state.zones(P0).discard().len(), 2);
    assert_eq!(active(&state).energies().len(), 1);
}

#[test]
fn retreat_continues_the_same_after_save_and_restore() {
    let mut state = start(Board {
        active: vec![STAGE1],
        active_energies: vec![ENERGY, OTHER_ENERGY],
        bench: vec![BASIC],
        ..Board::default()
    });
    let energy = active(&state).energies()[0];
    state
        .apply_many(&[Choice::Retreat, Choice::Card(energy)])
        .unwrap();
    let pending = decision(&mut state);
    assert_eq!(pending.picks().picked(), 1);
    let json = serde_json::to_string(&state).unwrap();
    let mut restored =
        GameState::restore(&mut serde_json::Deserializer::from_str(&json), sample()).unwrap();
    assert_eq!(restored, state);
    assert_eq!(decision(&mut restored), pending);
    let rest = active(&state).energies()[0];
    let bench = bench_cards(&state)[0];
    for game in [&mut state, &mut restored] {
        game.apply_many(&[Choice::Card(rest), Choice::Card(bench)])
            .unwrap();
    }
    assert_eq!(restored, state);
    assert_eq!(active(&state).card(), bench);
}

#[test]
fn restoring_broken_attached_cards_fails() {
    let state = start(Board {
        active: vec![BASIC],
        active_energies: vec![ENERGY],
        ..Board::default()
    });
    let energy = active(&state).energies()[0];
    let restore = |value| GameState::restore(value, sample());
    let value = serde_json::to_value(&state).unwrap();
    assert!(restore(value.clone()).is_ok());

    // 付いているカードが基本エネルギーでない。
    let mut broken = value.clone();
    broken["cards"][energy.as_usize()]["id"] = serde_json::json!(BASIC.0);
    let error = restore(broken).unwrap_err();
    assert!(error.to_string().contains("AttachedNotEnergy"), "{error}");

    // 付いているカードを、相手が知らない。
    let mut broken = value.clone();
    broken["cards"][energy.as_usize()]["known"] = serde_json::json!([true, false]);
    let error = restore(broken).unwrap_err();
    assert!(error.to_string().contains("NotKnown"), "{error}");

    // 付いているカードが、トラッシュにもある。
    let mut broken = value;
    broken["players"][0]["discard"] = serde_json::json!([energy.0]);
    assert!(restore(broken).is_err());
}

#[test]
fn retreat_aborts_instead_of_panicking_when_energy_runs_out() {
    // にげるコスト 2 のポケモンに 1 個しか付いていないまま、にげる途中に入った場合（テストで直接積む）。
    let mut state = start(Board {
        active: vec![STAGE1],
        active_energies: vec![ENERGY],
        bench: vec![OTHER_BASIC],
        ..Board::default()
    });
    state.apply(Choice::EndTurn).unwrap();
    let energy = active(&state).energies()[0];
    state.push_frame(Frame::Turn(TurnFrame::RetreatEnergy {
        cost: 2,
        discarded: 0,
        cards: 0,
    }));
    // 番を終える処理より先に、積んだフレームを処理する。
    assert_eq!(
        decision(&mut state).kind(),
        DecisionKind::RetreatEnergy { cost: 2 }
    );
    state.apply(Choice::Card(energy)).unwrap();
    assert_eq!(
        state.step(),
        StepResult::Finished(Outcome::Aborted(AbortReason::NoChoices))
    );
}

#[test]
fn a_saved_retreat_must_match_its_cost() {
    // にげるプレイヤーは手番から導く。必要な数は、トラッシュし始めるまでは今の数と同じでなければならない。
    let mut state = start(Board {
        active: vec![STAGE1],
        active_energies: vec![ENERGY, OTHER_ENERGY],
        bench: vec![BASIC],
        ..Board::default()
    });
    let restore = |value| GameState::restore(value, sample());

    // Retreat を選んだ直後（フレームはまだスタックにある）。
    state.apply(Choice::Retreat).unwrap();
    let value = serde_json::to_value(&state).unwrap();
    let frames = value["stack"]["frames"].as_array().unwrap();
    let retreat = frames
        .iter()
        .position(|frame| frame["Turn"].get("RetreatEnergy").is_some())
        .unwrap();
    assert_eq!(
        frames[retreat]["Turn"]["RetreatEnergy"],
        serde_json::json!({ "cost": 2, "discarded": 0, "cards": 0 })
    );
    assert!(frames.iter().any(|frame| frame["Turn"] == "RetreatSwitch"));
    assert!(restore(value.clone()).is_ok());
    // トラッシュした枚数がコスト（2）を超える。
    let mut broken = value;
    broken["stack"]["frames"][retreat]["Turn"]["RetreatEnergy"] =
        serde_json::json!({ "cost": 2, "discarded": 3, "cards": 3 });
    let error = restore(broken).unwrap_err();
    assert!(error.to_string().contains("InconsistentFrame"), "{error}");

    // 必要な数を減らす。
    let mut broken = serde_json::to_value(&state).unwrap();
    broken["stack"]["frames"][retreat]["Turn"]["RetreatEnergy"]["cost"] = serde_json::json!(1);
    let error = restore(broken).unwrap_err();
    assert!(error.to_string().contains("InconsistentFrame"), "{error}");

    // 判断を待っているとき。
    let pending = decision(&mut state);
    assert_eq!(pending.kind(), DecisionKind::RetreatEnergy { cost: 2 });
    let value = serde_json::to_value(&state).unwrap();
    let set = |value: &serde_json::Value, discarded: u8, cards: u8| {
        let mut value = value.clone();
        value["stack"]["progress"]["Waiting"]["Turn"]["RetreatEnergy"] =
            serde_json::json!({ "cost": 2, "discarded": discarded, "cards": cards });
        value
    };
    assert_eq!(restore(set(&value, 0, 0)).unwrap(), state);
    // 前の版の保存データは、枚数の代わりに `smallest` を持つ。
    let mut old = value.clone();
    old["stack"]["progress"]["Waiting"]["Turn"]["RetreatEnergy"] =
        serde_json::json!({ "cost": 2, "discarded": 1, "smallest": 1 });
    assert!(restore(old).is_ok());
    // 選び終えたはずの判断は、選択肢を作れない。
    let error = restore(set(&value, 2, 2)).unwrap_err();
    assert!(error.to_string().contains("NoDecision"), "{error}");
    // 個数より多くの枚数はトラッシュできない。
    let error = restore(set(&value, 1, 2)).unwrap_err();
    assert!(error.to_string().contains("InconsistentFrame"), "{error}");
    let error = restore(set(&value, 5, 3)).unwrap_err();
    assert!(error.to_string().contains("InconsistentFrame"), "{error}");
}

#[test]
fn new_active_after_a_knock_out_moves_a_bench_pokemon_to_the_empty_active_spot() {
    // きぜつ（#20）で使う。バトル場が空なので、入れ替えではなく出す。
    let mut state = start(Board {
        active: vec![BASIC],
        bench: vec![OTHER_BASIC],
        ..Board::default()
    });
    let old = active(&state).card();
    state
        .move_card(
            old,
            Location::new(P0, Zone::Active),
            Location::new(P0, Zone::Discard),
        )
        .unwrap();
    state.apply(Choice::EndTurn).unwrap();
    state.push_frame(Frame::Turn(TurnFrame::KnockedOutNewActive { player: P0 }));
    let bench = bench_cards(&state)[0];
    assert_eq!(decision(&mut state).choices(), [Choice::Card(bench)]);
    state.apply(Choice::Card(bench)).unwrap();
    assert_eq!(active(&state).card(), bench);
    assert!(state.zones(P0).bench().is_empty());
}

#[test]
fn hand_actions_follow_the_hand_order() {
    // 選択肢の並びは公式ルールで決まらないので、C++ 版と同じく手札の順にする。
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![ENERGY, OTHER_BASIC],
        ..Board::default()
    });
    let energy = in_hand(&state, ENERGY)[0];
    let basic = in_hand(&state, OTHER_BASIC)[0];
    let to = active(&state).card();
    assert_eq!(
        decision(&mut state).choices(),
        [
            Choice::Attach { energy, to },
            Choice::PlayBasic { card: basic },
            Choice::EndTurn
        ]
    );
}
