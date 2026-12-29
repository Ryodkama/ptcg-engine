//! 自分のサイドを見る、切る、使用中のカードと入れ替える効果のテスト。根拠は公式 Q&A の「ヒスイのヘビーボール」。

use super::*;
use crate::catalog::{ContinuousEffect, Passive, Recipients, UseEffect, Whose};
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::{Checked, OPPONENT, check_information_set};

/// サイドを見て、たねポケモンを 1 枚まで選び、このカードと入れ替えて手札に加え、サイドを切るグッズ。
const BALL: CardId = CardId(60);

const V2: Var = Var(2);

fn look() -> Effect {
    Effect::LookAtPrizes {
        player: PlayerSpec::You,
        store: V0,
    }
}

fn shuffle() -> Effect {
    Effect::ShufflePrizes {
        player: PlayerSpec::You,
    }
}

fn ball() -> Effect {
    let swap = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Playing,
            filter: CardFilter::Any,
            store: V2,
        },
        Effect::Reveal { cards: V1 },
        Effect::SwapPrize {
            prize: V1,
            card: V2,
        },
    ]);
    let found = Cond::Compare(Expr::Count(V1), Cmp::Ge, Expr::Const(1));
    Effect::seq([
        look(),
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Chosen(V0),
            filter: CardFilter::BasicPokemon,
            selection: Selection::UpTo(Expr::Const(1)),
            store: V1,
        },
        Effect::when(found, swap),
        shuffle(),
    ])
}

fn game() -> Game {
    let cards = catalog().add_item(BALL, UseEffect::new(ball())).build();
    let you = Side::new().active(MON).hand([BALL]).deck([MON; 3]);
    let you = you.prizes([FILLER, OTHER, FIRE_ENERGY]);
    let opponent = Side::new().active(MON).prizes([OTHER]).deck([MON]);
    Scenario::new(cards).you(you).opponent(opponent).build()
}

fn known(game: &Game, viewer: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let prizes = seen.player(YOU).prizes().known().iter();
    let mut ids: Vec<CardId> = prizes.map(|card| card.id()).collect();
    ids.sort_unstable();
    ids
}

/// 位置まで知っているサイドの枚数。
fn placed(game: &Game, viewer: PlayerId) -> usize {
    let seen = game.state().observe(viewer);
    seen.player(YOU).prizes().positions().len()
}

pub(super) fn assert_hides(game: &mut Game, viewer: PlayerId) {
    let (state, catalog) = (game.state(), game.catalog());
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, catalog).unwrap(), state);
    let cards = game.state().cards().iter();
    let theirs = cards.filter(|card| card.owner() != viewer);
    let deck: Vec<CardId> = theirs.map(|card| card.id()).collect();
    let mut rng = GameRng::from_seed([3; 32]);
    let checked = check_information_set(game.state(), viewer, &deck, &mut rng);
    assert_eq!(checked, Checked::Ok);
}

/// 見たプレイヤーだけが、中身と位置を知る。切ると、位置は分からなくなる。
#[test]
fn looking_at_the_prizes_tells_only_the_player() {
    let mut seen = game();
    seen.resolve(look());
    assert_resolved(&mut seen);
    assert_eq!(known(&seen, YOU), [OTHER, FILLER, FIRE_ENERGY]);
    assert_eq!(placed(&seen, YOU), 3);
    assert!(known(&seen, OPPONENT).is_empty());
    for viewer in [YOU, OPPONENT] {
        assert_hides(&mut seen, viewer);
    }
    seen.resolve(shuffle());
    assert_resolved(&mut seen);
    assert_eq!(known(&seen, YOU), [OTHER, FILLER, FIRE_ENERGY]);
    assert_eq!(placed(&seen, YOU), 0);
    for viewer in [YOU, OPPONENT] {
        assert_hides(&mut seen, viewer);
    }
}

/// 使ったカードがサイドになり、選んだカードが手札に入る。相手は、どちらのカードも知っている。
#[test]
fn the_card_being_played_is_swapped_with_a_prize() {
    let mut game = game();
    game.play(BALL);
    let choices = game.decision();
    let chosen = game.state().zones(YOU).prizes()[1];
    assert_eq!(choices.choices(), [Choice::Card(chosen), Choice::Done]);
    game.state_mut().take_events();
    game.apply(Choice::Card(chosen));
    assert_resolved(&mut game);
    let events = game.state_mut().take_events();
    let shuffled = Event::PrizesShuffled { player: YOU };
    assert!(events.events().any(|event| event == shuffled));
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
    let mut prizes = game.ids(YOU, Zone::Prizes);
    prizes.sort_unstable();
    assert_eq!(prizes, [FILLER, FIRE_ENERGY, BALL]);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
    assert_eq!(known(&game, YOU), [FILLER, FIRE_ENERGY, BALL]);
    assert_eq!(known(&game, OPPONENT), [BALL]);
    assert_eq!(placed(&game, OPPONENT), 0);
    for viewer in [YOU, OPPONENT] {
        assert_hides(&mut game, viewer);
    }
}

/// 選ばなければ、このカードはトラッシュし、サイドは切る。
#[test]
fn a_declined_swap_discards_the_card() {
    let mut game = game();
    game.play(BALL);
    game.done();
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [BALL]);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
    assert_eq!(placed(&game, YOU), 0);
}

/// 相手のサポートの効果を受けないプレイヤーは、続けておたがいがとる効果でも、サイドをとらない。
#[test]
fn a_shielded_player_does_not_take_a_prize_after_the_user() {
    const SHIELD: CardId = CardId(41);
    const SPLIT: CardId = CardId(42);
    let take = |player| Effect::TakePrizes { player, count: 1 };
    let shield = Passive::new(
        Recipients::Players(Whose::Own),
        ContinuousEffect::NoSupporterEffectsOnPlayer,
    );
    let both = Effect::seq([take(PlayerSpec::You), take(PlayerSpec::Opponent)]);
    let cards = catalog()
        .add_pokemon(
            SHIELD,
            TestPokemon::basic(EnergyType::Water, 60).ability([shield]),
        )
        .add_supporter(SPLIT, UseEffect::new(both))
        .build();
    for (active, left) in [(MON, 1), (SHIELD, 2)] {
        let you = Side::new().active(MON).hand([SPLIT]).prizes([FILLER; 2]);
        let opponent = Side::new().active(active).prizes([FILLER; 2]);
        let scenario = Scenario::new(cards.clone()).you(you).opponent(opponent);
        let mut game = scenario.build();
        game.play(SPLIT);
        while let (_, DecisionKind::TakePrize { .. }) = game.waiting() {
            game.take_prize(0);
        }
        assert_resolved(&mut game);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), 1);
        assert_eq!(game.ids(OPPONENT, Zone::Prizes).len(), left);
    }
}
