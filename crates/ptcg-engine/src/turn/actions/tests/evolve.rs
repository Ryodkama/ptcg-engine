//! 進化のテスト。根拠は上級ガイド p.8 と、あそびかた「ポケモンを進化させる」
//! （おたがいの最初の番と、場に出したか進化したその番のポケモンは進化できない。
//! ダメカンやエネルギーはそのまま）。

use super::*;
use crate::catalog::testing::STAGE2;
use crate::state::ZoneError;

/// 手札の `id` のうち、選択肢に使われる `CardIdx` の最も小さい 1 枚。
fn smallest_in_hand(state: &GameState, id: CardId) -> CardIdx {
    in_hand(state, id).into_iter().min().unwrap()
}

fn evolve_choices(pending: &PendingDecision) -> Vec<Choice> {
    pending
        .choices()
        .iter()
        .copied()
        .filter(|choice| matches!(choice, Choice::Evolve { .. }))
        .collect()
}

#[test]
fn evolution_is_not_offered_on_either_players_first_turn() {
    // 上級ガイド p.8：先攻の最初の番も、後攻の最初の番も進化できない。
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![STAGE1],
        ..Board::default()
    });
    assert_eq!(evolve_choices(&decision(&mut state)), []);

    // 後攻の最初の番。プレイヤー 1 はバトル場にたねポケモンがいて、引いた 1 進化が手札にある。
    state.apply(Choice::EndTurn).unwrap();
    let pending = decision(&mut state);
    assert_eq!(pending.player(), P1);
    assert!(!in_hand_of(&state, P1, STAGE1).is_empty());
    assert_eq!(evolve_choices(&pending), []);

    // 3 番目の番（先攻の 2 回目）からは進化できる。
    state.apply(Choice::EndTurn).unwrap();
    let pending = decision(&mut state);
    let card = smallest_in_hand(&state, STAGE1);
    let target = active(&state).card();
    assert_eq!(evolve_choices(&pending), [Choice::Evolve { card, target }]);

    // 後攻の 2 回目の番も進化できる。
    state.apply(Choice::EndTurn).unwrap();
    let pending = decision(&mut state);
    assert_eq!(pending.player(), P1);
    let p1_active = state.zones(P1).active().unwrap().card();
    assert_eq!(
        evolve_choices(&pending),
        [Choice::Evolve {
            card: *in_hand_of(&state, P1, STAGE1).iter().min().unwrap(),
            target: p1_active
        }]
    );
}

fn in_hand_of(state: &GameState, player: PlayerId, id: CardId) -> Vec<CardIdx> {
    cards_with_id(state, state.zones(player).hand(), id)
}

#[test]
fn evolution_targets_every_matching_own_pokemon_in_hand_order() {
    // 進化先は同じカードをまとめ、進化させるポケモンはまとめない（docs/design-decisions.md 5 章）。
    // 進化元でないポケモン（OTHER_BASIC）と相手のポケモンは対象にならない。
    let mut state = start(Board {
        active: vec![BASIC],
        active_energies: vec![ENERGY],
        bench: vec![OTHER_BASIC, BASIC],
        hand: vec![STAGE1, STAGE1],
    });
    pass_round(&mut state);
    let card = smallest_in_hand(&state, STAGE1);
    let active_card = active(&state).card();
    let bench = bench_cards(&state);
    assert_eq!(
        decision(&mut state).choices(),
        [
            Choice::Evolve {
                card,
                target: active_card
            },
            Choice::Evolve {
                card,
                target: bench[1]
            },
            Choice::Retreat,
            Choice::EndTurn,
        ]
    );
}

#[test]
fn evolving_stacks_the_card_and_keeps_attached_energy() {
    // あそびかた：進化しても、のっていたダメカンやついていたエネルギーはそのまま。
    // ダメカン（#19）はまだ無いので、エネルギーで確かめる。
    let mut state = start(Board {
        active: vec![BASIC],
        active_energies: vec![ENERGY, OTHER_ENERGY],
        ..Board::default()
    });
    pass_round(&mut state);
    let before = active(&state).clone();
    let card = smallest_in_hand(&state, STAGE1);
    state
        .apply(Choice::Evolve {
            card,
            target: before.card(),
        })
        .unwrap();

    let evolved = active(&state);
    assert_eq!(evolved.card(), card);
    assert_eq!(evolved.evolved_from(), [before.card()]);
    assert_eq!(evolved.energies(), before.energies());
    assert_eq!(evolved.entered_turn(), Some(3));
    assert!(!state.zones(P0).hand().contains(&card));
    assert_eq!(knowers(&state, card), PlayerId::ALL);
    // にげるためのエネルギーは、上のカード（1 進化：2 個）のもの。
    assert_eq!(retreat_cost(&state, P0), Some(2));
    assert_eq!(decision(&mut state).kind(), DecisionKind::MainAction);
    assert_eq!(state.check_invariants(), Ok(()));

    for viewer in PlayerId::ALL {
        let observation = state.observe(viewer);
        let seen = observation.player(P0).active().unwrap();
        assert_eq!(seen.card().map(|c| c.idx()), Some(card));
        assert_eq!(
            seen.evolved_from()
                .iter()
                .map(|c| c.idx())
                .collect::<Vec<_>>(),
            [before.card()]
        );
        assert_eq!(seen.entered_turn(), Some(3));
    }
}

#[test]
fn pokemon_put_into_play_this_turn_cannot_evolve() {
    // 上級ガイド p.8：場に出したばかりのポケモンは、その番には進化できない。次の番からはできる。
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![BASIC],
        ..Board::default()
    });
    pass_round(&mut state);
    let basic = in_hand(&state, BASIC)[0];
    state.apply(Choice::PlayBasic { card: basic }).unwrap();
    assert_eq!(state.zones(P0).bench()[0].entered_turn(), Some(3));
    let card = smallest_in_hand(&state, STAGE1);
    let blocked = Choice::Evolve {
        card,
        target: basic,
    };
    let pending = decision(&mut state);
    assert!(!pending.offers(blocked));
    // 準備で置いたバトルポケモンは進化できる。
    assert!(pending.offers(Choice::Evolve {
        card,
        target: active(&state).card()
    }));
    assert_eq!(state.apply(blocked), Err(ChoiceError::NotOffered(blocked)));

    pass_round(&mut state);
    let card = smallest_in_hand(&state, STAGE1);
    assert!(decision(&mut state).offers(Choice::Evolve {
        card,
        target: basic
    }));
}

#[test]
fn pokemon_evolved_this_turn_cannot_evolve_again() {
    // あそびかた：進化したばかりのポケモンは、その番には進化できない。次の番から進化できる。
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![STAGE2],
        ..Board::default()
    });
    pass_round(&mut state);
    let stage2 = in_hand(&state, STAGE2)[0];
    let basic = active(&state).card();
    // 2 進化は、たねポケモンに直接は重ねられない。
    assert!(!decision(&mut state).offers(Choice::Evolve {
        card: stage2,
        target: basic
    }));
    let stage1 = smallest_in_hand(&state, STAGE1);
    state
        .apply(Choice::Evolve {
            card: stage1,
            target: basic,
        })
        .unwrap();
    let again = Choice::Evolve {
        card: stage2,
        target: stage1,
    };
    assert!(!decision(&mut state).offers(again));

    pass_round(&mut state);
    assert!(decision(&mut state).offers(again));
    state.apply(again).unwrap();
    assert_eq!(active(&state).evolved_from(), [basic, stage1]);
    assert_eq!(active(&state).entered_turn(), Some(5));
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn moving_between_field_zones_keeps_the_turn_it_entered() {
    // ベンチからバトル場に出ても、場に出したことにはならない。
    let mut state = start(Board {
        active: vec![OTHER_BASIC],
        hand: vec![BASIC],
        ..Board::default()
    });
    pass_round(&mut state);
    let basic = in_hand(&state, BASIC)[0];
    state.apply(Choice::PlayBasic { card: basic }).unwrap();
    // にげるためのエネルギーが 0 個のバトルポケモンとの入れ替え。
    assert!(decision(&mut state).offers(Choice::Retreat));
    state.apply(Choice::Retreat).unwrap();
    assert_eq!(
        decision(&mut state).kind(),
        DecisionKind::NewActive {
            reason: NewActiveReason::Retreat
        }
    );
    state.apply(Choice::Card(basic)).unwrap();
    assert_eq!(active(&state).card(), basic);
    assert_eq!(active(&state).entered_turn(), Some(3));
    assert_eq!(state.zones(P0).bench()[0].entered_turn(), None);
    let card = smallest_in_hand(&state, STAGE1);
    assert!(!decision(&mut state).offers(Choice::Evolve {
        card,
        target: basic
    }));
}

#[test]
fn the_turn_a_pokemon_entered_is_saved_and_checked_on_restore() {
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![BASIC],
        ..Board::default()
    });
    pass_round(&mut state);
    let basic = in_hand(&state, BASIC)[0];
    state.apply(Choice::PlayBasic { card: basic }).unwrap();
    let pending = decision(&mut state);

    let value = serde_json::to_value(&state).unwrap();
    let restore = |value| GameState::restore(value, sample());
    let mut restored = restore(value.clone()).unwrap();
    assert_eq!(restored, state);
    assert_eq!(decision(&mut restored), pending);

    // 今の番より後に出したことになっている。
    let mut broken = value.clone();
    broken["players"][0]["bench"][0]["entered_turn"] = serde_json::json!(4);
    let error = restore(broken).unwrap_err();
    assert!(error.to_string().contains("EnteredLater"), "{error}");

    // 準備の間に、出した番が記録されている。
    let mut setup = GameState::with_decks(sample(), [vec![BASIC], vec![BASIC]], [0; 32]).unwrap();
    take(&mut setup, P0, BASIC, Location::new(P0, Zone::Active));
    let mut broken = serde_json::to_value(&setup).unwrap();
    broken["players"][0]["active"]["entered_turn"] = serde_json::json!(1);
    let broken = restore(broken).unwrap_err();
    assert!(broken.to_string().contains("EnteredLater"), "{broken}");
}

#[test]
fn evolving_rejects_what_cannot_be_stacked() {
    let mut state = start(Board {
        active: vec![BASIC],
        hand: vec![STAGE1],
        ..Board::default()
    });
    let hand = Location::new(P0, Zone::Hand);
    let stage1 = in_hand(&state, STAGE1)[0];
    let basic = active(&state).card();
    let p1_active = state.zones(P1).active().unwrap().card();
    let before = state.clone();
    assert_eq!(
        state.evolve(CardIdx(999), hand, basic),
        Err(ZoneError::UnknownCard(CardIdx(999)))
    );
    assert_eq!(
        state.evolve(stage1, Location::new(P0, Zone::Discard), basic),
        Err(ZoneError::NotInLocation {
            card: stage1,
            location: Location::new(P0, Zone::Discard)
        })
    );
    assert_eq!(
        state.evolve(basic, Location::new(P0, Zone::Active), basic),
        Err(ZoneError::EvolveFromField(Location::new(P0, Zone::Active)))
    );
    // 相手のポケモンには重ねられない。
    assert_eq!(
        state.evolve(stage1, hand, p1_active),
        Err(ZoneError::NotInPlay(p1_active))
    );
    assert_eq!(state, before);
}

#[test]
fn evolving_outside_turns_is_an_error() {
    let mut state =
        GameState::with_decks(sample(), [vec![BASIC, STAGE1], Vec::new()], [0; 32]).unwrap();
    let stage1 = take(&mut state, P0, STAGE1, Location::new(P0, Zone::Hand));
    let basic = take(&mut state, P0, BASIC, Location::new(P0, Zone::Active));
    let before = state.clone();
    assert_eq!(
        state.evolve(stage1, Location::new(P0, Zone::Hand), basic),
        Err(ZoneError::NoTurn)
    );
    assert_eq!(state, before);
}
