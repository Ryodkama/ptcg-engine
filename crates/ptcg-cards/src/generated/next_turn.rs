//! 自動で組み立てたワザの登録：次の番の効果の句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    Cmp, Cond, ContinuousEffect, DamageCondition, Duration, Effect, Expr, Flips, PlayerSpec,
    PokemonAction, Recipients, Target, TrainerKind, Var, Whose,
};

use super::{continuous, n};
use crate::registry::{AttackText, Entry, effects};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 規則 コインを1回投げウラなら、 ＋ 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "コインを1回投げウラなら、次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    continuous(
                        Target::This,
                        ContinuousEffect::Cannot(PokemonAction::Attack),
                        Duration::OwnNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        continuous(
                            Target::This,
                            ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                            Duration::OpponentsNextTurn,
                        ),
                        continuous(
                            Target::This,
                            ContinuousEffect::NoAttackEffects(DamageCondition::Always),
                            Duration::OpponentsNextTurn,
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このポケモンはワザのダメージを受けない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              このポケモンはワザのダメージを受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                        Duration::OpponentsNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、このワザを受けたポケモンは、\
              にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::Cannot(PokemonAction::Retreat),
                        Duration::OpponentsNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、このワザを受けたポケモンは、\
              ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::Cannot(PokemonAction::Attack),
                        Duration::OpponentsNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                        duration: Duration::OpponentsNextTurn,
                    },
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -100,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-20」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -20,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-30」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -30,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 40）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-40」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -40,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 50）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-50」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -50,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、ワザが使えない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            )))
        },
    },
];
