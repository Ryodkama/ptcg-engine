//! 自動で組み立てたワザの登録：特殊状態、回復、ダメカンの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    BaseDamageChange, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, DamageSpec, Destination, Duration, Effect, EnergyFilter, EnergyType, Expr,
    Flips, Hp, KnockOutCondition, LastAttacker, PlayerSpec, PokemonAction, PokemonFilter,
    PokemonGroup, PokemonTraits, Recipients, Selection, SpecialCondition, Stage, Target,
    TrainerKind, Trigger, TriggerWhen, Var, Whose,
};

use super::{ability_named, add, continuous, min, mul, n, optional, owned_by, sub};
use crate::registry::{
    AttackText, Entry, also_damage, alternate_cost, before_damage, bonus_damage, effects,
    gx_attack, unprinted, usable_asleep, usable_when, vstar_power,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 「ポケモンのどうぐ」がついている相手のポケモン全員に、それぞれダメカンを{n}個のせる。（値 3）
    Entry {
        key: "「ポケモンのどうぐ」がついている相手のポケモン全員に、\
              それぞれダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_tool: true,
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 全体 おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。
    Entry {
        key: "おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::Active(PlayerSpec::You),
                    count: Expr::DamageCounters(Target::Active(PlayerSpec::You)),
                    store: Var(0),
                },
                Effect::RemoveDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    store: Var(1),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(0)),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::You),
                    count: Expr::Count(Var(1)),
                },
            ])))
        },
    },
    // 句 おたがいのバトルポケモンのHPを、それぞれ「{n}」回復する。（値 30）
    Entry {
        key: "おたがいのバトルポケモンのHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(30),
                },
                Effect::Heal {
                    target: Target::Active(PlayerSpec::Opponent),
                    amount: n(30),
                },
            ])))
        },
    },
    // 句 おたがいのバトルポケモンの残りHPが、それぞれ「{n}」になるように、ダメカンをのせる。（値 10）
    Entry {
        key: "おたがいのバトルポケモンの残りHPが、それぞれ「10」になるように、\
              ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: sub(
                        Expr::RemainingCounters(Target::Active(PlayerSpec::Opponent)),
                        n(1),
                    ),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::You),
                    count: sub(
                        Expr::RemainingCounters(Target::Active(PlayerSpec::You)),
                        n(1),
                    ),
                },
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 こんらん）
    Entry {
        key: "おたがいのバトルポケモンを、それぞれこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::You),
                    SpecialCondition::Confused,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "おたがいのバトルポケモンを、それぞれどくとこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::You),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::You),
                        SpecialCondition::Confused,
                    ),
                ]),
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
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 どく）
    Entry {
        key: "おたがいのバトルポケモンを、それぞれどくにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::You),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 ねむり）
    Entry {
        key: "おたがいのバトルポケモンを、それぞれねむりにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::Active(PlayerSpec::You), SpecialCondition::Asleep),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 ねむり）
    // 句 次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 100）
    Entry {
        key: "おたがいのバトルポケモンを、それぞれねむりにする。\
              次の自分の番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+100」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::You),
                        SpecialCondition::Asleep,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Asleep,
                    ),
                ]),
                continuous(
                    Target::This,
                    ContinuousEffect::DamageToOpponentsActive(100),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 こんらん）
    Entry {
        key: "おたがいのバトルポケモンをそれぞれこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::You),
                    SpecialCondition::Confused,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員に、それぞれダメカンを1個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::BothFields,
                count: n(1),
            }))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 20、おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::BothFields,
                amount: n(20),
            }))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::BothFields,
                amount: n(30),
            }))
        },
    },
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
    // 全体 おたがいの特性を持つポケモン全員に、それぞれダメカンを{n}個のせる。（値 6）
    Entry {
        key: "おたがいの特性を持つポケモン全員に、それぞれダメカンを6個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::BothFields,
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_ability: true,
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(6),
                },
            ])))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 10、おたがいのポケモン全員）
    Entry {
        key: "お互いの場にいるポケモン全員から、それぞれダメージカウンターを1つずつ、\
              とりのぞく。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::BothFields,
                amount: n(10),
            }))
        },
    },
    // 句 {count}×{n}個ぶんのダメカンを、相手のポケモンに好きなようにのせる。（値 2、このポケモンにのっているダメカンの数）
    Entry {
        key: "この「ガラルデスバーン」にのっているダメカンの数×2個ぶんのダメカンを、\
              相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                mul(Expr::DamageCounters(Target::This), n(2)),
                Var(0),
            )))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 こんらん）
    Entry {
        key: "このポケモンと相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::You),
                    SpecialCondition::Confused,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 ねむり）
    Entry {
        key: "このポケモンと相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::Active(PlayerSpec::You), SpecialCondition::Asleep),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、このポケモン）
    Entry {
        key: "このポケモンに、ダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::This,
                count: n(3),
            }))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              相手のバトルポケモンをマヒにする。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::Or(vec![
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 1、エネルギー） ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーを1個トラッシュし、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 1、エネルギー） ＋ 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーを1個トラッシュし、\
              相手のバトルポケモンをどくにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 8）
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、ダメカン8個を、\
              相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
                Effect::distribute_damage_counters(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    n(8),
                    Var(1),
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のバトルポケモンをどくとマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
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
            ])))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、エネルギー） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーを2個トラッシュし、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のバトルポケモンをやけどにする。",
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
                    SpecialCondition::Burned,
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
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 自分の{kind}全員のHPを、すべて回復する。（値 「テラスタル」のポケモン）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              自分の「テラスタル」のポケモン全員のHPを、すべて回復する。",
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
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::DamagedWithTag(CardTag::Terastal),
                        store: Var(1),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(1)),
                        amount: mul(Expr::DamageCounters(Target::Chosen(Var(1))), n(10)),
                    },
                ]),
            ])))
        },
    },
    // 全体 このポケモンについている{type}エネルギーを{n}個選び、ベンチポケモンにつけ替える。その後、つけ替えたポケモンのHPを「{n}」回復する。（値 フェアリー、1、50）
    Entry {
        key: "このポケモンについているフェアリーエネルギーを1個選び、\
              ベンチポケモンにつけ替える。\
              その後、つけ替えたポケモンのHPを「50」回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fairy),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                            Effect::Heal {
                                target: Target::Chosen(Var(1)),
                                amount: n(50),
                            },
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、水エネルギー） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンについている水エネルギーを2個トラッシュし、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Units(n(2)),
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
    // 規則 このポケモンについている{energy}を{n}個トラッシュし、（値 2、炎エネルギー） ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "このポケモンについている炎エネルギーを2個トラッシュし、\
              相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Units(n(2)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            ])))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 雷エネルギー） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュし、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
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
    // 句 このポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "このポケモンにのっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。\
              次の自分の番、このポケモンは「{card_name}」を使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::RemoveDamageCounters {
                        target: Target::This,
                        count: Expr::DamageCounters(Target::This),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: Expr::Count(Var(0)),
                    },
                ]),
                continuous(
                    Target::This,
                    ContinuousEffect::CannotUseAttack(p.attack(0)?),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンにのっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::This,
                    count: Expr::DamageCounters(Target::This),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(0)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 水） ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "このポケモンに水エネルギーがついているなら、\
              相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Water),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、\
              相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Fire),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーが{n}個ついている（値 草、2） ＋ 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    Entry {
        key: "このポケモンに草エネルギーが2個ついているなら、\
              このポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Grass),
                    Cmp::Ge,
                    n(2),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(60),
                },
            )))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 草） ＋ 句 {who}のHPを「{n}」回復する。（値 20、このポケモン）
    Entry {
        key: "このポケモンに草エネルギーがついているなら、\
              このポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Grass),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            )))
        },
    },
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "このポケモンのHPを、すべて回復する。\
              次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 草、1） ＋ 句 自分のトラッシュにあるカードをすべて山札にもどして切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンのHPを、すべて回復する。\
              追加で草エネルギーが1個ついているなら、\
              自分のトラッシュにあるカードをすべて山札にもどして切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::Compare(
                    Expr::EnergiesOverCostOf(EnergyType::Grass),
                    Cmp::Ge,
                    n(1),
                ))),
                store: Var(2),
            })
            .and(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::Any,
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        }
                        .and_then(Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        }),
                    ]),
                ),
            ])))
            .and(gx_attack()))
        },
    },
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンのHPを、すべて回復する。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: mul(Expr::DamageCounters(Target::This), n(10)),
            })
            .and(gx_attack()))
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
    // 句 {who}のHPを「{n}」回復する。（値 200、このポケモン）
    Entry {
        key: "このポケモンのHPを「200」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(200),
            }))
        },
    },
    // 句 このポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。（値 20）
    Entry {
        key: "このポケモンのHPを「20」回復し、特殊状態もすべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
                Effect::RecoverConditions {
                    target: Target::This,
                },
            ])))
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
    // 句 {who}のHPを「{n}」回復する。（値 20、このポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "このポケモンのHPを「20」回復する。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。（値 30）
    Entry {
        key: "このポケモンのHPを「30」回復し、特殊状態もすべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
                Effect::RecoverConditions {
                    target: Target::This,
                },
            ])))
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
    // 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンのHPを「30」回復する。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
                Effect::switch_own_active(Var(1)),
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "このポケモンのHPを「30」回復する。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "このポケモンのHPを「30」回復する。\
              次の相手の番、このワザを受けた相手のバトルポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    // 句 次の自分の番、このポケモンはにげられない。
    Entry {
        key: "このポケモンのHPを「30」回復する。\
              次の自分の番、このポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OwnNextTurn,
                ),
            ])))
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
    // 句 {who}のHPを「{n}」回復する。（値 40、このポケモン）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンのHPを「40」回復する。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(40),
                },
                Effect::switch_own_active(Var(1)),
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 40、このポケモン）
    // 句 次の自分の番、このポケモンはにげられない。
    Entry {
        key: "このポケモンのHPを「40」回復する。\
              次の自分の番、このポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(40),
                },
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OwnNextTurn,
                ),
            ])))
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
    Entry {
        key: "このポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::This,
                amount: n(60),
            }))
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
    // 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "このポケモンのHPを「60」回復する。\
              次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::This,
                    amount: n(60),
                },
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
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
    // 句 このポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "このポケモンの特殊状態をすべて回復する。",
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
    // 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    // 句 次の自分の番、このポケモンの「{card_name}」のダメージは「+{n}」される。（値 100）
    Entry {
        key: "このポケモンをこんらんにする。\
              次の自分の番、\
              このポケモンが使う「{card_name}」のダメージは「+100」され\
              る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Confused),
                continuous(
                    Target::This,
                    ContinuousEffect::AttackDamage {
                        attack: p.attack(0)?,
                        change: BaseDamageChange::More(100),
                    },
                    Duration::OwnNextTurn,
                ),
            ])))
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
    // 全体 このポケモンを{condition}にする。この{condition}で投げるコインは2回になり、すべてオモテが出ないと回復しない。（値 ねむり、ねむり）
    Entry {
        key: "このポケモンをねむりにする。\
              このねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::This,
                condition: SpecialCondition::Asleep,
                counters: Some(2),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 {who}のHPを「{n}」回復する。（値 20、このポケモン）
    Entry {
        key: "このポケモンをねむりにする。このポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            ])))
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
    // 句 {who}のHPを「{n}」回復する。（値 90、このポケモン）
    Entry {
        key: "このポケモンをねむりにする。このポケモンのHPを「90」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Heal {
                    target: Target::This,
                    amount: n(90),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    Entry {
        key: "このポケモンをねむりにする。このポケモンのHPをすべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 句 次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。
    Entry {
        key: "このポケモンをねむりにする。\
              次の相手の番の終わりに、このワザを受けた相手のポケモンはきぜつする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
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
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンをねむりにする。［対戦中、自分はGXワザを1回しか使えない。\
              ］",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::This,
                SpecialCondition::Asleep,
            ))
            .and(gx_attack()))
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
    // 全体 このポケモン以外の、おたがいの場のポケモン全員の中から、残りHPが一番少ないポケモンのうち1匹を選び、きぜつさせる。
    Entry {
        key: "このポケモン以外の、おたがいの場のポケモン全員の中から、\
              残りHPが一番少ないポケモンのうち1匹を選び、きぜつさせる。",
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
    // 句 このワザは、このポケモンが{condition}でも使える。（値 ねむり）
    // 規則 〜なら、：{who}が{condition}（値 ねむり、このポケモン） ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "このワザは、このポケモンがねむりでも使える。\
              このポケモンがねむりなら、30ダメージを追加。",
        build: |_| {
            Ok(usable_asleep().and(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::This,
                    Some(SpecialCondition::Asleep),
                ))),
                n(30),
            ))))
        },
    },
    // 句 このワザは、このポケモンが{condition}でも使える。（値 ねむり）
    // 規則 〜なら、：{who}が{condition}（値 ねむり、このポケモン） ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "このワザは、このポケモンがねむりでも使える。\
              このポケモンがねむりなら、90ダメージを追加。",
        build: |_| {
            Ok(usable_asleep().and(bonus_damage(mul(
                Expr::Holds(Box::new(Cond::InCondition(
                    Target::This,
                    Some(SpecialCondition::Asleep),
                ))),
                n(90),
            ))))
        },
    },
    // 句 このワザは、このポケモンが{condition}なら、使える。（値 ねむり）
    // 規則 〜なら、：{who}が{condition}でない（値 ねむり、このポケモン） ＋ 句 このワザは失敗。
    Entry {
        key: "このワザは、このポケモンがねむりなら、使える。\
              このポケモンがねむりでないなら、このワザは失敗。",
        build: |_| {
            Ok(usable_asleep().and(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::InCondition(
                    Target::This,
                    Some(SpecialCondition::Asleep),
                ))),
                Effect::FailAttack,
            ))))
        },
    },
    // 全体 このワザは、このポケモンが特殊状態なら、このワザを使うためのエネルギーがこのポケモンについていなくても、使える。
    Entry {
        key: "このワザは、このポケモンが特殊状態なら、\
              このワザを使うためのエネルギーがこのポケモンについていなくても、使える。",
        build: |_| Ok(alternate_cost(Cond::InCondition(Target::This, None), [])),
    },
    // 句 このワザは、このポケモンにダメカンがのっているときにしか使えない。
    // 句 おたがいのバトルポケモンをきぜつさせる。
    Entry {
        key: "このワザは、このポケモンにダメカンがのっているときにしか使えない。\
              おたがいのバトルポケモンをきぜつさせる。",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::DamageCounters(Target::This),
                Cmp::Ge,
                n(1),
            ))
            .and(effects(Effect::seq([
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::You),
                },
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ]))))
        },
    },
    // 全体 このワザは、このポケモンにダメカンがのっているなら、{type}エネルギー{n}個で使える。（値 悪、1）
    Entry {
        key: "このワザは、このポケモンにダメカンがのっているなら、\
              悪エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(1)),
                [EnergyType::Darkness],
            ))
        },
    },
    // 全体 このワザは、このポケモンにダメカンがのっているなら、{type}エネルギー{n}個で使える。（値 水、1）
    Entry {
        key: "このワザは、このポケモンにダメカンがのっているなら、\
              水エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(1)),
                [EnergyType::Water],
            ))
        },
    },
    // 全体 このワザは、このポケモンにダメカンがのっているなら、{type}エネルギー{n}個で使える。（値 闘、1）
    Entry {
        key: "このワザは、このポケモンにダメカンがのっているなら、\
              闘エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(1)),
                [EnergyType::Fighting],
            ))
        },
    },
    // 全体 このワザは、このポケモンにダメカンがのっているなら、{type}エネルギー{n}個で使える。（値 雷、1）
    Entry {
        key: "このワザは、このポケモンにダメカンがのっているなら、\
              雷エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(1)),
                [EnergyType::Lightning],
            ))
        },
    },
    // 句 このワザは、相手のバトルポケモンが特殊状態なら、使える。
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このワザは、相手のバトルポケモンが特殊状態なら、使える。\
              相手のベンチポケモン1匹に、90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(usable_when(Cond::InCondition(
                Target::Active(PlayerSpec::Opponent),
                None,
            ))
            .and(before_damage(Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                filter: PokemonFilter::Any,
                selection: Selection::Exactly(n(1)),
                store: Var(0),
            }))
            .and(also_damage(Target::Chosen(Var(0)), 90))
            .and(unprinted()))
        },
    },
    // 全体 このワザを受けたポケモンがどくなら、ポケモンチェックのとき、そのどくでのせるダメカンの数が{n}個多くなる。（この効果は重なる。）（値 3）
    Entry {
        key: "このワザを受けたポケモンがどくなら、ポケモンチェックのとき、\
              そのどくでのせるダメカンの数が3個多くなる。（この効果は重なる。）",
        build: |_| {
            Ok(effects(Effect::MorePoisonCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: 3,
            }))
        },
    },
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    Entry {
        key: "この番、このポケモンが「{card_name}」から進化していたなら、\
              相手のバトルポケモンをどくとマヒにする。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::EvolvedFrom(Target::This, p.card(0)?),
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
            )))
        },
    },
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "この番、このポケモンが「{card_name}」から進化していたなら、\
              相手のバトルポケモンをマヒにする。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::EvolvedFrom(Target::This, p.card(0)?),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              相手のバトルポケモンをマヒにする。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::PlayedThisTurn(PlayerSpec::You, CardFilter::SameName(p.card(0)?)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 句 {condition}または{condition}のどちらかを選び、相手のバトルポケモンをその特殊状態にする。（値 どく、ねむり）
    Entry {
        key: "どくまたはねむりのどちらかを選び、\
              相手のバトルポケモンをその特殊状態にする。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Asleep,
                    ),
                ],
            }))
        },
    },
    // 全体 のぞむなら、このポケモンについている{type}エネルギーと{type}エネルギーを、それぞれ{n}個ずつ選び、トラッシュしてよい。その場合、相手のバトルポケモンを{condition}にする。（値 草、闘、1、マヒ）
    Entry {
        key: "のぞむなら、このポケモンについている草エネルギーと闘エネルギーを、\
              それぞれ1個ずつ選び、トラッシュしてよい。\
              その場合、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::And(vec![
                    Cond::Compare(
                        Expr::EnergiesOf(Target::This, EnergyType::Grass),
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::EnergiesOf(Target::This, EnergyType::Fighting),
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::EnergiesOfEither(
                            Target::This,
                            EnergyType::Grass,
                            EnergyType::Fighting,
                        ),
                        Cmp::Ge,
                        n(2),
                    ),
                ]),
                optional(
                    Effect::discard_energy(
                        Target::This,
                        Selection::OneOfEach(vec![EnergyType::Grass, EnergyType::Fighting]),
                        Var(0),
                    )
                    .and_then(Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    )),
                ),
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
                        selection: Selection::Units(n(2)),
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
    // 規則 のぞむなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 規則 その場合、 ＋ 句 このポケモンにも{n}ダメージ。（値 70）
    Entry {
        key: "のぞむなら、相手のバトルポケモンをマヒにする。\
              その場合、このポケモンにも70ダメージ。",
        build: |_| {
            Ok(effects(
                optional(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ))
                .and_then(Effect::Damage(DamageSpec::new(Target::This, n(70)))),
            ))
        },
    },
    // 句 エネルギーがついている相手のポケモン全員に、それぞれダメカンを{n}個のせる。（値 3）
    Entry {
        key: "エネルギーがついている相手のポケモン全員に、\
              ダメカンをそれぞれ3個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::Attached),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 句 エネルギーがついている自分のポケモン全員のHPを、それぞれ「{n}」回復する。（値 20）
    Entry {
        key: "エネルギーがついている自分のポケモン全員のHPを、\
              それぞれ「20」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::Attached),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(20),
                },
            ])))
        },
    },
    // 句 エネルギーがついている自分のポケモン全員のHPを、それぞれ「{n}」回復する。（値 30）
    Entry {
        key: "エネルギーがついている自分のポケモン全員のHPを、\
              それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::Attached),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを「{n}」回復する。（値 10、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、このポケモンのHPを「10」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(10),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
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
    // 全体 コインを1回投げオモテなら、特殊状態の中から1つを選び、相手のバトルポケモンをその状態にする。
    Entry {
        key: "コインを1回投げオモテなら、特殊状態の中から1つを選び、\
              相手のバトルポケモンをその状態にする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Asleep,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Paralyzed,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Confused,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Poisoned,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Burned,
                            ),
                        ],
                    },
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、特殊状態の中から1つ選び、相手のバトルポケモンをその状態にする。
    Entry {
        key: "コインを1回投げオモテなら、特殊状態の中から1つ選び、\
              相手のバトルポケモンをその状態にする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Poisoned,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Burned,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Asleep,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Paralyzed,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Confused,
                            ),
                        ],
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 10）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンの残りHPが「10」になるように、ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: sub(
                            Expr::RemainingCounters(Target::Active(PlayerSpec::Opponent)),
                            n(1),
                        ),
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
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、このポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをこんらんにする。\
              ウラなら、このポケモンをこんらんにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Confused,
                        ),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::apply_condition(Target::This, SpecialCondition::Confused),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをこんらんにする。\
              ウラなら、相手のバトルポケモンについているエネルギーを1個選び、\
              トラッシュする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Confused,
                        ),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(1),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをこんらんにする。\
              ウラなら、相手のバトルポケモンをマヒにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Confused,
                        ),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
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
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、ねむり）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくとねむりにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Poisoned,
                        ),
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Asleep,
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
                    player: PlayerSpec::You,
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
                        player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 2）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は2個になる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::ApplyCondition {
                        target: Target::Active(PlayerSpec::Opponent),
                        condition: SpecialCondition::Poisoned,
                        counters: Some(2),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをどくにする。\
              ウラなら、こんらんにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Poisoned,
                        ),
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Asleep,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをねむりにする。\
              ウラなら、相手のバトルポケモンをこんらんにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Asleep,
                        ),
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
                    player: PlayerSpec::You,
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
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。\
              ウラなら、相手のバトルポケモンをこんらんにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Paralyzed,
                        ),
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。\
              ウラなら、相手のバトルポケモンをねむりにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Paralyzed,
                        ),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Asleep,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。\
              ウラなら、相手のバトルポケモンをやけどにする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Paralyzed,
                        ),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Burned,
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンを{condition}にする。（値 どく）
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。その後、新しく出てきたポケモンをどくにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::gust_opponent(Var(1)).and_then(Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    )),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを「{n}」回復する。（値 30、自分のポケモン1匹）
    Entry {
        key: "コインを1回投げオモテなら、自分のポケモン1匹のHPを「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::seq([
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを、それぞれ「{n}」回復する。（値 60、自分のポケモン全員）
    Entry {
        key: "コインを1回投げオモテなら、自分のポケモン全員のHPを、\
              それぞれ「60」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::Heal {
                        target: Target::Field(PlayerSpec::You),
                        amount: n(60),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {who}のHPを、すべて回復する。（値 自分のポケモン1匹）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、自分のポケモン1匹のHPを、\
              すべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(1)), Cmp::Ge, n(2)),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Damaged,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::Heal {
                            target: Target::Chosen(Var(0)),
                            amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                        },
                    ]),
                ),
            ])))
        },
    },
    // 全体 ダメカン{n}個を、相手のポケモンに好きなようにのせる。追加でエネルギーが{n}個ついているなら、のせるダメカンの数は{n}個になる。（値 10、3、20）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "ダメカン10個を、相手のポケモンに好きなようにのせる。\
              追加でエネルギーが3個ついているなら、のせるダメカンの数は20個になる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                add(
                    n(10),
                    mul(Expr::Holds(Box::new(Cond::EnergiesOverCost(3))), n(10)),
                ),
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 10）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "ダメカン10個を、相手のポケモンに好きなようにのせる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                n(10),
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 16）
    Entry {
        key: "ダメカン16個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                n(16),
                Var(0),
            )))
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
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 2）
    Entry {
        key: "ダメカン2個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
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
    // 全体 ダメカン{n}個を、相手のポケモンに好きなようにのせる。相手のサイドの残り枚数が{n}枚なら、のせるダメカンの数は{n}個になる。（値 4、3、12）
    Entry {
        key: "ダメカン4個を、相手のポケモンに好きなようにのせる。\
              相手のサイドの残り枚数が3枚なら、のせるダメカンの数は12個になる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                add(
                    n(4),
                    mul(
                        sub(
                            n(1),
                            min(
                                add(
                                    min(
                                        sub(Expr::PrizesRemaining(PlayerSpec::Opponent), n(3)),
                                        n(1),
                                    ),
                                    min(
                                        sub(n(3), Expr::PrizesRemaining(PlayerSpec::Opponent)),
                                        n(1),
                                    ),
                                ),
                                n(1),
                            ),
                        ),
                        n(8),
                    ),
                ),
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
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 5）
    Entry {
        key: "ダメカン5個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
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
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 6）
    Entry {
        key: "ダメカン6個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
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
    // 全体 ダメカンがのっている相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。
    Entry {
        key: "ダメカンがのっている相手のバトルポケモンと、ついているすべてのカードを、\
              相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Matches(Target::Active(PlayerSpec::Opponent), PokemonFilter::Damaged),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::Opponent),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            )))
        },
    },
    // 全体 ダメカンがのっている相手のベンチポケモン全員に、それぞれダメカンを{n}個のせる。（値 3）
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン全員に、\
              それぞれダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 句 ダメカンがのっている相手のポケモン全員に、それぞれダメカンを{n}個のせる。（値 2）
    Entry {
        key: "ダメカンがのっている相手のポケモン全員に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(2),
                },
            ])))
        },
    },
    // 句 ダメカンがのっている相手のポケモン全員に、それぞれダメカンを{n}個のせる。（値 3）
    Entry {
        key: "ダメカンがのっている相手のポケモン全員に、それぞれダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 句 ダメカンがのっている相手のポケモン全員に、それぞれダメカンを{n}個のせる。（値 2）
    Entry {
        key: "ダメカンがのっている相手のポケモン全員に、\
              ダメカンをそれぞれ2個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(2),
                },
            ])))
        },
    },
    // 句 ダメカンがのっている相手のポケモン全員に、それぞれダメカンを{n}個のせる。（値 3）
    Entry {
        key: "ダメカンがのっている相手のポケモン全員に、\
              ダメカンをそれぞれ3個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていた ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "前の相手の番に、ワザのダメージで、自分のポケモンがきぜつしていたなら、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::Any,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 全体 場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、相手のバトルポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::StadiumOf(PlayerSpec::Opponent),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                )),
            ))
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
    // 句 {count}×{n}個ぶんのダメカンを、相手のバトルポケモンにのせる。（値 3、相手がすでにとったサイドの枚数）
    Entry {
        key: "相手がすでにとったサイドの枚数×3個ぶんのダメカンを、\
              相手のバトルポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: mul(sub(n(6), Expr::PrizesRemaining(PlayerSpec::Opponent)), n(3)),
            }))
        },
    },
    // 全体 相手の「ポケモンV」全員に、それぞれ残りHPが「{n}」になるように、ダメカンをのせる。（値 100）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手の「ポケモンV」全員に、それぞれ残りHPが「100」になるように、\
              ダメカンをのせる。［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::V),
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: sub(Expr::RemainingCounters(Target::Chosen(Var(1))), n(10)),
                    }),
                },
            ]))
            .and(vstar_power()))
        },
    },
    // 句 {count}ぶんのダメカンを、相手のポケモンに好きなようにのせる。（値 相手のトラッシュにあるポケモンの枚数）
    Entry {
        key: "相手のトラッシュにあるポケモンの枚数ぶんのダメカンを、\
              相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                mul(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                    },
                    n(1),
                ),
                Var(0),
            )))
        },
    },
    // 句 {count}ぶんのダメカンを、相手のポケモンに好きなようにのせる。（値 相手のトラッシュにあるポケモンの枚数）
    // 規則 その後、 ＋ 句 相手のトラッシュにある{cards}をすべて、相手の山札にもどして切る。（値 ポケモン）
    Entry {
        key: "相手のトラッシュにあるポケモンの枚数ぶんのダメカンを、\
              相手のポケモンに好きなようにのせる。\
              その後、相手のトラッシュにあるポケモンをすべて、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(
                Effect::distribute_damage_counters(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    mul(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::Pokemon,
                        },
                        n(1),
                    ),
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::Opponent,
                        },
                    ),
                ])),
            ))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 こんらん、相手のバトルポケモン） ＋ 句 そのポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "相手のバトルポケモンがこんらんなら、そのポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Confused),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {who}のHPを「{n}」回復する。（値 100、このポケモン）
    Entry {
        key: "相手のバトルポケモンがどくなら、このポケモンのHPを「100」回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(100),
                },
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン） ＋ 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    Entry {
        key: "相手のバトルポケモンがどくなら、このポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(60),
                },
            )))
        },
    },
    // 全体 相手のバトルポケモンがどくなら、そのどくでのせるダメカンの数は{n}個になる。（値 10）
    Entry {
        key: "相手のバトルポケモンがどくなら、\
              そのどくでのせるダメカンの数は10個になる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Poisoned),
                ),
                Effect::ApplyCondition {
                    target: Target::Active(PlayerSpec::Opponent),
                    condition: SpecialCondition::Poisoned,
                    counters: Some(10),
                },
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 ドラゴンポケモン） ＋ 句 そのポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "相手のバトルポケモンがドラゴンタイプなら、そのポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 ドラゴンポケモン） ＋ 句 そのポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "相手のバトルポケモンがドラゴンポケモンなら、そのポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 炎ポケモン） ＋ 句 そのポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "相手のバトルポケモンが炎ポケモンなら、そのポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::OfType(EnergyType::Fire),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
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
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 鋼ポケモン） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンが鋼ポケモンなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::OfType(EnergyType::Metal),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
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
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンに、ダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(2),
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
    // 全体 相手のバトルポケモンにダメカンが{n}個のっているなら、そのポケモンをきぜつさせる。（値 4）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンにダメカンが4個のっているなら、\
              そのポケモンをきぜつさせる。［対戦中、自分はGXワザを1回しか使えない。\
              ］",
        build: |_| {
            Ok(unprinted()
                .and(effects(Effect::when(
                    Cond::Compare(
                        Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                        Cmp::Eq,
                        n(4),
                    ),
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                )))
                .and(gx_attack()))
        },
    },
    // 句 相手のバトルポケモンにダメカンを{n}個のせる。（値 1）
    Entry {
        key: "相手のバトルポケモンにダメカンを1個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(1),
            }))
        },
    },
    // 句 相手のバトルポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "相手のバトルポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(2),
            }))
        },
    },
    // 句 相手のバトルポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "相手のバトルポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(3),
            }))
        },
    },
    // 句 相手のバトルポケモンにダメカンを{n}個のせる。（値 5）
    Entry {
        key: "相手のバトルポケモンにダメカンを5個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: n(5),
            }))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに{type}エネルギーがついている（値 水） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンに水エネルギーがついているなら、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::EnergiesOf(Target::Active(PlayerSpec::Opponent), EnergyType::Water),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 句 相手のバトルポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 10）
    Entry {
        key: "相手のバトルポケモンの残りHPが「10」になるように、ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: sub(
                    Expr::RemainingCounters(Target::Active(PlayerSpec::Opponent)),
                    n(1),
                ),
            }))
        },
    },
    // 句 相手のバトルポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 10）
    // 規則 その後、 ＋ 句 このポケモンに{n}ダメージ。（値 120）
    Entry {
        key: "相手のバトルポケモンの残りHPが「10」になるように、ダメカンをのせる。\
              その後、このポケモンに120ダメージ。",
        build: |_| {
            Ok(effects(
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: sub(
                        Expr::RemainingCounters(Target::Active(PlayerSpec::Opponent)),
                        n(1),
                    ),
                }
                .and_then(Effect::Damage(DamageSpec::new(Target::This, n(120)))),
            ))
        },
    },
    // 句 相手のバトルポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 50）
    Entry {
        key: "相手のバトルポケモンの残りHPが「50」になるように、ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: sub(
                    Expr::RemainingCounters(Target::Active(PlayerSpec::Opponent)),
                    n(5),
                ),
            }))
        },
    },
    // 句 相手のバトルポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 60）
    Entry {
        key: "相手のバトルポケモンの残りHPが「60」になるように、ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: sub(
                    Expr::RemainingCounters(Target::Active(PlayerSpec::Opponent)),
                    n(6),
                ),
            }))
        },
    },
    // 句 相手のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "相手のバトルポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(effects(Effect::RecoverConditions {
                target: Target::Active(PlayerSpec::Opponent),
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
    // 句 このこんらんでのせるダメカンの数は{n}個になる。（値 6）
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              このこんらんでのせるダメカンの数は6個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Confused,
                counters: Some(6),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 句 このこんらんでのせるダメカンの数は{n}個になる。（値 8）
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              このこんらんでのせるダメカンの数は8個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Confused,
                counters: Some(8),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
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
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
                Effect::switch_own_active(Var(0)),
            ])))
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
                    per: None,
                },
            ])))
        },
    },
    // 全体 相手のバトルポケモンを{condition}にする。相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。（値 こんらん）
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              相手の場のポケモンにのっているダメカンを好きなだけ選び、\
              相手の場のポケモンに好きなようにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
                Effect::CollectPokemon {
                    target: Target::Field(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(
                        Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::Repeat {
                        times: Expr::DamageCounters(Target::Field(PlayerSpec::Opponent)),
                        body: Box::new(Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                                    filter: PokemonFilter::Damaged,
                                    selection: Selection::UpTo(n(1)),
                                    store: Var(0),
                                },
                                Effect::when(
                                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                    Effect::seq([
                                        Effect::ChoosePokemon {
                                            chooser: PlayerSpec::You,
                                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                                            filter: PokemonFilter::Other(Var(0)),
                                            selection: Selection::Exactly(n(1)),
                                            store: Var(1),
                                        },
                                        Effect::RemoveDamageCounters {
                                            target: Target::Chosen(Var(0)),
                                            count: n(1),
                                            store: Var(2),
                                        },
                                        Effect::PlaceDamageCounters {
                                            target: Target::Chosen(Var(1)),
                                            count: Expr::Count(Var(2)),
                                        },
                                    ]),
                                ),
                            ]),
                        )),
                    },
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、悪エネルギー）
    Entry {
        key: "相手のバトルポケモンをこんらんにする。\
              自分のトラッシュから悪エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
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
    // 全体 相手のバトルポケモンをどくとこんらんにする。このどくでのせるダメカンの数は{n}個になる。（値 8）
    Entry {
        key: "相手のバトルポケモンをどくとこんらんにする。\
              このどくでのせるダメカンの数は8個になる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ApplyCondition {
                    target: Target::Active(PlayerSpec::Opponent),
                    condition: SpecialCondition::Poisoned,
                    counters: Some(8),
                },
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
    // 全体 相手のバトルポケモンを{condition}と{condition}にする。のぞむなら、効果を与える前に、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。（新しく出てきたポケモンを{condition}と{condition}にする。）（値 どく、ねむり、どく、ねむり）
    Entry {
        key: "相手のバトルポケモンをどくとねむりにする。\
              のぞむなら、効果を与える前に、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。\
              （新しく出てきたポケモンをどくとねむりにする。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional(Effect::gust_opponent(Var(0))),
                ),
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
    // 句 相手のバトルポケモンを{condition}と{condition}と{condition}にする。（値 どく、やけど、こんらん）
    Entry {
        key: "相手のバトルポケモンをどくとやけどとこんらんにする。",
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
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}と{condition}にする。（値 どく、やけど、ねむり）
    Entry {
        key: "相手のバトルポケモンをどくとやけどとねむりにする。",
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
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}と{condition}にする。（値 どく、やけど、マヒ）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをどくとやけどとマヒにする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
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
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ]))
            .and(gx_attack()))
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
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    Entry {
        key: "相手のバトルポケモンをどくとマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    // 句 このポケモンと、ついているすべてのカードを、ロストゾーンに置く。
    Entry {
        key: "相手のバトルポケモンをどくとマヒにする。\
              このポケモンと、ついているすべてのカードを、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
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
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::LostZone,
                    },
                ]),
            ])))
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、マヒ）
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "相手のバトルポケモンをどくとマヒにする。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどす。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
    // 全体 相手のバトルポケモンをどくとマヒにする。追加でエネルギーが{n}個ついているなら、このどくでのせるダメカンの数は{n}個になる。（値 4、15）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをどくとマヒにする。\
              追加でエネルギーが4個ついているなら、\
              このどくでのせるダメカンの数は15個になる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::If {
                    cond: Cond::EnergiesOverCost(4),
                    then: Box::new(Effect::ApplyCondition {
                        target: Target::Active(PlayerSpec::Opponent),
                        condition: SpecialCondition::Poisoned,
                        counters: Some(15),
                    }),
                    otherwise: Some(Box::new(Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ))),
                },
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ]))
            .and(gx_attack()))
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
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 10）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は10個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(10),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 12）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は12個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(12),
            }))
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
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 3）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は3個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(3),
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
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 5）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このどくでのせるダメカンの数は5個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(5),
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
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::switch_own_active(Var(0)),
            ])))
        },
    },
    // 全体 相手のバトルポケモンをどくにする。この番、このポケモンが「{card_name}」から進化していたなら、このどくでのせるダメカンの数は{n}個になる。（値 8）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              この番、このポケモンが「{card_name}」から進化していたなら、\
              このどくでのせるダメカンの数は8個になる。",
        build: |p| {
            Ok(effects(Effect::If {
                cond: Cond::EvolvedFrom(Target::This, p.card(0)?),
                then: Box::new(Effect::ApplyCondition {
                    target: Target::Active(PlayerSpec::Opponent),
                    condition: SpecialCondition::Poisoned,
                    counters: Some(8),
                }),
                otherwise: Some(Box::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ))),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              コインを1回投げオモテなら、\
              さらにそのポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(
                        Cond::heads(Var(1)),
                        Effect::discard_energy(
                            Target::Active(PlayerSpec::Opponent),
                            Selection::Units(n(1)),
                            Var(0),
                        ),
                    ),
                ]),
            ])))
        },
    },
    // 全体 相手のバトルポケモンをどくにする。コインを1回投げオモテなら、さらに{condition}にする。（値 マヒ）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              コインを1回投げオモテなら、さらにマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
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
                ]),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 2）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              ポケモンチェックのとき、このどくでのせるダメカンの数は2個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(2),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 3）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              ポケモンチェックのとき、このどくでのせるダメカンの数は3個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(3),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 このどくでのせるダメカンの数は{n}個になる。（値 4）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              ポケモンチェックのとき、このどくでのせるダメカンの数は4個になる。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Poisoned,
                counters: Some(4),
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
    // 句 次の相手の番、このワザを受けたポケモンは、手札から出すエネルギーをつけられない。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              次の相手の番、このワザを受けたポケモンは、\
              手札から出すエネルギーをつけられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::NoEnergyFromHand,
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 次の相手の番、このワザを受けたポケモンがワザを使うとき、相手はコインを1回投げる。
    // 規則 注記 ウラならそのワザは失敗。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              次の相手の番、このワザを受けた相手のバトルポケモンがワザを使うとき、\
              相手はコインを1回投げる。ウラならそのワザは失敗。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::AttackNeedsHeads,
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              次の相手の番、このワザを受けた相手のバトルポケモンは、にげられない。",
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
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、相手のベンチポケモン全員）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              相手のベンチポケモン全員に、それぞれダメカンを1個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::PlaceDamageCounters {
                    target: Target::Bench(PlayerSpec::Opponent),
                    count: n(1),
                },
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、相手のベンチポケモン全員）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              相手のベンチポケモン全員に、ダメカンをそれぞれ1個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::PlaceDamageCounters {
                    target: Target::Bench(PlayerSpec::Opponent),
                    count: n(1),
                },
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
    // 全体 相手のバトルポケモンを{condition}にする。この{condition}で投げるコインは2回になり、すべてオモテが出ないと回復しない。（値 ねむり、ねむり）
    Entry {
        key: "相手のバトルポケモンをねむりにする。\
              このねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Asleep,
                counters: Some(2),
            }))
        },
    },
    // 全体 相手のバトルポケモンを{condition}にする。この{condition}で投げるコインは2回になり、すべてオモテが出ないと回復しない。（値 ねむり、ねむり）
    Entry {
        key: "相手のバトルポケモンをねむりにする。\
              ポケモンチェックのとき、このねむりで投げるコインは2回になり、\
              すべてオモテが出ないと回復しない。",
        build: |_| {
            Ok(effects(Effect::ApplyCondition {
                target: Target::Active(PlayerSpec::Opponent),
                condition: SpecialCondition::Asleep,
                counters: Some(2),
            }))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    // 句 自分のポケモン全員のHPを、それぞれすべて回復する。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをねむりにする。\
              自分のポケモン全員のHPを、すべて回復する。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
                Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: mul(Expr::DamageCounters(Target::Field(PlayerSpec::You)), n(10)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 4） ＋ 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、200）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをねむりにする。\
              追加でエネルギーが4個ついているなら、相手のベンチポケモン1匹に、\
              200ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::EnergiesOverCost(4))),
                store: Var(1),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
            )))
            .and(also_damage(Target::Chosen(Var(0)), 200))
            .and(unprinted())
            .and(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Asleep,
            )))
            .and(gx_attack()))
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
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 やけど、マヒ）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをやけどとマヒにする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ]))
            .and(gx_attack()))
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをやけどにする。\
              コインを1回投げオモテなら、さらに相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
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
                ]),
            ])))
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
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "相手のバトルポケモンをやけどにする。\
              次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをやけどにする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Burned,
            ))
            .and(gx_attack()))
        },
    },
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをマヒにする。\
              このポケモンと、ついているすべてのカードを、手札にもどす。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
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
                        to: Destination::Hand,
                    },
                ]),
            ]))
            .and(gx_attack()))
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
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 句 次の自分の番、このポケモンは「{card_name}」が使えない。
    Entry {
        key: "相手のバトルポケモンをマヒにする。\
              次の自分の番、このポケモンは「{card_name}」を使えない。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
                continuous(
                    Target::This,
                    ContinuousEffect::CannotUseAttack(p.attack(0)?),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 水、3） ＋ 句 {n}ダメージ追加。（値 150）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをマヒにする。\
              追加で水エネルギーが3個ついているなら、150ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::Compare(
                    Expr::EnergiesOverCostOf(EnergyType::Water),
                    Cmp::Ge,
                    n(3),
                ))),
                store: Var(0),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(0)), n(1)), n(1)), n(1)),
                n(150),
            )))
            .and(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Paralyzed,
            )))
            .and(gx_attack()))
        },
    },
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンをマヒにする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Paralyzed,
            ))
            .and(gx_attack()))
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
    // 句 相手のベンチポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、3）
    Entry {
        key: "相手のベンチポケモン2匹に、それぞれダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 全体 相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手のバトルポケモンにのせ替える。
    Entry {
        key: "相手のベンチポケモンにのっているダメカンを好きなだけ選び、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::Repeat {
                    times: Expr::DamageCounters(Target::Bench(PlayerSpec::Opponent)),
                    body: Box::new(Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Damaged,
                                selection: Selection::UpTo(n(1)),
                                store: Var(0),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                Effect::seq([
                                    Effect::RemoveDamageCounters {
                                        target: Target::Chosen(Var(0)),
                                        count: n(1),
                                        store: Var(1),
                                    },
                                    Effect::PlaceDamageCounters {
                                        target: Target::Active(PlayerSpec::Opponent),
                                        count: Expr::Count(Var(1)),
                                    },
                                ]),
                            ),
                        ]),
                    )),
                },
            ])))
        },
    },
    // 全体 相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。
    Entry {
        key: "相手のベンチポケモンにのっているダメカンを好きなだけ選び、\
              相手の場のポケモンに好きなようにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Bench(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(
                        Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::Repeat {
                        times: Expr::DamageCounters(Target::Bench(PlayerSpec::Opponent)),
                        body: Box::new(Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                    filter: PokemonFilter::Damaged,
                                    selection: Selection::UpTo(n(1)),
                                    store: Var(0),
                                },
                                Effect::when(
                                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                    Effect::seq([
                                        Effect::ChoosePokemon {
                                            chooser: PlayerSpec::You,
                                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                                            filter: PokemonFilter::Other(Var(0)),
                                            selection: Selection::Exactly(n(1)),
                                            store: Var(1),
                                        },
                                        Effect::RemoveDamageCounters {
                                            target: Target::Chosen(Var(0)),
                                            count: n(1),
                                            store: Var(2),
                                        },
                                        Effect::PlaceDamageCounters {
                                            target: Target::Chosen(Var(1)),
                                            count: Expr::Count(Var(2)),
                                        },
                                    ]),
                                ),
                            ]),
                        )),
                    },
                ),
            ])))
        },
    },
    // 句 {count}×{n}個ぶんのダメカンを、相手のバトルポケモンにのせる。（値 2、相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数×2個ぶんのダメカンを、\
              相手のバトルポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: mul(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    n(2),
                ),
            }))
        },
    },
    // 句 {count}ぶんのダメカンを、相手のポケモンに好きなようにのせる。（値 相手のベンチポケモンの数）
    Entry {
        key: "相手のベンチポケモンの数ぶんのダメカンを、\
              相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                mul(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    n(1),
                ),
                Var(0),
            )))
        },
    },
    // 全体 相手のベンチポケモン全員に、それぞれ残りHPが「{n}」になるように、ダメカンをのせる。（値 100）
    Entry {
        key: "相手のベンチポケモン全員に、それぞれ残りHPが「100」になるように、\
              ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Bench(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: sub(Expr::RemainingCounters(Target::Chosen(Var(1))), n(10)),
                    }),
                },
            ])))
        },
    },
    // 全体 相手のポケモン1匹に、そのポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 100）
    Entry {
        key: "相手のポケモン1匹に、そのポケモンの残りHPが「100」になるように、\
              ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: sub(Expr::RemainingCounters(Target::Chosen(Var(1))), n(10)),
                    }),
                },
            ])))
        },
    },
    // 全体 相手のポケモン1匹に、そのポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 30）
    Entry {
        key: "相手のポケモン1匹に、そのポケモンの残りHPが「30」になるように、\
              ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: sub(Expr::RemainingCounters(Target::Chosen(Var(1))), n(3)),
                    }),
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
    // 全体 相手のポケモン1匹に、ダメカンを{n}個のせる。このワザで相手のポケモンがきぜつしたなら、この番が終わったら、もう{n}回自分の番を始める。前の自分の番に、自分のポケモンが「{card_name}」を使っていたなら、このワザは使えない。（値 2、1）
    Entry {
        key: "相手のポケモン1匹に、ダメカンを2個のせる。\
              このワザで相手のポケモンがきぜつしたなら、この番が終わったら、\
              もう1回自分の番を始める。\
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
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::RemainingCounters(Target::Chosen(Var(0))),
                            Cmp::Eq,
                            n(0),
                        ),
                    ]),
                    Effect::ExtraTurn,
                ),
            ]))))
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
    // 句 相手のポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、2）
    Entry {
        key: "相手のポケモン2匹に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(2),
                },
            ])))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、3）
    Entry {
        key: "相手のポケモン2匹に、それぞれダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                },
            ])))
        },
    },
    // 句 相手のポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、5）
    Entry {
        key: "相手のポケモン2匹に、それぞれダメカンを5個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(5),
                },
            ])))
        },
    },
    // 全体 相手のポケモン{n}匹に、それぞれ残りHPが「{n}」になるように、ダメカンをのせる。（値 2、60）
    Entry {
        key: "相手のポケモン2匹に、それぞれ残りHPが「60」になるように、\
              ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: sub(Expr::RemainingCounters(Target::Chosen(Var(1))), n(6)),
                    }),
                },
            ])))
        },
    },
    // 句 相手のポケモンを{n}匹選び、このポケモンにのっているダメカンと同じ数のダメカンをのせる。（値 1）
    Entry {
        key: "相手のポケモンを1匹選び、\
              このポケモンにのっているダメカンと同じ数のダメカンをのせる。",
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
                    count: Expr::DamageCounters(Target::This),
                },
            ])))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 1、相手のポケモン1匹）
    Entry {
        key: "相手のポケモンを1匹選び、ダメカンを1個のせる。",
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
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のポケモン1匹）
    Entry {
        key: "相手のポケモンを1匹選び、ダメカンを3個のせる。",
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
    // 句 {who}に、ダメカンを{n}個のせる。（値 4、相手のポケモン1匹）
    Entry {
        key: "相手のポケモンを1匹選び、ダメカンを4個のせる。",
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
                    count: n(4),
                },
            ])))
        },
    },
    // 句 相手のポケモン全員に、それぞれのっているダメカンの数が2倍になるように、ダメカンをのせる。
    Entry {
        key: "相手のポケモン全員に、それぞれのっているダメカンの数が2倍になるように、\
              ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: Expr::DamageCounters(Target::Chosen(Var(1))),
                    }),
                },
            ])))
        },
    },
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 2、相手のポケモン全員）
    Entry {
        key: "相手のポケモン全員に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Field(PlayerSpec::Opponent),
                count: n(2),
            }))
        },
    },
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、相手のポケモン全員）
    Entry {
        key: "相手のポケモン全員に、ダメカンをそれぞれ1個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Field(PlayerSpec::Opponent),
                count: n(1),
            }))
        },
    },
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、相手のポケモン全員）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のポケモン全員に、ダメカンをそれぞれ1個ずつのせる。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PlaceDamageCounters {
                    target: Target::Field(PlayerSpec::Opponent),
                    count: n(1),
                },
                Effect::switch_own_active(Var(0)),
            ])))
        },
    },
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 2、相手のポケモン全員）
    Entry {
        key: "相手のポケモン全員に、ダメカンをそれぞれ2個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Field(PlayerSpec::Opponent),
                count: n(2),
            }))
        },
    },
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 3、相手のポケモン全員）
    Entry {
        key: "相手のポケモン全員に、ダメカンをそれぞれ3個ずつのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Field(PlayerSpec::Opponent),
                count: n(3),
            }))
        },
    },
    // 全体 相手の場のポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。
    Entry {
        key: "相手の場のポケモンにのっているダメカンを好きなだけ選び、\
              相手の場のポケモンに好きなようにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Field(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(
                        Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::Repeat {
                        times: Expr::DamageCounters(Target::Field(PlayerSpec::Opponent)),
                        body: Box::new(Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                                    filter: PokemonFilter::Damaged,
                                    selection: Selection::UpTo(n(1)),
                                    store: Var(0),
                                },
                                Effect::when(
                                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                    Effect::seq([
                                        Effect::ChoosePokemon {
                                            chooser: PlayerSpec::You,
                                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                                            filter: PokemonFilter::Other(Var(0)),
                                            selection: Selection::Exactly(n(1)),
                                            store: Var(1),
                                        },
                                        Effect::RemoveDamageCounters {
                                            target: Target::Chosen(Var(0)),
                                            count: n(1),
                                            store: Var(2),
                                        },
                                        Effect::PlaceDamageCounters {
                                            target: Target::Chosen(Var(1)),
                                            count: Expr::Count(Var(2)),
                                        },
                                    ]),
                                ),
                            ]),
                        )),
                    },
                ),
            ])))
        },
    },
    // 句 {count}ぶんのダメカンを、相手のポケモンに好きなようにのせる。（値 相手の場のポケモンの数）
    Entry {
        key: "相手の場のポケモンの数ぶんのダメカンを、\
              相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                mul(
                    Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                    n(1),
                ),
                Var(0),
            )))
        },
    },
    // 全体 相手の場の残りHPが「{n}」以下のポケモンを1匹選び、きぜつさせる。（値 60）
    Entry {
        key: "相手の場の残りHPが「60」以下のポケモンを1匹選び、きぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::RemainingHpAtMost(Hp(60)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::KnockOut {
                    target: Target::Chosen(Var(0)),
                },
            ])))
        },
    },
    // 句 {count}ぶんのダメカンを、相手のバトルポケモンにのせる。（値 相手の手札の枚数）
    Entry {
        key: "相手の手札の枚数ぶんのダメカンを、相手のバトルポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: mul(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    n(1),
                ),
            }))
        },
    },
    // 全体 相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンを{condition}にする。（値 ねむり）
    Entry {
        key: "相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::OpponentIsAffected,
                Effect::switch_opponent_active(Var(0)).and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                )),
            )))
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 100、たねポケモン）
    Entry {
        key: "自分のたねポケモン全員のHPを、それぞれ「100」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(100),
                },
            ])))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 1） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分のサイドの残り枚数が1枚なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(1)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 3） ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分のサイドの残り枚数が3枚なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(3)),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PrizesRemaining(PlayerSpec::You),
                    Cmp::Gt,
                    Expr::PrizesRemaining(PlayerSpec::Opponent),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 全体 自分のトラッシュに、特性「ばけがくれ」を持つポケモンが{n}枚以上あるなら、相手のポケモンを{n}匹選び、それぞれのっているダメカンの数が4倍になるように、ダメカンをのせる。（値 13、2）
    Entry {
        key: "自分のトラッシュに、\
              特性「ばけがくれ」を持つポケモンが13枚以上あるなら、\
              相手のポケモンを2匹選び、\
              それぞれのっているダメカンの数が4倍になるように、ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::WithSkill(ability_named("ばけがくれ")?),
                    },
                    Cmp::Ge,
                    n(13),
                ),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::ForEachPokemon {
                        pokemon: Var(0),
                        each: Var(1),
                        body: Box::new(Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(1)),
                            count: mul(Expr::DamageCounters(Target::Chosen(Var(1))), n(3)),
                        }),
                    },
                ]),
            )))
        },
    },
    // 規則 〜なら、：自分のトラッシュに{cards}が{n}枚以上ある（値 6、、特性「ばけがくれ」を持つポケモン） ＋ 句 {who}に、それぞれダメカンを{n}個のせる。（値 4、相手のポケモン全員）
    Entry {
        key: "自分のトラッシュに、特性「ばけがくれ」を持つポケモンが6枚以上あるなら、\
              相手のポケモン全員に、それぞれダメカンを4個のせる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::WithSkill(ability_named("ばけがくれ")?),
                    },
                    Cmp::Ge,
                    n(6),
                ),
                Effect::PlaceDamageCounters {
                    target: Target::Field(PlayerSpec::Opponent),
                    count: n(4),
                },
            )))
        },
    },
    // 句 {count}ぶんのダメカンを、相手のバトルポケモンにのせる。（値 自分のトラッシュにあるポケモンの枚数）
    Entry {
        key: "自分のトラッシュにあるポケモンの枚数ぶんのダメカンを、\
              相手のバトルポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: mul(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                    },
                    n(1),
                ),
            }))
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 30、フェアリーポケモン）
    Entry {
        key: "自分のフェアリーポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Fairy),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ])))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {who}のHPを「{n}」回復する。（値 20、このポケモン）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、\
              このポケモンのHPを「20」回復する。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 {who}のHPを「{n}」回復する。（値 30、このポケモン）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、\
              このポケモンのHPを「30」回復する。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ),
                Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            )))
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
                    filter: PokemonFilter::DamagedWithTag(CardTag::Ancient),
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
                    filter: PokemonFilter::WithTag(CardTag::Ancient),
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
    // 句 自分のベンチの{kind}{n}匹のHPを「{n}」回復する。（値 1、120、超ポケモン）
    Entry {
        key: "自分のベンチの超ポケモン1匹のHPを「120」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Psychic),
                        damaged: true,
                        ..PokemonTraits::default()
                    }),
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
    // 句 {who}のHPを、すべて回復する。（値 自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモン1匹のHPを、すべて回復する。",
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
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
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
    // 句 自分のベンチポケモンを{n}匹選び、HPをすべて回復する。（値 2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のベンチポケモン2匹のHPを、すべて回復する。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：自分のベンチポケモンと相手のベンチポケモンの数が同じ ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分のベンチポケモンと相手のベンチポケモンが同じ数なら、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Eq,
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモンを1匹選び、HPを「30」回復する。",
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
                    amount: n(30),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 40、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモンを1匹選び、HPを「40」回復する。",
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
                    amount: n(40),
                },
            ])))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 60、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモンを1匹選び、HPを「60」回復する。",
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
    // 句 {who}のHPを「{n}」回復する。（値 90、自分のベンチポケモン1匹）
    Entry {
        key: "自分のベンチポケモンを1匹選び、HPを「90」回復する。",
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
                    amount: n(90),
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、HPをすべて回復する。（値 1）
    Entry {
        key: "自分のベンチポケモンを1匹選び、HPをすべて回復する。",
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
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。（値 1）
    Entry {
        key: "自分のベンチポケモンを1匹選び、のっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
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
    // 全体 自分のベンチポケモンを1匹選び、選んだポケモンにのっているダメカンと同じ数のダメカンを、相手のバトルポケモンにのせる。
    Entry {
        key: "自分のベンチポケモンを1匹選び、\
              選んだポケモンにのっているダメカンと同じ数のダメカンを、\
              相手のバトルポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::DamageCounters(Target::Chosen(Var(0))),
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のバトルポケモンにのせ替える。（値 1）
    Entry {
        key: "自分のベンチポケモンを1匹選び、\
              選んだポケモンにのっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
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
    // 句 自分のベンチポケモンを{n}匹選び、選んだポケモンにのっているダメカンをすべて、相手のポケモン1匹にのせ替える。（値 1）
    Entry {
        key: "自分のベンチポケモンを1匹選び、\
              選んだポケモンにのっているダメカンをすべて、\
              相手のポケモン1匹にのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(Var(1)),
                    count: Expr::DamageCounters(Target::Chosen(Var(1))),
                    store: Var(2),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: Expr::Count(Var(2)),
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、HPをすべて回復する。（値 2）
    Entry {
        key: "自分のベンチポケモンを2匹選び、HPをすべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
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
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 100、自分のベンチポケモン全員）
    // 規則 その後、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    Entry {
        key: "自分のベンチポケモン全員のHPを、それぞれ「100」回復する。\
              その後、このポケモンについているエネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(
                Effect::Heal {
                    target: Target::Bench(PlayerSpec::You),
                    amount: n(100),
                }
                .and_then(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(2)),
                    Var(0),
                )),
            ))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、自分のベンチポケモン全員）
    Entry {
        key: "自分のベンチポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Bench(PlayerSpec::You),
                amount: n(30),
            }))
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 40、自分のベンチポケモン全員）
    Entry {
        key: "自分のベンチポケモン全員のHPを、それぞれ「40」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Bench(PlayerSpec::You),
                amount: n(40),
            }))
        },
    },
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹に、ダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 {who}に、ダメカンを{n}個のせる。（値 4、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹に、ダメカンを4個のせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(4),
                },
            ])))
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
    // 句 {who}のHPを「{n}」回復する。（値 20、自分のポケモン1匹）
    Entry {
        key: "自分のポケモンを1匹選び、HPを「20」回復する。",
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
        key: "自分のポケモンを1匹選び、HPを「30」回復する。",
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
    // 句 {who}のHPを「{n}」回復する。（値 50、自分のポケモン1匹）
    Entry {
        key: "自分のポケモンを1匹選び、HPを「50」回復する。",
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
                    amount: n(50),
                },
            ])))
        },
    },
    // 句 {who}のHPを、すべて回復する。（値 自分のポケモン1匹）
    // 規則 その後、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    Entry {
        key: "自分のポケモンを1匹選び、HPをすべて回復する。\
              その後、このポケモンについているエネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                    },
                ])
                .and_then(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ])),
            ))
        },
    },
    // 句 自分のポケモン全員にのっているダメカンをすべて、相手のバトルポケモンにのせ替える。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のポケモン全員にのっているダメカンをすべて、\
              相手のバトルポケモンにのせ替える。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::Field(PlayerSpec::You),
                    count: Expr::DamageCounters(Target::Field(PlayerSpec::You)),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(0)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 自分の場のポケモン全員にのっているダメカンをそれぞれ{n}個、相手のバトルポケモンにのせ替える。（値 2）
    Entry {
        key: "自分のポケモン全員にのっているダメカンをそれぞれ2個ずつ選び、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::Field(PlayerSpec::You),
                    count: n(2),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(0)),
                },
            ])))
        },
    },
    // 全体 自分のポケモン全員にのっているダメカンをそれぞれ{n}個ずつ選び、相手のポケモン1匹にのせ替える。（値 2）
    Entry {
        key: "自分のポケモン全員にのっているダメカンをそれぞれ2個ずつ選び、\
              相手のポケモン1匹にのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::RemoveDamageCounters {
                    target: Target::Field(PlayerSpec::You),
                    count: n(2),
                    store: Var(1),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: Expr::Count(Var(1)),
                },
            ])))
        },
    },
    // 句 自分のポケモン全員のHPを、それぞれすべて回復する。
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "自分のポケモン全員のHPを、すべて回復する。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: mul(Expr::DamageCounters(Target::Field(PlayerSpec::You)), n(10)),
                },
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
    // 句 自分のポケモン全員のHPを、それぞれすべて回復する。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のポケモン全員のHPを、すべて回復する。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: mul(Expr::DamageCounters(Target::Field(PlayerSpec::You)), n(10)),
            })
            .and(gx_attack()))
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
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 10、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを「10」回復する。",
        build: |_| {
            Ok(effects(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(10),
            }))
        },
    },
    // 全体 自分の場の「{card_name}」の数ぶんのダメカンを、相手のポケモン全員に、それぞれのせる。
    Entry {
        key: "自分の場の「{card_name}」の数ぶんのダメカンを、\
              相手のポケモン全員に、それぞれのせる。",
        build: |p| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Field(PlayerSpec::Opponent),
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
            }))
        },
    },
    // 句 自分の場のポケモンにのっているダメカンを{n}個選び、相手の場のポケモンにのせ替える。（値 1）
    Entry {
        key: "自分の場のポケモンにのっているダメカンを1個選び、\
              相手の場のポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(1),
                    store: Var(1),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(2),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(2)),
                    count: Expr::Count(Var(1)),
                },
            ])))
        },
    },
    // 句 自分の場のポケモンにのっているダメカンを{n}個選び、相手のバトルポケモンにのせ替える。（値 6）
    Entry {
        key: "自分の場のポケモンにのっているダメカンを6個選び、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::Repeat {
                times: n(6),
                body: Box::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(1),
                        store: Var(1),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: Expr::Count(Var(1)),
                    },
                ])),
            }))
        },
    },
    // 句 自分の場のポケモン全員にのっているダメカンをそれぞれ{n}個、相手のバトルポケモンにのせ替える。（値 4）
    Entry {
        key: "自分の場のポケモン全員にのっているダメカンをそれぞれ4個、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::Field(PlayerSpec::You),
                    count: n(4),
                    store: Var(0),
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(Var(0)),
                },
            ])))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Eq,
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            )))
        },
    },
    // 句 {count}×{n}個ぶんのダメカンを、相手のバトルポケモンにのせる。（値 2、自分の手札の枚数）
    Entry {
        key: "自分の手札の枚数×2個ぶんのダメカンを、相手のバトルポケモンにのせる。",
        build: |_| {
            Ok(effects(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: mul(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    n(2),
                ),
            }))
        },
    },
    // 句 自分の{kind}全員のHPを、すべて回復する。（値 水ポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の水ポケモン全員のHPを、すべて回復する。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Water),
                        damaged: true,
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 30、水ポケモン）
    Entry {
        key: "自分の水ポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Water),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ])))
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 20、草ポケモン）
    Entry {
        key: "自分の草ポケモン全員のHPを、それぞれ「20」ずつ回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Grass),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(20),
                },
            ])))
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 20、草ポケモン）
    Entry {
        key: "自分の草ポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Grass),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(20),
                },
            ])))
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 40、草ポケモン）
    Entry {
        key: "自分の草ポケモン全員のHPを、それぞれ「40」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Grass),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(40),
                },
            ])))
        },
    },
    // 句 自分の{kind}全員のHPを、すべて回復する。（値 草エネルギーがついているポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "草エネルギーがついている自分のポケモン全員のHPを、すべて回復する。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        }),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 1） ＋ 句 自分のポケモン全員のHPを、それぞれすべて回復する。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "追加でエネルギーが1個ついているなら、自分のポケモン全員のHPを、\
              すべて回復する。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::EnergiesOverCost(1),
                Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: mul(Expr::DamageCounters(Target::Field(PlayerSpec::You)), n(10)),
                },
            ))
            .and(gx_attack()))
        },
    },
];
