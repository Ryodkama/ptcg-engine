//! 手札からの進化、コイン、トラッシュのトレーナーズ、ねむりのコイン、エネルギーの数の条件についての
//! 継続効果のテスト（#271）。

use super::*;
use crate::applied::Duration;
use crate::catalog::{DamageCondition, PassiveCondition, UseEffect};
use crate::condition::SpecialCondition;
use crate::effect::{
    CardFilter, CardSource, CardZone, Cond, Destination, Effect, EvolveTiming, Flips, Selection,
    Var,
};
use crate::rng::CoinFace::{Heads, Tails};

const EVOLVED: CardId = CardId(30);
/// 山札の [`EVOLVED`] に、バトルポケモンを進化させるグッズ。
const GROW_ITEM: CardId = CardId(31);
/// コインを 2 回投げ、オモテの数だけ山札を引くグッズ。
const COIN_ITEM: CardId = CardId(32);
/// 自分のトラッシュのカードを、すべて山札にもどすグッズとスタジアム。
const RETURN_ITEM: CardId = CardId(33);
const RETURN_FIELD: CardId = CardId(34);
const V0: Var = Var(0);
const V1: Var = Var(1);

fn from(zone: CardZone) -> CardSource {
    let player = PlayerSpec::You;
    CardSource::Zone { player, zone }
}

fn return_all() -> UseEffect {
    UseEffect::new(Effect::seq([
        Effect::CollectCards {
            from: from(CardZone::Discard),
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckBottom,
        },
    ]))
}

fn cards(ability: Passive) -> Arc<dyn CardCatalog> {
    let grow = Effect::seq([
        Effect::CollectPokemon {
            target: Target::Active(PlayerSpec::You),
            store: V0,
        },
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: from(CardZone::Deck),
            filter: CardFilter::EvolvesFrom(Target::Active(PlayerSpec::You), EvolveTiming::AnyTime),
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::Evolve {
            card: V1,
            pokemon: V0,
        },
    ]);
    let toss = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(2)),
            store: V0,
        },
        Effect::when(
            Cond::heads(V0),
            Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Heads(V0),
            },
        ),
    ]);
    catalog_with(|c| {
        let negate = ContinuousEffect::NegateAbilities;
        let negate = Passive::new(opponents(Position::Any), negate);
        c.add_pokemon(ABILITY_A, with_ability([ability]))
            .add_pokemon(ABILITY_B, with_ability([negate]))
            .add_pokemon(
                EVOLVED,
                TestPokemon::basic(FIRE, 90).evolves_from(Stage::Stage1, PLAIN),
            )
            .add_item(GROW_ITEM, UseEffect::new(grow))
            .add_item(COIN_ITEM, UseEffect::new(toss))
            .add_item(RETURN_ITEM, return_all())
            .add_stadium_effect(RETURN_FIELD, return_all())
    })
}

/// `ability` を持つポケモンを使わない場面のカード。
fn plain_cards() -> Arc<dyn CardCatalog> {
    cards(this(ContinuousEffect::MaxHp(0)))
}

fn table(cards: Arc<dyn CardCatalog>, you: Side, opponent: Side) -> Scenario {
    let fill = |side: Side| side.prizes([PLAIN; 3]);
    Scenario::new(cards)
        .turn(3)
        .you(fill(you))
        .opponent(fill(opponent).deck([PLAIN; 5]))
}

/// 手札からは進化できず、山札からは進化できる。ベンチにもどれば、効果はなくなる（公式 Q&A のアマージョ）。
#[test]
fn a_pokemon_can_be_kept_from_evolving_by_hand() {
    let game = || {
        let you = Side::new().active(PLAIN).bench(PLAIN);
        let you = you.hand([EVOLVED, GROW_ITEM]).deck([EVOLVED, PLAIN]);
        let opponent = Side::new().active(PLAIN);
        let mut game = table(plain_cards(), you, opponent).build();
        game.resolve(Effect::ApplyContinuous {
            target: Target::Active(PlayerSpec::You),
            effect: ContinuousEffect::CannotEvolveByHand,
            duration: Duration::ThisTurn,
        });
        game
    };
    let evolve = |game: &Game, target| Choice::Evolve {
        card: game.in_hand(YOU, EVOLVED),
        target,
    };
    let mut kept = game();
    kept.decision();
    let active = kept.active(YOU).card();
    let benched = kept.bench(YOU, 0).card();
    let [on_active, on_bench] = [active, benched].map(|target| evolve(&kept, target));
    assert!(!kept.offers(on_active));
    assert!(kept.offers(on_bench));
    kept.play(GROW_ITEM);
    let card = kept.decision().choices()[0];
    kept.apply(card);
    kept.decision();
    assert_eq!(kept.id_of(kept.active(YOU).card()), EVOLVED);

    let mut moved = game();
    moved.decision();
    let choose = Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: crate::effect::PokemonGroup::Bench(PlayerSpec::You),
        filter: crate::effect::PokemonFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    };
    let switch = Effect::Switch {
        player: PlayerSpec::You,
        with: V0,
        receiver: crate::effect::SwitchReceiver::Active,
    };
    moved.resolve(Effect::seq([choose, switch]));
    moved.choose(benched);
    moved.decision();
    let back = evolve(&moved, active);
    assert!(moved.offers(back));
}

/// 受けたプレイヤーが投げるコインは、トレーナーズ、こんらんのワザ、ポケモンチェックのどれでもウラになり、
/// 乱数を使わない。どのコインに働くかは、効果の期間で決まる（公式 Q&A のダーテング「ふきつなかぜ」）。
#[test]
fn every_coin_of_a_player_can_be_tails() {
    let tails = |whose| Passive::new(Recipients::Players(whose), ContinuousEffect::CoinsAreTails);
    for (whose, own) in [(Whose::Opponent, false), (Whose::Own, true)] {
        let active = pokemon(PLAIN).condition(SpecialCondition::Asleep);
        let you = Side::new().active(active).hand([COIN_ITEM]);
        let you = you.deck([PLAIN; 4]);
        // 特性を持つのは相手のポケモンなので、「相手」は自分。
        let opponent = Side::new().active(ABILITY_A);
        let scenario = table(cards(tails(whose)), you, opponent);
        let mut game = scenario.coins([Heads, Tails, Heads]).build();
        game.play(COIN_ITEM);
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Hand).len(), usize::from(own));
        game.end_turn();
        game.decision();
        let asleep = game.active(YOU).conditions().has(SpecialCondition::Asleep);
        assert_eq!(asleep, !own);
        assert_eq!(game.coins_left(), if own { 0 } else { 3 });
    }
    let you = Side::new().active(pokemon(WATER_MON).energies([WATER_ENERGY]));
    let opponent = Side::new().active(ABILITY_A).bench(PLAIN);
    let scenario = table(cards(tails(Whose::Opponent)), you, opponent);
    let mut confused = scenario.coins([Heads]).build();
    let card = confused.active(YOU).card();
    confused.resolve(Effect::apply_condition(
        Target::This,
        SpecialCondition::Confused,
    ));
    confused.decision();
    confused.use_attack(0);
    confused.decision();
    assert_eq!(confused.damage_counters(OPPONENT).0, 0);
    assert_eq!(confused.active(YOU).card(), card);
    assert_eq!(confused.damage_counters(YOU).0, 3);
    assert_eq!(confused.coins_left(), 1);
}

/// 効果を使った側ではなく、コインを投げるプレイヤーで決まる。
#[test]
fn the_player_who_flips_decides_the_coins() {
    let tails = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::CoinsAreTails,
    );
    for (player, heads) in [(PlayerSpec::You, 0), (PlayerSpec::Opponent, 2)] {
        let you = Side::new().active(PLAIN).deck([PLAIN; 4]);
        let opponent = Side::new().active(ABILITY_A);
        let scenario = table(cards(tails.clone()), you, opponent);
        let mut game = scenario.coins([Heads, Heads]).build();
        game.resolve(Effect::seq([
            Effect::FlipCoins {
                player,
                flips: Flips::Times(Expr::Const(2)),
                store: V0,
            },
            Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Heads(V0),
            },
        ]));
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Hand).len(), heads);
        assert_eq!(game.coins_left(), 2 - heads);
    }
}

/// 相手のグッズの効果ではもどせず、スタジアムの効果ではもどせる。トレーナーズのほかはもどせる。
#[test]
fn trainers_can_be_kept_in_the_discard_pile() {
    let guard = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::KeepsTrainersInDiscard,
    );
    let game = |stadium: bool| {
        let you = Side::new().active(PLAIN).hand([RETURN_ITEM]);
        let you = you.discard([COIN_ITEM, FIRE_ENERGY]);
        let you = if stadium {
            you.stadium(RETURN_FIELD)
        } else {
            you
        };
        let opponent = Side::new().active(ABILITY_A);
        table(cards(guard.clone()), you, opponent).build()
    };
    let mut item = game(false);
    item.play(RETURN_ITEM);
    item.decision();
    assert_eq!(item.ids(YOU, Zone::Deck), [FIRE_ENERGY]);
    assert_eq!(item.ids(YOU, Zone::Discard), [COIN_ITEM, RETURN_ITEM]);
    let mut stadium = game(true);
    stadium.apply(Choice::UseStadium);
    stadium.decision();
    assert_eq!(stadium.ids(YOU, Zone::Deck).len(), 2);
}

/// 特性がなくなれば、コインは 1 回にもどる。
#[test]
fn an_ability_changes_the_coins_that_wake_a_pokemon() {
    for (negated, coins, asleep, left) in [
        (false, [Heads, Heads], false, 0),
        (false, [Heads, Tails], true, 0),
        (true, [Heads, Tails], false, 1),
    ] {
        let sleeper = pokemon(ABILITY_A).condition(SpecialCondition::Asleep);
        let you = Side::new().active(sleeper).deck([PLAIN; 2]);
        let opponent = Side::new().active(if negated { ABILITY_B } else { PLAIN });
        let twice = cards(this(ContinuousEffect::SleepCoins(2)));
        let mut game = table(twice, you, opponent).coins(coins).build();
        game.end_turn();
        game.decision();
        let conditions = game.active(YOU).conditions();
        assert_eq!(conditions.has(SpecialCondition::Asleep), asleep);
        assert_eq!(game.coins_left(), left);
    }
}

/// 比べるのは、相手のバトルポケモンについているエネルギー（公式 Q&A のバリヤード）。
#[test]
fn a_passive_can_depend_on_matching_the_opponents_energies() {
    let guard = ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon);
    let guard = this(guard).only_while(PassiveCondition::EnergiesMatchOpponentsActive);
    for (own, theirs, safe) in [(1, 1, true), (2, 1, false), (1, 2, false)] {
        let attacker = pokemon(WATER_MON).energies(vec![WATER_ENERGY; own]);
        let holder = pokemon(ABILITY_A).energies(vec![FIRE_ENERGY; theirs]);
        let opponent = Side::new().active(holder).bench(PLAIN);
        let you = Side::new().active(attacker);
        let mut game = table(cards(guard.clone()), you, opponent).build();
        game.use_attack(0);
        game.decision();
        // 弱点の 2 倍で、きぜつする。
        assert_eq!(game.state().zones(OPPONENT).active().is_some(), safe);
    }
}
