//! 自動で組み立てたワザの登録：ついているエネルギーの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    CardFilter, CardSource, Cmp, Cond, ContinuousEffect, DamageCondition, Destination, Duration,
    Effect, Expr, Flips, PlayerSpec, PokemonAction, Recipients, Selection, Target, TrainerKind,
    Var, Whose,
};

use super::{continuous, n};
use crate::registry::{AttackText, Entry, effects};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その後、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              その後、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(
                Effect::discard_energy(Target::This, Selection::Exactly(n(1)), Var(0))
                    .and_then(Effect::switch_own_active(Var(1))),
            ))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              次の相手の番、このワザを受けたポケモンは、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Exactly(n(1)), Var(0)),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンについているエネルギーを{n}個選び、手札にもどす。（値 1）
    Entry {
        key: "このポケモンについているエネルギーを1個選び、手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "このポケモンについているエネルギーを2個選び、トラッシュする。\
              次の相手の番、このポケモンが受けるワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Exactly(n(2)), Var(0)),
                continuous(
                    Target::This,
                    ContinuousEffect::DamageTaken {
                        amount: -100,
                        when: DamageCondition::Always,
                    },
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンについているエネルギーを{n}個選び、手札にもどす。（値 2）
    Entry {
        key: "このポケモンについているエネルギーを2個選び、手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              次の相手の番、このポケモンが受けるワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                continuous(
                    Target::This,
                    ContinuousEffect::DamageTaken {
                        amount: -100,
                        when: DamageCondition::Always,
                    },
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              次の相手の番、相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    Entry {
        key: "コインを1回投げウラなら、このポケモンについているエネルギーを、\
              すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Exactly(n(1)),
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Exactly(n(1)),
                Var(0),
            )))
        },
    },
];
