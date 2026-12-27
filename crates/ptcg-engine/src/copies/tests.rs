use std::sync::Arc;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use super::*;
use crate::catalog::{CardCatalog, EnergyType, UseCost, UseEffect};
use crate::decision::{DecisionKind, Outcome, StepResult};
use crate::effect::{
    CardFilter, CardSource, Destination, Effect, Expr, PlayerSpec, Selection, Target, Var,
};
use crate::ids::CardId;
use crate::testing::{
    Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon, random_battle,
};
use crate::zones::Zone;

const BASIC: CardId = CardId(1);
const FIRE: CardId = CardId(2);
const WATER: CardId = CardId(3);
/// 山札の上から 4 枚を見て、炎エネルギーを 2 枚まで手札に加える。
const LOOK: CardId = CardId(4);
/// 手札を 2 枚トラッシュして使う。山札からエネルギーを 1 枚手札に加える。
const SEARCH: CardId = CardId(5);
/// バトルポケモンのエネルギーを 1 枚トラッシュする。
const REMOVE: CardId = CardId(6);

fn number(n: u16) -> Expr {
    Expr::Const(n)
}

fn catalog() -> Arc<dyn CardCatalog> {
    let choose = |from, filter, count| Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from,
        filter,
        selection: Selection::UpTo(number(count)),
        store: Var(1),
    };
    let to = |to| Effect::MoveCards { cards: Var(1), to };
    let look = Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: number(4),
            store: Var(0),
        },
        choose(
            CardSource::Looked(Var(0)),
            CardFilter::BasicEnergyOf(EnergyType::Fire),
            2,
        ),
        to(Destination::Hand),
    ]);
    let search = Effect::search_deck(
        CardFilter::BasicEnergy,
        Selection::UpTo(number(1)),
        Destination::Hand,
        Var(1),
    );
    let remove = Effect::seq([
        choose(
            CardSource::Attached(Target::Active(PlayerSpec::You)),
            CardFilter::Any,
            1,
        ),
        to(Destination::Discard),
    ]);
    TestCatalog::new()
        .add_pokemon(
            BASIC,
            TestPokemon::basic(EnergyType::Fire, 100)
                .retreat(1)
                .attack(&[EnergyType::Fire], 10),
        )
        .add_energy(FIRE, EnergyType::Fire)
        .add_energy(WATER, EnergyType::Water)
        .add_item(LOOK, UseEffect::new(look))
        .add_item(
            SEARCH,
            UseEffect::new(search).cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            }),
        )
        .add_item(REMOVE, UseEffect::new(remove))
        .build()
}

fn game(you: Side) -> Game {
    let mut game = Scenario::new(catalog())
        .you(you)
        .opponent(Side::new().active(BASIC))
        .build();
    game.decision();
    game
}

/// `player` の `zone` にある `id` のカード。番号の順。
fn cards(game: &Game, player: PlayerId, zone: Zone, id: CardId) -> Vec<CardIdx> {
    let zones = game.state().zones(player);
    let mut cards: Vec<CardIdx> = zones
        .cards(zone)
        .filter(|&card| game.id_of(card) == id)
        .collect();
    cards.sort_unstable();
    cards
}

/// `choice` にまとめた答え。
fn copies(game: &Game, choice: Choice) -> Vec<Choice> {
    let all = game.state().choice_copies(YOU);
    let found = all.iter().find(|copies| copies.choice() == choice);
    found.unwrap().copies().to_vec()
}

#[test]
fn the_named_copy_is_the_one_that_moves() {
    let you = Side::new().active(BASIC).hand([FIRE, WATER, FIRE, FIRE]);
    let mut game = game(you);
    let to = game.active(YOU).card();
    let fires = cards(&game, YOU, Zone::Hand, FIRE);
    let each: Vec<Choice> = fires
        .iter()
        .map(|&energy| Choice::Attach { energy, to })
        .collect();
    // 選択肢は 1 つのまま、まとめた 3 枚が分かる。
    let offered: Vec<Choice> = game.decision().choices().to_vec();
    let offered: Vec<&Choice> = offered.iter().filter(|c| each.contains(c)).collect();
    assert_eq!(offered.len(), 1);
    assert_eq!(copies(&game, *offered[0]), each);
    for &choice in &each {
        let mut state = game.state().clone();
        state.apply_copy(choice).unwrap();
        let Choice::Attach { energy, .. } = choice else {
            unreachable!()
        };
        assert_eq!(state.zones(YOU).active().unwrap().energies(), [energy]);
        assert!(!state.zones(YOU).hand().contains(&energy));
        assert_eq!(state.zones(YOU).hand().len(), 3);
    }

    // まとめた選択肢だけを受け付ける `apply` は変わらない。
    let other = each.iter().copied().find(|c| c != offered[0]).unwrap();
    let before = game.state().clone();
    let refused = Err(ChoiceError::NotOffered(other));
    assert_eq!(game.state_mut().apply(other), refused);
    // 同じ種類の答えでも、違うカードと、場のポケモンの取り違えは受け付けない。
    let water = cards(&game, YOU, Zone::Hand, WATER)[0];
    let foe = game.active(OPPONENT).card();
    for wrong in [
        Choice::PlayBasic { card: water },
        Choice::Attach {
            energy: fires[0],
            to: foe,
        },
        Choice::Attach { energy: to, to },
    ] {
        let refused = Err(ChoiceError::NotOffered(wrong));
        assert_eq!(game.state_mut().apply_copy(wrong), refused);
    }
    assert_eq!(*game.state(), before);
}

#[test]
fn only_the_cards_being_looked_at_are_listed() {
    // 山札の末尾が上。見る 4 枚の外にも、同じ炎エネルギーがある。
    let deck = [FIRE, FIRE, WATER, FIRE, WATER, FIRE, FIRE];
    let mut game = game(Side::new().active(BASIC).hand([LOOK]).deck(deck));
    let top: Vec<CardIdx> = game.state().zones(YOU).deck()[3..].to_vec();
    game.play(LOOK);
    game.decision();
    let mut expected: Vec<CardIdx> = top
        .into_iter()
        .filter(|&card| game.id_of(card) == FIRE)
        .collect();
    expected.sort_unstable();
    let listed = |game: &Game| -> Vec<Choice> {
        let all = game.state().choice_copies(YOU);
        all.iter().flat_map(|c| c.copies().to_vec()).collect()
    };
    let mut answers: Vec<Choice> = expected.iter().copied().map(Choice::Card).collect();
    answers.push(Choice::Done);
    assert_eq!(listed(&game), answers);
    assert!(game.state().choice_copies(OPPONENT).is_empty());

    // 選んだ 1 枚だけが消え、続けて選べる。
    let last = *expected.last().unwrap();
    game.state_mut().apply_copy(Choice::Card(last)).unwrap();
    game.decision();
    answers.retain(|&choice| choice != Choice::Card(last));
    assert_eq!(listed(&game), answers);
    game.state_mut().apply_copy(answers[0]).unwrap();
    game.decision();
    let mut taken = vec![last, expected[0]];
    taken.sort_unstable();
    assert_eq!(cards(&game, YOU, Zone::Hand, FIRE), taken);
}

/// 山札の並びだけが違うとき、一覧は同じになる。
#[test]
fn the_list_does_not_tell_the_order_of_the_deck() {
    let you = || Side::new().active(BASIC).hand([SEARCH, WATER, WATER]);
    let mut lists = Vec::new();
    for reverse in [false, true] {
        let mut game = game(you().deck([FIRE, WATER, FIRE, WATER, FIRE]));
        if reverse {
            game.state_mut().zones_mut(YOU).deck_mut().reverse();
        }
        game.play(SEARCH);
        for _ in 0..2 {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        game.decision();
        lists.push(game.state().choice_copies(YOU));
    }
    assert_eq!(lists[0], lists[1]);
    assert_eq!(lists[0].iter().map(|c| c.copies().len()).max(), Some(3));
}

#[test]
fn costs_take_the_named_copies_and_attached_cards_stay_apart() {
    let you = Side::new()
        .active(pokemon(BASIC).energies([FIRE, FIRE]))
        .hand([SEARCH, WATER, WATER, WATER, REMOVE])
        .deck([FIRE]);
    let mut game = game(you);
    let waters = cards(&game, YOU, Zone::Hand, WATER);
    let mut other = game.clone();
    game.play(SEARCH);
    for card in [waters[2], waters[1]] {
        assert!(matches!(
            game.decision().kind(),
            DecisionKind::UseCost { .. }
        ));
        game.state_mut().apply_copy(Choice::Card(card)).unwrap();
    }
    game.decision();
    assert_eq!(cards(&game, YOU, Zone::Hand, WATER), [waters[0]]);

    // ついているカードは、もともと 1 枚ずつの選択肢なので、重ねて出さない。
    let attached = other.active(YOU).energies().to_vec();
    other.play(REMOVE);
    other.decision();
    let all = other.state().choice_copies(YOU);
    assert!(all.iter().all(|c| c.copies() == [c.choice()]));
    for card in attached {
        assert!(all.iter().any(|c| c.choice() == Choice::Card(card)));
    }
}

#[test]
fn drawing_and_shuffling_reveal_but_paying_does_not() {
    let you = Side::new()
        .active(BASIC)
        .hand([SEARCH, WATER, WATER, LOOK])
        .deck([FIRE, FIRE]);
    let mut game = game(you);
    let start = game.state().clone();
    assert!(!game.state().reveals_since(&start, YOU));
    game.play(SEARCH);
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    assert!(!game.state().reveals_since(&start, YOU));
    // 相手には、トラッシュしたカードが新しく見える。
    assert!(game.state().reveals_since(&start, OPPONENT));
    // 払い終えると、山札が見える。
    let choice = game.decision().choices()[0];
    game.apply(choice);
    game.decision();
    assert!(game.state().reveals_since(&start, YOU));
}

/// 無作為な対戦のどの判断でも、一覧は選ぶ人が知っているカードだけで、どの 1 枚でも進められる。
#[test]
fn every_listed_copy_works_in_random_games() {
    let catalog = random_battle::catalog();
    let mut merged = 0;
    for seed in 0..30 {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let decks = [random_battle::deck(&mut rng), random_battle::deck(&mut rng)];
        let mut state = GameState::new(Arc::clone(&catalog), decks, [seed as u8; 32]).unwrap();
        for _ in 0..400 {
            let decision = match state.step() {
                StepResult::Decision(decision) => decision,
                StepResult::Finished(outcome) => {
                    assert!(!matches!(outcome, Outcome::Aborted(_)), "{outcome:?}");
                    break;
                }
                StepResult::Chance(_) => unreachable!(),
            };
            let me = decision.player();
            assert!(state.choice_copies(me.opponent()).is_empty());
            let all = state.choice_copies(me);
            let choices: Vec<Choice> = all.iter().map(ChoiceCopies::choice).collect();
            assert_eq!(choices, decision.choices());
            let mut seen = Vec::new();
            for copies in &all {
                assert!(copies.copies().contains(&copies.choice()));
                for &copy in copies.copies() {
                    assert!(!seen.contains(&copy), "{copy:?} が 2 回ある");
                    seen.push(copy);
                    if copies.copies().len() > 1 {
                        merged += 1;
                        let card = mergeable_card(copy).unwrap();
                        assert!(state.is_known(card, me));
                        let mut tried = state.clone();
                        tried.apply_copy(copy).unwrap();
                        let next = tried.step();
                        assert!(!matches!(next, StepResult::Finished(Outcome::Aborted(_))));
                    }
                }
            }
            let pick = usize::try_from(rng.next_u32()).unwrap() % seen.len();
            state.apply_copy(seen[pick]).unwrap();
        }
    }
    assert!(merged > 1000, "{merged}");
}
