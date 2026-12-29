//! 番の終わりとポケモンチェックのテスト。カードは架空のもの。
//! 特殊状態ごとの処理の根拠は、公式の遊びかたのページ「特殊状態」。

use std::sync::Arc;

use super::*;
use crate::catalog::{
    CardCatalog, ContinuousEffect, CounterChange, EnergyType, FieldFilter, Passive, Position,
    Recipients, Stage, TriggerWhen, Whose,
};
use crate::damage::DamageCounters;
use crate::decision::DecisionKind;
use crate::effect::{Effect, Expr, PlayerSpec, Target};
use crate::ids::CardId;
use crate::rng::CoinFace::{Heads, Tails};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};

use SpecialCondition::{Asleep, Burned, Paralyzed, Poisoned};

/// HP 100 のたねポケモン。ワザは 0 番目が 10 ダメージ、1 番目がこのポケモンをマヒにする、
/// 2 番目が相手のバトルポケモンをマヒにする。
const MON: CardId = CardId(1);
/// 番の終わりに、相手のバトルポケモンにダメカンを 5 個のせる特性を持つ。
const END_OF_TURN: CardId = CardId(2);
/// ポケモンチェックのたび、このポケモンの HP を 10 回復する特性を持つ。
const CHECKUP_HEAL: CardId = CardId(3);
/// 相手のポケモンが、どくでのせるダメカンが 3 個になり、2 個多くなる特性を持つ。
const POISON_UP: CardId = CardId(4);
/// HP 20 のたねポケモン。
const FRAIL: CardId = CardId(5);
/// 山札とサイドを埋めるポケモン。
const FILL: CardId = CardId(6);
/// HP 200 のたねポケモン。
const STURDY: CardId = CardId(7);
/// ポケモンチェックでねむりから回復しなかったとき、このポケモンの HP を 30 回復する特性を持つ。
const SLEEPER: CardId = CardId(8);

fn basic(hp: u16) -> TestPokemon {
    TestPokemon::basic(EnergyType::Colorless, hp)
        .attack(&[], 10)
        .attack_without_damage(&[])
        .effect(Effect::apply_condition(Target::This, Paralyzed))
        .attack_without_damage(&[])
        .effect(Effect::apply_condition(
            Target::Active(PlayerSpec::Opponent),
            Paralyzed,
        ))
}

fn cards() -> Arc<dyn CardCatalog> {
    let opponents_field = Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any));
    let poison = |change| ContinuousEffect::ConditionCounters {
        condition: CounterCondition::Poisoned,
        change,
    };
    TestCatalog::new()
        .add_pokemon(MON, basic(100))
        .add_pokemon(
            END_OF_TURN,
            basic(100).trigger(
                TriggerWhen::EndOfTurn(Whose::Both),
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Const(5),
                },
            ),
        )
        .add_pokemon(
            SLEEPER,
            basic(100).trigger(
                TriggerWhen::StayedAsleep,
                Effect::Heal {
                    target: Target::This,
                    amount: Expr::Const(30),
                },
            ),
        )
        .add_pokemon(
            CHECKUP_HEAL,
            basic(100).trigger(
                TriggerWhen::Checkup,
                Effect::Heal {
                    target: Target::This,
                    amount: Expr::Const(10),
                },
            ),
        )
        .add_pokemon(
            POISON_UP,
            basic(100).ability([
                Passive::new(opponents_field, poison(CounterChange::Become(3))),
                Passive::new(opponents_field, poison(CounterChange::More(2))),
            ]),
        )
        .add_pokemon(FRAIL, basic(20))
        .add_pokemon(STURDY, basic(200))
        .add_pokemon(FILL, basic(100).stage(Stage::Stage1))
        .build()
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    let side = |side: Side| side.deck([FILL; 4]).prizes([FILL; 2]);
    Scenario::new(cards())
        .you(side(you))
        .opponent(side(opponent))
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

/// ポケモンチェックで起きたことを、起きた順に短く書いたもの。
fn checkup_log(game: &mut Game) -> Vec<String> {
    let events: Vec<Event> = game.state_mut().take_events().events().collect();
    let state = game.state();
    let name = |pokemon: crate::event::PokemonRef| {
        if state.card(pokemon.card().idx()).unwrap().owner() == YOU {
            "YOU"
        } else {
            "OPP"
        }
    };
    events
        .into_iter()
        .filter_map(|event| {
            let line = if let Event::DamageCountersPlaced {
                pokemon, counters, ..
            } = event
            {
                format!("{} +{}", name(pokemon), counters.0)
            } else if let Event::ConditionCoinFlipped {
                pokemon,
                condition,
                face,
            } = event
            {
                format!("{} {condition:?} {face:?}", name(pokemon))
            } else if let Event::ConditionRecovered { pokemon, condition } = event {
                format!("{} recovers {condition:?}", name(pokemon))
            } else if let Event::Healed { pokemon, counters } = event {
                format!("{} -{}", name(pokemon), counters.0)
            } else if let Event::KnockedOut { pokemon, .. } = event {
                format!("{} knocked out", name(pokemon))
            } else {
                return None;
            };
            Some(line)
        })
        .collect()
}

/// 上級ガイド p.14（R21）：ポケモンチェックは、どく、やけど、ねむり、マヒの順に、両者のポケモンを
/// 確かめる。コインは番を行ったプレイヤーのポケモンから投げる（ガイドに記述なし、7.1）。
#[test]
fn checkup_goes_poison_burn_sleep_for_both_players_turn_player_first() {
    let all = |id| {
        pokemon(id)
            .condition(Poisoned)
            .condition(Burned)
            .condition(Asleep)
    };
    let mut game = scenario(Side::new().active(all(MON)), Side::new().active(all(MON)))
        .coins([Heads, Tails, Tails, Heads])
        .build();
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(
        checkup_log(&mut game),
        [
            "YOU +1",
            "OPP +1",
            "YOU +2",
            "YOU Burned Heads",
            "YOU recovers Burned",
            "OPP +2",
            "OPP Burned Tails",
            "YOU Asleep Tails",
            "OPP Asleep Heads",
            "OPP recovers Asleep",
        ]
    );
    assert_eq!(game.active(YOU).damage_counters(), DamageCounters(3));
    assert!(has(&game, YOU, Poisoned) && !has(&game, YOU, Burned) && has(&game, YOU, Asleep));
    assert!(has(&game, OPPONENT, Burned) && !has(&game, OPPONENT, Asleep));
}

/// 効果が決めた数のコインを、途中でウラが出ても投げ、すべてオモテなら回復する。ほかのねむりを受けると、
/// 投げるコインは 1 回にもどる。
#[test]
fn an_effect_sets_how_many_coins_wake_a_pokemon() {
    let asleep = |counters| Effect::ApplyCondition {
        target: Target::Active(PlayerSpec::Opponent),
        condition: Asleep,
        counters,
    };
    for (coins, wakes) in [
        ([Heads, Heads], true),
        ([Heads, Tails], false),
        ([Tails, Heads], false),
    ] {
        let mut game = scenario(Side::new().active(MON), Side::new().active(MON))
            .coins(coins)
            .build();
        game.resolve(asleep(Some(2)));
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let mut expected = coins.map(|face| format!("OPP Asleep {face:?}")).to_vec();
        if wakes {
            expected.push("OPP recovers Asleep".to_owned());
        }
        assert_eq!(checkup_log(&mut game), expected);
        assert_eq!(has(&game, OPPONENT, Asleep), !wakes);
    }
    let mut game = scenario(Side::new().active(MON), Side::new().active(MON))
        .coins([Heads])
        .build();
    game.resolve(asleep(Some(2)));
    game.resolve(asleep(None));
    game.end_turn();
    game.decision();
    assert!(!has(&game, OPPONENT, Asleep));
}

/// 上級ガイド p.62：番の終わりの効果はポケモンチェックの前に行う。
#[test]
fn end_of_turn_effects_come_before_the_checkup() {
    let mut game = scenario(
        Side::new().active(END_OF_TURN),
        Side::new().active(pokemon(MON).condition(Poisoned)),
    )
    .build();
    game.end_turn();
    game.decision();
    assert_eq!(checkup_log(&mut game), ["OPP +5", "OPP +1"]);
}

/// 上級ガイド p.14：ポケモンチェックで働く特性は、特殊状態の確認の前に行える。前か後か、
/// その順番は、次の番を行うプレイヤーが選ぶ。
#[test]
fn the_next_player_may_put_checkup_effects_before_the_conditions() {
    let mut game = scenario(
        Side::new().active(pokemon(CHECKUP_HEAL).condition(Poisoned)),
        Side::new().active(MON),
    )
    .build();
    let healer = game.active(YOU).card();
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::CheckupBefore));
    game.choose(healer);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    // ダメカンが無いうちに回復しても何も変わらず、そのあとどくでダメカンがのる。
    assert_eq!(checkup_log(&mut game), ["YOU +1"]);
}

/// 特殊状態の確認のあとに回したら、どくでのったダメカンを回復する。
#[test]
fn checkup_effects_left_for_later_come_after_the_conditions() {
    let mut game = scenario(
        Side::new().active(pokemon(CHECKUP_HEAL).condition(Poisoned)),
        Side::new().active(MON),
    )
    .build();
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::CheckupBefore));
    game.done();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(checkup_log(&mut game), ["YOU +1", "YOU -1"]);
}

/// ねむりから回復しなかったときの効果は、あとに回した効果と合わせて、次の番のプレイヤーが順番を選ぶ。
#[test]
fn staying_asleep_joins_the_effects_left_for_later() {
    for (coin, orders) in [(Tails, true), (Heads, false)] {
        let mut game = scenario(
            Side::new().active(pokemon(SLEEPER).counters(5).condition(Asleep)),
            Side::new().active(pokemon(CHECKUP_HEAL).counters(2)),
        )
        .coins([coin])
        .build();
        let sleeper = game.active(YOU).card();
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::CheckupBefore));
        game.done();
        if orders {
            let decision = game.decision();
            assert_eq!(decision.player(), OPPONENT);
            assert_eq!(decision.choices().len(), 2);
            game.choose(sleeper);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let left = if orders { 2 } else { 5 };
        assert_eq!(game.damage_counters(YOU), DamageCounters(left));
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    }
}

/// 上級ガイド p.12：ポケモンチェックでのきぜつは、ポケモンチェックの最後に確かめる。
/// どくで残り HP がなくなっても、やけどの処理は行う。
#[test]
fn knock_outs_are_checked_at_the_end_of_the_checkup() {
    let mut game = scenario(
        Side::new().active(MON),
        Side::new()
            .active(
                pokemon(FRAIL)
                    .counters(1)
                    .condition(Poisoned)
                    .condition(Burned),
            )
            .bench(MON),
    )
    .coins([Tails])
    .build();
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(
        checkup_log(&mut game),
        ["OPP +1", "OPP +2", "OPP Burned Tails", "OPP knocked out"]
    );
}

/// 遊びかた：マヒは、マヒとして自分の番を 1 回すごしたあとのポケモンチェックで回復する。
#[test]
fn paralysis_recovers_after_the_owner_spends_a_turn_paralyzed() {
    let mut game = scenario(Side::new().active(MON), Side::new().active(MON)).build();
    game.use_attack(2);
    // 相手の番の前のポケモンチェックでは回復しない。
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(has(&game, OPPONENT, Paralyzed));
    assert!(game.offered_attacks().is_empty());
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(!has(&game, OPPONENT, Paralyzed));
}

/// 自分の番に自分のポケモンがマヒになったら、その番のあとでも、相手の番のあとでも回復せず、
/// 次の自分の番をすごしてから回復する（design-effects.md 7.1）。C++ 版は、番を行ったプレイヤーの
/// マヒをその番のあとのポケモンチェックで回復させる。
#[test]
fn paralysis_from_the_owners_own_turn_lasts_through_the_next_own_turn() {
    let mut game = scenario(Side::new().active(MON), Side::new().active(MON)).build();
    game.use_attack(1);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(has(&game, YOU, Paralyzed));
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(has(&game, YOU, Paralyzed));
    assert!(game.offered_attacks().is_empty());
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(!has(&game, YOU, Paralyzed));
}

/// 上級ガイド p.59〜60：どくでのせるダメカンの数は、「個になる」のうち最も大きい数を 1 回使い、
/// そのあと「個多くなる」を合計する。どくにした効果が決めた数も「個になる」と同じに扱う。
#[test]
fn poison_counters_use_the_largest_become_then_add_more() {
    for (counters, expected) in [(Some(8), 10), (None, 5), (Some(2), 5)] {
        let mut game = scenario(Side::new().active(POISON_UP), Side::new().active(STURDY)).build();
        game.resolve(Effect::ApplyCondition {
            target: Target::Active(PlayerSpec::Opponent),
            condition: Poisoned,
            counters,
        });
        game.end_turn();
        game.decision();
        assert_eq!(
            game.active(OPPONENT).damage_counters(),
            DamageCounters(expected),
            "{counters:?}"
        );
    }
}

/// 上級ガイド p.58：同じ種類の特殊状態を、のせる数の違うものとして受け直したら、新しく受けたほうになる。
#[test]
fn a_new_poison_overwrites_the_number_of_counters() {
    let mut game = scenario(Side::new().active(MON), Side::new().active(MON)).build();
    let poison = |counters| Effect::ApplyCondition {
        target: Target::Active(PlayerSpec::Opponent),
        condition: Poisoned,
        counters,
    };
    game.resolve(poison(Some(8)));
    game.decision();
    game.resolve(poison(None));
    game.end_turn();
    game.decision();
    assert_eq!(game.active(OPPONENT).damage_counters(), DamageCounters(1));
}

/// ポケモンチェックで働いた効果がかけた「この番」の効果は、次の番へ持ち越さない。
#[test]
fn this_turn_effects_applied_during_the_checkup_expire_before_the_next_turn() {
    let catalog = TestCatalog::new()
        .add_pokemon(
            MON,
            basic(100).trigger(
                TriggerWhen::Checkup,
                Effect::Listen {
                    target: Target::This,
                    trigger: Box::new(crate::catalog::Trigger {
                        when: TriggerWhen::Damaged,
                        effect: Effect::seq([]),
                    }),
                    duration: crate::applied::Duration::ThisTurn,
                },
            ),
        )
        .add_pokemon(FILL, basic(100).stage(Stage::Stage1))
        .build();
    let side = |active| Side::new().active(active).deck([FILL; 2]).prizes([FILL]);
    let mut game = Scenario::new(catalog)
        .you(side(MON))
        .opponent(side(FILL))
        .build();
    game.end_turn();
    game.done();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(game.state().check_invariants().is_ok());
}

/// ポケモンチェックの中で解決する効果は、ポケモンチェックの中で働く効果を使う。チェックの中で
/// かけた「この番」のリスナーは、同じチェックの中でエネルギーをつけても働かない（上級ガイド p.51、62）。
#[test]
fn effects_resolved_in_the_checkup_see_the_checkup_phase() {
    const ENERGY: CardId = CardId(11);
    let listener = Effect::Listen {
        target: Target::This,
        trigger: Box::new(crate::catalog::Trigger {
            when: TriggerWhen::EnergyAttached(crate::catalog::TriggerPokemon::This),
            effect: Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(1),
            },
        }),
        duration: crate::applied::Duration::ThisTurn,
    };
    let attach_top = Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(1),
            store: crate::effect::Var(0),
        },
        Effect::AttachEnergy {
            cards: crate::effect::Var(0),
            to: Target::This,
        },
    ]);
    let catalog = TestCatalog::new()
        .add_pokemon(
            MON,
            basic(100).trigger(TriggerWhen::Checkup, Effect::seq([listener, attach_top])),
        )
        .add_pokemon(FILL, basic(100).stage(Stage::Stage1))
        .add_energy(ENERGY, EnergyType::Fire)
        .build();
    let mut game = Scenario::new(catalog)
        .you(Side::new().active(MON).deck([ENERGY; 2]).prizes([FILL]))
        .opponent(Side::new().active(FILL).deck([FILL; 2]).prizes([FILL]))
        .build();
    game.end_turn();
    game.done();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).energies().len(), 1);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 番の終わりの効果でのきぜつは、その番に数える。ポケモンチェックでのきぜつは、ポケモンチェックが
/// 番に含まれないので数えない（上級ガイド p.51、62〜63、#142）。
#[test]
fn only_knock_outs_before_the_checkup_count_for_the_turn() {
    let knocked_out_last_turn = |end_of_turn: bool| {
        let you = if end_of_turn { END_OF_TURN } else { MON };
        let frail = pokemon(FRAIL).counters(1).condition(Poisoned);
        let mut game = scenario(
            Side::new().active(you),
            Side::new().active(frail).bench(MON),
        )
        .build();
        game.end_turn();
        game.take_prize(0);
        let benched = game.bench(OPPONENT, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let state = game.state();
        state
            .history()
            .knocked_out_last_turn(state.turn(), OPPONENT)
    };
    assert!(knocked_out_last_turn(true));
    assert!(!knocked_out_last_turn(false));
}
