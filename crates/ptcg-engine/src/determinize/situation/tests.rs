use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::SeedableRng;
use serde_json::{Value, json};

use super::*;
use crate::catalog::CardCatalog;
use crate::decision::{DecisionKind, Outcome, StepResult};
use crate::determinize::saved::tests::{advance, below, deck_of, random_scenes};
use crate::determinize::{InformationSet, of};
use crate::ids::CardIdx;
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::random_battle::catalog;

/// JSON の値のどこか 1 か所を、無作為に書き換える。
pub(in crate::determinize) fn mutate(value: &mut Value, rng: &mut ChaCha8Rng) {
    let last = below(rng, 6) == 0;
    match value {
        Value::Array(items) if !items.is_empty() => {
            let at = below(rng, items.len());
            if !last {
                return mutate(&mut items[at], rng);
            }
            match below(rng, 3) {
                0 => drop(items.remove(at)),
                1 => items.push(items[at].clone()),
                _ => items.swap(0, at),
            }
        }
        Value::Object(fields) if !fields.is_empty() => {
            let at = below(rng, fields.len());
            let (_, field) = fields.iter_mut().nth(at).unwrap();
            if last {
                *field = Value::Null;
            } else {
                mutate(field, rng);
            }
        }
        Value::Bool(value) => *value = !*value,
        Value::Null | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
            let numbers = [
                0,
                1,
                2,
                3,
                5,
                12,
                20,
                21,
                41,
                60,
                255,
                256,
                70_000,
                u32::MAX,
            ];
            *value = match below(rng, 8) {
                0 => json!("P0"),
                1 => json!("P1"),
                at => json!(numbers[(at * 7 + below(rng, 14)) % numbers.len()]),
            };
        }
    }
}

/// [`Situation::build`] がカードを置く順の、`info` の番号。組み立てたものが、番号まで同じになる。
fn numbers(info: &InformationSet) -> Vec<CardIdx> {
    let mut numbers = Vec::new();
    for player in [info.me, info.me.opponent()] {
        let zones = info.base.zones(player);
        for pokemon in zones.field() {
            numbers.push(pokemon.card());
            numbers.extend(pokemon.evolved_from());
            numbers.extend(pokemon.energies());
            numbers.extend(pokemon.tools());
        }
        numbers.extend(zones.discard());
        numbers.extend(zones.stadium());
        if player == info.me {
            numbers.extend(zones.hand());
        } else {
            numbers.extend(info.known_hand(player));
        }
        numbers.extend(info.known_prizes(player));
        let deck = info.deck_layout(player);
        numbers.extend(deck.places.iter().map(|&(_, card)| card));
        numbers.extend(deck.groups.iter().flat_map(|(_, cards)| cards));
        numbers.extend(deck.unplaced);
        let hidden = of(&info.hidden, player);
        if player == info.me {
            numbers.extend(info.by_id(hidden.cards.clone()));
        } else {
            numbers.extend(info.unlocated());
            numbers.extend(&hidden.unidentified);
        }
    }
    numbers
}

fn rebuild(info: &InformationSet, situation: &Situation) -> InformationSet {
    situation
        .build(catalog(), &mut numbers(info).into_iter())
        .unwrap()
}

/// 無作為な対戦の、番の中の行動を選ぶ場面。
fn main_scenes(
    seeds: std::ops::Range<u64>,
    every: usize,
    mut visit: impl FnMut(&GameState, InformationSet, &mut ChaCha8Rng),
) {
    random_scenes(seeds, |state, rng| {
        for me in PlayerId::ALL {
            let is_main = state.stack().is_waiting_for_main_action();
            if is_main && below(rng, every) == 0 {
                visit(state, state.information_set(me).unwrap(), rng);
            }
        }
    });
}

/// 書き出して JSON にし、外から組み立てたものは、対戦から作ったものと、見えるもの、選べる行動、見えない
/// カードの範囲が同じ。
#[test]
fn a_set_built_from_outside_equals_the_one_made_in_the_game() {
    let mut compared = 0;
    main_scenes(0..10, 3, |state, info, _| {
        let situation = info.situation().unwrap();
        let written = serde_json::to_string(&situation).unwrap();
        let read: Situation = serde_json::from_str(&written).unwrap();
        assert_eq!(read, situation);
        let built = rebuild(&info, &read);
        assert_eq!(built.observe(), state.observe(info.me));
        assert_eq!(built.hidden, info.hidden);
        assert_eq!(built.seen, info.seen);
        assert_eq!(built.hand_rule, info.hand_rule);
        assert_eq!(built.situation().unwrap(), situation);
        // 番号を渡さずに組み立てても、番号のほかは同じ。
        let plain = read.information_set(catalog()).unwrap();
        assert_eq!(plain.situation().unwrap(), situation);
        compared += 1;
    });
    assert!(compared > 100, "{compared}");
}

/// 見えるものに出ない違いも無いことを確かめる。同じ仮定と乱数で最後まで進め、どの時点でも、両者の観測と
/// 判断が同じ。
#[test]
fn games_from_a_built_set_play_out_the_same_way() {
    let (mut games, mut steps) = (0, 0);
    main_scenes(50..58, 12, |state, info, rng| {
        let built = rebuild(&info, &info.situation().unwrap());
        let theirs = deck_of(state, info.me.opponent());
        let sampler = GameRng::from_seed([3; 32]);
        let mut pair =
            [info, built].map(|info| info.determinize(&theirs, &mut sampler.clone()).unwrap());
        loop {
            let [one, other] = pair.each_mut().map(GameState::step);
            assert_eq!(one, other);
            for player in PlayerId::ALL {
                let [one, other] = pair.each_ref().map(|state| state.observe(player));
                assert_eq!(one, other);
            }
            let mut copy = rng.clone();
            advance(&mut pair[0], &mut copy);
            if !advance(&mut pair[1], rng) {
                break;
            }
            steps += 1;
        }
        games += 1;
    });
    assert!(games > 20 && steps > 1000, "{games} {steps}");
}

/// 書き出したものにあるカード ID は、見えているか前に見えたカードと、自分のデッキのものだけ。見えない
/// ものだけが違う 2 つの対戦からは、同じものが書き出される。
#[test]
fn what_is_written_does_not_depend_on_hidden_cards() {
    let mut compared = 0;
    main_scenes(300..310, 8, |state, info, rng| {
        let theirs = deck_of(state, info.me.opponent());
        let situation = info.situation().unwrap();
        for seed in 0..3 {
            let seed = [u8::try_from(below(rng, 200)).unwrap() + seed; 32];
            let other = info.determinize(&theirs, &mut GameRng::from_seed(seed));
            let other = other.unwrap().information_set(info.me).unwrap();
            assert_eq!(other.situation().unwrap(), situation);
        }
        compared += 1;
    });
    assert!(compared > 50, "{compared}");
}

#[test]
fn other_scenes_are_refused_with_the_reason() {
    let mut seen = Vec::new();
    random_scenes(0..4, |state, _| {
        let Ok(info) = state.information_set(PlayerId::P0) else {
            return;
        };
        match info.situation() {
            Ok(situation) => assert_eq!(situation.scene, Scene::MainAction),
            Err(SituationError::Scene(scene)) => {
                assert!(!state.stack().is_waiting_for_main_action());
                if !seen.contains(&scene) {
                    seen.push(scene);
                }
            }
            Err(error) => panic!("{error}"),
        }
    });
    for scene in [Scene::Setup, Scene::Resolving, Scene::Finished] {
        assert!(seen.contains(&scene), "{scene:?}");
        let situation = Situation {
            scene,
            ..small_situation()
        };
        let error = situation.information_set(catalog()).unwrap_err();
        assert_eq!(error, SituationError::Scene(scene));
        assert!(!error.to_string().is_empty());
    }
}

const BASIC: CardId = CardId(1);
const EVOLVED: CardId = CardId(2);
const ENERGY: CardId = CardId(20);
const ITEM: CardId = CardId(30);
const ME: PlayerId = PlayerId::P0;
const THEM: PlayerId = PlayerId::P1;

/// 手で書いた、3 番目の番の場面。
fn small_situation() -> Situation {
    let mut deck_list = vec![BASIC; 4];
    deck_list.extend([ENERGY; 56]);
    let mut own = PublicSide::new(PokemonSituation::new(BASIC));
    own.discard = vec![ENERGY; 2];
    Situation {
        me: ME,
        scene: Scene::MainAction,
        turn: TurnSituation {
            number: 3,
            first: ME,
            used: vec![OncePerTurn::AttachEnergy],
            stadium_effect: None,
            declarable_abilities: Vec::new(),
        },
        own: OwnSide {
            deck_list,
            hand: vec![HandCard {
                id: BASIC,
                known_to_opponent: false,
            }],
            deck: DeckSituation {
                count: 50,
                unplaced: Vec::new(),
                places: Vec::new(),
                groups: Vec::new(),
            },
            prizes: PrizeSituation {
                count: 6,
                known: vec![BASIC],
            },
            public: own,
        },
        opponent: OpponentSide {
            hand: HandSituation {
                count: 5,
                known: vec![ITEM],
            },
            deck: DeckSituation {
                count: 48,
                unplaced: Vec::new(),
                places: vec![DeckPlace {
                    from_top: 0,
                    id: ENERGY,
                    opponent: OpponentKnowledge::Place,
                }],
                groups: Vec::new(),
            },
            prizes: PrizeSituation {
                count: 6,
                known: Vec::new(),
            },
            unlocated: vec![EVOLVED],
            public: PublicSide::new(PokemonSituation::new(BASIC)),
        },
        tiebreaks: 0,
        config: GameConfig::default(),
    }
}

/// 相手のデッキとして、見えているカードに合うもの。
fn their_deck() -> Vec<CardId> {
    let mut deck = vec![BASIC, EVOLVED, ITEM];
    deck.extend([ENERGY; 57]);
    deck
}

#[test]
fn a_hand_written_situation_starts_a_search() {
    let info = small_situation().information_set(catalog()).unwrap();
    let decision = info.observe().decision().cloned().unwrap();
    assert_eq!(decision.kind(), DecisionKind::MainAction);
    let rng = &mut GameRng::from_seed([1; 32]);
    let mut state = info.determinize(&their_deck(), rng).unwrap();
    assert_eq!(state.check_invariants(), Ok(()));
    let top = *state.zones(THEM).deck().last().unwrap();
    assert_eq!(state.card(top).unwrap().id(), ENERGY);
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    while advance(&mut state, &mut rng) {}
    let end = state.step();
    assert!(!matches!(end, StepResult::Finished(Outcome::Aborted(_))));
}

/// 前に見えた相手のカードを指すのに、どこにも書いていなければ、見えない領域のどこかにあるとする。
#[test]
fn a_card_seen_in_the_past_is_known_to_be_somewhere() {
    let mut situation = small_situation();
    situation.turn.number = 4;
    situation.opponent.public.played = vec![CardId(35)];
    let info = situation.information_set(catalog()).unwrap();
    let seen = info.situation().unwrap();
    assert_eq!(seen.opponent.unlocated, [EVOLVED, CardId(35)]);
    assert_eq!(seen.opponent.public.played, [CardId(35)]);
}

#[test]
fn contradictions_are_told_apart() {
    type Change = fn(&mut Situation);
    let known = DeckCard {
        id: ENERGY,
        known_to_opponent: false,
    };
    let unknown_card = CardId(999);
    let cases: Vec<(Change, SituationError)> = vec![
        (|s| s.turn.number = 0, SituationError::Turn(0)),
        (
            |s| s.own.public.active.entered_turn = Some(4),
            SituationError::Turn(4),
        ),
        (
            |s| s.opponent.hand.known.push(CardId(999)),
            SituationError::UndefinedCard(unknown_card),
        ),
        (
            |s| s.opponent.public.discard.push(CardId(0)),
            SituationError::UndefinedCard(CardId(0)),
        ),
        (
            |s| s.own.public.discard.push(ITEM),
            SituationError::MissingCard {
                owner: ME,
                id: ITEM,
            },
        ),
        (
            |s| s.opponent.unlocated = vec![ITEM; 60],
            SituationError::MissingCard {
                owner: THEM,
                id: ITEM,
            },
        ),
        (
            |s| s.own.deck.count = 49,
            SituationError::DeckSize {
                placed: 59,
                listed: 60,
            },
        ),
        (
            |s| s.opponent.deck.count = u32::MAX,
            SituationError::TooManyCards,
        ),
        (
            |s| s.opponent.hand.count = 0,
            SituationError::TooManyKnown {
                player: THEM,
                zone: Zone::Hand,
            },
        ),
        (
            |s| s.own.prizes.count = 0,
            SituationError::TooManyKnown {
                player: ME,
                zone: Zone::Prizes,
            },
        ),
        (
            |s| s.opponent.deck.places[0].from_top = 48,
            SituationError::DeckPosition {
                player: THEM,
                from_top: 48,
            },
        ),
        (
            |s| {
                let again = s.opponent.deck.places[0];
                s.opponent.deck.places.push(again);
            },
            SituationError::DeckPosition {
                player: THEM,
                from_top: 0,
            },
        ),
        (
            |s| {
                s.own.deck.groups.push(DeckCardGroup {
                    from_top: vec![1],
                    cards: Vec::new(),
                });
            },
            SituationError::DeckGroups(ME),
        ),
        (
            |s| s.own.public.bench = vec![PokemonSituation::new(BASIC); 6],
            SituationError::BenchOverCapacity(ME),
        ),
        (
            |s| {
                s.opponent.public.used_abilities.push(UsedAbilitySituation {
                    card: BASIC,
                    ability: AbilityIndex(0),
                    pokemon: Some(3),
                });
            },
            SituationError::NoSuchPokemon {
                player: THEM,
                pokemon: 3,
            },
        ),
    ];
    for (change, expected) in cases {
        let mut situation = small_situation();
        change(&mut situation);
        let error = situation.information_set(catalog()).unwrap_err();
        assert_eq!(error, expected);
        assert!(!error.to_string().is_empty());
    }
    let mut situation = small_situation();
    situation.own.deck.count = 0;
    situation.own.deck.unplaced = vec![known];
    let error = situation.information_set(catalog()).unwrap_err();
    let (player, zone) = (ME, Zone::Deck);
    assert_eq!(error, SituationError::TooManyKnown { player, zone });
    // 盤面として成り立たないことは、状態と同じ不変条件で見つける。
    let impossible: [Change; 3] = [
        |s| s.own.public.active.damage_counters = DamageCounters(500),
        |s| s.opponent.public.active.energies.push(BASIC),
        |s| s.opponent.public.active.card = ENERGY,
    ];
    for change in impossible {
        let mut situation = small_situation();
        change(&mut situation);
        let error = situation.information_set(catalog()).unwrap_err();
        assert!(matches!(error, SituationError::Contradiction(_)), "{error}");
    }
}

/// 見える情報を無作為に書き換えても panic せず、組み立てられたものからは対戦を続けられる。
#[test]
fn contradictory_input_does_not_panic() {
    let catalog: std::sync::Arc<dyn CardCatalog> = catalog();
    let (mut built, mut refused, mut played) = (0, 0, 0);
    main_scenes(400..408, 10, |state, info, rng| {
        let written = serde_json::to_value(info.situation().unwrap()).unwrap();
        let theirs = deck_of(state, info.me.opponent());
        for _ in 0..30 {
            let mut changed = written.clone();
            for _ in 0..=below(rng, 3) {
                mutate(&mut changed, rng);
            }
            let Ok(situation) = serde_json::from_value::<Situation>(changed) else {
                continue;
            };
            let Ok(info) = situation.information_set(catalog.clone()) else {
                refused += 1;
                continue;
            };
            built += 1;
            let _ = info.situation().unwrap();
            let sampler = &mut GameRng::from_seed([5; 32]);
            if let Ok(mut state) = info.determinize(&theirs, sampler) {
                played += 1;
                for _ in 0..40 {
                    if !advance(&mut state, rng) {
                        break;
                    }
                }
            }
        }
    });
    assert!(
        built > 100 && refused > 100 && played > 50,
        "{built} {refused} {played}"
    );
}
