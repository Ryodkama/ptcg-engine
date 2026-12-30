//! 探索用の状態の作り直しのテスト。いろいろな場面で漏れが無いことは、無作為な対戦（`testing::search`）で
//! 確かめる。

use std::collections::BTreeSet;
use std::sync::Arc;

use super::*;
use crate::applied::{AppliedKind, Duration, Exempt, Origin};
use crate::catalog::testing::{BASIC, ENERGY, OTHER_BASIC, STAGE1, sample};
use crate::catalog::{
    CardCatalog, ContinuousEffect, EnergyType, Passive, Recipients, TriggerWhen, Whose,
};
use crate::decision::{Choice, DecisionKind, StepResult};
use crate::effect::{
    CardFilter, CardSource, CardZone, Destination, Effect, EffectFrame, Expr, PlayerSpec,
    PokemonFilter, PokemonGroup, Selection, Target, Var,
};
use crate::history::KnockOutRecord;
use crate::ids::{AbilityIndex, AttackIndex, PokemonId};
use crate::play::PlayFrame;
use crate::state::{Sight, Watchers};
use crate::testing::{
    Checked, Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, check_information_set,
};
use crate::zones::{DeckEnd, Location, Zone};

mod assumption;

const MON: CardId = CardId(1);
/// 基本エネルギーの ID の始まり。1 枚ずつ違う ID にして見分ける。
const FIRST_ENERGY: u32 = 100;
const V0: Var = Var(0);
const V1: Var = Var(1);

fn energies(from: u32, count: u32) -> impl Iterator<Item = CardId> {
    (from..from + count).map(CardId)
}

fn cards() -> Arc<dyn CardCatalog> {
    let mon = TestPokemon::basic(EnergyType::Fire, 100).attack(&[], 10);
    let mut catalog = TestCatalog::new().add_pokemon(MON, mon);
    for id in energies(FIRST_ENERGY, 60) {
        catalog = catalog.add_energy(id, EnergyType::Fire);
    }
    catalog.build()
}

/// どのカードも ID が違う盤面。自分は手札 2 枚、山札 8 枚、サイド 6 枚。相手は手札 4 枚、山札 8 枚、
/// サイド 6 枚。
fn game() -> Game {
    let side = |from, hand| {
        Side::new()
            .active(MON)
            .bench(MON)
            .hand(energies(from, hand))
            .deck(energies(from + 10, 8))
            .prizes(energies(from + 20, 6))
    };
    Scenario::new(cards())
        .you(side(FIRST_ENERGY, 2))
        .opponent(side(FIRST_ENERGY + 30, 4))
        .build()
}

fn deck_of(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let cards = state.cards().iter().filter(|card| card.owner() == player);
    cards.map(CardInstance::id).collect()
}

fn rng(seed: u8) -> GameRng {
    GameRng::from_seed([seed; 32])
}

fn rebuilt(state: &GameState, me: PlayerId, seed: u8) -> GameState {
    let deck = deck_of(state, me.opponent());
    let info = state.information_set(me).unwrap();
    info.determinize(&deck, &mut rng(seed)).unwrap()
}

fn ids(state: &GameState, player: PlayerId, zone: Zone) -> Vec<CardId> {
    let cards = state.zones(player).cards(zone);
    cards.map(|card| state.card(card).unwrap().id()).collect()
}

fn choose(chooser: PlayerSpec, zone: CardZone, selection: Selection, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser,
        from: CardSource::Zone {
            player: chooser,
            zone,
        },
        filter: CardFilter::Any,
        selection,
        store,
    }
}

#[test]
fn hidden_cards_and_the_rng_are_sampled_anew_for_each_seed() {
    let mut game = game();
    game.decision();
    let state = game.state();
    let mut hands = BTreeSet::new();
    let mut own_prizes = BTreeSet::new();
    for seed in 0..40 {
        let built = rebuilt(state, YOU, seed);
        assert_eq!(built.observe(YOU), state.observe(YOU));
        assert_eq!(
            rebuilt(state, YOU, seed),
            built,
            "同じ乱数からは同じ状態ができる"
        );
        hands.extend(ids(&built, OPPONENT, Zone::Hand));
        own_prizes.extend(ids(&built, YOU, Zone::Prizes));
        // どの状態でも、デッキの中身は変わらない。
        for player in PlayerId::ALL {
            let sorted = |state| {
                let mut deck = deck_of(state, player);
                deck.sort_unstable();
                deck
            };
            assert_eq!(sorted(&built), sorted(state));
        }
        let mut seeds = [state.clone(), built, rebuilt(state, YOU, seed + 1)];
        let [real, one, other] = seeds.each_mut().map(|state| state.rng_mut().fork());
        assert!(real != one && one != other);
    }
    // 40 回のうちに、見えないカードのどれもが手札とサイドに入る。
    assert_eq!(hands.len(), 4 + 8 + 6);
    assert_eq!(own_prizes.len(), 8 + 6);
}

#[test]
fn known_cards_stay_where_they_are_known_to_be() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let shown = state.zones(OPPONENT).hand()[2];
    state.reveal(shown, YOU).unwrap();
    // 相手の山札の上から 2 枚目までと、自分の山札のいちばん下を見て、自分の山札のどこかの 1 枚を知る。
    let [.., second, top] = *state.zones(OPPONENT).deck() else {
        panic!("山札が足りない");
    };
    let [bottom, _, _, somewhere, ..] = *state.zones(YOU).deck() else {
        panic!("山札が足りない");
    };
    for card in [top, second, bottom] {
        state.reveal_in_place(card, YOU).unwrap();
    }
    state.reveal(somewhere, YOU).unwrap();
    let mut places = BTreeSet::new();
    for seed in 0..40 {
        let built = rebuilt(state, YOU, seed);
        assert_eq!(built.observe(YOU), state.observe(YOU));
        assert!(built.zones(OPPONENT).hand().contains(&shown));
        assert!(built.zones(OPPONENT).deck().ends_with(&[second, top]));
        let deck = built.zones(YOU).deck();
        assert_eq!(deck.first(), Some(&bottom));
        places.insert(deck.iter().position(|&card| card == somewhere).unwrap());
        for card in [shown, top, second, bottom, somewhere] {
            assert_eq!(
                built.card(card).unwrap().id(),
                state.card(card).unwrap().id()
            );
        }
    }
    // 山札にあることだけを知っているカードは、下の 1 枚のほかのどこにでも来る。
    assert_eq!(places, (1..8).collect());
}

/// 相手が自分の山札やサイドの何を知っているかは、相手の知識なので分からない。
#[test]
fn what_the_opponent_knows_about_unseen_cards_is_dropped() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let theirs = state.zones(OPPONENT).deck()[7];
    let ours = state.zones(YOU).deck()[7];
    state.reveal_in_place(theirs, OPPONENT).unwrap();
    state.reveal_in_place(ours, OPPONENT).unwrap();
    let built = rebuilt(state, YOU, 1);
    let seen = built.observe(OPPONENT);
    assert!(PlayerId::ALL.into_iter().all(|player| {
        let deck = seen.player(player).deck();
        deck.known().is_empty() && deck.positions().is_empty()
    }));
    // 相手の手札は、相手が知っている。
    assert_eq!(seen.player(OPPONENT).hand().known().len(), 4);
}

/// 働いている効果の出どころは、両者が見ている。そのカードが山札にもどって切られると、どこにあるかは
/// 分からなくなるが、何のカードかは分かったままにする。
#[test]
fn the_source_of_an_effect_stays_identified_after_it_is_shuffled_away() {
    let mut game = game();
    game.decision();
    let target = game.active(YOU).card();
    let state = game.state_mut();
    let source = state.zones(OPPONENT).deck()[7];
    let at = |zone| Location::new(OPPONENT, zone);
    state
        .move_card(source, at(Zone::Deck), at(Zone::Discard))
        .unwrap();
    state
        .apply_effect(
            target,
            AppliedKind::Continuous(ContinuousEffect::RetreatCost(1)),
            Duration::ThisTurn,
            Origin::Trainer(source),
            OPPONENT,
        )
        .unwrap();
    state
        .move_card(source, at(Zone::Discard), at(Zone::Deck))
        .unwrap();
    state.shuffle_deck(OPPONENT);
    let mut zones = BTreeSet::new();
    for seed in 0..40 {
        let built = rebuilt(state, YOU, seed);
        assert_eq!(built.observe(YOU), state.observe(YOU));
        let holder = built.zones(OPPONENT);
        zones.extend(
            [Zone::Hand, Zone::Deck, Zone::Prizes]
                .map(|zone| holder.contains(zone, source).then_some(zone)),
        );
    }
    assert_eq!(zones.into_iter().flatten().count(), 3);
}

/// 状態の記録と処理の途中が指すカードは、両者が見たカードなので、どこにあるか分からなくなっても、何の
/// カードかは分かったままにする。
#[test]
fn every_public_reference_keeps_its_card_identified() {
    type Refer = fn(&mut GameState, CardIdx);
    let references: [(&str, Refer); 8] = [
        (
            "この番に効果を使ったスタジアム",
            |state, card| {
                state.mark_stadium_effect_used(card).unwrap();
            },
        ),
        ("プレイヤーが受けている効果", |state, card| {
            let passive = Passive::new(Recipients::This, ContinuousEffect::RetreatCost(1));
            let origin = Origin::Trainer(card);
            state
                .apply_player_effect(
                    YOU,
                    passive,
                    Duration::ThisTurn,
                    origin,
                    OPPONENT,
                    Exempt::default(),
                )
                .unwrap();
        }),
        ("使った特性", |state, card| {
            let used = state.used_abilities_mut();
            used.record(OPPONENT, Some(PokemonId(0)), card, AbilityIndex(0));
        }),
        ("最後に使ったワザ", |state, card| {
            let turn = state.turn();
            let history = state.history_mut();
            history.record_attack(turn, OPPONENT, PokemonId(0), card, AttackIndex(0), None);
        }),
        ("前の番にきぜつしたポケモン", |state, card| {
            let history = state.history_mut();
            history.record_knocked_out_pokemon(KnockOutRecord {
                turn: std::num::NonZeroU32::MIN,
                owner: OPPONENT,
                card,
                types: Vec::new(),
                attack: None,
            });
        }),
        ("この番に使ったトレーナーズ", |state, card| {
            let turn = state.turn();
            state.history_mut().record_played(turn, OPPONENT, card);
        }),
        ("使っているカード", |state, card| {
            state.push_frame(Frame::Play(PlayFrame::Discard { card }));
        }),
        ("解決中の効果", |state, card| {
            let origin = Origin::Trainer(card);
            let frame = EffectFrame::new(state, Effect::seq([]), origin).unwrap();
            state.push_frame(Frame::Effect(frame));
        }),
    ];
    for (name, refer) in references {
        let mut game = game();
        game.decision();
        let state = game.state_mut();
        let card = state.zones(OPPONENT).deck()[7];
        refer(state, card);
        let id = state.card(card).unwrap().id();
        for seed in 0..5 {
            let built = rebuilt(state, YOU, seed);
            assert_eq!(built.card(card).unwrap().id(), id, "{name}");
        }
    }
}

/// ワザの手順、順番を選ぶ効果、ポケモンチェックの途中も、出どころのカードを指す。
#[test]
fn frames_waiting_for_a_choice_point_to_their_sources() {
    let heal = Effect::Heal {
        target: Target::This,
        amount: Expr::Const(10),
    };
    let choose_pokemon = Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    };
    let mon = TestPokemon::basic(EnergyType::Fire, 100)
        .trigger(TriggerWhen::EndOfTurn(Whose::Own), heal.clone())
        .trigger(TriggerWhen::Checkup, heal)
        .attack(&[], 10)
        .effect(choose_pokemon);
    let catalog = TestCatalog::new().add_pokemon(MON, mon).build();
    let side = || {
        Side::new()
            .active(MON)
            .bench(MON)
            .deck([MON; 3])
            .prizes([MON; 6])
    };
    let mut game = Scenario::new(catalog).you(side()).opponent(side()).build();
    let sources: BTreeSet<CardIdx> = game
        .state()
        .zones(YOU)
        .field()
        .map(FieldPokemon::card)
        .collect();
    let attacker = game.active(YOU).card();
    game.use_attack(0);
    let mut kinds = Vec::new();
    while kinds.len() < 3 {
        let decision = game.decision();
        let identified = game.state().identified_cards();
        if matches!(decision.kind(), DecisionKind::EffectChoice { .. }) {
            assert!(identified.contains(&attacker));
        } else {
            // 2 匹の特性の、どちらを先に行うか。
            assert!(sources.iter().all(|card| identified.contains(card)));
        }
        kinds.push(decision.kind());
        game.apply(decision.choices()[0]);
    }
    assert!(matches!(
        kinds[..],
        [
            DecisionKind::EffectChoice { .. },
            DecisionKind::TriggerOrder { .. },
            DecisionKind::CheckupBefore
        ]
    ));
}

/// 先頭に置くカードを決めたあとの残りは、どの位置にも同じ確率で来る。
#[test]
fn the_rest_is_dealt_evenly_after_the_front_is_fixed() {
    const TRIALS: u32 = 4000;
    let mut sampler = rng(6);
    let wanted = |card: CardIdx| card.0 >= 5;
    let mut unwanted = [0_u32; 10];
    for _ in 0..TRIALS {
        let mut order: Vec<CardIdx> = (0..10).map(CardIdx).collect();
        sampler.shuffle(&mut order);
        bring_forward(&mut order, 3, &wanted, &mut sampler).unwrap();
        for (count, &card) in unwanted.iter_mut().zip(&order) {
            *count += u32::from(!wanted(card));
        }
    }
    assert_eq!(unwanted[..3], [0; 3]);
    // 残り 7 枚のうち 5 枚。標準偏差は約 29。
    let expected = TRIALS * 5 / 7;
    for count in &unwanted[3..] {
        assert!(count.abs_diff(expected) < 150, "{unwanted:?}");
    }
}

/// 山札からも、相手の手札からも、選択肢はカード ID の順に並ぶ。領域の中の並びは、選択肢から分からない。
#[test]
fn the_order_of_a_hidden_zone_does_not_show_in_the_choices() {
    let from = |player, zone| Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: CardSource::Zone { player, zone },
        filter: CardFilter::Any,
        selection: Selection::UpTo(Expr::Const(2)),
        store: V0,
    };
    for (player, zone) in [
        (PlayerSpec::You, CardZone::Deck),
        (PlayerSpec::Opponent, CardZone::Hand),
    ] {
        let mut game = game();
        let mut orders = BTreeSet::new();
        game.decision();
        let mut seen = Vec::new();
        for seed in 0..10 {
            let state = game.state_mut();
            let mut sampler = rng(seed);
            let (_, zones) = state.cards_and_zones_mut();
            sampler.shuffle(zones[0].deck_mut());
            sampler.shuffle(zones[1].hand_mut());
            orders.insert((zones[0].deck().to_vec(), zones[1].hand().to_vec()));
            let mut branch = Game::from_state(state.clone(), cards());
            branch.resolve(from(player, zone));
            let decision = branch.decision();
            // 1 枚ずつ見せる出来事の順にも出ない。
            let events = branch.state_mut().take_events().view(YOU);
            assert!(events.len() > 1);
            let ids: Vec<CardId> = decision
                .choices()
                .iter()
                .filter_map(|&choice| {
                    let Choice::Card(card) = choice else {
                        return None;
                    };
                    Some(branch.id_of(card))
                })
                .collect();
            assert!(ids.is_sorted());
            // 1 枚選んだあとも同じ。
            branch.apply(decision.choices()[1]);
            let next = branch.decision();
            seen.push((decision, events, next, branch.state().observe(YOU)));
        }
        assert!(orders.len() > 1);
        assert!(seen.iter().all(|view| *view == seen[0]));
    }
}

/// 手札をまとめてトラッシュするときも、出来事とトラッシュの順に、手札の並びを残さない。
#[test]
fn discarding_a_hidden_hand_does_not_show_its_order() {
    let mut game = game();
    game.decision();
    let mut seen = Vec::new();
    for seed in 0..10 {
        let state = game.state_mut();
        let (_, zones) = state.cards_and_zones_mut();
        rng(seed).shuffle(zones[1].hand_mut());
        let mut branch = Game::from_state(state.clone(), cards());
        branch.resolve(Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::BasicEnergy,
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::Discard,
            },
        ]));
        branch.decision();
        let events = branch.state_mut().take_events().view(YOU);
        assert_eq!(events.len(), 4);
        seen.push((events, branch.state().observe(YOU)));
    }
    assert!(seen.iter().all(|view| *view == seen[0]));
}

#[test]
fn rebuilt_states_can_be_saved_and_played_on_in_the_middle_of_an_effect() {
    let mut game = game();
    let look = Effect::look_and_take(
        Expr::Const(4),
        CardFilter::Any,
        Selection::UpTo(Expr::Const(1)),
        Destination::Hand,
        V0,
        V1,
    );
    game.resolve(look);
    let decision = game.decision();
    let mut built = rebuilt(game.state(), YOU, 3);
    let saved = serde_json::to_value(&built).unwrap();
    assert_eq!(GameState::restore(saved, cards()).unwrap(), built);
    assert_eq!(built.step(), StepResult::Decision(decision.clone()));
    let picked = decision.choices()[1];
    built.apply(picked).unwrap();
    built.step();
    let Choice::Card(card) = picked else {
        panic!("カードを選ぶ判断ではない");
    };
    assert!(built.zones(YOU).hand().contains(&card));
}

#[test]
fn a_deck_that_does_not_fit_what_was_seen_is_an_error() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let shown = state.zones(OPPONENT).hand()[0];
    state.reveal(shown, YOU).unwrap();
    let shown = state.card(shown).unwrap().id();
    let info = state.information_set(YOU).unwrap();
    let deck = deck_of(state, OPPONENT);
    let with = |edit: &dyn Fn(&mut Vec<CardId>)| {
        let mut deck = deck.clone();
        edit(&mut deck);
        info.determinize(&deck, &mut rng(0)).map(|_| ())
    };
    assert_eq!(with(&|deck| deck.reverse()), Ok(()));
    let (expected, actual) = (deck.len(), deck.len() - 1);
    assert_eq!(
        with(&|deck| deck.truncate(actual)),
        Err(DeterminizeError::DeckSize { expected, actual })
    );
    let replace = |from: CardId, to: CardId| {
        with(&|deck| {
            let card = deck.iter_mut().find(|id| **id == from).unwrap();
            *card = to;
        })
    };
    assert_eq!(
        replace(shown, CardId(FIRST_ENERGY)),
        Err(DeterminizeError::MissingCard(shown))
    );
    // 場に 2 匹いるので、1 枚では足りない。
    assert_eq!(
        replace(MON, CardId(FIRST_ENERGY)),
        Err(DeterminizeError::MissingCard(MON))
    );
    let undefined = CardId(9999);
    assert_eq!(
        replace(deck[deck.len() - 1], undefined),
        Err(DeterminizeError::UndefinedCard(undefined))
    );
}

#[test]
fn effects_that_involve_cards_the_player_cannot_see_are_refused() {
    // 相手から見て、選んでいる途中。
    let hand = |store| {
        choose(
            PlayerSpec::You,
            CardZone::Hand,
            Selection::Exactly(Expr::Const(1)),
            store,
        )
    };
    let mut game = game();
    game.resolve(Effect::seq([
        hand(V0),
        Effect::ChoosePokemon {
            chooser: PlayerSpec::Opponent,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckTop,
        },
    ]));
    let decision = game.decision();
    let refused = |game: &Game| game.state().information_set(OPPONENT).unwrap_err();
    assert_eq!(refused(&game), DeterminizeError::HiddenChoice);
    assert!(game.state().information_set(YOU).is_ok());
    // 選んだカードを効果が持ったまま、相手が選ぶ。
    game.apply(decision.choices()[0]);
    assert_eq!(game.decision().player(), OPPONENT);
    assert_eq!(refused(&game), DeterminizeError::HiddenCardInEffect);
    assert!(game.state().information_set(YOU).is_ok());
}

/// 手札をすべて相手に知られていても、伏せて選んだカードがどれかは、相手には分からない。どれを選んでも、
/// 選んでいる途中でも、選び終えて効果が持っている間でも、相手から見た結果は同じになる。
#[test]
fn a_private_choice_among_known_cards_is_not_told() {
    let choose_two = |zone| {
        Effect::seq([
            choose(
                PlayerSpec::You,
                zone,
                Selection::Exactly(Expr::Const(2)),
                V0,
            ),
            Effect::ChoosePokemon {
                chooser: PlayerSpec::Opponent,
                from: PokemonGroup::Field(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V1,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::DeckTop,
            },
        ])
    };
    // 選択肢の `picks` 番目を順に選んだあとの、相手から見た様子。
    let seen_after = |zone, picks: &[usize]| {
        let side = || Side::new().active(MON).bench(MON).prizes([MON; 6]);
        let cards_in_pile = energies(FIRST_ENERGY, 3);
        let you = match zone {
            CardZone::Hand => side().hand(cards_in_pile),
            CardZone::Discard => side().discard(cards_in_pile),
            CardZone::LostZone => side().lost_zone(cards_in_pile),
            CardZone::Deck => side().deck(cards_in_pile),
        };
        let mut game = Scenario::new(cards()).you(you).opponent(side()).build();
        game.resolve(choose_two(zone));
        for card in game.state().zones(YOU).hand().to_vec() {
            game.state_mut().reveal(card, OPPONENT).unwrap();
        }
        for &pick in picks {
            let choice = game.decision().choices()[pick];
            game.apply(choice);
        }
        game.decision();
        let state = game.state();
        (state.observe(OPPONENT), state.information_set(OPPONENT))
    };
    let refused = Err(DeterminizeError::HiddenCardInEffect);
    for (one, other) in [([0].as_slice(), [1].as_slice()), (&[0, 0], &[1, 1])] {
        let one = seen_after(CardZone::Hand, one);
        assert_eq!(one, seen_after(CardZone::Hand, other));
        assert_eq!(one.1, refused);
        // トラッシュから選ぶのは、両者に見えている。
        assert!(seen_after(CardZone::Discard, &[0]).1.is_ok());
        assert!(seen_after(CardZone::Discard, &[0, 0]).1.is_ok());
    }
}

/// 伏せて選んだカードも、トラッシュすれば、選んだことが両者に分かる。
#[test]
fn a_private_choice_is_told_once_the_cards_are_seen() {
    let mut game = game();
    game.resolve(Effect::seq([
        choose(
            PlayerSpec::You,
            CardZone::Hand,
            Selection::Exactly(Expr::Const(1)),
            V0,
        ),
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::Opponent,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Count(V0)),
            store: V1,
        },
        Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Count(V0),
        },
    ]));
    let choice = game.decision().choices()[0];
    game.apply(choice);
    assert_eq!(game.decision().player(), OPPONENT);
    assert!(game.state().information_set(OPPONENT).is_ok());
}

/// 選んだエネルギーを山札にもどして切ると、効果の変数には、どこにあるか分からなくなったカードが残る。
/// もう読まない変数なので、選んだ人の次の判断でも、相手の次の判断でも作り直せる
/// （オーガポン いどのめんexの「げきりゅうポンプ」の形）。
#[test]
fn variables_that_are_no_longer_read_do_not_stop_rebuilding() {
    let choose_pokemon = |chooser| Effect::ChoosePokemon {
        chooser,
        from: PokemonGroup::Field(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V1,
    };
    let mut game = game();
    game.resolve(Effect::seq([
        choose(
            PlayerSpec::You,
            CardZone::Hand,
            Selection::Exactly(Expr::Const(2)),
            V0,
        ),
        Effect::MoveCardsRevealed {
            cards: V0,
            to: Destination::DeckTop,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
        choose_pokemon(PlayerSpec::You),
        choose_pokemon(PlayerSpec::Opponent),
    ]));
    let mut sampler = rng(4);
    let mut returned = Vec::new();
    for _ in 0..2 {
        let choice = game.decision().choices()[0];
        let Choice::Card(card) = choice else {
            panic!("カードを選ぶ判断ではない");
        };
        returned.push(card);
        game.apply(choice);
    }
    for _ in 0..2 {
        let decision = game.decision();
        for viewer in PlayerId::ALL {
            let theirs = deck_of(game.state(), viewer.opponent());
            let checked = check_information_set(game.state(), viewer, &theirs, &mut sampler);
            assert_eq!(checked, Checked::Ok);
        }
        // もどしたカードは、切ったあとの山札かサイドのどこにでもある。
        let places: BTreeSet<_> = (0..40)
            .map(|seed| {
                let built = rebuilt(game.state(), YOU, seed);
                let deck = built.zones(YOU).deck();
                deck.iter().position(|&card| card == returned[0])
            })
            .collect();
        assert!(places.len() > 5 && places.contains(&None), "{places:?}");
        let mut built = rebuilt(game.state(), decision.player(), 1);
        built.apply(decision.choices()[0]).unwrap();
        built.step();
        game.apply(decision.choices()[0]);
    }
}

/// 準備では、相手が伝えた「たねポケモンがあるか」と、裏向きのポケモンがたねポケモンであることが
/// 分かる（上級ガイド p.14〜15）。
#[test]
fn setup_reports_limit_the_opponents_hidden_cards() {
    let mut deck = vec![BASIC, OTHER_BASIC];
    deck.resize(30, STAGE1);
    deck.resize(60, ENERGY);
    let mut only_energy = vec![ENERGY; 59];
    only_energy.push(STAGE1);
    let mut sampler = rng(9);
    let (mut without, mut face_down) = (0, 0);
    for seed in 0..30 {
        let decks = [deck.clone(), deck.clone()];
        let mut state = GameState::new(sample(), decks, [seed; 32]).unwrap();
        while let StepResult::Decision(decision) = state.step() {
            if !state.in_setup() {
                break;
            }
            let me = decision.player();
            let them = me.opponent();
            let checked = check_information_set(&state, me, &deck, &mut sampler);
            assert_eq!(checked, Checked::Ok);
            let info = state.information_set(me).unwrap();
            assert_eq!(
                info.determinize(&only_energy, &mut sampler),
                Err(DeterminizeError::BasicPokemonMismatch)
            );
            let built = info.determinize(&deck, &mut sampler).unwrap();
            let is_basic = |card: CardIdx| {
                let id = built.card(card).unwrap().id();
                built.catalog().is_basic_pokemon(id)
            };
            let zones = built.zones(them);
            assert!(zones.field().all(|pokemon| is_basic(pokemon.card())));
            face_down += zones.field().count();
            if zones.active().is_none() && !zones.hand().is_empty() {
                let has_basic = zones.hand().iter().any(|&card| is_basic(card));
                assert_eq!(Some(has_basic), built.setup_report(them).has_basic());
                without += u32::from(!has_basic);
            }
            state.apply(decision.choices()[0]).unwrap();
        }
    }
    assert!(without > 0 && face_down > 0, "{without} {face_down}");
}

/// `player` が知っている、自分のサイドのカード。
fn known_prizes(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let view = state.observe(player);
    let known = view.player(player).prizes().known().iter();
    known.map(|card| card.id()).collect()
}

/// 自分の山札から 1 枚を選び、手札に加えて切る。
fn search_own_deck() -> Effect {
    Effect::search_deck(
        CardFilter::Any,
        Selection::Exactly(Expr::Const(1)),
        Destination::Hand,
        V0,
    )
}

/// 自分の山札をすべて見れば、デッキのほかのカードがサイドにあると分かる。切っても、サイドをとっても
/// 変わらない。並びと、相手の知識は変わらない（docs/design-decisions.md 7.1）。
#[test]
fn seeing_the_whole_deck_tells_which_cards_are_prizes() {
    let mut game = game();
    game.resolve(search_own_deck());
    assert_eq!(known_prizes(game.state(), YOU), []);
    let choice = game.decision().choices()[0];
    let prizes: Vec<CardId> = energies(FIRST_ENERGY + 20, 6).collect();
    assert_eq!(known_prizes(game.state(), YOU), prizes);
    game.apply(choice);
    game.decision();
    assert_eq!(game.state().observe(YOU).player(YOU).deck().known(), []);
    assert_eq!(known_prizes(game.state(), YOU), prizes);
    let theirs = game.state().observe(OPPONENT);
    assert_eq!(theirs.player(YOU).prizes().known(), []);

    let mut firsts = BTreeSet::new();
    let mut decks = BTreeSet::new();
    for seed in 0..60 {
        let built = rebuilt(game.state(), YOU, seed);
        assert_eq!(built.check_invariants(), Ok(()));
        assert_eq!(built.observe(YOU), game.state().observe(YOU));
        let mut placed = ids(&built, YOU, Zone::Prizes);
        firsts.insert(placed[0]);
        placed.sort_unstable();
        assert_eq!(placed, prizes);
        decks.insert(ids(&built, YOU, Zone::Deck));
        // 相手から作り直すと、自分のサイドの中身は決まらない。
        let theirs = rebuilt(game.state(), OPPONENT, seed);
        assert_eq!(known_prizes(&theirs, YOU), []);
    }
    assert_eq!(firsts.len(), 6);
    assert!(decks.len() > 50);

    // 1 枚とって、山札を切っても、残りは分かっている。
    let state = game.state_mut();
    let taken = state.zones(YOU).prizes()[2];
    let at = |zone| Location::new(YOU, zone);
    state
        .move_card(taken, at(Zone::Prizes), at(Zone::Hand))
        .unwrap();
    state.shuffle_deck(YOU);
    let taken = state.card(taken).unwrap().id();
    let rest: Vec<CardId> = prizes.into_iter().filter(|&id| id != taken).collect();
    assert_eq!(known_prizes(state, YOU), rest);
}

/// サイドの中身が分かっていれば、作り直した状態の並びは、どれも同じ確率になる。
#[test]
fn known_prizes_are_dealt_to_every_slot_evenly() {
    const TRIALS: usize = 3000;
    let mut game = game();
    game.resolve(search_own_deck());
    game.decision();
    let info = game.state().information_set(YOU).unwrap();
    let deck = deck_of(game.state(), OPPONENT);
    let mut sampler = rng(2);
    let mut counts = [[0_usize; 6]; 6];
    for _ in 0..TRIALS {
        let built = info.determinize(&deck, &mut sampler).unwrap();
        for (slot, id) in ids(&built, YOU, Zone::Prizes).into_iter().enumerate() {
            let card = usize::try_from(id.0 - FIRST_ENERGY - 20).unwrap();
            counts[slot][card] += 1;
        }
    }
    // 期待は 500 で、標準偏差は約 20。
    for count in counts.into_iter().flatten() {
        assert!(count.abs_diff(TRIALS / 6) < 110, "{counts:?}");
    }
}

/// 山札の一部だけを見ても、サイドは分からない。残りがサイドか山札かは決まらないため。
#[test]
fn seeing_part_of_the_deck_does_not_tell_the_prizes() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let deck = state.zones(YOU).deck().to_vec();
    let (&last, others) = deck.split_first().unwrap();
    for &card in others {
        state.reveal_in_place(card, YOU).unwrap();
        assert_eq!(known_prizes(state, YOU), []);
    }
    // 相手が山札をすべて見ても、持ち主のサイドは分からない。相手はデッキの中身を知らない。
    for &card in &deck {
        state.reveal(card, OPPONENT).unwrap();
    }
    assert_eq!(known_prizes(state, YOU), []);
    let theirs = state.observe(OPPONENT);
    assert_eq!(theirs.player(YOU).prizes().known(), []);
    // 残りの 1 枚を引けば、山札がすべて分かる。
    state.reveal(last, YOU).unwrap();
    assert_eq!(known_prizes(state, YOU).len(), 6);
}

/// 山札をすべて引けば、見えていないカードはサイドだけになる。
#[test]
fn drawing_the_last_card_tells_the_prizes() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    for left in (0..8).rev() {
        state
            .move_deck_top(YOU, Location::new(YOU, Zone::Hand))
            .unwrap();
        let known = if left == 0 { 6 } else { 0 };
        assert_eq!(known_prizes(state, YOU).len(), known, "{left}");
    }
}

/// サイドを伏せたまま動かすと、どれが動いたか分からないので、サイドの知識は消える。山札から伏せて
/// 足したカードが何かは分からない。
#[test]
fn hidden_moves_of_prizes_forget_what_is_no_longer_certain() {
    let at = |zone| Location::new(YOU, zone);
    let searched = || {
        let mut game = game();
        game.resolve(search_own_deck());
        let choice = game.decision().choices()[0];
        game.apply(choice);
        game.decision();
        game.state().clone()
    };
    // 1 枚を山札の下に置く。どのカードかは、持ち主にも分からない。
    let mut views = Vec::new();
    for slot in 0..6 {
        let mut state = searched();
        state.take_events();
        let card = state.zones(YOU).prizes()[slot];
        state
            .move_to_deck(card, at(Zone::Prizes), DeckEnd::Bottom, Watchers::NOBODY)
            .unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        assert_eq!(known_prizes(&state, YOU), []);
        views.push((state.observe(YOU), state.information_set(YOU).unwrap()));
    }
    // 観測には出ないので、残した情報の中の位置で比べる。
    assert!(views.iter().all(|view| view.0 == views[0].0));
    assert!(views.iter().all(|view| view.1 == views[0].1));

    // 山札の上から 1 枚を足す。前からある 6 枚は分かったままで、足した 1 枚は分からない。
    let mut state = searched();
    let added = state.move_deck_top(YOU, at(Zone::Prizes)).unwrap();
    let prizes: Vec<CardId> = energies(FIRST_ENERGY + 20, 6).collect();
    assert_eq!(known_prizes(&state, YOU), prizes);
    let mut slots = BTreeSet::new();
    let mut extras = BTreeSet::new();
    for seed in 0..60 {
        let built = rebuilt(&state, YOU, seed);
        assert_eq!(built.observe(YOU), state.observe(YOU));
        let placed = ids(&built, YOU, Zone::Prizes);
        assert!(prizes.iter().all(|id| placed.contains(id)));
        let extra = placed.iter().position(|id| !prizes.contains(id)).unwrap();
        slots.insert(extra);
        extras.insert(placed[extra]);
    }
    assert_eq!(slots.len(), 7);
    // 足す前の山札 7 枚のどれでもありうる。
    assert_eq!(extras.len(), 7);
    assert!(extras.contains(&state.card(added).unwrap().id()));
}

/// 切って山札の下にもどしたカードは、その枚数のどこかにある。作り直しても、組の中だけで入れ替わる。
#[test]
fn cards_shuffled_to_the_bottom_stay_in_their_places_as_a_group() {
    let mut game = game();
    game.resolve(Effect::seq([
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
    let hand = game.state().zones(YOU).hand().to_vec();
    game.decision();
    let state = game.state_mut();
    let groups = |state: &GameState, viewer| {
        let seen = state.observe(viewer);
        let groups = seen.player(YOU).deck().groups().iter();
        groups
            .map(|group| (group.from_top().to_vec(), group.cards().len()))
            .collect::<Vec<_>>()
    };
    assert_eq!(groups(state, YOU), [(vec![8, 9], 2)]);
    assert_eq!(groups(state, OPPONENT), []);
    let mut orders = BTreeSet::new();
    for seed in 0..30 {
        let built = rebuilt(state, YOU, seed);
        assert_eq!(built.observe(YOU), state.observe(YOU));
        orders.insert(built.zones(YOU).deck()[..2].to_vec());
    }
    assert_eq!(orders.len(), 2);
    assert!(orders.iter().flatten().all(|card| hand.contains(card)));
    // 上から引いても、組は残る。組の 1 枚を引けば、残りの 1 枚の位置が分かる。
    let to_hand = Location::new(YOU, Zone::Hand);
    for _ in 0..8 {
        state.move_deck_top(YOU, to_hand).unwrap();
    }
    assert_eq!(groups(state, YOU), [(vec![0, 1], 2)]);
    let drawn = state.move_deck_top(YOU, to_hand).unwrap();
    assert!(hand.contains(&drawn));
    assert_eq!(groups(state, YOU), []);
    let seen = state.observe(YOU);
    let positions = seen.player(YOU).deck().positions();
    assert_eq!(positions.len(), 1);
    assert_eq!(positions[0].from_top(), 0);
    let built = rebuilt(state, YOU, 0);
    assert_eq!(built.zones(YOU).deck(), state.zones(YOU).deck());
}

/// 新しい記録の無い、前の版の保存データも読める。
#[test]
fn saves_without_the_new_knowledge_can_be_read() {
    let mut game = game();
    game.resolve(search_own_deck());
    game.decision();
    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved.clone(), cards()).unwrap();
    assert_eq!(known_prizes(&restored, YOU).len(), 6);
    let mut old = saved;
    for card in old["cards"].as_array_mut().unwrap() {
        let card = card.as_object_mut().unwrap();
        assert!(!card.contains_key("group"));
    }
    for card in game.state().zones(YOU).prizes() {
        old["cards"][card.as_usize()]["known"] = serde_json::json!([false, false]);
    }
    let restored = GameState::restore(old, cards()).unwrap();
    assert_eq!(known_prizes(&restored, YOU), []);
}

/// 位置の組のどれか 1 枚が伏せて動くと、どれが動いたか分からないので、組の知識は消える。
#[test]
fn a_hidden_move_out_of_a_group_breaks_it() {
    let mut views = Vec::new();
    for slot in 0..2 {
        let mut game = game();
        game.decision();
        let state = game.state_mut();
        let hand = state.zones(YOU).hand().to_vec();
        assert_eq!(state.hide_at_deck_bottom(&hand, Watchers::NOBODY), 2);
        state.take_events();
        let card = state.zones(YOU).deck()[slot];
        let among = [card];
        let sight = Sight {
            watchers: Watchers::only(OPPONENT),
            among: Some(&among),
        };
        let pile = Location::new(YOU, Zone::Deck);
        state.move_to_deck(card, pile, DeckEnd::Top, sight).unwrap();
        assert_eq!(state.check_invariants(), Ok(()));
        let seen = state.observe(YOU);
        let deck = seen.player(YOU).deck();
        assert_eq!((deck.groups(), deck.positions()), (&[][..], &[][..]));
        // 山札にあることは分かっている。
        assert_eq!(deck.known().len(), 2);
        views.push((seen, state.take_events().view(YOU)));
    }
    assert_eq!(views[0], views[1]);
}

/// 相手が、見たカードの中から伏せて選んでいる途中は、中のカードを自分が知っているかによらず、同じ理由で
/// 断る。理由が違うと、見たカードに自分の知っているカードがあるかが分かる。
#[test]
fn the_reason_for_refusing_does_not_depend_on_hidden_cards() {
    let reasons = [false, true].map(|knows_all| {
        let mut game = game();
        let looked = game.state().zones(YOU).deck()[5..].to_vec();
        game.resolve(Effect::look_and_take(
            Expr::Const(3),
            CardFilter::Any,
            Selection::Exactly(Expr::Const(2)),
            Destination::Hand,
            V0,
            V1,
        ));
        game.decision();
        if knows_all {
            for card in looked {
                game.state_mut().reveal(card, OPPONENT).unwrap();
            }
        }
        let choice = game.decision().choices()[0];
        game.apply(choice);
        game.decision();
        assert!(game.state().information_set(YOU).is_ok());
        game.state().information_set(OPPONENT).unwrap_err()
    });
    assert_eq!(reasons, [DeterminizeError::HiddenChoice; 2]);
}

/// 相手が山札を見ている途中で自分が選ぶときも、見た中身は分からず、作り直せる。
#[test]
fn cards_the_opponent_is_looking_at_are_not_told() {
    let mut game = game();
    game.resolve(Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(3),
            store: V0,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::Opponent,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
    ]));
    assert_eq!(game.decision().player(), OPPONENT);
    let deck = deck_of(game.state(), YOU);
    let checked = check_information_set(game.state(), OPPONENT, &deck, &mut rng(7));
    assert_eq!(checked, Checked::Ok);
}

/// 相手に見えている、`YOU` の山札の位置。
fn positions_seen_by(state: &GameState, viewer: PlayerId) -> Vec<(u32, CardIdx)> {
    let seen = state.observe(viewer);
    let positions = seen.player(YOU).deck().positions().iter();
    positions
        .map(|at| (at.from_top(), at.card().idx()))
        .collect()
}

/// 自分の山札から 3 枚を選び、切ってから、選んだ 3 枚を切って下にもどす。切ると `known` は消えるが、選んだ人は
/// 3 枚とも分かっている。途中で上の 4 枚を見て一部だけを見直しても、組は 3 枚のままで、位置は分からない。
#[test]
fn a_group_holds_every_card_that_was_put_back() {
    let mut partly_seen = false;
    for seed in 0..20 {
        let side = |from| {
            Side::new()
                .active(MON)
                .bench(MON)
                .deck(energies(from, 8))
                .prizes(energies(from + 10, 6))
        };
        let mut game = Scenario::new(cards())
            .you(side(FIRST_ENERGY))
            .opponent(side(FIRST_ENERGY + 30))
            .seed([seed; 32])
            .build();
        game.resolve(Effect::seq([
            choose(
                PlayerSpec::You,
                CardZone::Deck,
                Selection::Exactly(Expr::Const(3)),
                V0,
            ),
            Effect::ShuffleDeck {
                player: PlayerSpec::You,
            },
            Effect::LookAtDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(4),
                store: V1,
            },
            Effect::ShuffleToDeckBottom { cards: V0 },
        ]));
        let mut chosen = Vec::new();
        for _ in 0..3 {
            let choice = game.decision().choices()[0];
            let Choice::Card(card) = choice else {
                panic!("カードを選ぶ判断ではない");
            };
            chosen.push(card);
            game.apply(choice);
        }
        game.decision();
        chosen.sort_unstable();
        let state = game.state();
        assert_eq!(state.check_invariants(), Ok(()));
        let seen = state.observe(YOU);
        let deck = seen.player(YOU).deck();
        let [group] = deck.groups() else {
            panic!("組は 1 つ：{deck:?}");
        };
        assert_eq!(group.from_top(), [5, 6, 7]);
        let members: Vec<CardIdx> = group.cards().iter().map(|card| card.idx()).collect();
        assert_eq!(members, chosen);
        // 見直した 4 枚のうち、選んでいなかったカードが山札に残っている。
        partly_seen |= matches!(deck.known().len(), 4..=6);
        assert_eq!(rebuilt(state, YOU, 0).observe(YOU), seen);
    }
    assert!(partly_seen);
}

/// もどしたカードの一部が分からなければ、組にしない。
#[test]
fn cards_put_back_with_an_unseen_one_do_not_form_a_group() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let cards = [state.zones(YOU).hand()[0], state.zones(YOU).deck()[4]];
    assert_eq!(state.hide_at_deck_bottom(&cards, Watchers::NOBODY), 2);
    assert_eq!(state.check_invariants(), Ok(()));
    let seen = state.observe(YOU);
    let deck = seen.player(YOU).deck();
    assert_eq!((deck.groups(), deck.positions()), (&[][..], &[][..]));
}

/// 山札をすべて見て選ぶ間も、下にもどした組の知識は残る。切ると消える。
#[test]
fn searching_the_deck_keeps_the_groups_until_it_is_shuffled() {
    let mut game = game();
    game.decision();
    let hand = game.state().zones(YOU).hand().to_vec();
    let state = game.state_mut();
    assert_eq!(state.hide_at_deck_bottom(&hand, Watchers::NOBODY), 2);
    let groups = |state: &GameState| {
        let seen = state.observe(YOU);
        seen.player(YOU).deck().groups().len()
    };
    game.resolve(search_own_deck());
    let choice = game.decision().choices()[0];
    let state = game.state();
    assert_eq!(groups(state), 1);
    let mut bottoms = BTreeSet::new();
    for seed in 0..20 {
        let built = rebuilt(state, YOU, seed);
        assert_eq!(built.observe(YOU), state.observe(YOU));
        let bottom: BTreeSet<CardIdx> = built.zones(YOU).deck()[..2].iter().copied().collect();
        assert_eq!(bottom, hand.iter().copied().collect());
        bottoms.insert(built.zones(YOU).deck()[0]);
    }
    assert_eq!(bottoms.len(), 2);
    game.apply(choice);
    game.decision();
    assert_eq!(groups(game.state()), 0);
}

/// 自分がサイドの中身を推理できても、相手がそれを知っているかは分からない。
#[test]
fn whether_the_opponent_knows_a_prize_is_dropped() {
    let mut game = game();
    game.resolve(search_own_deck());
    game.decision();
    let state = game.state_mut();
    let before = state.information_set(YOU).unwrap();
    let prize = state.zones(YOU).prizes()[0];
    let (cards, _) = state.cards_and_zones_mut();
    cards[prize.as_usize()].set_known(OPPONENT, true);
    assert_eq!(state.information_set(YOU).unwrap(), before);
}

/// 前に見た範囲は、山札を切ったあとと、ワザの次の段階では使わない。間に山札が動くと、見たカードがどこに
/// あるかは、見ていない側には分からない。
#[test]
fn the_looked_range_is_not_used_after_the_deck_may_have_moved() {
    let look = || {
        Effect::seq([
            Effect::LookAtDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(2),
                store: V0,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Looked(V0),
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V1,
            },
        ])
    };
    let take = || Effect::MoveCards {
        cards: V1,
        to: Destination::Hand,
    };
    // 1 つ目のワザは同じ段階で、2 つ目は次の段階で、選んだ 1 枚を伏せて手札に加える。
    let mon = TestPokemon::basic(EnergyType::Fire, 100)
        .attack(&[], 10)
        .before_damage(Effect::seq([look(), take()]))
        .attack(&[], 10)
        .before_damage(look())
        .effect(take());
    let catalog = TestCatalog::new().add_pokemon(MON, mon).build();
    for (attack, kept) in [(0, true), (1, false)] {
        let side = || {
            Side::new()
                .active(MON)
                .bench(MON)
                .deck([MON; 6])
                .prizes([MON; 6])
        };
        let mut game = Scenario::new(Arc::clone(&catalog))
            .you(side())
            .opponent(side())
            .build();
        game.decision();
        let state = game.state_mut();
        let below = state.zones(YOU).deck()[1];
        state.reveal_in_place(below, OPPONENT).unwrap();
        game.use_attack(attack);
        let choice = game.decision().choices()[0];
        game.apply(choice);
        game.decision();
        let expected = if kept { vec![(3, below)] } else { Vec::new() };
        assert_eq!(positions_seen_by(game.state(), OPPONENT), expected);
    }

    // 切ってから、公開のカードを上に置き、選んでいた 1 枚を伏せて手札に加える。
    let mut game = game();
    game.resolve(Effect::seq([
        look(),
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
        choose(
            PlayerSpec::You,
            CardZone::Hand,
            Selection::Exactly(Expr::Const(1)),
            V0,
        ),
        Effect::MoveCardsRevealed {
            cards: V0,
            to: Destination::DeckTop,
        },
        take(),
    ]));
    for _ in 0..2 {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    game.decision();
    assert_eq!(positions_seen_by(game.state(), OPPONENT), []);
}

/// 作り直した状態でも、相手のカードの番号から、カードの並びは分からない。
#[test]
fn numbers_in_rebuilt_states_do_not_follow_the_card_order() {
    let mut game = game();
    game.decision();
    let mut firsts = BTreeSet::new();
    let mut sorted = 0;
    for seed in 0..30 {
        let built = rebuilt(game.state(), YOU, seed);
        let hidden: Vec<CardId> = deck_of(&built, OPPONENT)
            .into_iter()
            .filter(|&id| id != MON)
            .collect();
        firsts.insert(hidden[0]);
        sorted += u32::from(hidden.is_sorted());
    }
    assert!(firsts.len() > 5 && sorted == 0, "{firsts:?}");
}

/// 乱数を決め直せるのは探索用の状態だけで、変わるのは、これから出るコインと切り方だけ。
#[test]
fn only_rebuilt_states_can_be_reseeded() {
    let game = game();
    let mut real = game.state().clone();
    assert_eq!(real.reseed([9; 32]), Err(NotRebuilt));
    assert_eq!(&real, game.state());
    assert!(!serde_json::to_string(&real).unwrap().contains("rebuilt"));
    real.step();

    let mut built = rebuilt(&real, YOU, 1);
    let decision = built.step();
    let before = built.clone();
    built.reseed([9; 32]).unwrap();
    assert_ne!(built, before);
    assert_eq!(built.step(), decision);
    for player in PlayerId::ALL {
        assert_eq!(built.observe(player), before.observe(player));
    }
    // 同じシードなら、前にどれだけ乱数を使っていても同じになる。
    let mut used = before.clone();
    used.rng_mut().flip_coin();
    used.reseed([9; 32]).unwrap();
    assert_eq!(used, built);
    // 保存して読み込んでも、探索用のまま。
    let saved = serde_json::to_value(&before).unwrap();
    let mut restored = GameState::restore(saved, cards()).unwrap();
    assert_eq!(restored.reseed([9; 32]), Ok(()));
    // 見えるものの記録には、元が探索用かどうかを残さない。
    assert_eq!(before.information_set(YOU), real.information_set(YOU));
}

/// 持ち主に見えない山札とサイドのカードだけが動き、観測、手札、これから出るコインは変わらない。
#[test]
fn only_cards_unseen_by_their_owner_are_shuffled() {
    let mut game = game();
    game.decision();
    let state = game.state_mut();
    let [bottom, .., top] = *state.zones(YOU).deck() else {
        panic!("山札が足りない");
    };
    let theirs = state.zones(YOU).deck()[3];
    state.reveal_in_place(bottom, YOU).unwrap();
    state.reveal_in_place(top, YOU).unwrap();
    // 相手だけが知っている 1 枚。
    state.reveal_in_place(theirs, OPPONENT).unwrap();
    let state = state.clone();
    let hidden = |state: &GameState| {
        PlayerId::ALL.map(|player| [Zone::Deck, Zone::Prizes].map(|zone| ids(state, player, zone)))
    };
    let mut prizes = BTreeSet::new();
    for seed in 0..40 {
        let mut other = state.clone();
        assert!(other.shuffle_unseen([seed; 32]));
        let mut again = state.clone();
        assert!(again.shuffle_unseen([seed; 32]));
        assert_eq!(again, other);
        assert_eq!(other.check_invariants(), Ok(()));
        assert_eq!(other.step(), state.clone().step());
        for player in PlayerId::ALL {
            assert_eq!(
                ids(&other, player, Zone::Hand),
                ids(&state, player, Zone::Hand)
            );
        }
        assert_eq!(other.observe(YOU), state.observe(YOU));
        let seen = other.observe(OPPONENT);
        assert_eq!(seen.player(YOU).deck().known(), []);
        assert_eq!(other.rng_mut().fork(), state.clone().rng_mut().fork());
        let deck = other.zones(YOU).deck();
        assert_eq!((deck.first(), deck.last()), (Some(&bottom), Some(&top)));

        let (ours, before) = (hidden(&other), hidden(&state));
        assert_ne!(ours, before);
        for (ours, before) in ours.into_iter().zip(before) {
            let sorted = |zones: [Vec<CardId>; 2]| {
                let mut cards = zones.concat();
                cards.sort_unstable();
                cards
            };
            assert_eq!(sorted(ours), sorted(before));
        }
        prizes.extend(ids(&other, YOU, Zone::Prizes));
    }
    assert_eq!(prizes.len(), 6 + 8 - 2);
}

/// 中身を推理できたサイドは、中身を変えない。山札を見ている途中では、置き直さない。
#[test]
fn known_prizes_survive_a_shuffle_of_unseen_cards() {
    let mut game = game();
    game.resolve(search_own_deck());
    let choice = game.decision().choices()[0];
    let before = game.state().clone();
    assert!(!game.state_mut().shuffle_unseen([1; 32]));
    assert_eq!(*game.state(), before);
    game.apply(choice);
    game.decision();
    let mut state = game.state().clone();
    let known = known_prizes(&state, YOU);
    assert_eq!(known.len(), 6);
    assert!(state.shuffle_unseen([1; 32]));
    assert_eq!(known_prizes(&state, YOU), known);
    let mut prizes = ids(&state, YOU, Zone::Prizes);
    prizes.sort_unstable();
    assert_eq!(prizes, known);
}
