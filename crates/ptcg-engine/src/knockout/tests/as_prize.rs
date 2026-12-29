//! とったサイドの、手札に加える前に使える特性のテスト（上級ガイド G51、公式 Q&A のラッキー「ラッキーボーナス」）。

use std::sync::Arc;

use crate::catalog::{
    CardCatalog, ContinuousEffect, EnergyType, FieldFilter, Passive, Position, Recipients,
    UseEffect, Whose,
};
use crate::decision::{Choice, DecisionKind, Outcome};
use crate::determinize::DeterminizeError;
use crate::effect::{
    CardFilter, CardSource, Cmp, Cond, Destination, Effect, Expr, Flips, PlayerSpec, Target, Var,
};
use crate::ids::{AbilityIndex, CardId, CardIdx, PlayerId};
use crate::rng::CoinFace::{self, Heads, Tails};
use crate::rng::GameRng;
use crate::state::GameState;
use crate::testing::{
    Checked, Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, check_information_set,
};
use crate::zones::Zone;

/// HP 200。ワザは 100 ダメージ。
const ATTACKER: CardId = CardId(1);
/// HP 100 で、とられるサイドは 1 枚。2 つ目のワザで自分をきぜつさせる。
const PLAIN: CardId = CardId(2);
/// HP 100 で、とられるサイドは 2 枚。
const EX: CardId = CardId(3);
/// サイドをとったとき、ベンチに出し、コインがオモテなら、さらに 1 枚とる。
const LUCKY: CardId = CardId(4);
/// 場にいるかぎり、おたがいの場の特性をなくす。
const SILENCER: CardId = CardId(5);
/// 相手がとるサイドを、ロストゾーンに置かせる。
const BLOCKER: CardId = CardId(7);
/// サイドを 1 枚とるグッズ。
const TAKE_ITEM: CardId = CardId(6);

const V0: Var = Var(0);
const V1: Var = Var(1);

fn take_one() -> Effect {
    Effect::TakePrizes {
        player: PlayerSpec::You,
        count: 1,
    }
}

fn lucky_bonus() -> UseEffect {
    let bench = Effect::seq([
        Effect::CollectCards {
            from: CardSource::ThisCard,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Bench,
        },
    ]);
    let more = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V1,
        },
        Effect::when(Cond::heads(V1), take_one()),
    ]);
    let room = Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, Expr::Const(1));
    UseEffect::new(bench.and_then(more)).when(room)
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).attack(&[], 100);
    let silence = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        ContinuousEffect::NegateAbilities,
    );
    let block = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::PrizesToLostZone,
    );
    let faint = Effect::KnockOut {
        target: Target::This,
    };
    TestCatalog::new()
        .add_pokemon(ATTACKER, basic(200))
        .add_pokemon(PLAIN, basic(100).attack_without_damage(&[]).effect(faint))
        .add_pokemon(EX, basic(100).prizes(2))
        .add_pokemon(
            LUCKY,
            basic(60).activated_as_prize("ラッキー", lucky_bonus()),
        )
        .add_pokemon(SILENCER, basic(100).ability([silence]))
        .add_pokemon(BLOCKER, basic(100).ability([block]))
        .add_item(TAKE_ITEM, UseEffect::new(take_one()))
        .build()
}

fn game(you: Side, opponent: Side, coins: &[CoinFace]) -> Game {
    Scenario::new(cards())
        .turn(3)
        .you(you.deck([PLAIN; 4]))
        .opponent(opponent.prizes([PLAIN; 3]).deck([PLAIN; 4]))
        .coins(coins.iter().copied())
        .build()
}

/// [`ATTACKER`] で、`knocked_out` をきぜつさせた場面。サイドは [`LUCKY`] と [`PLAIN`] 3 枚。
fn after_knock_out(knocked_out: CardId, coins: &[CoinFace]) -> Game {
    let you = Side::new().active(ATTACKER);
    let you = you.prizes([LUCKY, PLAIN, PLAIN, PLAIN]);
    let opponent = Side::new().active(knocked_out).bench(PLAIN);
    let mut game = game(you, opponent, coins);
    game.use_attack(0);
    game
}

fn next(game: &mut Game) -> (PlayerId, DecisionKind) {
    let waiting = game.waiting();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    let restored = GameState::restore(saved.clone(), game.catalog()).unwrap();
    // 与えたコインの結果は保存しない。
    assert_eq!(serde_json::to_value(&restored).unwrap(), saved);
    waiting
}

fn lucky_prize(game: &Game) -> CardIdx {
    game.state().zones(YOU).prizes()[0]
}

fn bonus(card: CardIdx) -> Choice {
    Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    }
}

fn taking(count: u8) -> (PlayerId, DecisionKind) {
    (YOU, DecisionKind::TakePrize { count })
}

const DECLARED: (PlayerId, DecisionKind) = (YOU, DecisionKind::DeclaredAbility);

fn bench(game: &Game) -> Vec<CardId> {
    let bench = game.state().zones(YOU).bench().iter();
    bench.map(|pokemon| game.id_of(pokemon.card())).collect()
}

/// ベンチに出し、オモテなら、さらに 1 枚とる。2 枚のうちの 1 枚目なら、残りの 1 枚と合わせて 2 枚とる。
#[test]
fn the_prize_enters_the_bench_and_may_take_another() {
    for (knocked_out, coin, more) in [
        (PLAIN, Heads, 1),
        (PLAIN, Tails, 0),
        (EX, Heads, 2),
        (EX, Tails, 1),
    ] {
        let mut game = after_knock_out(knocked_out, &[coin]);
        let card = lucky_prize(&game);
        game.decision();
        game.take_prize(0);
        assert_eq!(next(&mut game), DECLARED);
        assert!(game.offers(bonus(card)));
        game.apply(bonus(card));
        for left in 0..more {
            let (player, kind) = next(&mut game);
            assert_eq!(player, YOU, "残り {left}");
            assert!(matches!(kind, DecisionKind::TakePrize { .. }));
            game.take_prize(0);
        }
        assert_eq!(next(&mut game).0, OPPONENT);
        assert_eq!(bench(&game), [LUCKY]);
        assert_eq!(game.ids(YOU, Zone::Prizes).len(), 3 - more);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), more);
    }
}

/// 使わなければ、手札に加えて、残りのサイドをとる。
#[test]
fn a_declined_prize_goes_to_the_hand() {
    let mut game = after_knock_out(EX, &[]);
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    assert_eq!(next(&mut game), DECLARED);
    game.done();
    let (player, kind) = next(&mut game);
    assert_eq!(player, YOU);
    assert!(matches!(kind, DecisionKind::TakePrize { .. }));
    assert_eq!(game.ids(YOU, Zone::Hand), [LUCKY]);
    game.take_prize(0);
    assert_eq!(next(&mut game).0, OPPONENT);
    assert!(bench(&game).is_empty());
    assert_eq!(game.ids(YOU, Zone::Prizes).len(), 2);
}

/// 相手の効果でロストゾーンに置くサイドでは、使えない（公式 Q&A のガメノデス「ロストブロック」とトレジャー
/// エネルギー）。
#[test]
fn a_prize_sent_to_the_lost_zone_cannot_be_used() {
    let you = Side::new().active(ATTACKER).prizes([LUCKY, PLAIN]);
    let mut game = game(you, Side::new().active(PLAIN).bench(BLOCKER), &[]);
    game.use_attack(0);
    assert_eq!(next(&mut game), taking(1));
    game.take_prize(0);
    assert_eq!(next(&mut game).0, OPPONENT);
    assert_eq!(game.ids(YOU, Zone::LostZone), [LUCKY]);
    assert!(bench(&game).is_empty());
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 相手には、使うまで、どのカードをとったかが見えない。
#[test]
fn the_opponent_does_not_see_the_prize_being_decided() {
    let mut game = after_knock_out(PLAIN, &[Tails]);
    let card = lucky_prize(&game);
    game.decision();
    game.take_prize(0);
    game.decision();
    let known = |viewer| {
        let seen = game.state().observe(viewer);
        let prizes = seen.player(YOU).prizes().known().iter();
        prizes.map(|card| card.id()).collect::<Vec<_>>()
    };
    assert_eq!(known(YOU), [LUCKY]);
    assert!(known(OPPONENT).is_empty());
    let deck = |viewer: PlayerId| {
        let cards = game.state().cards().iter();
        let theirs = cards.filter(|card| card.owner() != viewer);
        theirs.map(|card| card.id()).collect::<Vec<_>>()
    };
    let mut rng = GameRng::from_seed([5; 32]);
    let checked = check_information_set(game.state(), YOU, &deck(YOU), &mut rng);
    assert_eq!(checked, Checked::Ok);
    let checked = check_information_set(game.state(), OPPONENT, &deck(OPPONENT), &mut rng);
    let hidden = Checked::Unsupported(DeterminizeError::HiddenChoice);
    assert_eq!(checked, hidden);
    game.apply(bonus(card));
    game.decision();
    assert_eq!(bench(&game), [LUCKY]);
}

/// ベンチに空きが無いとき、オモテのサイドをとるとき、相手の番には使えない。
#[test]
fn the_ability_needs_room_a_face_down_prize_and_the_own_turn() {
    let you = || Side::new().active(ATTACKER).prizes([LUCKY, PLAIN]);
    let target = || Side::new().active(PLAIN).bench(PLAIN);
    let full = (0..5).fold(you(), |side, _| side.bench(PLAIN));
    let mut full = game(full, target(), &[]);
    full.use_attack(0);
    let mut face_up = game(you(), target(), &[]);
    let card = lucky_prize(&face_up);
    face_up.state_mut().turn_prize_face_up(card);
    face_up.use_attack(0);
    // 相手が、自分の番に、ワザで自分のポケモンをきぜつさせる。
    let mut theirs = game(you(), target(), &[]);
    theirs.end_turn();
    theirs.use_attack(1);
    for mut game in [full, face_up, theirs] {
        assert_eq!(next(&mut game), taking(1));
        game.take_prize(0);
        assert_ne!(next(&mut game), DECLARED);
        assert!(game.ids(YOU, Zone::Hand).contains(&LUCKY));
        assert!(!bench(&game).contains(&LUCKY));
    }
}

/// 効果でとるときも使える。場の特性をなくす効果は、サイドの特性には働かない。
#[test]
fn a_prize_taken_by_an_effect_can_be_used() {
    let you = Side::new().active(PLAIN).hand([TAKE_ITEM]);
    let you = you.prizes([LUCKY, PLAIN, PLAIN]);
    let mut game = game(you, Side::new().active(SILENCER), &[Heads]);
    let card = lucky_prize(&game);
    game.play(TAKE_ITEM);
    game.decision();
    game.take_prize(0);
    assert_eq!(next(&mut game), DECLARED);
    game.apply(bonus(card));
    // とる枚数は、もうとった 1 枚もふくむ。
    assert_eq!(next(&mut game), taking(2));
    game.take_prize(0);
    assert_eq!(next(&mut game), (YOU, DecisionKind::MainAction));
    assert_eq!(bench(&game), [LUCKY]);
    assert_eq!(game.ids(YOU, Zone::Prizes), [PLAIN]);
}

/// 最後のサイドなら、使っても使わなくても勝つ。
#[test]
fn the_last_prize_still_wins() {
    for used in [true, false] {
        let you = Side::new().active(ATTACKER).prizes([LUCKY]);
        let opponent = Side::new().active(PLAIN).bench(PLAIN);
        let mut game = game(you, opponent, &[Heads]);
        let card = lucky_prize(&game);
        game.use_attack(0);
        game.decision();
        game.take_prize(0);
        assert_eq!(next(&mut game), DECLARED);
        game.apply(if used { bonus(card) } else { Choice::Done });
        assert_eq!(game.outcome(), Outcome::Win(YOU));
    }
}
