//! 見えない所の中身を指定した作り直しのテスト。本当の中身をいろいろな場面で指定することは、
//! [`check_information_set`] が無作為な対戦で確かめる。

use super::*;

fn assume(state: &GameState, assumption: &Assumption<'_>) -> Result<GameState, DeterminizeError> {
    let info = state.information_set(YOU).unwrap();
    info.determinize_with(assumption, &mut rng(1))
}

fn problem(state: &GameState, assumption: &Assumption<'_>) -> (AssumedZone, ZoneProblem) {
    match assume(state, assumption) {
        Err(DeterminizeError::Zone { zone, problem }) => (zone, problem),
        other => panic!("{:?}", other.map(|_| ())),
    }
}

/// [`energies`] の `offsets` 番目。
fn cards_at(offsets: impl IntoIterator<Item = u32>) -> Vec<CardId> {
    let id = |offset| CardId(FIRST_ENERGY + offset);
    offsets.into_iter().map(id).collect()
}

fn from_top(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let mut deck = ids(state, player, Zone::Deck);
    deck.reverse();
    deck
}

fn sorted(mut cards: Vec<CardId>) -> Vec<CardId> {
    cards.sort_unstable();
    cards
}

/// すべての所を指定すれば、相手のデッキを渡さなくてよく、中身も並びも指定どおりになる。
#[test]
fn every_hidden_zone_can_be_given_without_the_deck_list() {
    let mut game = game();
    game.decision();
    let state = game.state();
    let own = cards_at((10..18).chain(20..26).rev());
    let theirs = cards_at((200..204).chain(210..216).chain(230..238));
    // 本物の対戦には無いカードでも、定義にあればよい。
    let theirs: Vec<CardId> = theirs
        .iter()
        .map(|id| CardId(FIRST_ENERGY + id.0 % 60))
        .collect();
    let (hand, rest) = theirs.split_at(4);
    let (prizes, deck) = rest.split_at(6);
    let assumption = Assumption {
        own_deck: Contents::InOrder(&own[..8]),
        own_prizes: Contents::InOrder(&own[8..]),
        opponent_deck: Contents::InOrder(deck),
        opponent_prizes: Contents::InOrder(prizes),
        opponent_hand: Some(hand),
        ..Assumption::default()
    };
    let built = assume(state, &assumption).unwrap();
    assert_eq!(from_top(&built, YOU), own[..8]);
    assert_eq!(ids(&built, YOU, Zone::Prizes), own[8..]);
    assert_eq!(from_top(&built, OPPONENT), deck);
    assert_eq!(ids(&built, OPPONENT, Zone::Prizes), prizes);
    assert_eq!(
        sorted(ids(&built, OPPONENT, Zone::Hand)),
        sorted(hand.to_vec())
    );
    assert_eq!(built.check_invariants(), Ok(()));
    // 指定した中身は、自分が知っていることにはならない。
    assert_eq!(built.observe(YOU), state.observe(YOU));
    assert!(state.information_set(YOU).unwrap() == built.information_set(YOU).unwrap());

    // どれか 1 つを省くと、相手のデッキが決まらない。
    for (zone, without) in [
        (
            AssumedZone::OpponentDeck,
            Assumption {
                opponent_deck: Contents::Sampled,
                ..assumption
            },
        ),
        (
            AssumedZone::OpponentPrizes,
            Assumption {
                opponent_prizes: Contents::Sampled,
                ..assumption
            },
        ),
        (
            AssumedZone::OpponentHand,
            Assumption {
                opponent_hand: None,
                ..assumption
            },
        ),
    ] {
        let needed = (zone, ZoneProblem::DeckListNeeded);
        assert_eq!(problem(state, &without), needed);
    }
}

/// 手札だけを指定すると、残りのカードは、山札とサイドのどこにも同じ確率で入る。並びを決めない山札の
/// 指定では、どの並びも出る。
#[test]
fn what_is_not_given_is_dealt_evenly() {
    const TRIALS: usize = 3000;
    let mut game = game();
    game.decision();
    let state = game.state();
    let list = deck_of(state, OPPONENT);
    let hand = cards_at([30, 41, 42, 50]);
    let rest: Vec<CardId> = list
        .iter()
        .copied()
        .filter(|id| *id != MON && !hand.contains(id))
        .collect();
    let own_deck = cards_at(10..18);
    let assumption = Assumption {
        opponent_deck_list: Some(&list),
        opponent_hand: Some(&hand),
        own_deck: Contents::AnyOrder(&own_deck),
        ..Assumption::default()
    };
    let info = state.information_set(YOU).unwrap();
    let mut sampler = rng(3);
    let mut places = vec![[0_usize; 14]; rest.len()];
    let mut own_places = [[0_usize; 8]; 8];
    for _ in 0..TRIALS {
        let built = info.determinize_with(&assumption, &mut sampler).unwrap();
        assert_eq!(sorted(ids(&built, OPPONENT, Zone::Hand)), hand);
        let mut dealt = ids(&built, OPPONENT, Zone::Prizes);
        dealt.extend(ids(&built, OPPONENT, Zone::Deck));
        for (place, id) in dealt.iter().enumerate() {
            places[rest.iter().position(|rest| rest == id).unwrap()][place] += 1;
        }
        for (place, id) in ids(&built, YOU, Zone::Deck).iter().enumerate() {
            own_places[own_deck.iter().position(|card| card == id).unwrap()][place] += 1;
        }
    }
    // 標準偏差は、約 14 と約 18。
    for count in places.into_iter().flatten() {
        assert!(count.abs_diff(TRIALS / 14) < 80, "{count}");
    }
    for count in own_places.into_iter().flatten() {
        assert!(count.abs_diff(TRIALS / 8) < 100, "{count}");
    }
}

/// 2 枚あるカードの、どちらの 1 枚がどこに行くかは決まらない。同じカードが別々の所にあっても、並びは
/// 偏らない。
#[test]
fn copies_of_one_card_are_spread_evenly() {
    const TRIALS: usize = 3000;
    let [a, b] = [CardId(FIRST_ENERGY), CardId(FIRST_ENERGY + 1)];
    // 枚数がかたよっていないと、前の 1 枚から取ったままの並びを見分けられない。
    let (deck, prizes) = ([a, b, b, b], [a, a, a, b]);
    let side = || Side::new().active(MON).deck(deck).prizes(prizes);
    let mut game = Scenario::new(cards()).you(side()).opponent(side()).build();
    game.decision();
    let list = deck_of(game.state(), OPPONENT);
    let assumption = Assumption {
        opponent_deck_list: Some(&list),
        own_deck: Contents::AnyOrder(&deck),
        own_prizes: Contents::AnyOrder(&prizes),
        ..Assumption::default()
    };
    let info = game.state().information_set(YOU).unwrap();
    let mut sampler = rng(5);
    let mut firsts = [[0_usize; 4]; 2];
    let mut cards = std::collections::BTreeMap::new();
    for _ in 0..TRIALS {
        let built = info.determinize_with(&assumption, &mut sampler).unwrap();
        for (counts, zone) in firsts.iter_mut().zip([Zone::Deck, Zone::Prizes]) {
            for (count, id) in counts.iter_mut().zip(ids(&built, YOU, zone)) {
                *count += usize::from(id == a);
            }
        }
        *cards.entry(built.zones(YOU).prizes()[0]).or_insert(0) += 1;
    }
    // 標準偏差は約 24。
    for (counts, expected) in firsts.iter().zip([TRIALS / 4, TRIALS / 4 * 3]) {
        let near = |count: &usize| count.abs_diff(expected) < 130;
        assert!(counts.iter().all(near), "{firsts:?}");
    }
    assert_eq!(cards.len(), 8);
    // サイドの先頭は、4 分の 3 で a。4 枚ずつある a と b の、どの 1 枚が来るかは同じ確率。
    for (&card, count) in &cards {
        let is_a = info.base.card(card).unwrap().id() == a;
        let expected = if is_a { TRIALS / 16 * 3 } else { TRIALS / 16 };
        assert!(expected.abs_diff(*count) < 110, "{cards:?}");
    }
}

#[test]
fn contents_that_do_not_fit_what_is_known_are_errors() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let shown = state.zones(OPPONENT).hand()[2];
    state.reveal(shown, YOU).unwrap();
    let shown = state.card(shown).unwrap().id();
    let bottom = state.zones(YOU).deck()[0];
    state.reveal_in_place(bottom, YOU).unwrap();
    let list = deck_of(state, OPPONENT);
    let base = Assumption {
        opponent_deck_list: Some(&list),
        ..Assumption::default()
    };
    let hand = ids(state, OPPONENT, Zone::Hand);
    let with_hand = |cards: &[CardId]| {
        let assumption = Assumption {
            opponent_hand: Some(cards),
            ..base
        };
        assume(state, &assumption).map(|_| ())
    };
    let in_hand = |problem| {
        Err(DeterminizeError::Zone {
            zone: AssumedZone::OpponentHand,
            problem,
        })
    };
    assert_eq!(with_hand(&hand), Ok(()));
    let (expected, actual) = (4, 3);
    let size = ZoneProblem::Size { expected, actual };
    assert_eq!(with_hand(&hand[1..]), in_hand(size));
    let swapped = |at: usize, id: CardId| {
        let mut hand = hand.clone();
        hand[at] = id;
        with_hand(&hand)
    };
    let undefined = CardId(9999);
    let missing = in_hand(ZoneProblem::UndefinedCard(undefined));
    assert_eq!(swapped(0, undefined), missing);
    // 見せたカードは手札にある。
    let missing = in_hand(ZoneProblem::MissingCard(shown));
    assert_eq!(swapped(2, CardId(FIRST_ENERGY + 40)), missing);
    // デッキに無いカードと、デッキに 1 枚しか無いカードの 2 枚目。
    for id in [CardId(FIRST_ENERGY), hand[1]] {
        assert_eq!(swapped(0, id), in_hand(ZoneProblem::NoCopyLeft(id)));
    }

    // 2 つの所を合わせると足りない。
    let prizes = [&hand[..1], &ids(state, OPPONENT, Zone::Prizes)[1..]].concat();
    let both = Assumption {
        opponent_hand: Some(&hand),
        opponent_prizes: Contents::AnyOrder(&prizes),
        ..base
    };
    let twice = (
        AssumedZone::OpponentPrizes,
        ZoneProblem::NoCopyLeft(hand[0]),
    );
    assert_eq!(problem(state, &both), twice);

    // 自分の山札のいちばん下は知っている。
    let mut deck = from_top(state, YOU);
    let own = |deck: Contents<'_>| {
        let assumption = Assumption {
            own_deck: deck,
            ..base
        };
        assume(state, &assumption).map(|_| ())
    };
    let in_deck = |problem| {
        Err(DeterminizeError::Zone {
            zone: AssumedZone::OwnDeck,
            problem,
        })
    };
    assert_eq!(own(Contents::InOrder(&deck)), Ok(()));
    deck.swap(3, 7);
    assert_eq!(
        own(Contents::InOrder(&deck)),
        in_deck(ZoneProblem::Position(7))
    );
    assert_eq!(own(Contents::AnyOrder(&deck)), Ok(()));
    let known = std::mem::replace(&mut deck[3], CardId(FIRST_ENERGY + 20));
    assert_eq!(
        own(Contents::AnyOrder(&deck)),
        in_deck(ZoneProblem::MissingCard(known))
    );

    // 裏向きのポケモンはいない。
    let active = Assumption {
        opponent_active: Some(&[MON]),
        ..base
    };
    let (expected, actual) = (0, 1);
    let size = ZoneProblem::Size { expected, actual };
    assert_eq!(problem(state, &active), (AssumedZone::OpponentActive, size));
}

/// 相手のデッキを省いたとき、相手のどこかにあると分かっているカードが、どこにも無ければ断る。
#[test]
fn a_card_known_to_be_somewhere_must_be_given_somewhere() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let card = state.zones(OPPONENT).deck()[7];
    state.push_frame(Frame::Play(PlayFrame::Discard { card }));
    let id = state.card(card).unwrap().id();
    let mut deck = ids(state, OPPONENT, Zone::Deck);
    let prizes = ids(state, OPPONENT, Zone::Prizes);
    let hand = ids(state, OPPONENT, Zone::Hand);
    let with = |deck: &[CardId]| {
        let assumption = Assumption {
            opponent_deck: Contents::AnyOrder(deck),
            opponent_prizes: Contents::AnyOrder(&prizes),
            opponent_hand: Some(&hand),
            ..Assumption::default()
        };
        assume(state, &assumption)
    };
    let built = with(&deck).unwrap();
    assert_eq!(built.card(card).unwrap().id(), id);
    assert!(built.zones(OPPONENT).deck().contains(&card));
    deck[7] = CardId(FIRST_ENERGY);
    assert_eq!(
        with(&deck).map(|_| ()),
        Err(DeterminizeError::MissingCard(id))
    );
}

/// サイドにあると分かっているカードと、位置の組だけが分かっているカード。
#[test]
fn known_prizes_and_groups_limit_the_contents() {
    let mut game = game();
    game.resolve(Effect::seq([
        search_own_deck(),
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::ShuffleToDeckBottom { cards: V0 },
    ]));
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    let state = game.state();
    let list = deck_of(state, OPPONENT);
    let with = |deck: Contents<'_>, prizes: Contents<'_>| {
        let assumption = Assumption {
            opponent_deck_list: Some(&list),
            own_deck: deck,
            own_prizes: prizes,
            ..Assumption::default()
        };
        assume(state, &assumption)
    };
    let mut prizes = ids(state, YOU, Zone::Prizes);
    prizes.reverse();
    let mut deck = from_top(state, YOU);
    // 下の 3 枚は、どれがどこにあるかは分からない。
    deck[7..].reverse();
    let built = with(Contents::InOrder(&deck), Contents::InOrder(&prizes)).unwrap();
    assert_eq!(from_top(&built, YOU), deck);
    assert_eq!(ids(&built, YOU, Zone::Prizes), prizes);
    assert_eq!(built.observe(YOU), state.observe(YOU));

    let error = |deck, prizes| match with(deck, prizes) {
        Err(DeterminizeError::Zone { zone, problem }) => (zone, problem),
        other => panic!("{:?}", other.map(|_| ())),
    };
    let known = prizes[0];
    prizes[0] = deck[0];
    let missing = (AssumedZone::OwnPrizes, ZoneProblem::MissingCard(known));
    assert_eq!(
        error(Contents::Sampled, Contents::AnyOrder(&prizes)),
        missing
    );
    deck.swap(0, 8);
    let moved = (AssumedZone::OwnDeck, ZoneProblem::Position(8));
    assert_eq!(error(Contents::InOrder(&deck), Contents::Sampled), moved);
}

/// 準備で伝えられたことに合わない手札と、たねポケモンでない裏向きのポケモンは断る。
#[test]
fn setup_reports_limit_the_given_cards() {
    let mut deck = vec![BASIC, OTHER_BASIC];
    deck.resize(30, STAGE1);
    deck.resize(60, ENERGY);
    let list = deck.clone();
    let base = Assumption {
        opponent_deck_list: Some(&list),
        ..Assumption::default()
    };
    let mut found = [0; 3];
    for seed in 0..30 {
        let mut state = GameState::new(sample(), [deck.clone(), deck.clone()], [seed; 32]).unwrap();
        while let StepResult::Decision(decision) = state.step() {
            if !state.in_setup() {
                break;
            }
            let me = decision.player();
            let them = me.opponent();
            let info = state.information_set(me).unwrap();
            let error = |assumption: Assumption<'_>| {
                let built = info.determinize_with(&assumption, &mut rng(0));
                match built {
                    Err(DeterminizeError::Zone { zone, problem }) => (zone, problem),
                    other => panic!("{:?}", other.map(|_| ())),
                }
            };
            let zones = state.zones(them);
            if zones.active().is_some() {
                found[0] += 1;
                let built = info.determinize_with(
                    &Assumption {
                        opponent_active: Some(&[OTHER_BASIC]),
                        ..base
                    },
                    &mut rng(0),
                );
                // 2 匹のうちの 1 匹がベンチか自分に見えている所にいれば、もう残っていない。
                if let Ok(built) = built {
                    assert_eq!(ids(&built, them, Zone::Active), [OTHER_BASIC]);
                    assert_eq!(built.observe(me), state.observe(me));
                }
                let wrong = Assumption {
                    opponent_active: Some(&[ENERGY]),
                    ..base
                };
                let basic = (AssumedZone::OpponentActive, ZoneProblem::BasicPokemon);
                assert_eq!(error(wrong), basic);
            } else if !zones.hand().is_empty() {
                let report = state.setup_report(them).has_basic();
                let mut hand = vec![ENERGY; zones.hand().len()];
                let basic = (AssumedZone::OpponentHand, ZoneProblem::BasicPokemon);
                match report {
                    Some(true) => found[1] += 1,
                    Some(false) => {
                        found[2] += 1;
                        hand[0] = BASIC;
                    }
                    None => {
                        state.apply(decision.choices()[0]).unwrap();
                        continue;
                    }
                }
                let wrong = Assumption {
                    opponent_hand: Some(&hand),
                    ..base
                };
                assert_eq!(error(wrong), basic);
            }
            state.apply(decision.choices()[0]).unwrap();
        }
    }
    assert!(found.iter().all(|&count| count > 0), "{found:?}");
}

/// 何も指定しなければ、[`InformationSet::determinize`] と同じ状態になる。
#[test]
fn giving_only_the_deck_list_is_the_same_as_determinize() {
    let mut game = game();
    game.decision();
    let list = deck_of(game.state(), OPPONENT);
    let assumption = Assumption {
        opponent_deck_list: Some(&list),
        ..Assumption::default()
    };
    let built = assume(game.state(), &assumption).unwrap();
    assert_eq!(built, rebuilt(game.state(), YOU, 1));
}
