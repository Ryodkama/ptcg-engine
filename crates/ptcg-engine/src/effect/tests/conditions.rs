//! 「その後」、「のぞむなら」と「その場合」、条件のテスト。根拠は上級ガイド p.55〜56、61、63〜65。

use super::*;
use crate::condition::SpecialCondition;
use crate::damage::DamageCounters;
use crate::rng::CoinFace::{Heads, Tails};
use crate::testing::{OPPONENT, pokemon};

/// 上級ガイド p.61：「その後」は、前の文の効果を 1 つでも行えたときだけ後の文を行う。
#[test]
fn and_then_runs_only_after_something_was_done() {
    let effect = || draw(1).and_then(counters_on_opponent(1));

    let mut game = resolving(Side::new().active(MON), effect());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    let mut game = resolving(Side::new().active(MON).deck([OTHER]), effect());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 何も手に入らずに山札を切っただけ、コインを投げただけでは、「その後」を行わない。
/// ガイドに記述が無いので、C++ 版に合わせる。
#[test]
fn shuffling_or_flipping_alone_does_not_count_for_and_then() {
    let searched = Effect::search_deck(
        CardFilter::BasicEnergy,
        Selection::Exactly(Expr::Const(1)),
        Destination::Hand,
        V0,
    );
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER]),
        searched.and_then(counters_on_opponent(1)),
    );
    assert_resolved(&mut game);
    assert_eq!(shuffles(&mut game), 1);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    let flipped = Effect::FlipCoins {
        player: PlayerSpec::You,
        flips: Flips::Times(Expr::Const(1)),
        store: V0,
    };
    let mut game = scenario(Side::new().active(MON)).coins([Heads]).build();
    game.resolve(flipped.and_then(counters_on_opponent(1)));
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 上級ガイド p.61：後の文に従えなくても、前の文は行う。
#[test]
fn and_then_keeps_the_first_part_when_the_second_cannot_be_done() {
    let effect = draw(1).and_then(Effect::Heal {
        target: Target::This,
        amount: Expr::Const(30),
    });
    let mut game = resolving(Side::new().active(MON).deck([OTHER]), effect);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
}

/// 上級ガイド p.55：「のぞむなら」の部分を行えなかったときは、「その場合」の効果を行わない。
#[test]
fn if_you_do_needs_the_optional_part_done() {
    let effect = || {
        Effect::Optional {
            chooser: PlayerSpec::You,
            effect: Box::new(Effect::seq([
                choose_from_hand(
                    CardFilter::BasicEnergy,
                    Selection::Exactly(Expr::Const(1)),
                    V0,
                ),
                Effect::MoveCards {
                    cards: V0,
                    to: Destination::Discard,
                },
            ])),
        }
        .and_then(counters_on_opponent(3))
    };

    // 行わないことを選んだ。
    let mut game = resolving(Side::new().active(MON).hand([FIRE_ENERGY]), effect());
    game.no();
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    // 行おうとしたが、トラッシュするエネルギーが無かった。
    let mut game = resolving(Side::new().active(MON).hand([OTHER]), effect());
    game.yes();
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    // 行った。
    let mut game = resolving(Side::new().active(MON).hand([FIRE_ENERGY]), effect());
    game.yes();
    let energy = game.in_hand(YOU, FIRE_ENERGY);
    game.choose(energy);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE_ENERGY]);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

/// コインがオモテなら、の条件。
#[test]
fn if_branches_on_the_coin() {
    let effect = || {
        Effect::seq([
            Effect::FlipCoins {
                player: PlayerSpec::You,
                flips: Flips::Times(Expr::Const(1)),
                store: V0,
            },
            Effect::If {
                cond: Cond::heads(V0),
                then: Box::new(counters_on_opponent(2)),
                otherwise: Some(Box::new(draw(1))),
            },
        ])
    };
    let side = || Side::new().active(MON).deck([OTHER]);

    let mut game = scenario(side()).coins([Heads]).build();
    game.resolve(effect());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    assert!(game.ids(YOU, Zone::Hand).is_empty());

    let mut game = scenario(side()).coins([Tails]).build();
    game.resolve(effect());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
}

/// 繰り返す回数は始める時点で決める。
#[test]
fn repeat_runs_the_body_the_given_times() {
    let effect = Effect::Repeat {
        times: Expr::CardsIn {
            player: PlayerSpec::You,
            zone: CardZone::Hand,
        },
        body: Box::new(draw(1)),
    };
    let mut game = resolving(
        Side::new()
            .active(MON)
            .hand([OTHER, OTHER])
            .deck([FILLER, FILLER, FILLER]),
        effect,
    );
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 4);
}

/// 上級ガイド p.65：「回復していたなら」は 10 以上の回復が条件。効果ではないので、
/// ベンチにもどって受けていた効果がなくなっても判定できる（p.56、64）。
#[test]
fn healed_this_turn_survives_returning_to_the_bench() {
    let healed = Cond::Healed(Target::This);
    let you = Side::new().active(pokemon(MON).counters(1)).bench(OTHER);
    let mut game = scenario(you).build();
    game.resolve(Effect::seq([
        Effect::Heal {
            target: Target::This,
            amount: Expr::Const(10),
        },
        Effect::switch_own_active(V1),
        Effect::when(healed, counters_on_opponent(1)),
    ]));
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 回復しなかった（ダメカンがのっていなかった）なら、回復していたことにならない。
#[test]
fn healing_nothing_is_not_healing() {
    let effect = Effect::seq([
        Effect::Heal {
            target: Target::This,
            amount: Expr::Const(30),
        },
        Effect::when(Cond::Healed(Target::This), counters_on_opponent(1)),
    ]);
    let mut game = resolving(Side::new().active(MON), effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 上級ガイド p.55〜56、63〜65（G85）：何回回復していても、「回復していたなら」は 1 度だけ働く。
#[test]
fn healing_twice_meets_the_condition_once() {
    let heal = || Effect::Heal {
        target: Target::This,
        amount: Expr::Const(10),
    };
    let effect = Effect::seq([
        heal(),
        heal(),
        Effect::when(Cond::Healed(Target::This), counters_on_opponent(1)),
    ]);
    let mut game = resolving(Side::new().active(pokemon(MON).counters(2)), effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 上級ガイド p.63〜64：「ベンチから出ていたなら」と「進化していたなら」は、この番のことを判定する。
/// 進化する前のことは、進化したポケモンには数えない（公式 Q&A のれんげきウーラオスVMAX「しっぷうづき」と、
/// 回復した番に進化したラランテスex「はつらつカッター」）。
#[test]
fn moved_from_bench_and_evolved_this_turn() {
    let you = Side::new()
        .active(MON)
        .bench(pokemon(MON).counters(1))
        .hand([EVOLVED]);
    // 自分の最初の番は進化できないので、2 回目の番にする。
    let mut game = scenario(you).turn(4).build();
    let effect = Effect::seq([
        Effect::when(Cond::MovedFromBench(Target::This), counters_on_opponent(1)),
        Effect::when(Cond::Healed(Target::This), counters_on_opponent(4)),
        Effect::when(Cond::Evolved(Target::This), counters_on_opponent(2)),
    ]);
    // まだどれも起きていない。
    game.resolve(effect.clone());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    // ベンチのポケモンを出して回復し、それを進化させる。
    let benched = game.bench(YOU, 0).card();
    game.resolve(Effect::switch_own_active(V1));
    game.choose(benched);
    assert_resolved(&mut game);
    game.resolve(Effect::Heal {
        target: Target::This,
        amount: Expr::Const(10),
    });
    assert_resolved(&mut game);
    game.resolve(effect.clone());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    let evolved = game.in_hand(YOU, EVOLVED);
    game.apply(Choice::Evolve {
        card: evolved,
        target: benched,
    });
    game.resolve(effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(7));
}

/// ポケモンチェックは番に含まないので、そこでのきぜつは「前の相手の番に、自分のポケモンがきぜつしていたなら」に数えない（#142）。
#[test]
fn a_knock_out_in_the_checkup_is_not_in_the_last_turn() {
    // どくで、番 2 の後のポケモンチェックでダメカンが 9 個、番 3（相手の番）の後のポケモンチェックで 10 個になり、きぜつする。
    let mut game = Scenario::new(cards())
        .you(
            Side::new()
                .active(
                    pokemon(MON)
                        .counters(8)
                        .condition(SpecialCondition::Poisoned),
                )
                .bench(OTHER)
                .prizes([OTHER, OTHER])
                .deck([FILLER, FILLER]),
        )
        .opponent(
            Side::new()
                .active(MON)
                .prizes([OTHER, OTHER])
                .deck([FILLER, FILLER]),
        )
        .build();
    let effect = Effect::when(
        Cond::KnockedOutLastTurn(PlayerSpec::You),
        counters_on_opponent(1),
    );
    game.end_turn();
    game.end_turn();
    game.take_prize(0);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    // 番 4（自分の番）。
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Discard), [MON]);
    game.resolve(effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 上級ガイド p.55〜56：「前の相手の番に、自分のポケモンがきぜつしていたなら」。
#[test]
fn knocked_out_during_the_last_turn() {
    // 番 3（相手の番）に、相手のワザで自分のバトルポケモンがきぜつする。
    let mut game = Scenario::new(cards())
        .you(
            Side::new()
                .active(pokemon(MON).counters(7))
                .bench(OTHER)
                .prizes([OTHER, OTHER])
                .deck([FILLER, FILLER]),
        )
        .opponent(
            Side::new()
                .active(pokemon(MON).energies([FIRE_ENERGY]))
                .prizes([OTHER, OTHER])
                .deck([FILLER, FILLER]),
        )
        .build();
    let effect = Effect::when(
        Cond::KnockedOutLastTurn(PlayerSpec::You),
        counters_on_opponent(1),
    );
    game.end_turn();
    game.use_attack(0);
    game.take_prize(0);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    // 番 4（自分の番）。
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    game.resolve(effect.clone());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));

    // 番 6 から見ると、きぜつしたのは前の番ではない。
    game.end_turn();
    game.end_turn();
    game.resolve(effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 「最初の自分の番にだけ」。先攻も後攻も、それぞれの最初の番だけ。
#[test]
fn the_first_turn_is_counted_for_each_player() {
    for (turn, first) in [(1, true), (2, true), (3, false), (4, false)] {
        let mut game = Scenario::new(cards())
            .turn(turn)
            .you(Side::new().active(MON).deck([OTHER; 2]).prizes([OTHER]))
            .opponent(Side::new().active(MON).deck([OTHER; 2]).prizes([OTHER]))
            .build();
        let mine = Effect::when(Cond::FirstTurnOf(PlayerSpec::You), draw(1));
        let theirs = Effect::when(Cond::FirstTurnOf(PlayerSpec::Opponent), draw(1));
        game.resolve(Effect::seq([mine, theirs]));
        assert_resolved(&mut game);
        let drawn = game.ids(YOU, Zone::Hand).len();
        assert_eq!(drawn, usize::from(first), "番 {turn}");
    }
}
