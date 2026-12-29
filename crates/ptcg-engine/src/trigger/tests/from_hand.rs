//! 手札から出した、つけた、トラッシュされたときと、HP がまんたんできぜつしたときのトリガーのテスト。

use super::*;
use crate::catalog::{CardTag, KnockOutCondition, TriggerPokemon, Whose};

/// 手札からたねポケモンをベンチに出すたび、ダメカンを 2 個のせるスタジアム。
const SWAMP: CardId = CardId(30);
/// 自分の番に、自分のバトルポケモンがベンチにもどるたび、ダメカンを 2 個のせるスタジアム。
const TOWN: CardId = CardId(31);
/// 手札からエネルギーを超ポケモン以外につけるたび、ダメカンを 2 個のせるスタジアム。
const GRAVEYARD: CardId = CardId(32);
/// 【炎】エネルギーをつけるたび、自分にダメカンを 1 個のせる。
const PICKY: CardId = CardId(33);
const WATER: CardId = CardId(35);
/// 相手の効果で手札からトラッシュされたとき、相手の手札をすべてトラッシュする。
const TRAP: CardId = CardId(36);
/// HP がまんたんのまま、相手のワザのダメージできぜつしたとき、相手にダメカンを 4 個のせる。HP 50。
const AVENGER: CardId = CardId(37);
/// 50 ダメージのワザを持つ、「ポケモンV」の超ポケモン。
const PSYCHIC_V: CardId = CardId(38);
/// 手札から「ポケモンV」にエネルギーをつけるたび、ダメカンを 1 個のせる。
const BUG: CardId = CardId(39);
/// おたがいの手札をすべてトラッシュするグッズ。
const SWEEP: CardId = CardId(40);
/// 山札のポケモンを 1 匹、ベンチに出すグッズ。
const CALL: CardId = CardId(41);

fn on(target: Target, count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(count),
    }
}

fn discard_hand(player: PlayerSpec) -> Effect {
    let hand = CardSource::Zone {
        player,
        zone: CardZone::Hand,
    };
    Effect::seq([
        Effect::CollectCards {
            from: hand,
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::MoveCards {
            cards: Var(0),
            to: Destination::Discard,
        },
    ])
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).retreat(0);
    let event = on(Target::EventPokemon, 2);
    let but_psychic = TriggerPokemon::ExceptType(Whose::Both, EnergyType::Psychic);
    let of = TriggerWhen::EnergyOfAttachedFromHand;
    let sweep = discard_hand(PlayerSpec::Opponent).and_then(discard_hand(PlayerSpec::You));
    let call = Effect::search_deck(
        CardFilter::Pokemon,
        Selection::Exactly(Expr::Const(1)),
        Destination::Bench,
        Var(0),
    );
    let v = TriggerPokemon::WithTag(Whose::Both, CardTag::V);
    TestCatalog::new()
        .add_pokemon(PLAIN, basic(100).attack(&[], 50))
        .add_pokemon(
            PICKY,
            basic(200).trigger(of(EnergyType::Fire), on(Target::This, 1)),
        )
        .add_pokemon(
            TRAP,
            basic(100).trigger(
                TriggerWhen::DiscardedFromHandByOpponent,
                discard_hand(PlayerSpec::Opponent),
            ),
        )
        .add_pokemon(
            AVENGER,
            basic(50).trigger(
                TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageFromOpponentsAtFullHp,
                },
                on(Target::AttackUser, 4),
            ),
        )
        .add_pokemon(
            PSYCHIC_V,
            TestPokemon::basic(EnergyType::Psychic, 100)
                .attack(&[], 50)
                .tags([CardTag::V, CardTag::RuleBox]),
        )
        .add_pokemon(
            BUG,
            basic(100).trigger(
                TriggerWhen::EnergyAttachedFromHand(v),
                on(Target::EventPokemon, 1),
            ),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .add_energy(WATER, EnergyType::Water)
        .add_stadium_trigger(SWAMP, TriggerWhen::BasicPlayedToBench, event.clone())
        .add_stadium_trigger(TOWN, TriggerWhen::OwnActiveBenched, event.clone())
        .add_stadium_trigger(
            GRAVEYARD,
            TriggerWhen::EnergyAttachedFromHand(but_psychic),
            event,
        )
        .add_item(SWEEP, UseEffect::new(sweep))
        .add_item(CALL, UseEffect::new(call))
        .build()
}

fn game(you: Side, opponent: Side) -> Game {
    let fill = |side: Side| side.prizes([PLAIN; 3]).deck([PLAIN; 3]);
    let scenario = Scenario::new(cards()).turn(3).you(fill(you));
    scenario.opponent(fill(opponent)).build()
}

fn on_bench(game: &Game, player: PlayerId) -> Vec<u16> {
    let bench = game.state().zones(player).bench().iter();
    bench.map(|pokemon| pokemon.damage_counters().0).collect()
}

/// 番のプレイヤーが、手札の `energy` をバトルポケモンにつける。
fn attach(game: &mut Game, energy: CardId) {
    let player = game.decision().player();
    let (energy, to) = (game.in_hand(player, energy), game.active(player).card());
    game.apply(Choice::Attach { energy, to });
    game.decision();
}

/// 大口の沼：おたがいの番に働き、山札から出したときは働かない。
#[test]
fn only_basics_played_from_the_hand_count() {
    let you = Side::new().active(PLAIN).stadium(SWAMP).hand([PLAIN, CALL]);
    let mut game = game(you, Side::new().active(PLAIN).hand([PLAIN]));
    let card = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card });
    game.play(CALL);
    let first = game.decision().choices()[0];
    game.apply(first);
    game.decision();
    assert_eq!(on_bench(&game, YOU), [2, 0]);
    game.end_turn();
    let card = game.in_hand(OPPONENT, PLAIN);
    game.apply(Choice::PlayBasic { card });
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [2]);
}

/// スパイクタウン：スタジアムを出していないプレイヤーの番にも働く。
#[test]
fn retreating_players_are_hurt_by_a_stadium() {
    let side = || Side::new().active(PLAIN).bench(PSYCHIC_V);
    let mut game = game(side().stadium(TOWN), side());
    for player in [YOU, OPPONENT] {
        game.apply(Choice::Retreat);
        let bench = game.decision().choices()[0];
        game.apply(bench);
        assert_eq!(game.waiting(), (player, DecisionKind::MainAction));
        assert_eq!(on_bench(&game, player), [2]);
        game.end_turn();
    }
}

#[test]
fn the_type_and_the_tag_of_the_pokemon_are_checked() {
    for (active, counters) in [(PLAIN, 2), (PSYCHIC_V, 0)] {
        let you = Side::new().active(active).stadium(GRAVEYARD).hand([WATER]);
        let mut game = game(you, Side::new().active(PLAIN));
        attach(&mut game, WATER);
        assert_eq!(game.damage_counters(YOU).0, counters);
    }
    for (active, counters) in [(PLAIN, 0), (PSYCHIC_V, 1)] {
        let you = Side::new().active(active).hand([WATER]);
        let mut game = game(you, Side::new().active(BUG));
        attach(&mut game, WATER);
        assert_eq!(game.damage_counters(YOU).0, counters);
    }
}

#[test]
fn the_type_and_the_name_of_the_energy_are_checked() {
    for (energy, counters) in [(ENERGY, 1), (WATER, 0)] {
        let you = Side::new().active(PICKY).hand([energy]);
        let mut game = game(you, Side::new().active(PLAIN));
        attach(&mut game, energy);
        assert_eq!(game.damage_counters(YOU).0, counters);
    }
}

/// モロバレル：自分の効果でトラッシュしたときは働かない。もとの効果が終わってから働く。
#[test]
fn a_card_reacts_to_being_discarded_by_the_opponent() {
    let hold = |cards: &[CardId]| Side::new().active(PLAIN).hand(cards.iter().copied());
    let mut game = game(hold(&[SWEEP]), hold(&[TRAP, WATER]));
    game.play(SWEEP);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [WATER, TRAP]);

    let mut game = game_after_own_sweep(hold(&[SWEEP, TRAP]), hold(&[WATER]));
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), []);
}

fn game_after_own_sweep(you: Side, opponent: Side) -> Game {
    let mut game = game(you, opponent);
    game.play(SWEEP);
    game.decision();
    game
}

#[test]
fn a_knock_out_at_full_hp_is_told_apart() {
    for (before, counters) in [(0, 4), (1, 0)] {
        let target = pokemon(AVENGER).counters(before);
        let opponent = Side::new().active(target).bench(PLAIN);
        let mut game = game(Side::new().active(PLAIN), opponent);
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(YOU).0, counters);
        // 途中の状態を保存しても、まんたんだったことが残る
        let saved = serde_json::to_value(game.state()).unwrap();
        let restored = GameState::restore(saved, game.catalog()).unwrap();
        assert_eq!(&restored, game.state());
    }
}
