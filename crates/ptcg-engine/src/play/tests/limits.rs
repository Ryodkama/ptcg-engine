//! 使えるサポートの枚数、にげるエネルギー、つける前のコイン、手札からベンチに出す特性、手札との入れ替え、サイドと
//! 山札の入れ替えのテスト（#293）。

use super::*;
use crate::effect::Purpose;
use crate::event::Event;
use crate::ids::PlayerId;
use crate::rng::CoinFace::{Heads, Tails};
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};

const PLAIN: CardId = CardId(1);
/// 手札がほかに無いときだけ、ベンチに出て、山札を 2 枚引く。
const LONELY: CardId = CardId(2);
/// 相手が手札からエネルギーをつけるとき、コインを投げさせる。
const SLIMY: CardId = CardId(3);
/// 手札の [`PLAIN`] と入れ替わる。
const SWAPPER: CardId = CardId(4);
/// 相手のウラのサイドを、相手の山札の上と入れ替える。
const PRIZE_SWAPPER: CardId = CardId(5);
const FIRE: CardId = CardId(11);
const TWIN: CardId = CardId(12);
/// 山札を 1 枚引くサポート。
const DRAWER: CardId = CardId(21);
/// この番に使えるサポートを 3 枚にするサポート。
const TACTICS: CardId = CardId(22);
/// にげるための基本エネルギーを手札にもどすスタジアム。
const PARK: CardId = CardId(23);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Fire, 100).attack(&[], 10);
    let empty = Expr::CardsIn {
        player: PlayerSpec::You,
        zone: CardZone::Hand,
    };
    let empty = Cond::Compare(empty, Cmp::Eq, Expr::Const(0));
    let come = UseEffect::new(draw(2)).cost(UseCost::BenchThis).when(empty);
    let slimy = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::EnergyFromHandNeedsHeads,
    );
    let hand = CardSource::Zone {
        player: PlayerSpec::You,
        zone: CardZone::Hand,
    };
    let swap = Effect::seq([
        choose(hand, CardFilter::SameName(PLAIN)),
        Effect::ReplaceCard {
            card: V0,
            pokemon: Target::This,
        },
    ]);
    let prize = Effect::seq([
        Effect::ChooseFaceDownPrize {
            player: PlayerSpec::Opponent,
            store: V0,
        },
        Effect::SwapPrizeWithDeckTop { prize: V0 },
    ]);
    let once = |effect| {
        basic().activated_ability("一度", AbilityLimit::OncePerTurn, UseEffect::new(effect))
    };
    let more = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::You,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::SupporterLimit(3),
        duration: Duration::ThisTurn,
        per: None,
    };
    let park = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Active)),
        ContinuousEffect::BasicRetreatEnergyToHand,
    );
    TestCatalog::new()
        .add_pokemon(PLAIN, basic().retreat(1))
        .add_pokemon(LONELY, basic().activated_in_hand("ひとり", come))
        .add_pokemon(SLIMY, basic().ability([slimy]))
        .add_pokemon(SWAPPER, once(swap))
        .add_pokemon(PRIZE_SWAPPER, once(prize))
        .add_energy(FIRE, EnergyType::Fire)
        .add_special_energy(TWIN, Provides::Type(EnergyType::Colorless), 2)
        .add_supporter(DRAWER, UseEffect::new(draw(1)))
        .add_supporter(TACTICS, UseEffect::new(more))
        .add_stadium(PARK, [park])
        .build()
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards())
        .turn(3)
        .you(you.prizes([FIRE; 3]))
        .opponent(opponent.prizes([PLAIN; 3]).deck([FIRE, FIRE, DRAWER]))
}

fn plain() -> Side {
    Side::new().active(PLAIN)
}

/// 使った 1 枚もふくめて 3 枚まで。次の自分の番は 1 枚にもどる。
#[test]
fn three_supporters_are_used_in_one_turn() {
    let you = plain().hand([TACTICS, DRAWER, DRAWER, DRAWER, DRAWER]);
    let mut game = scenario(you.deck([FIRE; 9]), plain()).build();
    for card in [TACTICS, DRAWER, DRAWER] {
        assert!(play_offered(&mut game, card));
        game.play(card);
    }
    assert!(!play_offered(&mut game, DRAWER));
    game.end_turn();
    game.end_turn();
    assert!(play_offered(&mut game, DRAWER));
    game.play(DRAWER);
    assert!(!play_offered(&mut game, DRAWER));
}

/// 特殊エネルギーはトラッシュする。
#[test]
fn basic_energies_for_retreating_go_back_to_the_hand() {
    for (energy, to) in [(FIRE, Zone::Hand), (TWIN, Zone::Discard)] {
        let active = pokemon(PLAIN).energies([energy]);
        let you = Side::new().active(active).bench(SLIMY).stadium(PARK);
        let mut game = scenario(you, plain()).build();
        game.apply(Choice::Retreat);
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.ids(YOU, to), [energy]);
        assert_eq!(game.id_of(game.active(YOU).card()), SLIMY);
    }
}

/// 選ぶエネルギーごとに、行き先を伝える。
#[test]
fn energies_for_retreating_are_told_apart() {
    let active = pokemon(PLAIN).energies([FIRE, TWIN]);
    let you = Side::new().active(active).bench(SLIMY).stadium(PARK);
    let mut game = scenario(you, plain()).build();
    game.apply(Choice::Retreat);
    let choices = game.decision().choices().to_vec();
    let seen = game.state().observe(YOU).purpose().cloned().unwrap();
    assert_eq!(seen.by_choice().len(), choices.len());
    for (&choice, &purpose) in choices.iter().zip(seen.by_choice()) {
        let Choice::Card(energy) = choice else {
            panic!("{choice:?}")
        };
        let to_hand = game.id_of(energy) == FIRE;
        let expected = if to_hand {
            Purpose::ToHand
        } else {
            Purpose::Discard
        };
        assert_eq!(purpose, expected);
    }
    assert_eq!(seen.uses().len(), 2);
}

/// ウラなら、つけたことにならず、もう一度つけられる。
#[test]
fn a_coin_decides_whether_an_energy_is_attached() {
    let you = plain().hand([FIRE, FIRE]);
    let opponent = Side::new().active(SLIMY);
    let mut game = scenario(you, opponent).coins([Tails, Heads]).build();
    for attached in [0, 1] {
        let (energy, to) = (game.in_hand(YOU, FIRE), game.active(YOU).card());
        game.apply(Choice::Attach { energy, to });
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies().len(), attached);
    }
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);
    assert_eq!(game.coins_left(), 0);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn the_last_card_in_hand_comes_to_the_bench() {
    for (hand, bench, usable) in [
        (vec![LONELY], 0, true),
        (vec![LONELY, FIRE], 0, false),
        (vec![LONELY], 5, false),
    ] {
        let you = (0..bench).fold(plain(), |side, _| side.bench(PLAIN));
        let you = you.hand(hand).deck([FIRE; 3]);
        let mut game = scenario(you, plain()).build();
        let card = game.in_hand(YOU, LONELY);
        let choice = Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(0),
        };
        assert_eq!(game.offers(choice), usable);
        if usable {
            game.apply(choice);
            assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
            assert_eq!(game.bench(YOU, 0).card(), card);
            assert_eq!(game.ids(YOU, Zone::Hand), [FIRE, FIRE]);
            assert_eq!(game.state().check_invariants(), Ok(()));
        }
    }
}

fn use_ability(game: &mut Game) {
    let choice = Choice::UseAbility {
        pokemon: game.active(YOU).card(),
        ability: AbilityIndex(0),
    };
    assert!(game.offers(choice));
    game.apply(choice);
}

/// 探索用に作り直しても、見えないものが漏れない。
fn assert_hides(game: &Game) {
    let mut rng = GameRng::from_seed([7; 32]);
    for viewer in PlayerId::ALL {
        let cards = game.state().cards().iter();
        let theirs = cards.filter(|card| card.owner() != viewer);
        let deck: Vec<_> = theirs.map(|card| card.id()).collect();
        let checked = check_information_set(game.state(), viewer, &deck, &mut rng);
        assert_eq!(checked, Checked::Ok);
    }
}

/// もとのカードが手札にもどり、ダメカンとエネルギーは残る。
#[test]
fn a_pokemon_is_replaced_from_the_hand() {
    let active = pokemon(SWAPPER).counters(3).energies([FIRE]);
    let you = Side::new().active(active).hand([PLAIN]);
    let mut game = scenario(you, plain()).build();
    use_ability(&mut game);
    let card = game.decision().choices()[0];
    game.apply(card);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let active = game.active(YOU);
    assert_eq!(game.id_of(active.card()), PLAIN);
    assert_eq!(
        (active.damage_counters().0, active.energies().len()),
        (3, 1)
    );
    assert_eq!(game.ids(YOU, Zone::Hand), [SWAPPER]);
    assert_eq!(game.state().check_invariants(), Ok(()));
    let seen = game.state().observe(OPPONENT);
    assert_eq!(seen.player(YOU).hand().known().len(), 1);
    assert_hides(&game);
}

/// どちらのカードも、だれにも見えないまま入れ替わる。
#[test]
fn a_prize_is_swapped_with_the_top_card_unseen() {
    let you = Side::new().active(PRIZE_SWAPPER);
    let mut game = scenario(you, plain()).build();
    use_ability(&mut game);
    game.state_mut().take_events();
    let slot = game.decision().choices()[0];
    game.apply(slot);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(OPPONENT, Zone::Prizes), [FIRE, PLAIN, PLAIN]);
    let deck = game.state().zones(OPPONENT).deck();
    assert_eq!(game.id_of(*deck.last().unwrap()), PLAIN);
    let taken = game.state_mut().take_events();
    for viewer in PlayerId::ALL {
        let seen = game.state().observe(viewer);
        assert!(seen.player(OPPONENT).prizes().known().is_empty());
        assert!(seen.player(OPPONENT).deck().known().is_empty());
        let shown = |event: &Event| matches!(event, Event::CardRevealed { .. });
        assert!(!taken.view(viewer).iter().any(shown));
    }
    assert_eq!(game.state().check_invariants(), Ok(()));
    assert_hides(&game);
}
