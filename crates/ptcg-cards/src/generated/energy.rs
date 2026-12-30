//! 自動で組み立てたワザの登録：ついているエネルギーの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect, DamageCondition,
    DamageSpec, Destination, Duration, Effect, EnergyType, Expr, Flips, KnockOutCondition,
    PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, Recipients, Selection,
    SpecialCondition, Stage, Target, TrainerKind, Trigger, TriggerWhen, Var, Whose,
};

use super::{continuous, mul, n, optional, sub};
use crate::registry::{
    AttackText, Entry, before_damage, bonus_damage, effects, gx_attack, ignoring_effects,
    vstar_power,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 おたがいのバトルポケモンについているエネルギーを、すべてトラッシュする。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "おたがいのバトルポケモンについているエネルギーを、すべてトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Active(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ]))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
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
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            )))
        },
    },
    // 全体 このポケモンについているエネルギーの数ぶんまで、自分の山札から2進化ポケモン（「{card_name}」をのぞく）を選び、ベンチに出す。そして山札を切る。
    Entry {
        key: "このポケモンについているエネルギーの数ぶんまで、\
              自分の山札から2進化ポケモン（「{card_name}」をのぞく）を選び\
              、ベンチに出す。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::PokemonOfStage(Stage::Stage2),
                    CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                ]),
                Selection::UpTo(Expr::Energies(Target::This)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、エネルギー）
    Entry {
        key: "このポケモンについているエネルギーを1個、ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(1)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              このポケモンのHPを、すべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              このポケモンのHPをすべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その後、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              その後、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0))
                    .and_then(Effect::switch_own_active(Var(1))),
            ))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その後、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              その後、相手のバトルポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)).and_then(
                    Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(1),
                    ),
                ),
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
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 句 次の相手の番、このワザを受けたポケモンは、ワザが使えない。
    Entry {
        key: "このポケモンについているエネルギーを1個選び、トラッシュする。\
              次の相手の番、このワザを受けた相手のバトルポケモンは、ワザを使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、エネルギー）
    Entry {
        key: "このポケモンについているエネルギーを1個選び、\
              ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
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
                        ]),
                    ),
                ]),
            )))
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
                    selection: Selection::Units(n(1)),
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
    Entry {
        key: "このポケモンについているエネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(2)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを2個選び、トラッシュする。\
              このワザのダメージは、\
              相手のバトルポケモンにかかっている効果の計算をしない。",
        build: |_| {
            Ok(ignoring_effects().and(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(2)),
                Var(0),
            ))))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 規則 その後、 ＋ 句 相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
    Entry {
        key: "このポケモンについているエネルギーを2個選び、トラッシュする。\
              その後、相手のバトルポケモンと、ついているすべてのカードを、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)).and_then(
                    Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::Active(PlayerSpec::Opponent),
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
                    ]),
                ),
            ))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "このポケモンについているエネルギーを2個選び、トラッシュする。\
              次の相手の番、このポケモンが受けるワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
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
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このポケモンについているエネルギーを2個選び、トラッシュする。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(2)),
                Var(0),
            ))
            .and(vstar_power()))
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
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 3、このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを3個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(3)),
                Var(0),
            )))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモン{n}匹につけ替える。（値 3、1、エネルギー）
    Entry {
        key: "このポケモンについているエネルギーを3個選び、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(3)),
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(1)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを、1個トラッシュする。\
              このポケモンのHPをすべて回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
            ])))
        },
    },
    // 全体 このポケモンについているエネルギーを、{n}個トラッシュする。その後、おたがいのバトルポケモンにのっているダメカンを、すべてのせ替える。（値 1）
    Entry {
        key: "このポケモンについているエネルギーを、1個トラッシュする。\
              その後、おたがいのバトルポケモンにのっているダメカンを、\
              すべてのせ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                Effect::seq([
                    Effect::RemoveDamageCounters {
                        target: Target::Active(PlayerSpec::You),
                        count: Expr::DamageCounters(Target::Active(PlayerSpec::You)),
                        store: Var(1),
                    },
                    Effect::RemoveDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                        store: Var(2),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: Expr::Count(Var(1)),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::You),
                        count: Expr::Count(Var(2)),
                    },
                ]),
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その後、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンについているエネルギーを、1個トラッシュする。\
              その後、相手のバトルポケモンについているエネルギーを、\
              1個トラッシュする。",
        build: |_| {
            Ok(effects(
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)).and_then(
                    Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(1),
                    ),
                ),
            ))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 句 次の自分の番、このポケモンはワザが使えない。
    Entry {
        key: "このポケモンについているエネルギーを、1個トラッシュする。\
              次の自分の番、このポケモンはワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                continuous(
                    Target::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                    Duration::OwnNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンについているエネルギーを{n}個選び、手札にもどす。（値 1）
    Entry {
        key: "このポケモンについているエネルギーを、1個手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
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
    Entry {
        key: "このポケモンについているエネルギーを、2個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(2)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについているエネルギーを、2個トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(2)),
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 3、このポケモン）
    Entry {
        key: "このポケモンについているエネルギーを、3個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::Units(n(3)),
                Var(0),
            )))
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
    // 句 このワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              このワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(ignoring_effects().and(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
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
                    per: None,
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 句 次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。",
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
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 句 {who}のHPを、すべて回復する。（値 自分のベンチポケモン1匹）
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              自分のベンチポケモン1匹のHPを、すべて回復する。",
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
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Exactly(n(1)),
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
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについているエネルギーを、すべてトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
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
            ]))
            .and(gx_attack()))
        },
    },
    // 句 このポケモンについているエネルギーを、すべて手札にもどす。
    Entry {
        key: "このポケモンについているエネルギーを、すべて手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 このポケモンについているエネルギーを、すべて手札にもどす。
    // 句 次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。
    Entry {
        key: "このポケモンについているエネルギーを、すべて手札にもどす。\
              次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。",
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
                        to: Destination::Hand,
                    },
                ]),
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
    // 句 このポケモンについているエネルギーをすべて、ベンチポケモン{n}匹につけ替える。（値 1）
    Entry {
        key: "このポケモンについているエネルギーをすべて、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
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
                    ]),
                ),
            ])))
        },
    },
    // 句 このポケモンについているエネルギーをすべて、ベンチポケモンに好きなようにつけ替える。
    Entry {
        key: "このポケモンについているエネルギーをすべて、\
              ベンチポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::Repeat {
                    times: Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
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
                    ])),
                },
            )))
        },
    },
    // 句 このポケモンについているエネルギーをすべて、ベンチポケモンに好きなようにつけ替える。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンについているエネルギーをすべて、\
              ベンチポケモンに好きなようにつけ替える。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::Repeat {
                    times: Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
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
                    ])),
                },
            ))
            .and(gx_attack()))
        },
    },
    // 句 このポケモンについているエネルギーをすべて、ロストゾーンに置く。
    Entry {
        key: "このポケモンについているエネルギーをすべて、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 全体 このポケモンについているエネルギーをすべてトラッシュし、相手のバトルポケモンをどくとマヒにする。ポケモンチェックのとき、このどくでのせるダメカンの数は{n}個になる。（値 4）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              相手のバトルポケモンをどくとマヒにする。\
              ポケモンチェックのとき、このどくでのせるダメカンの数は4個になる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::ApplyCondition {
                    target: Target::Active(PlayerSpec::Opponent),
                    condition: SpecialCondition::Poisoned,
                    counters: Some(4),
                },
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            ])))
        },
    },
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュする。",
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
    // 句 次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュする。\
              次の相手の番の終わりに、このワザを受けたポケモンはきぜつする。",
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
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、基本エネルギー）
    Entry {
        key: "このポケモンについている基本エネルギーを1個選び、\
              ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergy,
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、悪エネルギー）
    Entry {
        key: "このポケモンについている悪エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Darkness),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモン{n}匹につけ替える。（値 2、1、悪エネルギー）
    Entry {
        key: "このポケモンについている悪エネルギーを2個選び、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::Units(n(2)),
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、悪エネルギー）
    Entry {
        key: "このポケモンについている悪エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Darkness),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを1個、ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを1個選び、\
              ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモン{n}匹につけ替える。（値 2、1、水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを2個、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Units(n(2)),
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、水エネルギー）
    Entry {
        key: "このポケモンについている水エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーを、2個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 3、このポケモン、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーを、3個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Units(n(3)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、炎エネルギー）
    Entry {
        key: "このポケモンについている炎エネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、草エネルギー）
    Entry {
        key: "このポケモンについている草エネルギーを1個、ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、草エネルギー）
    Entry {
        key: "このポケモンについている草エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、草エネルギー）
    Entry {
        key: "このポケモンについている草エネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、超エネルギー）
    // 規則 その後、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    Entry {
        key: "このポケモンについている超エネルギーを1個選び、トラッシュする。\
              その後、自分のトラッシュからグッズを1枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Psychic),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(1),
                )),
            ))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、超エネルギー）
    Entry {
        key: "このポケモンについている超エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、超エネルギー）
    Entry {
        key: "このポケモンについている超エネルギーを、2個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、鋼エネルギー）
    Entry {
        key: "このポケモンについている鋼エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、鋼エネルギー）
    Entry {
        key: "このポケモンについている鋼エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、鋼エネルギー）
    Entry {
        key: "このポケモンについている鋼エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、闘エネルギー）
    Entry {
        key: "このポケモンについている闘エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、闘エネルギー）
    // 規則 その後、 ＋ 句 {who}のHPを「{n}」回復する。（値 50、このポケモン）
    Entry {
        key: "このポケモンについている闘エネルギーを1個選び、トラッシュする。\
              その後、このポケモンのHPを「50」回復する。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::Heal {
                    target: Target::This,
                    amount: n(50),
                }),
            ))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、闘エネルギー）
    Entry {
        key: "このポケモンについている闘エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、雷エネルギー）
    Entry {
        key: "このポケモンについている雷エネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについているエネルギーをすべて、ベンチポケモンに好きなようにつけ替える。
    Entry {
        key: "のぞむなら、このポケモンについているすべてのエネルギーを、\
              ベンチポケモンに好きなようにつけ替えてよい。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::Repeat {
                    times: Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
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
                    ])),
                },
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、\
              トラッシュしてよい。その場合、30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(30))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、\
              トラッシュしてよい。その場合、40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、\
              トラッシュしてよい。\
              その場合、相手のバトルポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(
                optional(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(1)),
                    Var(0),
                ))
                .and_then(Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、\
              トラッシュしてよい。その場合、相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(
                optional(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(1)),
                    Var(0),
                ))
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、\
              トラッシュしてよい。その場合、相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(effects(
                optional(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(1)),
                    Var(0),
                ))
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、\
              トラッシュする。\
              その場合、相手のバトルポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(
                optional(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(1)),
                    Var(0),
                ))
                .and_then(Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについているエネルギーを{n}個選び、手札にもどす。（値 1）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、手札にもどす。\
              その場合、100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(100))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについているエネルギーを{n}個選び、手札にもどす。（値 1）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを1個選び、手札にもどす。\
              その場合、70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(70))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 規則 その場合、 ＋ 句 次の相手の番、このポケモンが受けるワザのダメージは「-{n}」される。（値 100）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを2個選び、\
              トラッシュする。\
              その場合、次の相手の番、\
              このポケモンが受けるワザのダメージは「-100」される。",
        build: |_| {
            Ok(effects(
                optional(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(2)),
                    Var(0),
                ))
                .and_then(continuous(
                    Target::This,
                    ContinuousEffect::DamageTaken {
                        amount: -100,
                        when: DamageCondition::Always,
                    },
                    Duration::OpponentsNextTurn,
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについているエネルギーを{n}個選び、山札にもどして切る。（値 3）
    // 規則 その場合、 ＋ 句 相手のベンチポケモン{n}匹にも、{n}ダメージ。（値 1、120）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを3個選び、\
              山札にもどして切る。\
              その場合、相手のベンチポケモン1匹にも、120ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::Opponent),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::Damage(DamageSpec::new(Target::Chosen(Var(1)), n(120))),
                    ]),
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、1個トラッシュする。\
              その場合、40ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    // 規則 その場合、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、1個トラッシュする。\
              その場合、相手のバトルポケモンについているエネルギーを、\
              1個トラッシュする。",
        build: |_| {
            Ok(effects(
                optional(Effect::discard_energy(
                    Target::This,
                    Selection::Units(n(1)),
                    Var(0),
                ))
                .and_then(Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、2個トラッシュする。\
              その場合、80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(80))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 150）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、すべてトラッシュする。\
              その場合、150ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(150))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、すべてトラッシュする。\
              その場合、60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(60))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、すべてトラッシュする。\
              その場合、80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(80))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 このポケモン）
    // 規則 その場合、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーを、すべてトラッシュする。\
              その場合、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(
                optional(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]))
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについているエネルギーをすべて、ベンチポケモン{n}匹につけ替える。（値 1）
    Entry {
        key: "のぞむなら、このポケモンについているエネルギーをすべて、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::Any,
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
                    ]),
                ),
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについている{energy}を{n}個選び、ベンチポケモンにつけ替える。（値 1、基本エネルギー）
    Entry {
        key: "のぞむなら、このポケモンについている基本エネルギーを1個選び、\
              ベンチポケモンにつけ替えてよい。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::BasicEnergy,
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
                        ]),
                    ),
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、悪エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "のぞむなら、このポケモンについている悪エネルギーを1個選び、\
              トラッシュする。その場合、140ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(140))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、水エネルギー）
    // 規則 その場合、 ＋ 句 {who}にも、それぞれ{n}ダメージ。（値 40、相手のベンチポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "のぞむなら、このポケモンについている水エネルギーを1個選び、\
              トラッシュする。\
              その場合、相手のベンチポケモン全員にも、それぞれ40ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::Damage(DamageSpec::new(Target::Bench(PlayerSpec::Opponent), n(40))),
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、水エネルギー）
    // 規則 その場合、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "のぞむなら、このポケモンについている水エネルギーを、2個トラッシュする。\
              その場合、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(
                optional(Effect::seq([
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
                ]))
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                )),
            ))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、水エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 60）
    Entry {
        key: "のぞむなら、このポケモンについている水エネルギーを、\
              すべてトラッシュする。その場合、60ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(60))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、炎エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 30）
    Entry {
        key: "のぞむなら、このポケモンについている炎エネルギーを1個選び、\
              トラッシュしてよい。その場合、30ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(30))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、特殊エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 80）
    Entry {
        key: "のぞむなら、このポケモンについている特殊エネルギーを、\
              1個トラッシュする。その場合、80ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(80))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、闘エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、このポケモンについている闘エネルギーを1個選び、\
              トラッシュする。その場合、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(120))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、雷エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーを1個選び、\
              トラッシュしてよい。その場合、40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(40))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 3、このポケモン、雷エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーを3個選び、\
              トラッシュする。その場合、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(120))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::Units(n(3)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、雷エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 100）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーを、\
              すべてトラッシュする。その場合、100ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(100))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、雷エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーを、\
              すべてトラッシュする。その場合、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(120))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、雷エネルギー）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "のぞむなら、このポケモンについている雷エネルギーをすべてトラッシュする。\
              その場合、70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                optional(Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(1),
                }),
            ))
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(70))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "のぞむなら、相手のバトルポケモンについているエネルギーを1個、\
              ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Other(Var(0)),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "のぞむなら、相手のバトルポケモンについているエネルギーを1個選び、\
              ベンチポケモンにつけ替えてよい。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Other(Var(0)),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "のぞむなら、相手のバトルポケモンについているエネルギーを1個選び、\
              相手のベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Other(Var(0)),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    Entry {
        key: "のぞむなら、相手のバトルポケモンについているエネルギーを1個選び、\
              相手の手札にもどす。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の山札にもどして切る。（値 2）
    Entry {
        key: "のぞむなら、相手のバトルポケモンについているエネルギーを2個選び、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 2）
    Entry {
        key: "のぞむなら、相手のバトルポケモンについているエネルギーを2個選び、\
              相手の手札にもどす。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 全体 のぞむなら、相手のバトル場の{kind}についているエネルギーを{n}個選び、相手の手札にもどす。（値 2、2進化ポケモン）
    Entry {
        key: "のぞむなら、\
              相手のバトル場の2進化ポケモンについているエネルギーを2個選び、\
              相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::And(vec![
                    Cond::Matches(
                        Target::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfStage(Stage::Stage2),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]),
                optional(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(2)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ])),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分のベンチポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。（値 1、鋼エネルギー）
    Entry {
        key: "のぞむなら、自分のベンチポケモンについている鋼エネルギーを1個選び、\
              このポケモンにつけ替えてよい。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ]))))
        },
    },
    // 句 {coins}オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、\
              相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(Expr::Heads(Var(0))),
                    Var(1),
                ),
            ])))
        },
    },
    // 全体 ウラが出るまでコインを投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、相手の山札にもどして切る。
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、\
              相手のバトルポケモンについているエネルギーを選び、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                            filter: CardFilter::Any,
                            selection: Selection::Units(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        }
                        .and_then(Effect::ShuffleDeck {
                            player: PlayerSpec::Opponent,
                        }),
                    ]),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数ぶん、\
              相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(Expr::Heads(Var(0))),
                    Var(1),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    Entry {
        key: "コインを1回投げウラなら、このポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(0)),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、このポケモン）
    Entry {
        key: "コインを1回投げウラなら、このポケモンについているエネルギーを2個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::discard_energy(Target::This, Selection::Units(n(2)), Var(0)),
                ),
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
                    player: PlayerSpec::You,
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
    // 規則 コインを1回投げウラなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 2、このポケモン、水エネルギー）
    Entry {
        key: "コインを1回投げウラなら、\
              このポケモンについている水エネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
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
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、炎エネルギー）
    Entry {
        key: "コインを1回投げウラなら、\
              このポケモンについている炎エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::EnergyOf(EnergyType::Fire),
                            selection: Selection::Units(n(1)),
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
    // 規則 コインを1回投げウラなら、 ＋ 句 {who}についている{energy_kind}を、すべてトラッシュする。（値 このポケモン、雷エネルギー）
    Entry {
        key: "コインを1回投げウラなら、\
              このポケモンについている雷エネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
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
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個選び、\
              相手のベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(2),
                },
                Effect::when(
                    Cond::heads(Var(2)),
                    Effect::when(
                        Cond::Compare(
                            Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                                selection: Selection::Units(n(1)),
                                store: Var(0),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                Effect::seq([
                                    Effect::ChoosePokemon {
                                        chooser: PlayerSpec::You,
                                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                        filter: PokemonFilter::Other(Var(0)),
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(1),
                                    },
                                    Effect::AttachEnergy {
                                        cards: Var(0),
                                        to: Target::Chosen(Var(1)),
                                    },
                                ]),
                            ),
                        ]),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを、2個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Units(n(2)),
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、相手のバトルポケモンを{condition}にする。さらに、そのポケモンについているエネルギーを{n}個選び、トラッシュする。（値 マヒ、1）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。\
              さらに、そのポケモンについているエネルギーを1個選び、トラッシュする。",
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
                            SpecialCondition::Paralyzed,
                        ),
                        Effect::discard_energy(
                            Target::Active(PlayerSpec::Opponent),
                            Selection::Units(n(1)),
                            Var(1),
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、相手のバトルポケモンを{condition}にする。さらに、相手のバトルポケモンについているエネルギーを、{n}個トラッシュする。（値 マヒ、1）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。\
              さらに、相手のバトルポケモンについているエネルギーを、\
              1個トラッシュする。",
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
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Paralyzed,
                        ),
                        Effect::discard_energy(
                            Target::Active(PlayerSpec::Opponent),
                            Selection::Units(n(1)),
                            Var(0),
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::discard_energy(
                        Target::Field(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手の場のポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::discard_energy(
                        Target::Field(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {who}についているエネルギーを、すべてトラッシュする。（値 相手のバトルポケモン）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、\
              相手のバトルポケモンについているエネルギーをすべてトラッシュする。",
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
        },
    },
    // 句 {coins}オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。（値 2、コインを{n}回投げ、）
    Entry {
        key: "コインを2回投げ、オモテの数ぶん、\
              相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(Expr::Heads(Var(0))),
                    Var(1),
                ),
            ])))
        },
    },
    // 句 コインを{n}回投げ、ウラの数ぶん、このポケモンについているエネルギーを選び、トラッシュする。（値 3）
    Entry {
        key: "コインを3回投げ、ウラの数ぶん、\
              このポケモンについているエネルギーを選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::discard_energy(Target::This, Selection::Units(Expr::Tails(Var(0))), Var(1)),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、トラッシュする。（値 3、コインを{n}回投げ、）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、\
              相手のバトルポケモンについているエネルギーを選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(Expr::Heads(Var(0))),
                    Var(1),
                ),
            ])))
        },
    },
    // 規則 ダメージを与える前に、 ＋ 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、特殊エネルギー）
    Entry {
        key: "ダメージを与える前に、\
              相手のバトルポケモンについている特殊エネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 〜なら、：前の相手の番に、ワザのダメージで、自分の場の「{card_name}」がきぜつしていた ＋ 句 相手のバトルポケモンについているエネルギーをすべて相手の手札にもどす。
    Entry {
        key: "前の相手の番に、ワザのダメージで、\
              自分の場にいる「{card_name}」がきぜつしていたなら、\
              相手のバトルポケモンについているエネルギーをすべて相手の手札にもどす。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::SameName(p.card(0)?),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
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
    // 全体 場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、相手のバトルポケモンについているエネルギーを{n}個選び、トラッシュする。（値 2）
    Entry {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、\
              相手のバトルポケモンについているエネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::StadiumOf(PlayerSpec::Opponent),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(2)),
                    Var(0),
                )),
            ))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンEX」） ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」なら、\
              そのポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::OldEx),
                ),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            )))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 句 相手のバトルポケモンについているエネルギーを、すべて山札にもどして切る。
    Entry {
        key: "相手のバトルポケモンがねむりなら、\
              相手のバトルポケモンについているエネルギーを、すべて山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    }),
                ]),
            )))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、\
              そのバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::InCondition(Target::Active(PlayerSpec::Opponent), None),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            )))
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個、\
              ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Other(Var(0)),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Units(n(1)),
                Var(0),
            )))
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、\
              ベンチポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Other(Var(0)),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、ロストゾーンに置く。（値 1）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、\
              ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、\
              相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、ロストゾーンに置く。（値 2）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを2個、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを2個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Units(n(2)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Units(n(1)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 2、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを、2個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Units(n(2)),
                Var(0),
            )))
        },
    },
    // 句 {who}についているエネルギーを、すべてトラッシュする。（値 相手のバトルポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンについているエネルギーを、すべてトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、悪エネルギー）
    Entry {
        key: "相手のバトルポケモンについている悪エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Darkness),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、水エネルギー）
    Entry {
        key: "相手のバトルポケモンについている水エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、水エネルギー）
    Entry {
        key: "相手のバトルポケモンについている水エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、炎エネルギー）
    Entry {
        key: "相手のバトルポケモンについている炎エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、炎エネルギー）
    Entry {
        key: "相手のバトルポケモンについている炎エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、特殊エネルギー）
    Entry {
        key: "相手のバトルポケモンについている特殊エネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、特殊エネルギー）
    Entry {
        key: "相手のバトルポケモンについている特殊エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、草エネルギー）
    Entry {
        key: "相手のバトルポケモンについている草エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、草エネルギー）
    Entry {
        key: "相手のバトルポケモンについている草エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、闘エネルギー）
    Entry {
        key: "相手のバトルポケモンについている闘エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手のバトル場の「ポケモンex」についているエネルギーを{n}個選び、トラッシュする。（値 1）
    Entry {
        key: "相手のバトル場の「ポケモンex」についているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Matches(
                    Target::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::Ex),
                ),
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            )))
        },
    },
    // 句 相手のベンチポケモンについているエネルギーを{n}個選び、相手の別のポケモンにつけ替える。（値 1）
    Entry {
        key: "相手のベンチポケモンについているエネルギーを1個、\
              相手の別のポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Bench(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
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
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 相手のベンチポケモンについているエネルギーを{n}個選び、相手のバトルポケモンにつけ替える。（値 1）
    Entry {
        key: "相手のベンチポケモンについているエネルギーを1個選び、\
              相手のバトルポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::Active(PlayerSpec::Opponent),
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、特殊エネルギー）
    Entry {
        key: "相手のポケモンについている特殊エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手のポケモン全員についているエネルギーの数ぶんまで、自分のトラッシュから「基本{type}エネルギー」を選び、自分の{type}ポケモンに好きなようにつける。（値 雷、雷）
    Entry {
        key: "相手のポケモン全員についているエネルギーの数ぶんまで、\
              自分のトラッシュから「基本雷エネルギー」を選び、\
              自分の雷ポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Lightning),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(Expr::Energies(Target::Field(
                            PlayerSpec::Opponent,
                        ))),
                        store: Var(0),
                    },
                    Effect::attach_freely_among(
                        Var(0),
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Lightning),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 全体 相手の場のポケモンについているエネルギーを1個、相手の別のポケモンにつけ替える。その後、つけ替えたポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "相手の場のポケモンについているエネルギーを1個、\
              相手の別のポケモンにつけ替える。\
              その後、つけ替えたポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::And(vec![
                    Cond::Compare(
                        Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                        Cmp::Ge,
                        n(2),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(1),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Other(Var(1)),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::Chosen(Var(0)),
                    },
                ])
                .and_then(Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                }),
            )))
        },
    },
    // 句 相手の場のポケモンについているエネルギーを{n}個選び、相手の別のポケモンにつけ替える。（値 1）
    Entry {
        key: "相手の場のポケモンについているエネルギーを1個選び、\
              相手の別のポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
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
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 2、エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の場のポケモンについているエネルギーを、2個トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::Field(PlayerSpec::Opponent),
                Selection::Units(n(2)),
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 相手の場のポケモンについているエネルギーを、すべて山札にもどして切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の場のポケモンについているエネルギーを、すべて山札にもどして切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、ロストゾーンに置く。（値 1、特殊エネルギー）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを1個選び、\
              ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、特殊エネルギー）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手のポケモン全員についているエネルギーをそれぞれ{n}個ずつ選び、トラッシュする。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の場のポケモン全員についているエネルギーを、1個ずつトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::discard_energy(
                        Target::Chosen(Var(1)),
                        Selection::Units(n(1)),
                        Var(2),
                    )),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 相手の手札からオモテを見ないで1枚トラッシュし、相手の山札を上から1枚トラッシュし、相手のバトルポケモンについているエネルギーを、1個トラッシュする。
    Entry {
        key: "相手の手札からオモテを見ないで1枚トラッシュし、\
              相手の山札を上から1枚トラッシュし、\
              相手のバトルポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(2),
                ),
            ])))
        },
    },
    // 句 自分のベンチポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。（値 1、エネルギー）
    Entry {
        key: "自分のベンチポケモンについているエネルギーを1個選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 エネルギー）
    Entry {
        key: "自分のベンチポケモンについているエネルギーを好きなだけ、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 エネルギー）
    Entry {
        key: "自分のベンチポケモンについているエネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のポケモンについている{energy}を好きなだけ選び、自分のポケモンに好きなようにつけ替える。（値 エネルギー）
    Entry {
        key: "自分のポケモンについているエネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::attach_freely(Var(0), PokemonGroup::Field(PlayerSpec::You), Var(1), Var(2)),
            ])))
        },
    },
    // 句 自分のポケモンについている{energy}を好きなだけ選び、自分のポケモンに好きなようにつけ替える。（値 草エネルギー）
    Entry {
        key: "自分のポケモンについている草エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::attach_freely(Var(0), PokemonGroup::Field(PlayerSpec::You), Var(1), Var(2)),
            ])))
        },
    },
    // 全体 自分の場のポケモンについているエネルギーの数が、相手の場のポケモンについているエネルギーの数と同じになるまで、自分のトラッシュから{type}エネルギーを選び、自分のポケモンに好きなようにつける。（値 超）
    Entry {
        key: "自分の場のポケモンについているエネルギーの数が、\
              相手の場のポケモンについているエネルギーの数と同じになるまで、\
              自分のトラッシュから超エネルギーを選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Psychic),
                        selection: Selection::Exactly(sub(
                            Expr::Energies(Target::Field(PlayerSpec::Opponent)),
                            Expr::Energies(Target::Field(PlayerSpec::You)),
                        )),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 自分の場のポケモンについている{energy}を{n}個選び、ロストゾーンに置く。（値 2、エネルギー）
    Entry {
        key: "自分の場のポケモンについているエネルギーを2個選び、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 全体 自分の場のポケモンについているエネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 全体 自分の場のポケモンについているエネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            ))
            .and(gx_attack()))
        },
    },
    // 全体 自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。その後、このポケモンについているエネルギーを{n}個選び、新しく出したポケモンにつけ替える。（値 1）
    Entry {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。\
              その後、このポケモンについているエネルギーを1個選び、\
              新しく出したポケモンにつけ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::search_deck(
                    CardFilter::BasicPokemon,
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::Any,
                            selection: Selection::Units(n(1)),
                            store: Var(1),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::Chosen(Var(0)),
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 3） ＋ 句 相手の場のポケモンについているエネルギーを、すべて山札にもどして切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "追加でエネルギーが3個ついているなら、\
              相手の場のポケモンについているエネルギーを、すべて山札にもどして切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::EnergiesOverCost(3),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    }),
                ]),
            ))
            .and(gx_attack()))
        },
    },
];
