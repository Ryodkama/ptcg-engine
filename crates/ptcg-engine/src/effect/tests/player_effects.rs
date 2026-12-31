//! プレイヤーが受ける、手札、GXワザ、サイド、エネルギーの効果のテスト（#344）。

use super::prizes::assert_hides;
use super::*;
use crate::applied::{Duration, EffectPeriod};
use crate::catalog::{
    ContinuousEffect, FieldFilter, Hp, Passive, PassiveCondition, Position, PrizeSource,
    Recipients, UseEffect, Whose,
};
use crate::testing::{OPPONENT, pokemon};

const YOU_SPEC: PlayerSpec = PlayerSpec::You;
const OPPONENT_SPEC: PlayerSpec = PlayerSpec::Opponent;
const TOOL: CardId = CardId(90);
/// 自分の手札から山札を引く特性のポケモン。
const CALLER: CardId = CardId(91);
/// 200 ダメージのワザと、200 ダメージを与えてからベンチポケモンと入れ替えさせるワザを持つ。
const PUSHER: CardId = CardId(92);
const HEAVY: CardId = CardId(93);
/// [`MON`] から進化する。
const NEXT: CardId = CardId(94);
/// 1 枚引くグッズ。
const ITEM: CardId = CardId(95);

fn own() -> Recipients {
    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any))
}

fn on_player(recipients: Recipients, effect: ContinuousEffect, duration: Duration) -> Effect {
    Effect::ApplyContinuousToPlayer {
        player: YOU_SPEC,
        recipients,
        effect,
        duration,
        per: None,
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    let caller =
        TestPokemon::basic(EnergyType::Fire, 60).activated_in_hand("よぶ", UseEffect::new(draw(1)));
    let push = Effect::seq([
        Effect::ChoosePokemon {
            chooser: OPPONENT_SPEC,
            from: PokemonGroup::Bench(OPPONENT_SPEC),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::Switch {
            player: OPPONENT_SPEC,
            with: V0,
            receiver: SwitchReceiver::Active,
        },
    ]);
    let pusher = TestPokemon::basic(EnergyType::Fire, 60)
        .attack(&[], 200)
        .attack(&[], 200)
        .effect(push);
    let next = TestPokemon::basic(EnergyType::Fire, 90).evolves_from(Stage::Stage1, MON);
    let four = PassiveCondition::HolderRetreatCost {
        at_least: 4,
        at_most: 4,
    };
    let pad = Passive::new(Recipients::This, ContinuousEffect::MaxHp(50)).only_while(four);
    catalog()
        .add_tool(TOOL, [pad])
        .add_pokemon(CALLER, caller)
        .add_pokemon(PUSHER, pusher)
        .add_pokemon(NEXT, next)
        .add_pokemon(HEAVY, TestPokemon::basic(EnergyType::Fire, 90).retreat(3))
        .add_item(ITEM, UseEffect::new(draw(1)))
        .build()
}

fn table(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards())
        .turn(3)
        .you(you.prizes([OTHER; 3]).deck([OTHER; 5]))
        .opponent(opponent.prizes([OTHER; 3]).deck([OTHER; 5]))
}

/// 手札のカードも、手札で使う特性も使えない。ワザやグッズの効果でも、手札からつけられない。
#[test]
fn nothing_leaves_a_blocked_hand() {
    let hand = [OTHER, NEXT, FIRE_ENERGY, ITEM, TOOL, CALLER];
    let mut game = table(Side::new().active(MON).hand(hand), Side::new().active(MON)).build();
    assert!(game.decision().choices().len() > hand.len());
    let block = ContinuousEffect::CannotPlayFromHand;
    let player = Recipients::Players(Whose::Own);
    game.resolve(on_player(player, block, Duration::ThisTurn));
    assert_resolved(&mut game);
    let choices = game.decision().choices().to_vec();
    assert!(
        choices.iter().all(|choice| matches!(
            choice,
            Choice::Attack { .. } | Choice::Retreat | Choice::EndTurn
        )),
        "{choices:?}"
    );
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: YOU_SPEC,
                zone: CardZone::Hand,
            },
            filter: CardFilter::BasicEnergy,
            store: V0,
        },
        Effect::AttachEnergy {
            cards: V0,
            to: Target::Active(YOU_SPEC),
        },
    ]));
    assert_resolved(&mut game);
    assert!(game.active(YOU).energies().is_empty());
    for viewer in [YOU, OPPONENT] {
        assert_hides(&mut game, viewer);
    }
}

/// どの効果も、どちらのプレイヤーからも見え、保存してもどしても、見えないものを作り直しても残る。対戦が終わるまで続く。
#[test]
fn an_effect_for_the_rest_of_the_game_is_seen_and_kept() {
    let prizes = ContinuousEffect::MorePrizes {
        count: 1,
        from: PrizeSource::ActiveUntilKnockedOut,
    };
    let players = Recipients::Players(Whose::Own);
    for (recipients, effect) in [
        (own(), ContinuousEffect::DamageToOpponentsActive(30)),
        (own(), prizes),
        (own(), ContinuousEffect::CannotUseGxAttacks),
        (own(), ContinuousEffect::EnergiesAre(EnergyType::Fire)),
        (players, ContinuousEffect::AnyNumberOfEnergiesFromHand),
        (players, ContinuousEffect::CannotPlayFromHand),
    ] {
        let you = Side::new().active(MON).hand([FIRE_ENERGY]);
        let mut game = table(you, Side::new().active(MON)).build();
        game.resolve(on_player(recipients, effect, Duration::RestOfGame));
        assert_resolved(&mut game);
        for _ in 0..3 {
            for viewer in [YOU, OPPONENT] {
                let seen = game.state().observe(viewer);
                let effects = seen.player(YOU).effects();
                assert_eq!(effects.len(), 1, "{effect:?}");
                assert_eq!(effects[0].effect().effect, effect);
                assert_eq!(effects[0].period(), EffectPeriod::WhileInPlay);
                assert_hides(&mut game, viewer);
            }
            game.end_turn();
            game.decision();
        }
    }
}

/// サイドを多くとるのは、きぜつするときまでバトル場にいたポケモンだけ。入れ替えを選ぶ間に保存しても変わらない。
#[test]
fn the_extra_prize_needs_the_pokemon_to_stay_active() {
    let taken = |attack: u8| {
        let you = Side::new().active(PUSHER);
        let foe = Side::new().active(MON).bench(HEAVY).bench(HEAVY);
        let mut game = table(you, foe).build();
        let more = ContinuousEffect::MorePrizes {
            count: 1,
            from: PrizeSource::ActiveUntilKnockedOut,
        };
        game.resolve(on_player(own(), more, Duration::RestOfGame));
        game.use_attack(attack);
        loop {
            let (player, kind) = game.waiting();
            for viewer in [YOU, OPPONENT] {
                assert_hides(&mut game, viewer);
            }
            if kind == DecisionKind::MainAction {
                assert_eq!(player, OPPONENT);
                break;
            }
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        3 - game.state().zones(YOU).prizes().len()
    };
    assert_eq!(taken(0), 2);
    assert_eq!(taken(1), 1);
}

/// にげるためのエネルギーは、ほかの効果で変わったあとの数を見る（公式 Q&A のムキムキパッド）。
#[test]
fn the_hp_bonus_follows_the_changed_retreat_cost() {
    let you = Side::new().active(pokemon(HEAVY).tools([TOOL]));
    let mut game = table(you, Side::new().active(MON)).build();
    let hp = |game: &mut Game| {
        game.decision();
        let seen = game.state().observe(YOU);
        let active = seen.player(YOU).active().unwrap();
        active.stats().unwrap().max_hp()
    };
    assert_eq!(hp(&mut game), Some(Hp(90)));
    let heavier = ContinuousEffect::RetreatCost(1);
    game.resolve(on_player(own(), heavier, Duration::ThisTurn));
    assert_resolved(&mut game);
    assert_eq!(hp(&mut game), Some(Hp(140)));
    game.end_turn();
    assert_eq!(hp(&mut game), Some(Hp(90)));
}
