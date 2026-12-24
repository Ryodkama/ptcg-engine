//! 自動で組み立てたワザの登録：特殊状態、回復、ダメカンの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, Destination, Duration, Effect,
    EnergyType, Expr, Flips, Hp, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup,
    PokemonTag, Recipients, Selection, SpecialCondition, Target, TrainerKind, Var, Whose,
};

use super::{continuous, n, optional, owned_by, sub};
use crate::registry::{AttackText, Entry, effects};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 おたがいの場のポケモン（このポケモンをのぞく）の中から、残りHPが一番少ないポケモンを{n}匹選び、きぜつさせる。（値 1）
    Entry {
        key: "おたがいの場のポケモン（このポケモンをのぞく）の中から、\
              残りHPが一番少ないポケモンを1匹選び、きぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::BothFields,
                    filter: PokemonFilter::LeastRemainingHpExceptThis,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::KnockOut {
                    target: Target::Chosen(Var(0)),
                },
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Exactly(n(2)), Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のバトルポケモンをマヒにする。",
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
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 {who}に、ダメカンを{n}個のせる。（値 12、相手のポケモン1匹）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のポケモン1匹に、ダメカンを12個のせる。",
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
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: n(12),
                    },
                ]),
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 10、このポケモン）
    Entry {
        key: "このポケモンのHPを「10」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(10),
            }))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 20、このポケモン）
    Entry {
        key: "このポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(20),
            }))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(30),
            }))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 40、このポケモン）
    Entry {
        key: "このポケモンのHPを「40」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(40),
            }))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 50、このポケモン）
    Entry {
        key: "このポケモンのHPを「50」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(50),
            }))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 50、このポケモン）
    // 句 次の自分の番、このポケモンはにげられない。
    Entry {
        key: "このポケモンのHPを「50」回復する。\
              次の自分の番、このポケモンはにげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(50),
                },
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    // 句 次の自分の番、このポケモンはにげられない。
    Entry {
        key: "このポケモンのHPを「60」回復する。\
              次の自分の番、このポケモンはにげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(60),
                },
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "このポケモンの特殊状態を、すべて回復する。",
        build: |_| {
            Ok(effects(Effect::RecoverConditions {
                target: Target::This,
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "このポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Confused,
            )))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "このポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Asleep,
            )))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "このポケモンをねむりにする。このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    Entry {
        key: "このポケモンをねむりにする。このポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Heal {
                    target: Target::This,
                    amount: n(60),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "このポケモンをねむりにする。自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "このポケモンをねむりにする。自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(6),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 やけど、このポケモン）
    Entry {
        key: "このポケモンをやけどにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Burned,
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、雷エネルギー） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーを2個トラッシュし、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ]))))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(30),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくとこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Poisoned,
                        ),
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Confused,
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくとマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Poisoned,
                        ),
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Paralyzed,
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくとマヒにする。\
              ウラなら、相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::FlipCoins {
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::seq([
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Poisoned,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Paralyzed,
                            ),
                        ]),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Burned,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    ),
                ),
            ])))
        },
    },
    // 句 ダメカン{n}個を、相手のベンチポケモンに好きなようにのせる。（値 2）
    Entry {
        key: "ダメカン2個を、相手のベンチポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Bench(PlayerSpec::Opponent),
                n(2),
                Var(0),
            )))
        },
    },
    // 句 ダメカン{n}個を、相手のベンチポケモンに好きなようにのせる。（値 3）
    Entry {
        key: "ダメカン3個を、相手のベンチポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Bench(PlayerSpec::Opponent),
                n(3),
                Var(0),
            )))
        },
    },
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 3）
    Entry {
        key: "ダメカン3個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                n(3),
                Var(0),
            )))
        },
    },
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 4）
    Entry {
        key: "ダメカン4個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                n(4),
                Var(0),
            )))
        },
    },
    // 句 ダメカン{n}個を、相手のベンチポケモンに好きなようにのせる。（値 5）
    Entry {
        key: "ダメカン5個を、相手のベンチポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Bench(PlayerSpec::Opponent),
                n(5),
                Var(0),
            )))
        },
    },
    // 句 ダメカン{n}個を、相手のベンチポケモンに好きなようにのせる。（値 6）
    Entry {
        key: "ダメカン6個を、相手のベンチポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Bench(PlayerSpec::Opponent),
                n(6),
                Var(0),
            )))
        },
    },
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 8）
    Entry {
        key: "ダメカン8個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                n(8),
                Var(0),
            )))
        },
    },
    // 句 ダメカンが{n}個のっている相手のポケモンを{n}匹選び、きぜつさせる。（値 6、1）
    Entry {
        key: "ダメカンが6個のっている相手のポケモンを1匹選び、きぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithDamageCounters(6),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::KnockOut {
                    target: Target::Chosen(Var(0)),
                },
            ])))
        },
    },
    // 規則 〜なら、：後攻プレイヤーの最初の番 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "後攻プレイヤーの最初の番なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::SecondPlayersFirstTurn,
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 句 残りHPが「{n}」以下の相手のポケモン全員を、それぞれきぜつさせる。（値 50）
    Entry {
        key: "残りHPが「50」以下の相手のポケモン全員を、それぞれきぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::RemainingHpAtMost(Hp(50)),
                    store: Var(0),
                },
                Effect::KnockOut {
                    target: Target::Chosen(Var(0)),
                },
            ])))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {who}に、ダメカンを{n}個のせる。（値 6、相手のベンチポケモン1匹）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、相手のベンチポケモン1匹に、\
              ダメカンを6個のせる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(Target::Active(PlayerSpec::Opponent), None),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(6),
                    },
                ]),
            )))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンに、ダメカンを1個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(1),
            }))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンに、ダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(3),
            }))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 5、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンに、ダメカンを5個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(5),
            }))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 7、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンに、ダメカンを7個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(7),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Confused,
            )))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              次の相手の番、相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "相手のバトルポケモンをどくとこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のバトルポケモンをどくとこんらんにする。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ]),
                Effect::switch_own_active(Var(0)),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、ねむり）
    Entry {
        key: "相手のバトルポケモンをどくとねむりにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、やけど）
    Entry {
        key: "相手のバトルポケモンをどくとやけどにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、やけど）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のバトルポケモンをどくとやけどにする。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Burned,
                    ),
                ]),
                Effect::switch_own_active(Var(0)),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをどくにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Poisoned,
            )))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 16）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は16個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(16),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 2）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は2個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(2),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 4）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は4個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(4),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 6）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は6個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(6),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 8）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は8個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(8),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              次の自分の番、このポケモンは「{card_name}」が使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::CannotUseAttack(p.attack(0)?),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Asleep,
            )))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 やけど、こんらん）
    Entry {
        key: "相手のバトルポケモンをやけどとこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Burned,
            )))
        },
    },
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "相手のバトルポケモンをやけどにする。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "相手のバトルポケモンをマヒにする。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のベンチポケモン1匹）
    Entry {
        key: "相手のベンチポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(2),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 5、相手のベンチポケモン1匹）
    Entry {
        key: "相手のベンチポケモン1匹に、ダメカンを5個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(5),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 13、相手のポケモン1匹）
    Entry {
        key: "相手のポケモン1匹に、ダメカンを13個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(13),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 1、相手のポケモン1匹）
    Entry {
        key: "相手のポケモン1匹に、ダメカンを1個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(1),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    Entry {
        key: "相手のポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(2),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のポケモン1匹）
    Entry {
        key: "相手のポケモン1匹に、ダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 5、相手のポケモン1匹）
    Entry {
        key: "相手のポケモン1匹に、ダメカンを5個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(5),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 9、相手のポケモン1匹）
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "相手のポケモン1匹に、ダメカンを9個のせる。\
              次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(9),
                    },
                ]),
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 自分のベンチの{kind}を{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。（値 1、「ロケット団のポケモン」）
    Entry {
        key: "自分のベンチの「ロケット団のポケモン」を1匹選び、\
              選んだポケモンにのっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(owned_by("ロケット団")?),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: Expr::DamageCounters(Target::Chosen(Var(0))),
                    store: Var(1),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(1)),
                },
            ])))
        },
    },
    // 句 自分のベンチの{kind}{n}匹のHPを「{n}」回復する。（値 1、100、「古代」のポケモン）
    Entry {
        key: "自分のベンチの「古代」のポケモン1匹のHPを「100」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::DamagedWithTag(PokemonTag::Ancient),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(100),
                },
            ])))
        },
    },
    // 句 自分のベンチの{kind}を{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。（値 1、「古代」のポケモン）
    Entry {
        key: "自分のベンチの「古代」のポケモンを1匹選び、\
              選んだポケモンにのっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(PokemonTag::Ancient),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: Expr::DamageCounters(Target::Chosen(Var(0))),
                    store: Var(1),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(1)),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 120、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモン1匹のHPを「120」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(120),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 20、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモン1匹のHPを「20」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(20),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 60、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモン1匹のHPを「60」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(60),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 80、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモン1匹のHPを「80」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(80),
                },
            ])))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 100、自分のベンチポケモン全員）
    Entry {
        key: "自分のベンチポケモン全員のHPを、それぞれ「100」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Bench(PlayerSpec::You),
                amount: n(100),
            }))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 20、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹のHPを「20」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(20),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹のHPを「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 40、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹のHPを「40」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(40),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 60、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹のHPを「60」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(60),
                },
            ])))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 10、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを、それぞれ「10」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(10),
            }))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 20、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(20),
            }))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(30),
            }))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 50、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを、それぞれ「50」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(50),
            }))
        },
    },
];
