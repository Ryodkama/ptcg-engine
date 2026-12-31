//! 自動で組み立てたワザの登録：次の番の効果の句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AbilityHolder, AttackerKind, BaseDamageChange, CardFilter, CardSource, CardTag, CardZone, Cmp,
    Cond, ConditionImmunity, ContinuousEffect, DamageCondition, DamageSize, Destination, Duration,
    Effect, EnergyFilter, EnergyType, Expr, FieldFilter, Flips, KnockOutCondition, LastAttacker,
    PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients,
    Selection, SpecialCondition, Stage, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon,
    TriggerWhen, Var, Whose,
};

use super::{attack_name, continuous, n, sub};
use crate::registry::{
    AttackText, Entry, before_damage, effects, gx_attack, usable_when, vstar_power,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 規則 〜なら、：このワザのダメージで、相手のポケモンがきぜつした ＋ 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    Entry {
        key: "このワザのダメージで、相手のポケモンがきぜつしたなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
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
            )))
        },
    },
    // 規則 〜なら、：このワザのダメージで、相手のポケモンがきぜつした ＋ 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 120）
    Entry {
        key: "このワザのダメージで、相手のポケモンがきぜつしたなら、次の自分の番、\
              このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+120」される。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
                continuous(
                    Target::This,
                    ContinuousEffect::DamageToOpponentsActive(120),
                    Duration::OwnNextTurn,
                ),
            )))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。（値 30）
    Entry {
        key: "コインを1回投げウラなら、次の相手の番、\
              このポケモンが受けるワザのダメージは「+30」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    continuous(
                        Target::This,
                        ContinuousEffect::DamageTaken {
                            amount: 30,
                            when: DamageCondition::Always,
                        },
                        Duration::OpponentsNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "コインを1回投げウラなら、次の自分の番、\
              このポケモンは「{card_name}」が使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    continuous(
                        Target::This,
                        ContinuousEffect::CannotUseAttack(p.attack(0)?),
                        Duration::OwnNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "コインを1回投げウラなら、次の自分の番、\
              このポケモンは「{card_name}」を使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    continuous(
                        Target::This,
                        ContinuousEffect::CannotUseAttack(p.attack(0)?),
                        Duration::OwnNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "コインを1回投げウラなら、次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げウラなら、 ＋ 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "コインを1回投げウラなら、次の自分の番、このポケモンはワザを使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、このポケモンがきぜつしても、\
              相手はサイドをとれない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any),
                        Duration::OpponentsNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              このポケモンがワザのダメージを受けてきぜつするとき、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    continuous(
                        Target::This,
                        ContinuousEffect::SurviveAttack {
                            full_hp: false,
                            when: DamageCondition::Always,
                        },
                        Duration::OpponentsNextTurn,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              このポケモンがワザのダメージを受けてきぜつする場合、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    continuous(
                        Target::This,
                        ContinuousEffect::SurviveAttack {
                            full_hp: false,
                            when: DamageCondition::Always,
                        },
                        Duration::OpponentsNextTurn,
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
                    player: PlayerSpec::You,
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
                    player: PlayerSpec::You,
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
                    player: PlayerSpec::You,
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
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              このワザを受けたポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              このワザを受けた相手のバトルポケモンは、ワザを使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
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
                    player: PlayerSpec::You,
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
                        per: None,
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、相手は手札からサポートを出して使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              相手は手札からサポートを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、相手は手札からサポートを出して使えない。
    // 規則 （同じコインの）ウラなら、 ＋ 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              相手は手札からサポートを出して使えない。\
              ウラなら、次の相手の番、相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::Opponent,
                            recipients: Recipients::Players(Whose::Own),
                            effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                            duration: Duration::OpponentsNextTurn,
                            per: None,
                        },
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 次の相手の番、相手は手札からトレーナーズを出して使えない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番、\
              相手は手札からトレーナーズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::Opponent,
                            recipients: Recipients::Players(Whose::Own),
                            effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                            duration: Duration::OpponentsNextTurn,
                            per: None,
                        },
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::Opponent,
                            recipients: Recipients::Players(Whose::Own),
                            effect: ContinuousEffect::CannotPlay(TrainerKind::Tool),
                            duration: Duration::OpponentsNextTurn,
                            per: None,
                        },
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::Opponent,
                            recipients: Recipients::Players(Whose::Own),
                            effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                            duration: Duration::OpponentsNextTurn,
                            per: None,
                        },
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::Opponent,
                            recipients: Recipients::Players(Whose::Own),
                            effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                            duration: Duration::OpponentsNextTurn,
                            per: None,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 全体 次の相手の番、このポケモンが、相手のポケモンからワザのダメージできぜつしたなら、ワザを使ったポケモンについているエネルギーを{n}個選び、トラッシュする。（値 1）
    Entry {
        key: "次の相手の番、このポケモンが、\
              相手のポケモンからワザのダメージできぜつしたなら、\
              ワザを使ったポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                    effect: Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::AttackUser),
                            filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            selection: Selection::Units(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 句 次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。
    Entry {
        key: "次の相手の番、このポケモンがきぜつしても、相手はサイドをとれない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 10）
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを10個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(10),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 12）
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを12個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(12),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 5）
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを5個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(5),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 6）
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを6個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(6),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 8）
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを8個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(8),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              受けたダメージと同じ数ぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: Expr::CountersReceived,
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::This,
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: Expr::CountersReceived,
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。
    Entry {
        key: "次の相手の番、このポケモンがワザのダメージを受けるとき、\
              自分はコインを1回投げる。\
              オモテなら、このポケモンはそのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AvoidAttackDamageOnHeads,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。（値 100）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+100」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: 100,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。（値 20）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+20」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: 20,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。（値 30）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+30」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: 30,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。（値 40）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+40」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: 40,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「+{n}」される。（値 50）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「+50」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: 50,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -100,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 100）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-100」される。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -100,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            ))
            .and(gx_attack()))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 10）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-10」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -10,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 40）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-40」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -40,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 50）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-50」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -50,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 60）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-60」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -60,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 80）
    Entry {
        key: "次の相手の番、このポケモンが受けるワザのダメージは「-80」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTaken {
                    amount: -80,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンが進化ポケモンから受けるワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "次の相手の番、\
              このポケモンが進化ポケモンから受けるワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -100,
                    from: AttackerKind::Evolved,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "次の相手の番、このポケモンのHPがまんたんの状態で、\
              このポケモンがワザのダメージを受けてきぜつするとき、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::SurviveAttack {
                    full_hp: true,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンの弱点は、すべてなくなる。
    Entry {
        key: "次の相手の番、このポケモンの弱点は、すべてなくなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoWeakness,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンの弱点は、すべてなくなる。
    Entry {
        key: "次の相手の番、このポケモンの弱点はなくなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoWeakness,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このポケモンは「{n}」以下のワザのダメージを受けない。（値 40）
    Entry {
        key: "次の相手の番、このポケモンは「40」以下のワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageOf {
                    size: DamageSize::AtMost(40),
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このポケモンは「{n}」以下のワザのダメージを受けない。（値 50）
    Entry {
        key: "次の相手の番、このポケモンは「50」以下のワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageOf {
                    size: DamageSize::AtMost(50),
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このポケモンは「{n}」以下のワザのダメージを受けない。（値 60）
    Entry {
        key: "次の相手の番、このポケモンは「60」以下のワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageOf {
                    size: DamageSize::AtMost(60),
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「TAGTEAM」のポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンは「TAGTEAM」のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::TagTeam)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「ウルトラビースト」）
    Entry {
        key: "次の相手の番、\
              このポケモンは「ウルトラビースト」からワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::UltraBeast)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージや効果を受けない。（値 「ポケモンEX」）
    Entry {
        key: "次の相手の番、\
              このポケモンは「ポケモンEX」からワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::OldEx,
                    )),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::OldEx,
                    )),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「ポケモンEX」）
    Entry {
        key: "次の相手の番、\
              このポケモンは「ポケモンEX」からワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::OldEx)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「ポケモンGX・EX」）
    Entry {
        key: "次の相手の番、\
              このポケモンは「ポケモンGX・EX」からワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::GxOrOldEx)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「ポケモンGX・EX」）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、\
              このポケモンは「ポケモンGX・EX」からワザのダメージを受けない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::GxOrOldEx)),
                Duration::OpponentsNextTurn,
            ))
            .and(gx_attack()))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「ポケモンVMAX」）
    Entry {
        key: "次の相手の番、\
              このポケモンは「ポケモンVMAX」からワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::VMax)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 「古代」のポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンは「古代」のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::Ancient)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは進化ポケモンからワザのダメージを受けない。
    Entry {
        key: "次の相手の番、\
              このポケモンは「進化ポケモン」からワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::Evolved),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。
    Entry {
        key: "次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::Basic),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。\
              次の自分の番、このポケモンは「{card_name}」が使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamageFrom(AttackerKind::Basic),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::CannotUseAttack(p.attack(0)?),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このポケモンはたねポケモン（無色ポケモンをのぞく）からワザのダメージを受けない。
    Entry {
        key: "次の相手の番、\
              このポケモンはたねポケモン（無色ポケモンをのぞく）からワザのダメージを受\
              けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::BasicExceptColorless),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 やけどのポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンはやけどのポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::InCondition(
                    SpecialCondition::Burned,
                )),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージや効果を受けない。（値 ドラゴンポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンはドラゴンポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::OfType(
                        EnergyType::Dragon,
                    )),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::OfType(
                        EnergyType::Dragon,
                    )),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 ドラゴンポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンはドラゴンポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::OfType(EnergyType::Dragon)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    // 規則 〜なら、：前の自分の番に、自分のポケモンが「{card_name}」を使っていた ＋ 句 このワザは使えない。
    Entry {
        key: "次の相手の番、このポケモンはワザのダメージや効果を受けない。\
              前の自分の番に、\
              自分のポケモンが「{card_name}」を使っていたなら、\
              このワザは使えない。",
        build: |p| {
            Ok(usable_when(Cond::Not(Box::new(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Any,
                attack: Some(p.card_name(0)?.to_owned()),
            })))
            .and(effects(Effect::seq([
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
            ]))))
        },
    },
    // 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、このポケモンはワザのダメージや効果を受けない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ]))
            .and(gx_attack()))
        },
    },
    // 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "次の相手の番、このポケモンはワザのダメージや効果を受けない。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ]))
            .and(vstar_power()))
        },
    },
    // 句 次の相手の番、このポケモンはワザのダメージを受けない。
    // 規則 〜なら、：前の自分の番に、自分のポケモンが「{card_name}」を使っていた ＋ 句 このワザは使えない。
    Entry {
        key: "次の相手の番、このポケモンはワザのダメージを受けない。\
              前の自分の番に、\
              自分のポケモンが「{card_name}」を使っていたなら、\
              このワザは使えない。",
        build: |p| {
            Ok(usable_when(Cond::Not(Box::new(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Any,
                attack: Some(p.card_name(0)?.to_owned()),
            })))
            .and(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                Duration::OpponentsNextTurn,
            ))))
        },
    },
    // 句 次の相手の番、このポケモンはワザのダメージを受けない。
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "次の相手の番、このポケモンはワザのダメージを受けない。\
              次の自分の番、このポケモンは「{card_name}」を使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::CannotUseAttack(p.attack(0)?),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このポケモンはワザのダメージを受けない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、このポケモンはワザのダメージを受けない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                Duration::OpponentsNextTurn,
            ))
            .and(gx_attack()))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージや効果を受けない。（値 特性を持つポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンは特性を持つポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithAbility),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithAbility),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このポケモンは{attacker}からワザのダメージを受けない。（値 特性を持つポケモン）
    Entry {
        key: "次の相手の番、\
              このポケモンは特性を持つポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithAbility),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このポケモンは特性を持つポケモン（「{card_name}」をのぞく）からワザのダメージを受けない。
    Entry {
        key: "次の相手の番、\
              このポケモンは特性を持つポケモン（「{card_name}」をのぞく）か\
              らワザのダメージを受けない。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithAbilityExcept(p.card(0)?)),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは特殊状態にならない。
    Entry {
        key: "次の相手の番、このポケモンは特殊状態にならない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoCondition(ConditionImmunity::All),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは相手のポケモンが使うワザの効果を受けない。
    Entry {
        key: "次の相手の番、このポケモンは相手のポケモンが使うワザの効果を受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このポケモンは進化ポケモンからワザのダメージを受けない。
    Entry {
        key: "次の相手の番、このポケモンは進化ポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::Evolved),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 「ポケモンEX」）
    Entry {
        key: "次の相手の番、このワザを受けた「ポケモンEX」は、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::OldEx),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 「ポケモンV」）
    Entry {
        key: "次の相手の番、このワザを受けた「ポケモンV」は、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::V),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 「ポケモンV・GX」）
    Entry {
        key: "次の相手の番、このワザを受けた「ポケモンV・GX」は、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::VOrGx),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 たねポケモン）
    Entry {
        key: "次の相手の番、このワザを受けたたねポケモンは、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::OfStage(Stage::Basic),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。
    // 規則 注記 ウラならそのワザは失敗。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンがワザを使うとき、\
              相手はコインを1回投げる。ウラならそのワザは失敗。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::AttackNeedsHeads,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを2回投げる。
    // 規則 注記 1回でもウラなら、そのワザは失敗。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンがワザを使うとき、\
              相手はコインを2回投げる。1回でもウラなら、そのワザは失敗。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::AttackNeedsHeads,
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::AttackNeedsHeads,
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。（値 1）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンが使うワザに必要なエネルギーは、\
              無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::AttackCost(1),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「+{n}」される。（値 30）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「+30」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: 30,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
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
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 10）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-10」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -10,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 150）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-150」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -150,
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
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 60）
    Entry {
        key: "次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-60」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageDealt {
                    amount: -60,
                    when: DamageCondition::Always,
                },
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、そのポケモンにダメカンを{n}個のせる。（値 6）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンに、\
              相手が手札からエネルギーをつけたなら、\
              そのポケモンにダメカンを6個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                    effect: Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(6),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、そのポケモンを{condition}にする。（値 ねむり）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンに、\
              相手が手札からエネルギーをつけたなら、そのポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                    effect: Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、相手の番は終わる。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンに、\
              相手が手札からエネルギーをつけたなら、相手の番は終わる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                    effect: Effect::EndTurn,
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけるたび、そのポケモンにダメカンを{n}個のせる。（値 8）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンに、\
              相手が手札からエネルギーをつけるたび、\
              そのポケモンにダメカンを8個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                    effect: Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(8),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンのHPは、回復しない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンのHPは、回復しない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::NoHeal,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::Cannot(PokemonAction::Retreat),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 100）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、にげられない。\
              次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+100」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::DamageTaken {
                        amount: 100,
                        when: DamageCondition::Always,
                    },
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 120）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、にげられない。\
              次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+120」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::DamageTaken {
                        amount: 120,
                        when: DamageCondition::Always,
                    },
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 90）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、にげられない。\
              次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+90」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::DamageTaken {
                        amount: 90,
                        when: DamageCondition::Always,
                    },
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、{n}個ぶん多くなる。（値 1）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、にげるためのエネルギーが、\
              1個ぶん多くなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::RetreatCost(1),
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
    // 句 次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーとにげるためのエネルギーが、それぞれ無色エネルギー{n}個ぶん多くなる。（値 1）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              ワザに必要なエネルギーとにげるために必要なエネルギーが、\
              それぞれ無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::AttackCost(1),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::RetreatCost(1),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーとにげるためのエネルギーが、それぞれ無色エネルギー{n}個ぶん多くなる。（値 1）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              ワザに必要なエネルギーとにげるためのエネルギーが、\
              それぞれ無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::AttackCost(1),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::RetreatCost(1),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。（値 2）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーが、\
              無色エネルギー2個ぶん多くなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::AttackCost(2),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザを使うためのエネルギーとにげるためのエネルギーが、それぞれ無色エネルギー{n}個ぶん多くなる。（値 1）
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              ワザを使うためのエネルギーとにげるためのエネルギーが、\
              それぞれ無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::AttackCost(1),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::RetreatCost(1),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、ワザを使えない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、手札から出すエネルギーをつけられない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              手札からエネルギーを出してつけられない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::NoEnergyFromHand,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンは、手札から出すポケモンに進化できない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              手札からポケモンを出して進化できない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::CannotEvolveByHand,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、手札から出すエネルギーをつけられない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              手札から出すエネルギーをつけられない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::NoEnergyFromHand,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンは、手札から出すポケモンに進化できない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              手札から出すポケモンに進化できない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::CannotEvolveByHand,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 全体 次の相手の番、このワザを受けたポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。
    Entry {
        key: "次の相手の番、このワザを受けたポケモンは、\
              相手が手札からグッズまたはサポートを出して使ったとき、\
              その効果を受けない。",
        build: |_| {
            Ok(effects(Effect::seq([
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::NoOwnersTrainerEffects(TrainerKind::Item),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::NoOwnersTrainerEffects(TrainerKind::Supporter),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 次の相手の番、このワザを受けた{type}または{type}ポケモンは、ワザが使えない。（値 悪、フェアリー）
    Entry {
        key: "次の相手の番、このワザを受けた悪またはフェアリーポケモンは、\
              ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Matches(
                    Target::Active(PlayerSpec::Opponent),
                    PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Darkness),
                        or_type: Some(EnergyType::Fairy),
                        ..PokemonTraits::default()
                    }),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 「ポケモンEX」）
    Entry {
        key: "次の相手の番、このワザを受けた相手の「ポケモンEX」は、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::OldEx),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 「ポケモンEX」）
    Entry {
        key: "次の相手の番、このワザを受けた相手の「ポケモンEX」は、ワザを使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::OldEx),
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。
    // 規則 注記 ウラならそのワザは失敗。
    Entry {
        key: "次の相手の番、このワザを受けた相手のバトルポケモンがワザを使うとき、\
              相手はコインを1回投げる。ウラならそのワザは失敗。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::AttackNeedsHeads,
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "次の相手の番、\
              このワザを受けた相手のバトルポケモンが使うワザのダメージは「-20」され\
              る。",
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
              このワザを受けた相手のバトルポケモンが使うワザのダメージは「-30」され\
              る。",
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
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "次の相手の番、このワザを受けた相手のバトルポケモンは、にげられない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::Cannot(PokemonAction::Retreat),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "次の相手の番、このワザを受けた相手のバトルポケモンは、ワザを使えない。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OpponentsNextTurn,
            )))
        },
    },
    // 句 次の相手の番、このワザを受けた{kind}は、ワザが使えない。（値 進化ポケモン）
    Entry {
        key: "次の相手の番、このワザを受けた進化ポケモンは、ワザが使えない。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Or(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage1),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Mega),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Break),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VMax),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::VStar),
                    ),
                ]),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            )))
        },
    },
    // 全体 次の相手の番、ついているエネルギーが{n}個以下のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）（値 2）
    Entry {
        key: "次の相手の番、ついているエネルギーが2個以下のポケモン全員は、\
              ワザが使えない。（新しく場に出したポケモンもふくむ。）",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .with_energy(EnergyFilter::AtMost(2)),
                ),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 全体 次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。
    Entry {
        key: "次の相手の番、相手が投げるコインは、すべてウラとしてあつかう。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CoinsAreTails,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手のポケモン全員は、ワザが使えない。
    // 規則 注記 （新しく出したポケモンも含む。）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、相手のポケモン全員はワザが使えない。\
              （新しく出したポケモンも含む。\
              ）［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .and(gx_attack()))
        },
    },
    // 句 次の相手の番、相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられず「スタジアム」も出せない。
    Entry {
        key: "次の相手の番、相手は手札から、\
              「ポケモンのどうぐ」「特殊エネルギー」を出してつけられず「スタジアム」も\
              出せない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Tool),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotAttachSpecialEnergy,
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 全体 次の相手の番、相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられない。
    Entry {
        key: "次の相手の番、相手は手札から、\
              「ポケモンのどうぐ」「特殊エネルギー」を出してつけられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Tool),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotAttachSpecialEnergy,
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 句 次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。
    Entry {
        key: "次の相手の番、相手は手札から、\
              「特殊エネルギー」を出してつけられず「スタジアム」も出せない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotAttachSpecialEnergy,
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "次の相手の番、相手は手札から「グッズ」を出して使えない。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手は手札からサポートを出して使えない。
    Entry {
        key: "次の相手の番、相手は手札から「サポート」を出して使えない。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 全体 次の相手の番、相手は手札からカードを出して使えない。追加で{type}エネルギーが{n}個ついているなら、おたがいのプレイヤーは、それぞれの手札が{n}枚になるように、山札を引く。（値 超、1、7）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、相手は手札からカードを出して使えない。\
              追加で超エネルギーが1個ついているなら、おたがいのプレイヤーは、\
              それぞれの手札が7枚になるように、山札を引く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlayFromHand,
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::when(
                    Cond::Compare(Expr::EnergiesOverCostOf(EnergyType::Psychic), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: sub(
                                n(7),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                        },
                        Effect::Draw {
                            player: PlayerSpec::Opponent,
                            count: sub(
                                n(7),
                                Expr::CardsIn {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                            ),
                        },
                    ]),
                ),
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 次の相手の番、相手は手札からカードを出して使えない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、相手は手札からカードを出して使えない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlayFromHand,
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .and(gx_attack()))
        },
    },
    // 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "次の相手の番、相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手は手札からサポートを出して使えない。
    Entry {
        key: "次の相手の番、相手は手札からサポートを出して使えない。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手は手札からスタジアムを出せない。
    Entry {
        key: "次の相手の番、相手は手札からスタジアムを出せない。",
        build: |_| {
            Ok(effects(Effect::seq([Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                duration: Duration::OpponentsNextTurn,
                per: None,
            }])))
        },
    },
    // 全体 次の相手の番、相手は手札からトレーナーズを出して使うたび、使う前にコインを1回投げる。ウラなら、そのカードは使ったことにならず、トラッシュする。
    Entry {
        key: "次の相手の番、相手は手札からトレーナーズを出して使うたび、\
              使う前にコインを1回投げる。\
              ウラなら、そのカードは使ったことにならず、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::TrainersNeedHeads,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手は手札からトレーナーズを出して使うとき、コインを1回投げる。
    // 規則 注記 ウラなら、そのカードの効果は使えず、そのカードをトラッシュする。
    Entry {
        key: "次の相手の番、相手は手札からトレーナーズを出して使うとき、\
              コインを1回投げる。\
              ウラなら、そのカードの効果は使えず、そのカードをトラッシュする。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::TrainersNeedHeads,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手は手札からトレーナーズを出して使えない。
    // 規則 〜なら、：前の自分の番に、自分のポケモンが「{card_name}」を使っていた ＋ 句 このワザは使えない。
    Entry {
        key: "次の相手の番、相手は手札からトレーナーズを出して使えない。\
              前の自分の番に、\
              自分のポケモンが「{card_name}」を使っていたなら、\
              このワザは使えない。",
        build: |p| {
            Ok(usable_when(Cond::Not(Box::new(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Any,
                attack: Some(p.card_name(0)?.to_owned()),
            })))
            .and(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Tool),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
            ]))))
        },
    },
    // 句 次の相手の番、相手は手札からトレーナーズを出して使えない。
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 悪、5） ＋ 句 相手のバトルポケモンをきぜつさせる。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番、相手は手札からトレーナーズを出して使えない。\
              追加で悪エネルギーが5個ついているなら、\
              相手のバトルポケモンをきぜつさせる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::Compare(
                    Expr::EnergiesOverCostOf(EnergyType::Darkness),
                    Cmp::Ge,
                    n(5),
                ))),
                store: Var(0),
            })
            .and(effects(Effect::seq([
                Effect::seq([
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Tool),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                    Effect::ApplyContinuousToPlayer {
                        player: PlayerSpec::Opponent,
                        recipients: Recipients::Players(Whose::Own),
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                ]),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                ),
            ])))
            .and(gx_attack()))
        },
    },
    // 全体 次の相手の番、相手は手札からポケモンを出して進化させられない。
    Entry {
        key: "次の相手の番、相手は手札からポケモンを出して進化させられない。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotEvolveFromHand,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 全体 次の相手の番、相手は手札から特性を持つポケモンを場に出せない。
    Entry {
        key: "次の相手の番、相手は手札から特性を持つポケモンを場に出せない。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotPlayPokemonWithAbility { except: None },
                duration: Duration::OpponentsNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の相手の番、相手は手札から特殊エネルギーを出してつけられず、スタジアムも出せない。
    Entry {
        key: "次の相手の番、相手は手札から特殊エネルギーを出してつけられず、\
              スタジアムも出せない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotAttachSpecialEnergy,
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 句 次の相手の番、相手は手札から特殊エネルギーを出してつけられない。
    Entry {
        key: "次の相手の番、相手は手札から特殊エネルギーを出してつけられない。",
        build: |_| {
            Ok(effects(Effect::seq([Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::CannotAttachSpecialEnergy,
                duration: Duration::OpponentsNextTurn,
                per: None,
            }])))
        },
    },
    // 全体 次の相手の番、自分の「未来」のポケモン全員は、「ポケモンex」からワザのダメージを受けない。このポケモンがバトル場をはなれたら、この効果はなくなる。
    Entry {
        key: "次の相手の番、自分の「未来」のポケモン全員は、\
              「ポケモンex」からワザのダメージを受けない。\
              このポケモンがバトル場をはなれたら、この効果はなくなる。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Future)),
                ),
                effect: ContinuousEffect::NoAttackDamageFrom(AttackerKind::WithTag(CardTag::Ex)),
                duration: Duration::OpponentsNextTurnWhileUserActive,
                per: None,
            }))
        },
    },
    // 全体 次の相手の番、自分のポケモン全員は、相手の「ポケモンEX」からワザのダメージを受けない。このポケモンがバトル場をはなれたら、この効果はなくなる。
    Entry {
        key: "次の相手の番、自分のポケモン全員は、\
              相手の「ポケモンEX」からワザのダメージを受けない。\
              このポケモンがバトル場をはなれたら、この効果はなくなる。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::OldEx,
                )),
                duration: Duration::OpponentsNextTurnWhileUserActive,
                per: None,
            }))
        },
    },
    // 全体 次の相手の番の終わりに、このワザを受けたポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "次の相手の番の終わりに、このワザを受けたポケモンと、\
              ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番の終わりに、このワザを受けたポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "次の相手の番の終わりに、このワザを受けたポケモンと、\
              ついているカードをすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番の終わりに、このワザを受けたポケモンにダメカンを{n}個のせる。（値 12）
    Entry {
        key: "次の相手の番の終わりに、\
              このワザを受けたポケモンにダメカンを12個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(12),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 全体 次の相手の番の終わりに、このワザを受けたポケモンにダメカンを{n}個のせる。（値 9）
    Entry {
        key: "次の相手の番の終わりに、このワザを受けたポケモンにダメカンを9個のせる。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(9),
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 句 次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。
    Entry {
        key: "次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::KnockOut {
                        target: Target::This,
                    },
                }),
                duration: Duration::OpponentsNextTurn,
            }))
        },
    },
    // 句 次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 超、1） ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 相手のバトルポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。\
              追加で超エネルギーが1個ついているなら、\
              相手のバトルポケモンについているエネルギーを、すべてトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::Compare(
                    Expr::EnergiesOverCostOf(EnergyType::Psychic),
                    Cmp::Ge,
                    n(1),
                ))),
                store: Var(1),
            })
            .and(effects(Effect::seq([
                Effect::Listen {
                    target: Target::Active(PlayerSpec::Opponent),
                    trigger: Box::new(Trigger {
                        when: TriggerWhen::EndOfTurn(Whose::Opponent),
                        effect: Effect::KnockOut {
                            target: Target::This,
                        },
                    }),
                    duration: Duration::OpponentsNextTurn,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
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
            .and(gx_attack()))
        },
    },
    // 全体 次の相手の番の終わりまで、おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、すべてなくなる。（新しく場に出したカードもふくむ。）
    Entry {
        key: "次の相手の番の終わりまで、\
              おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、\
              すべてなくなる。（新しく場に出したカードもふくむ。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::NegateTools,
                    duration: Duration::UntilEndOfOpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::NegateTools,
                    duration: Duration::UntilEndOfOpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Players(Whose::Both),
                    effect: ContinuousEffect::NegateStadiums,
                    duration: Duration::UntilEndOfOpponentsNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 全体 次の相手の番の終わりまで、相手の場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。（新しく場に出したカードもふくむ。）
    Entry {
        key: "次の相手の番の終わりまで、\
              相手の場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。\
              （新しく場に出したカードもふくむ。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::NegateAbilities,
                    duration: Duration::UntilEndOfOpponentsNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::Any),
                    duration: Duration::UntilEndOfOpponentsNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 全体 次の自分の番、このポケモンが「{card_name}」で投げるコインの数は{n}回になる。（値 6）
    Entry {
        key: "次の自分の番、\
              このポケモンが「{card_name}」で投げるコインの数は6回になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::CoinsOfAttack {
                    attack: attack_name(p.card_name(0)?)?,
                    count: 6,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 100）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+100」され\
              る。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(100),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 20）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+20」される\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(20),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 30）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+30」される\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(30),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 40）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+40」される\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(40),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 50）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+50」される\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(50),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 60）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+60」される\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(60),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 70）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+70」される\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(70),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 120）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「120」になる\
              。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(120),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 40）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「40」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(40),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 50）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「50」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(50),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 60）
    Entry {
        key: "次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「60」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(60),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 100）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+100」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(100),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 120）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+120」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(120),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 150）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+150」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(150),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(20),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 60）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+60」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(60),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 80）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+80」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(80),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 90）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+90」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(90),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 120）
    Entry {
        key: "次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「＋120」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageToOpponentsActive(120),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザのダメージは「+{n}」される。（値 20）
    Entry {
        key: "次の自分の番、このポケモンが使うワザのダメージは「+20」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageDealt {
                    amount: 20,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザのダメージは「+{n}」される。（値 30）
    Entry {
        key: "次の自分の番、このポケモンが使うワザのダメージは「+30」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageDealt {
                    amount: 30,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザのダメージは「+{n}」される。（値 40）
    Entry {
        key: "次の自分の番、このポケモンが使うワザのダメージは「+40」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageDealt {
                    amount: 40,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザのダメージは「+{n}」される。（値 50）
    Entry {
        key: "次の自分の番、このポケモンが使うワザのダメージは「+50」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageDealt {
                    amount: 50,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンが使うワザのダメージは「+{n}」される。（値 80）
    Entry {
        key: "次の自分の番、このポケモンが使うワザのダメージは「+80」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::DamageDealt {
                    amount: 80,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 100）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+100」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(100),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 140）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+140」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(140),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 150）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+150」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(150),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 50）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+50」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(50),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 60）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+60」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(60),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 70）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+70」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(70),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 80）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+80」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(80),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 90）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「+90」される。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::More(90),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 100）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「100」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(100),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 120）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「120」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(120),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 240）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「240」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(240),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 60）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「60」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(60),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 80）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「80」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(80),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「{n}」になる。（値 90）
    Entry {
        key: "次の自分の番、\
              このポケモンの「{card_name}」のダメージは「90」になる。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::AttackDamage {
                    attack: p.attack(0)?,
                    change: BaseDamageChange::Become(90),
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "次の自分の番、このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::NoRetreatCost,
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "次の自分の番、このポケモンは「{card_name}」が使えない。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::CannotUseAttack(p.attack(0)?),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "次の自分の番、このポケモンは「{card_name}」を使えない。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::CannotUseAttack(p.attack(0)?),
                Duration::OwnNextTurn,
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
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "次の自分の番、このポケモンはワザを使えない。",
        build: |_| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::Cannot(PokemonAction::Attack),
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンがきぜつしたとき、サイドを{n}枚多くとる。（値 1）
    Entry {
        key: "次の自分の番、このワザを受けたポケモンがきぜつしたとき、\
              サイドを1枚多くとる。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::PrizesTaken {
                    amount: 1,
                    when: KnockOutCondition::Any,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンがきぜつしたとき、サイドを{n}枚多くとる。（値 2）
    Entry {
        key: "次の自分の番、このワザを受けたポケモンがきぜつしたとき、\
              サイドを2枚多くとる。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::PrizesTaken {
                    amount: 2,
                    when: KnockOutCondition::Any,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 20）
    Entry {
        key: "次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+20」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageTaken {
                    amount: 20,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 30）
    Entry {
        key: "次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+30」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageTaken {
                    amount: 30,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 50）
    Entry {
        key: "次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+50」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageTaken {
                    amount: 50,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンが受けるワザのダメージは「+{n}」される。（値 60）
    Entry {
        key: "次の自分の番、\
              このワザを受けたポケモンが受けるワザのダメージは「+60」される。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::DamageTaken {
                    amount: 60,
                    when: DamageCondition::Always,
                },
                Duration::OwnNextTurn,
            )))
        },
    },
    // 全体 次の自分の番、このワザを受けたポケモンは、「れんげき」のポケモンからワザのダメージを受けたらきぜつする。
    Entry {
        key: "次の自分の番、このワザを受けたポケモンは、\
              「れんげき」のポケモンからワザのダメージを受けたらきぜつする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::when(
                        Cond::Matches(
                            Target::AttackUser,
                            PokemonFilter::WithTag(CardTag::RapidStrike),
                        ),
                        Effect::KnockOut {
                            target: Target::This,
                        },
                    ),
                }),
                duration: Duration::OwnNextTurn,
            }))
        },
    },
    // 句 次の自分の番、このワザを受けたポケモンは、ワザのダメージを受けたらきぜつする。
    Entry {
        key: "次の自分の番、このワザを受けたポケモンは、\
              ワザのダメージを受けたらきぜつする。",
        build: |_| {
            Ok(effects(Effect::Listen {
                target: Target::Active(PlayerSpec::Opponent),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::KnockOut {
                        target: Target::This,
                    },
                }),
                duration: Duration::OwnNextTurn,
            }))
        },
    },
    // 句 次の自分の番、自分のポケモン全員は、ワザが使えない。
    // 規則 注記 （新しく場に出したポケモンもふくむ。）
    Entry {
        key: "次の自分の番、自分のポケモン全員は、ワザが使えない。\
              （新しく場に出したポケモンもふくむ。）",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OwnNextTurn,
                per: None,
            }))
        },
    },
    // 全体 次の自分の番、自分のポケモン全員はワザが使えない。（新しく出したポケモンも含む。）
    Entry {
        key: "次の自分の番、自分のポケモン全員はワザが使えない。\
              （新しく出したポケモンも含む。）",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                duration: Duration::OwnNextTurn,
                per: None,
            }))
        },
    },
    // 全体 次の自分の番、自分は、手札からエネルギーを何枚でもポケモンにつけられる。
    Entry {
        key: "次の自分の番、自分は、手札からエネルギーを何枚でもポケモンにつけられる。",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::AnyNumberOfEnergiesFromHand,
                duration: Duration::OwnNextTurn,
                per: None,
            }))
        },
    },
    // 全体 次の自分の番、{type}または{type}ポケモンがワザを使うためのエネルギーは、すべてなくなる。（新しく出したポケモンも含む。）（値 草、炎）
    Entry {
        key: "次の自分の番、草または炎ポケモンが使うワザに必要なエネルギーは、\
              すべてなくなる。（新しく出したポケモンも含む。）",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_either_type(EnergyType::Grass, EnergyType::Fire),
                ),
                effect: ContinuousEffect::NoAttackCost,
                duration: Duration::OwnNextTurn,
                per: None,
            }))
        },
    },
    // 句 次の自分の番の終わりまで、おたがいのプレイヤーは、手札からサポートを出して使えずスタジアムも出せない。
    Entry {
        key: "次の自分の番の終わりまで、おたがいのプレイヤーは、\
              手札からサポートを出して使えずスタジアムも出せない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                    duration: Duration::UntilEndOfOwnNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::UntilEndOfOwnNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                    duration: Duration::UntilEndOfOwnNextTurn,
                    per: None,
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::UntilEndOfOwnNextTurn,
                    per: None,
                },
            ])))
        },
    },
    // 句 次の自分の番の終わりまで、このワザを受けたポケモンが持つ特性はなくなる。
    Entry {
        key: "次の自分の番の終わりまで、このワザを受けたポケモンが持つ特性はなくなる。",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::NegateAbilities,
                Duration::UntilEndOfOwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番の終わりまで、このワザを受けたポケモンの弱点は{type}タイプになる。（値 悪）
    // 規則 注記 弱点は「×2」でダメージ計算をする。
    Entry {
        key: "次の自分の番の終わりまで、\
              このワザを受けたポケモンの弱点は悪タイプになる。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::WeaknessType(EnergyType::Darkness),
                Duration::UntilEndOfOwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番の終わりまで、このワザを受けたポケモンの弱点は{type}タイプになる。（値 無色）
    // 規則 注記 弱点は「×2」でダメージ計算をする。
    Entry {
        key: "次の自分の番の終わりまで、\
              このワザを受けたポケモンの弱点は無色タイプになる。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::WeaknessType(EnergyType::Colorless),
                Duration::UntilEndOfOwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番の終わりまで、このワザを受けたポケモンの弱点は{type}タイプになる。（値 超）
    // 規則 注記 弱点は「×2」でダメージ計算をする。
    Entry {
        key: "次の自分の番の終わりまで、\
              このワザを受けたポケモンの弱点は超タイプになる。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::WeaknessType(EnergyType::Psychic),
                Duration::UntilEndOfOwnNextTurn,
            )))
        },
    },
    // 句 次の自分の番の終わりまで、このワザを受けたポケモンの弱点は{type}タイプになる。（値 雷）
    // 規則 注記 弱点は「×2」でダメージ計算をする。
    Entry {
        key: "次の自分の番の終わりまで、\
              このワザを受けたポケモンの弱点は雷タイプになる。\
              ［弱点は「×2」でダメージ計算をする。］",
        build: |_| {
            Ok(effects(continuous(
                Target::Active(PlayerSpec::Opponent),
                ContinuousEffect::WeaknessType(EnergyType::Lightning),
                Duration::UntilEndOfOwnNextTurn,
            )))
        },
    },
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 1） ＋ 句 次の相手の番、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "追加でエネルギーが1個ついているなら、次の相手の番、\
              このポケモンがワザのダメージを受けてきぜつするとき、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::EnergiesOverCost(1),
                continuous(
                    Target::This,
                    ContinuousEffect::SurviveAttack {
                        full_hp: false,
                        when: DamageCondition::Always,
                    },
                    Duration::OpponentsNextTurn,
                ),
            ))
            .and(gx_attack()))
        },
    },
];
