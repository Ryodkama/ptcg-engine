//! 選んだカードの名前だけを伝え、相手が HP を答える命令のテスト。

use std::collections::BTreeSet;

use super::*;
use crate::card::CardInstance;
use crate::catalog::{Hp, TrainerKind, UseEffect};
use crate::damage::DamageCounters;
use crate::determinize::{AssumedZone, Assumption, DeterminizeError, InformationSet, ZoneProblem};
use crate::effect::ToldCard;
use crate::ids::CardName;
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::{Checked, OPPONENT, check_information_set};

/// 同じ名前のポケモン。HP は 60、80、60。
const TWINS: [CardId; 3] = [CardId(31), CardId(32), CardId(33)];
const NAME: CardName = CardName(TWINS[0]);
/// 効果が `quiz` のサポート。
const QUIZ: CardId = CardId(34);
/// 相手の手札のサポートの効果を、ワザの効果として使うポケモン。
const COPIER: CardId = CardId(35);

fn cards() -> Arc<dyn CardCatalog> {
    let twin = |hp| TestPokemon::basic(EnergyType::Water, hp).named_as(TWINS[0]);
    catalog()
        .add_pokemon(TWINS[0], twin(60))
        .add_pokemon(TWINS[1], twin(80))
        .add_pokemon(TWINS[2], twin(60))
        .add_supporter(QUIZ, UseEffect::new(quiz()))
        .add_pokemon(
            COPIER,
            TestPokemon::basic(EnergyType::Water, 60)
                .attack_without_damage(&[])
                .effect(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Supporter),
                        store: V0,
                    },
                    Effect::UseTrainerEffect(V0),
                ])),
        )
        .build()
}

/// 効果文「自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。相手は
/// そのポケモンのHPを答える。ウラにしたポケモンをオモテにして、」のあと、不正解なら相手にダメカンを 1 個のせる。
fn quiz() -> Effect {
    let wrong = Cond::Compare(Expr::Count(V1), Cmp::Eq, Expr::Const(0));
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Pokemon,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::TellName { card: V0 },
        Effect::AnswerHp {
            chooser: PlayerSpec::Opponent,
            card: V0,
            store: V1,
        },
        Effect::Reveal { cards: V0 },
        Effect::when(
            wrong,
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(1),
            },
        ),
    ])
}

/// `hand` の `chosen` 番目の名前を伝え、相手が答えるのを待っている場面。`known` 枚目までの手札は、相手が
/// 前から知っている。
fn asked(hand: &[CardId], chosen: usize, known: usize) -> Game {
    let you = Side::new()
        .active(MON)
        .hand(hand.to_vec())
        .deck([FIRE_ENERGY, FIRE_ENERGY, FIRE_ENERGY])
        .prizes([TWINS[0], TWINS[1]]);
    let opponent = Side::new().active(MON).prizes([OTHER]);
    let mut game = Scenario::new(cards()).you(you).opponent(opponent).build();
    let cards = game.state().zones(YOU).hand().to_vec();
    for &card in &cards[..known] {
        game.state_mut().reveal(card, OPPONENT).unwrap();
    }
    game.resolve(quiz());
    game.choose(cards[chosen]);
    assert_eq!(game.decision().player(), OPPONENT);
    game
}

fn deck_of(state: &GameState, player: PlayerId) -> Vec<CardId> {
    let cards = state.cards().iter().filter(|card| card.owner() == player);
    cards.map(CardInstance::id).collect()
}

/// 候補はその名前のカードにある HP と「ほかの数」。書かれている HP を答えたときだけ正解になる。
#[test]
fn only_the_printed_hp_is_right() {
    let candidates = [Choice::Number(60), Choice::Number(80), Choice::OtherNumber];
    for (chosen, right) in [(0, 60), (1, 80), (2, 60)] {
        for answer in candidates {
            let mut game = asked(&TWINS, chosen, 0);
            let decision = game.decision();
            assert_eq!(decision.choices(), candidates);
            let DecisionKind::EffectChoice { prompt, .. } = decision.kind() else {
                panic!("効果の判断ではない");
            };
            assert_eq!(prompt, EffectPrompt::Hp { name: NAME });
            game.state_mut().take_events();
            game.apply(answer);
            assert_resolved(&mut game);
            let wrong = u16::from(answer != Choice::Number(right));
            assert_eq!(game.damage_counters(OPPONENT), DamageCounters(wrong));
            // オモテにしたカードは手札にもどり、相手に分かっている。
            let hand = game.state().zones(YOU).hand().to_vec();
            assert_eq!(hand.len(), 3);
            let known: Vec<_> = hand
                .iter()
                .filter(|&&card| game.state().is_known(card, OPPONENT))
                .map(|&card| game.id_of(card))
                .collect();
            assert_eq!(known, [TWINS[chosen]]);
            let events = game.state_mut().take_events().view(OPPONENT);
            let hp = if let Choice::Number(hp) = answer {
                Some(Hp(hp))
            } else {
                None
            };
            let player = OPPONENT;
            assert_eq!(events[0], Event::HpAnswered { player, hp });
            assert!(
                matches!(events[1], Event::CardRevealed { card, .. } if card.id() == TWINS[chosen])
            );
        }
    }
}

/// HP が 1 つに決まる名前でも、わざと外せる。
#[test]
fn a_single_hp_can_still_be_answered_wrongly() {
    let mut game = asked(&[OTHER], 0, 0);
    let choices = [Choice::Number(60), Choice::OtherNumber];
    assert_eq!(game.decision().choices(), choices);
    game.apply(Choice::OtherNumber);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 答えるまで、相手には名前のほかは何も分からない。前から手札を知っていても、そのどれかは分からない。
#[test]
fn nothing_but_the_name_is_told_before_the_answer() {
    for known in [0, 3] {
        let mut seen = [0, 1, 2].map(|chosen| {
            let mut game = asked(&TWINS, chosen, known);
            let events = game.state_mut().take_events().view(OPPONENT);
            let told = Event::NameTold {
                player: YOU,
                name: NAME,
            };
            assert!(events.contains(&told), "{events:?}");
            let state = game.state();
            let info = state.information_set(OPPONENT).unwrap();
            let own = state.observe(YOU);
            // 伝えたプレイヤーには、どれを選んだかが分かる。
            let card = state.zones(YOU).hand()[chosen];
            assert_eq!(own.resolving()[0].held(), [state.card_view(card).unwrap()]);
            assert_eq!(own.resolving()[0].told_name(), Some(NAME));
            let observation = state.observe(OPPONENT);
            assert_eq!(observation.resolving()[0].held(), []);
            assert_eq!(observation.resolving()[0].told_name(), Some(NAME));
            (events, observation, info)
        });
        let first = seen[0].clone();
        assert!(seen.iter_mut().all(|other| *other == first));
    }
}

/// 名前だけを伝えられたカードは、作り直した状態でも、その名前のカードのどれか。
#[test]
fn rebuilt_hands_hold_a_card_of_the_told_name() {
    let hand = [OTHER, TWINS[1], FILLER];
    let mut game = asked(&hand, 1, 0);
    game.decision();
    let mut rng = GameRng::from_seed([3; 32]);
    let state = game.state();
    let deck = deck_of(state, YOU);
    for viewer in PlayerId::ALL {
        let theirs = deck_of(state, viewer.opponent());
        let checked = check_information_set(state, viewer, &theirs, &mut rng);
        assert_eq!(checked, Checked::Ok);
    }
    let info = state.information_set(OPPONENT).unwrap();
    let mut right = BTreeSet::new();
    for _ in 0..40 {
        let mut built = info.determinize(&deck, &mut rng).unwrap();
        let told = built.told_card().unwrap();
        assert!(built.zones(YOU).hand().contains(&told));
        right.insert(built.card(told).unwrap().id());
        built.step();
        built.apply(Choice::Number(80)).unwrap();
        built.step();
        assert!(built.is_known(told, OPPONENT));
    }
    // サイドに見えない同じ名前のカードがあるので、どちらもありうる。
    assert_eq!(right, BTreeSet::from([TWINS[0], TWINS[1]]));

    let saved = serde_json::to_string(&info).unwrap();
    let mut reader = serde_json::Deserializer::from_str(&saved);
    let read = InformationSet::restore(&mut reader, cards()).unwrap();
    assert_eq!(read, info);
}

/// 伝えられた名前のカードが無いデッキや手札は、仮定できない。
#[test]
fn assumptions_must_include_the_told_name() {
    let mut game = asked(&[TWINS[0], OTHER], 0, 0);
    game.decision();
    let info = game.state().information_set(OPPONENT).unwrap();
    let mut rng = GameRng::from_seed([4; 32]);
    let deck = deck_of(game.state(), YOU);
    let without: Vec<CardId> = deck
        .iter()
        .map(|id| if TWINS.contains(id) { FILLER } else { *id })
        .collect();
    let missing = DeterminizeError::NamedCard(NAME);
    assert_eq!(info.determinize(&without, &mut rng), Err(missing));
    for (hand, fits) in [([TWINS[1], OTHER], true), ([OTHER, FIRE_ENERGY], false)] {
        let assumption = Assumption {
            opponent_deck_list: Some(&deck),
            opponent_hand: Some(&hand),
            ..Assumption::default()
        };
        let built = info.determinize_with(&assumption, &mut rng);
        let error = DeterminizeError::Zone {
            zone: AssumedZone::OpponentHand,
            problem: ZoneProblem::NamedCard(NAME),
        };
        assert_eq!(built.err(), (!fits).then_some(error));
    }
}

/// 知っている手札に同じ名前のカードがあれば、残りの手札にその名前のカードが無くてもよい。
#[test]
fn a_known_card_can_be_the_told_one() {
    let mut game = asked(&[TWINS[0], OTHER, FILLER], 0, 1);
    game.decision();
    let state = game.state();
    let mut rng = GameRng::from_seed([5; 32]);
    let deck = deck_of(state, YOU);
    let known = state.zones(YOU).hand()[0];
    let info = state.information_set(OPPONENT).unwrap();
    let mut found = BTreeSet::new();
    for _ in 0..60 {
        let built = info.determinize(&deck, &mut rng).unwrap();
        let told = built.told_card().unwrap();
        let only_one = built.told_in_hand(YOU, ToldCard::Named(NAME)).len() == 1;
        found.insert((told == known, only_one));
        // どのカードかは、伝えたプレイヤーだけに分かる。
        assert_eq!(held_by_effects(&built, OPPONENT), []);
        assert_eq!(held_by_effects(&built, YOU), [told]);
    }
    let all = [(false, false), (true, false), (true, true)];
    assert_eq!(found, BTreeSet::from(all));
}

/// 解決している効果が持つカードのうち、`viewer` に見えるもの。
fn held_by_effects(state: &GameState, viewer: PlayerId) -> Vec<CardIdx> {
    let observation = state.observe(viewer);
    let held = observation
        .resolving()
        .iter()
        .flat_map(|effect| effect.held());
    held.map(|card| card.idx()).collect()
}

/// サポートの効果をワザの効果として使っても、作り直した状態で、名前を伝えたカードが決まる。
#[test]
fn an_attack_can_tell_a_name() {
    let you = Side::new()
        .active(COPIER)
        .hand([OTHER, TWINS[1], FILLER])
        .deck([FIRE_ENERGY, FIRE_ENERGY, FIRE_ENERGY])
        .prizes([TWINS[0]]);
    let opponent = Side::new().active(MON).hand([QUIZ]).prizes([OTHER]);
    let mut game = Scenario::new(cards()).you(you).opponent(opponent).build();
    game.use_attack(0);
    let chosen = game.in_hand(YOU, TWINS[1]);
    game.choose(chosen);
    assert_eq!(game.decision().player(), OPPONENT);
    let state = game.state();
    let deck = deck_of(state, YOU);
    let info = state.information_set(OPPONENT).unwrap();
    let mut rng = GameRng::from_seed([6; 32]);
    for _ in 0..20 {
        let mut built = info.determinize(&deck, &mut rng).unwrap();
        let told = built.told_card().unwrap();
        assert!(
            built
                .told_in_hand(YOU, ToldCard::Named(NAME))
                .contains(&told)
        );
        built.step();
        built.apply(Choice::OtherNumber).unwrap();
        built.step();
        assert!(built.is_known(told, OPPONENT));
    }
}

/// ウラにして置いたポケモンのタイプを、相手が答える効果。外れなら、相手にダメカンを 1 個のせる。
fn type_quiz() -> Effect {
    let wrong = Cond::Compare(Expr::Count(V1), Cmp::Eq, Expr::Const(0));
    let counter = Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(1),
    };
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Pokemon,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::AnswerType {
            chooser: PlayerSpec::Opponent,
            card: V0,
            store: V1,
        },
        Effect::Reveal { cards: V0 },
        Effect::when(wrong, counter),
    ])
}

/// 2 つのタイプのポケモン。
const DUAL: CardId = CardId(36);

/// 炎と水のポケモンか [`OTHER`] を選び、相手がタイプを答えるのを待っている場面。
fn asked_for_a_type(chosen: CardId, known: bool) -> Game {
    let dual = TestPokemon::basic(EnergyType::Fire, 60).also_type(EnergyType::Water);
    let cards = catalog().add_pokemon(DUAL, dual).build();
    let you = Side::new()
        .active(MON)
        .hand([DUAL, OTHER, FIRE_ENERGY])
        .deck([FIRE_ENERGY, OTHER, FIRE_ENERGY])
        .prizes([OTHER]);
    let opponent = Side::new().active(MON).prizes([OTHER]);
    let mut game = Scenario::new(cards).you(you).opponent(opponent).build();
    if known {
        let card = game.in_hand(YOU, OTHER);
        game.state_mut().reveal(card, OPPONENT).unwrap();
    }
    game.resolve(type_quiz());
    let card = game.in_hand(YOU, chosen);
    game.choose(card);
    assert_eq!(game.decision().player(), OPPONENT);
    game
}

/// どのタイプも答えられ、2 つのタイプのポケモンは、どちらを答えても正解。
#[test]
fn any_printed_type_is_right() {
    let all = EnergyType::ALL.len();
    for index in 0..u8::try_from(all).unwrap() {
        let mut game = asked_for_a_type(DUAL, false);
        let decision = game.decision();
        assert_eq!(decision.choices().len(), all);
        let DecisionKind::EffectChoice { prompt, .. } = decision.kind() else {
            panic!("効果の判断ではない");
        };
        assert_eq!(prompt, EffectPrompt::PokemonType);
        game.state_mut().take_events();
        game.apply(Choice::Option(index));
        assert_resolved(&mut game);
        let pokemon_type = EnergyType::ALL[usize::from(index)];
        let right = [EnergyType::Fire, EnergyType::Water].contains(&pokemon_type);
        let counters = DamageCounters(u16::from(!right));
        assert_eq!(game.damage_counters(OPPONENT), counters);
        let events = game.state_mut().take_events().view(OPPONENT);
        let player = OPPONENT;
        let answered = Event::TypeAnswered {
            player,
            pokemon_type,
        };
        assert_eq!(events[0], answered);
        assert!(matches!(events[1], Event::CardRevealed { card, .. } if card.id() == DUAL));
    }
}

/// 相手には、ポケモンであることのほかは分からない。作り直した状態でも、手札のポケモンのどれか。
#[test]
fn a_face_down_pokemon_stays_unknown_until_the_answer() {
    let mut rng = GameRng::from_seed([7; 32]);
    for known in [false, true] {
        let mut seen = [DUAL, OTHER].map(|chosen| {
            let game = asked_for_a_type(chosen, known);
            let state = game.state();
            for viewer in PlayerId::ALL {
                let theirs = deck_of(state, viewer.opponent());
                let checked = check_information_set(state, viewer, &theirs, &mut rng);
                assert_eq!(checked, Checked::Ok);
            }
            let deck = deck_of(state, YOU);
            let info = state.information_set(OPPONENT).unwrap();
            for _ in 0..20 {
                let built = info.determinize(&deck, &mut rng).unwrap();
                let told = built.told_card().unwrap();
                assert!(built.told_in_hand(YOU, ToldCard::Pokemon).contains(&told));
                assert_eq!(held_by_effects(&built, OPPONENT), []);
            }
            assert_eq!(state.observe(YOU).resolving()[0].held().len(), 1);
            (state.observe(OPPONENT), info)
        });
        let first = seen[0].clone();
        assert!(seen.iter_mut().all(|other| *other == first));
    }
    // ポケモンが無い手札やデッキは、仮定できない。
    let game = asked_for_a_type(DUAL, false);
    let info = game.state().information_set(OPPONENT).unwrap();
    let deck = deck_of(game.state(), YOU);
    let energies = [FIRE_ENERGY; 3];
    let assumption = Assumption {
        opponent_deck_list: Some(&deck),
        opponent_hand: Some(&energies),
        ..Assumption::default()
    };
    let error = DeterminizeError::Zone {
        zone: AssumedZone::OpponentHand,
        problem: ZoneProblem::HiddenPokemon,
    };
    assert_eq!(
        info.determinize_with(&assumption, &mut rng).err(),
        Some(error)
    );
}
