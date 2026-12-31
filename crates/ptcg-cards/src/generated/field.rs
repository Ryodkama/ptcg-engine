//! 自動で組み立てたワザの登録：場のポケモンの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AttackSource, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, DamageSpec, Destination, Duration, Effect, EnergyType, EvolveTiming, Expr,
    FieldFilter, Flips, Hp, KnockOutCondition, LastAttacker, Passive, PlayerSpec, PokemonAction,
    PokemonFilter, PokemonGroup, PokemonTraits, Position, Recipients, Selection, SpecialCondition,
    Stage, SwitchReceiver, TagFilter, Target, TrainerKind, Var, Whose,
};

use super::{add, continuous, min, mul, n, optional, owned_by, sub};
use crate::registry::{
    AttackText, Entry, also_damage, alternate_cost, before_damage, bonus_damage, effects,
    gx_attack, times_damage, unprinted, usable_from_bench, usable_on_first_turn, usable_when,
    vstar_power,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 おたがいのトラッシュにあるたねポケモンをそれぞれ{n}枚選び、持ち主のベンチに出す。（値 1）
    Entry {
        key: "おたがいのトラッシュにあるたねポケモンをそれぞれ1枚選び、\
              持ち主のベンチに出す。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::BasicPokemon,
                                CardFilter::CanBeBenched,
                            ]),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Bench,
                        },
                    ]),
                ),
                Effect::when(
                    Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::BasicPokemon,
                                CardFilter::CanBeBenched,
                            ]),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Bench,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 全体 おたがいのバトルポケモンと、ついているすべてのカードを、トラッシュする。［バトル場に次のポケモンを出すのは自分から。］
    Entry {
        key: "おたがいのバトルポケモンと、ついているすべてのカードを、トラッシュする。\
              ［バトル場に次のポケモンを出すのは自分から。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::You),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::Opponent),
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::PutInActive { card: Var(0) },
                    ]),
                ),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンについているカードを、すべてトラッシュする。
    Entry {
        key: "おたがいのバトルポケモンについているカードを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Active(PlayerSpec::You)),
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
                        from: CardSource::Attached(Target::Active(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        store: Var(3),
                    },
                    Effect::MoveCards {
                        cards: Var(3),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 おたがいのバトルポケモンをきぜつさせる。
    Entry {
        key: "おたがいのバトルポケモンをきぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::You),
                },
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ])))
        },
    },
    // 句 おたがいの場のポケモンについている特殊エネルギーを、すべてトラッシュする。
    Entry {
        key: "おたがいの場のポケモンについている特殊エネルギーを、\
              すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 全体 このポケモンが進化前に持っていたワザを1つ選び、このワザとして使う。
    Entry {
        key: "このポケモンが進化前に持っていたワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::EvolvedFrom(Target::This),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、ロストゾーンに置く。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 全体 このポケモンと、ついているすべてのカードを、手札にもどす。その後、のぞむなら、自分の手札にある「{card_name}」を直接バトル場に出す。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、手札にもどす。\
              その後、のぞむなら、\
              自分の手札にある「{card_name}」を直接バトル場に出す。",
        build: |p| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::SameName(p.card(0)?),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::UpTo(n(1)),
                        store: Var(1),
                    },
                    Effect::PutInActive { card: Var(1) },
                ])),
            ))
        },
    },
    // 全体 このポケモンについている「{card_name}」を1枚選び、トラッシュする。その場合、相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "このポケモンについている「{card_name}」を1枚選び、\
              トラッシュする。\
              その場合、相手のバトルポケモンと、ついているすべてのカードを、\
              トラッシュする。",
        build: |p| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::Opponent),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])),
            ))
        },
    },
    // 規則 このポケモンについている{energy}をすべてトラッシュし、（値 エネルギー） ＋ 句 自分のサイドを{n}枚とる。（値 1）
    Entry {
        key: "このポケモンについているエネルギーをすべてトラッシュし、\
              自分のサイドを1枚とる。",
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
                Effect::TakePrizes {
                    player: PlayerSpec::You,
                    count: 1,
                },
            ])))
        },
    },
    // 句 このポケモンについている{type}エネルギーと{type}エネルギーを、{n}個ずつトラッシュする。（値 悪、フェアリー、1）
    Entry {
        key: "このポケモンについている悪エネルギーとフェアリーエネルギーを、\
              1個ずつトラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::OneOfEach(vec![EnergyType::Darkness, EnergyType::Fairy]),
                Var(0),
            )))
        },
    },
    // 全体 このポケモンについている{type}エネルギーを{n}個選び、手札にもどす。（値 悪、2）
    Entry {
        key: "このポケモンについている悪エネルギーを2個選び、手札にもどす。",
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
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 このポケモンについている{type}エネルギーと{type}エネルギーを、それぞれ{n}個ずつ選び、トラッシュする。（値 水、雷、1）
    Entry {
        key: "このポケモンについている水エネルギーと雷エネルギーを、\
              それぞれ1個ずつ選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::OneOfEach(vec![EnergyType::Water, EnergyType::Lightning]),
                Var(0),
            )))
        },
    },
    // 全体 このポケモンについている{type}エネルギーを{n}個選び、手札にもどす。（値 水、2）
    Entry {
        key: "このポケモンについている水エネルギーを2個選び、手札にもどす。",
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
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 このポケモンについている{type}エネルギーと{type}エネルギーを、それぞれ{n}個ずつ選び、トラッシュする。（値 炎、雷、1）
    Entry {
        key: "このポケモンについている炎エネルギーと雷エネルギーを、\
              それぞれ1個ずつ選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::OneOfEach(vec![EnergyType::Fire, EnergyType::Lightning]),
                Var(0),
            )))
        },
    },
    // 全体 このポケモンについている{type}エネルギーを{n}個選び、手札にもどす。（値 炎、2）
    Entry {
        key: "このポケモンについている炎エネルギーを2個選び、手札にもどす。",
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
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 全体 このポケモンについている{type}エネルギーを{n}個選び、手札にもどす。（値 炎、2）
    Entry {
        key: "このポケモンについている炎エネルギーを、2個手札にもどす。",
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
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 全体 このポケモンについている炎水雷エネルギーを1個ずつ選び、トラッシュする。
    Entry {
        key: "このポケモンについている炎水雷エネルギーを1個ずつ選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::OneOfEach(vec![
                    EnergyType::Fire,
                    EnergyType::Water,
                    EnergyType::Lightning,
                ]),
                Var(0),
            )))
        },
    },
    // 句 このポケモンについている{type}エネルギーと{type}エネルギーを、{n}個ずつトラッシュする。（値 草、雷、1）
    Entry {
        key: "このポケモンについている草エネルギーと雷エネルギーを、\
              1個ずつトラッシュする。",
        build: |_| {
            Ok(effects(Effect::discard_energy(
                Target::This,
                Selection::OneOfEach(vec![EnergyType::Grass, EnergyType::Lightning]),
                Var(0),
            )))
        },
    },
    // 全体 このポケモンは、場をはなれるまで「相手の場の『ポケモンV』（『{card_name}』をのぞく）の特性は、すべてなくなる。」という効果の特性を持つ。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このポケモンは、\
              場をはなれるまで「相手の場の『ポケモンV』（『{card_name}』を\
              のぞく）の特性は、すべてなくなる。」という効果の特性を持つ。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |p| {
            Ok(effects(Effect::GrantAbility {
                target: Target::This,
                ability: Box::new(Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::V))
                            .except_named(p.card(0)?),
                    ),
                    ContinuousEffect::NegateAbilities,
                )),
            })
            .and(vstar_power()))
        },
    },
    // 全体 このポケモンは、場をはなれるまで「相手の場のポケモン全員の弱点は、すべて{type}タイプになる。」という効果の特性を持つ。［弱点は「×2」で計算する。］（値 超）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このポケモンは、場をはなれるまで「相手の場のポケモン全員の弱点は、\
              すべて超タイプになる。」という効果の特性を持つ。\
              ［弱点は「×2」で計算する。\
              ］［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::GrantAbility {
                target: Target::This,
                ability: Box::new(Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    ContinuousEffect::WeaknessType(EnergyType::Psychic),
                )),
            })
            .and(vstar_power()))
        },
    },
    // 句 このポケモンをきぜつさせる。
    Entry {
        key: "このポケモンをきぜつさせる。",
        build: |_| {
            Ok(effects(Effect::KnockOut {
                target: Target::This,
            }))
        },
    },
    // 句 このポケモンをベンチの{kind}と入れ替える。（値 悪ポケモン）
    Entry {
        key: "このポケモンをベンチの悪ポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Darkness),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::You,
                    with: Var(0),
                    receiver: SwitchReceiver::Active,
                },
            ])))
        },
    },
    // 句 このポケモンをベンチの{kind}と入れ替える。（値 雷ポケモン）
    Entry {
        key: "このポケモンをベンチの雷ポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Lightning),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::You,
                    with: Var(0),
                    receiver: SwitchReceiver::Active,
                },
            ])))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。",
        build: |_| Ok(effects(Effect::switch_own_active(Var(0)))),
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              その後、このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::switch_own_active(Var(0)).and_then(
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(2),
                        },
                        Effect::Evolve {
                            card: Var(1),
                            pokemon: Var(2),
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              その後、相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(
                Effect::switch_own_active(Var(0)).and_then(Effect::switch_opponent_active(Var(1))),
            ))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本鋼エネルギー」）
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              その後、自分のトラッシュから「基本鋼エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::switch_own_active(Var(0)).and_then(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本雷エネルギー」）
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              その後、自分の手札から「基本雷エネルギー」を2枚まで選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::switch_own_active(Var(0)).and_then(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 句 次の相手の番、このワザを受けたポケモンが使うワザのダメージは「-{n}」される。（値 60）
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              次の相手の番、\
              このワザを受けたポケモンが使うワザのダメージは「-60」される。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::switch_own_active(Var(0)),
                continuous(
                    Target::Active(PlayerSpec::Opponent),
                    ContinuousEffect::DamageDealt {
                        amount: -60,
                        when: DamageCondition::Always,
                    },
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 雷、2） ＋ 句 {n}ダメージ追加。（値 100）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              追加で雷エネルギーが2個ついているなら、100ダメージ追加。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::Compare(
                    Expr::EnergiesOverCostOf(EnergyType::Lightning),
                    Cmp::Ge,
                    n(2),
                ))),
                store: Var(1),
            })
            .and(bonus_damage(mul(
                min(sub(add(Expr::Count(Var(1)), n(1)), n(1)), n(1)),
                n(100),
            )))
            .and(effects(Effect::switch_own_active(Var(0))))
            .and(gx_attack()))
        },
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(effects(Effect::switch_own_active(Var(0))).and(gx_attack())),
    },
    // 規則 〜なら、：このワザのダメージで、相手のポケモンがきぜつした ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このワザのダメージで、相手のポケモンがきぜつしたなら、\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
                Effect::switch_own_active(Var(0)),
            )))
        },
    },
    // 規則 〜なら、：このワザのダメージで、相手のポケモンがきぜつした ＋ 句 サイドを{n}枚多くとる。（値 1）
    Entry {
        key: "このワザのダメージで、相手のポケモンがきぜつしたなら、\
              サイドを1枚多くとる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    effect: ContinuousEffect::PrizesTaken {
                        amount: 1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                },
            )))
        },
    },
    // 規則 〜なら、：このワザのダメージで、相手のポケモンがきぜつした ＋ 句 サイドを{n}枚多くとる。（値 2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このワザのダメージで、相手のポケモンがきぜつしたなら、\
              サイドを2枚多くとる。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::KnockedOutByThisAttack(PlayerSpec::Opponent),
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    effect: ContinuousEffect::PrizesTaken {
                        amount: 2,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                },
            ))
            .and(gx_attack()))
        },
    },
    // 全体 このワザは、おたがいのサイドの残り枚数の合計が{n}枚なら、{type}エネルギー{n}個で使える。（値 6、鋼、1）
    Entry {
        key: "このワザは、おたがいのサイドの残り枚数の合計が6枚なら、\
              鋼エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(
                    add(
                        Expr::PrizesRemaining(PlayerSpec::You),
                        Expr::PrizesRemaining(PlayerSpec::Opponent),
                    ),
                    Cmp::Eq,
                    n(6),
                ),
                [EnergyType::Metal],
            ))
        },
    },
    // 句 このワザは、おたがいのサイドの残り枚数の合計が、{n}枚以下のときにしか使えない。（値 6）
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 6、相手のポケモン全員）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このワザは、おたがいのサイドの残り枚数の合計が、\
              6枚以下のときにしか使えない。\
              相手のポケモン全員に、それぞれダメカンを6個のせる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                add(
                    Expr::PrizesRemaining(PlayerSpec::You),
                    Expr::PrizesRemaining(PlayerSpec::Opponent),
                ),
                Cmp::Le,
                n(6),
            ))
            .and(effects(Effect::PlaceDamageCounters {
                target: Target::Field(PlayerSpec::Opponent),
                count: n(6),
            }))
            .and(gx_attack()))
        },
    },
    // 全体 このワザは、このポケモンがベンチにいても使える。
    Entry {
        key: "このワザは、このポケモンがベンチにいても使える。",
        build: |_| Ok(usable_from_bench()),
    },
    // 全体 このワザは、このポケモンに「{card_name}」がついているなら、{type}エネルギー{n}個で使える。（値 無色、3）
    Entry {
        key: "このワザは、このポケモンに「{card_name}」がついているなら、\
              無色エネルギー3個で使える。",
        build: |p| {
            Ok(alternate_cost(
                Cond::Matches(
                    Target::This,
                    PokemonFilter::AllOf(PokemonTraits {
                        tool: Some(p.card(0)?),
                        ..PokemonTraits::default()
                    }),
                ),
                [
                    EnergyType::Colorless,
                    EnergyType::Colorless,
                    EnergyType::Colorless,
                ],
            ))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。",
        build: |_| Ok(usable_on_first_turn()),
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(1),
                    },
                    Effect::Evolve {
                        card: Var(0),
                        pokemon: Var(1),
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の山札からたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            ))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の山札からたねポケモンを3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            ))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の山札からエネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の山札から雷エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の山札にある好きなカードを１枚、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。自分の山札を2枚引く。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: n(2),
            })))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 5）
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の手札をすべてトラッシュし、山札を5枚引く。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                },
            ]))))
        },
    },
    // 句 このワザは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 6）
    Entry {
        key: "このワザは、先攻プレイヤーの最初の番でも使える。\
              自分の手札をすべてトラッシュし、山札を6枚引く。",
        build: |_| {
            Ok(usable_on_first_turn().and(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(6),
                },
            ]))))
        },
    },
    // 句 このワザは、前の自分の番に、このポケモンが「{card_name}」を使っていなければ使えない。
    Entry {
        key: "このワザは、前の自分の番に、\
              このポケモンが「{card_name}」を使っていなければ使えない。",
        build: |p| {
            Ok(usable_when(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::This,
                attack: Some(p.card_name(0)?.to_owned()),
            }))
        },
    },
    // 句 このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このワザは、\
              前の自分の番に「{card_name}」が「{card_name}」を使\
              っていなければ使えない。相手のバトルポケモンをマヒにする。",
        build: |p| {
            Ok(usable_when(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Named(p.card(0)?),
                attack: Some(p.card_name(1)?.to_owned()),
            })
            .and(effects(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Paralyzed,
            ))))
        },
    },
    // 句 このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。
    // 句 相手のベンチポケモン{n}匹に、{n}ダメージ。（値 1、90）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このワザは、\
              前の自分の番に「{card_name}」が「{card_name}」を使\
              っていなければ使えない。相手のベンチポケモン1匹に、90ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(usable_when(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Named(p.card(0)?),
                attack: Some(p.card_name(1)?.to_owned()),
            })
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
    // 句 このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。
    // 句 {who}に、それぞれ{n}ダメージ。（値 60、相手のポケモン全員）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    Entry {
        key: "このワザは、\
              前の自分の番に「{card_name}」が「{card_name}」を使\
              っていなければ使えない。相手のポケモン全員に、それぞれ60ダメージ。\
              ［ベンチは弱点・抵抗力を計算しない。］",
        build: |p| {
            Ok(usable_when(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Named(p.card(0)?),
                attack: Some(p.card_name(1)?.to_owned()),
            })
            .and(also_damage(Target::Field(PlayerSpec::Opponent), 60))
            .and(unprinted()))
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 次の相手の番、このポケモンはワザのダメージを受けない。
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              次の相手の番、このポケモンはワザのダメージを受けない。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                    Duration::OpponentsNextTurn,
                ))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 次の相手の番、相手は手札からサポートを出して使えない。
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              次の相手の番、相手は手札からサポートを出して使えない。",
        build: |_| {
            Ok(usable_when(Cond::SecondPlayersFirstTurn).and(effects(
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                },
            )))
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 次の相手の番、相手は手札からトレーナーズを出して使えない。
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              次の相手の番、相手は手札からトレーナーズを出して使えない。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::seq([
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
                ]))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。（値 1）
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              相手のベンチポケモン1匹と、そのポケモンについているすべてのカードを、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::Opponent,
                        },
                    ),
                ]))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。（値 1）
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              相手のベンチポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、相手の山札にもどして切る。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::Opponent,
                        },
                    ),
                ]))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              相手のポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::discard_energy(
                    Target::Field(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              相手の場のポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::discard_energy(
                    Target::Field(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 自分のベンチポケモンを{n}匹まで選び、山札から{cards}を1枚ずつつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              自分のベンチポケモンを2匹まで選び、\
              山札から基本エネルギーを1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                selection: Selection::UpTo(n(2)),
                                store: Var(0),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::BasicEnergy,
                                selection: Selection::Exactly(Expr::Count(Var(0))),
                                store: Var(1),
                            },
                            Effect::AttachEnergyToEach {
                                cards: Var(1),
                                to: Var(0),
                            },
                        ]),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番にだけ使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番にだけ使える。\
              自分の山札から好きなカードを3枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(
                usable_when(Cond::SecondPlayersFirstTurn).and(effects(Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ))),
            )
        },
    },
    // 句 このワザは、後攻プレイヤーの最初の番には使えない。
    // 句 {count}×{n}ダメージ。（値 30、自分のベンチポケモンの数）
    Entry {
        key: "このワザは、後攻プレイヤーの最初の番には使えない。\
              自分のベンチポケモンの数×30ダメージ。",
        build: |_| {
            Ok(
                usable_when(Cond::Not(Box::new(Cond::SecondPlayersFirstTurn))).and(times_damage(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    30,
                )),
            )
        },
    },
    // 句 このワザは、相手のサイドの残り枚数が{n}枚のときにしか使えない。（値 1）
    Entry {
        key: "このワザは、相手のサイドの残り枚数が1枚のときにしか使えない。",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Eq,
                n(1),
            )))
        },
    },
    // 句 このワザは、相手のサイドの残り枚数が{n}枚のときにしか使えない。（値 1）
    // 句 自分のサイドを{n}枚とる。（値 2）
    Entry {
        key: "このワザは、相手のサイドの残り枚数が1枚のときにしか使えない。\
              自分のサイドを2枚とる。",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Eq,
                n(1),
            ))
            .and(effects(Effect::TakePrizes {
                player: PlayerSpec::You,
                count: 2,
            })))
        },
    },
    // 句 このワザは、相手のサイドの残り枚数が{n}枚のときにしか使えない。（値 2）
    // 句 相手の場のポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "このワザは、相手のサイドの残り枚数が2枚のときにだけ使える。\
              相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Eq,
                n(2),
            ))
            .and(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ]))))
        },
    },
    // 全体 このワザは、相手の場に「ウルトラビースト」がいるなら、{type}エネルギー{n}個で使える。（値 無色、1）
    Entry {
        key: "このワザは、相手の場に「ウルトラビースト」がいるなら、\
              無色エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::UltraBeast),
                ),
                [EnergyType::Colorless],
            ))
        },
    },
    // 句 このワザは、自分のサイドの残り枚数が、相手より{n}枚以上多いときにしか使えない。（値 3）
    // 句 自分のトラッシュにある{type}エネルギーをすべて、自分のポケモンに好きなようにつける。（値 雷）
    Entry {
        key: "このワザは、自分のサイドの残り枚数が、\
              相手より3枚以上多いときにしか使えない。\
              自分のトラッシュにある雷エネルギーをすべて、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Ge,
                add(Expr::PrizesRemaining(PlayerSpec::Opponent), n(3)),
            ))
            .and(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::All,
                    store: Var(0),
                },
                Effect::attach_freely(Var(0), PokemonGroup::Field(PlayerSpec::You), Var(1), Var(2)),
            ]))))
        },
    },
    // 句 このワザは、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いときにしか使えない。
    // 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このワザは、自分のサイドの残り枚数が、相手より多いときにしか使えない。\
              次の相手の番、このポケモンはワザのダメージや効果を受けない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            ))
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
            ])))
            .and(gx_attack()))
        },
    },
    // 句 このワザは、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いときにしか使えない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このワザは、自分のサイドの残り枚数が、相手より多いときにしか使えない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            ))
            .and(gx_attack()))
        },
    },
    // 句 このワザは、自分のベンチに{type}と{type}と{type}ポケモンがいるときにしか使えない。（値 草、水、雷）
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このワザは、自分のベンチに草と水と雷ポケモンがいるときにしか使えない。\
              自分の山札にある基本エネルギーを3枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(usable_when(Cond::And(vec![
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Grass),
                ),
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Water),
                ),
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Lightning),
                ),
            ]))
            .and(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))))
        },
    },
    // 句 このワザは、自分のロストゾーンにカードが{n}枚以上あるときにしか使えない。（値 10）
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 12）
    Entry {
        key: "このワザは、\
              自分のロストゾーンにカードが10枚以上あるときにしか使えない。\
              ダメカン12個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::LostZone,
                },
                Cmp::Ge,
                n(10),
            ))
            .and(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                n(12),
                Var(0),
            ))))
        },
    },
    // 句 このワザは、自分のロストゾーンにカードが{n}枚以上あるときにしか使えない。（値 10）
    // 句 相手のバトルポケモンをきぜつさせる。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このワザは、\
              自分のロストゾーンにカードが10枚以上あるときにしか使えない。\
              相手のバトルポケモンをきぜつさせる。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(usable_when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::LostZone,
                },
                Cmp::Ge,
                n(10),
            ))
            .and(effects(Effect::KnockOut {
                target: Target::Active(PlayerSpec::Opponent),
            }))
            .and(vstar_power()))
        },
    },
    // 全体 このワザを使ったとき、自分のサイドの残り枚数が{n}枚なら、この対戦は自分の勝ちになる。（値 1）
    Entry {
        key: "このワザを使ったとき、自分のサイドの残り枚数が1枚なら、\
              この対戦は自分の勝ちになる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(1)),
                Effect::WinGame {
                    player: PlayerSpec::You,
                },
            )))
        },
    },
    // 句 このワザを使ったなら、このポケモンは、バトル場をはなれるまで「{card_name}」が使えない。
    Entry {
        key: "このワザを使ったなら、このポケモンは、\
              バトル場をはなれるまで「{card_name}」が使えない。",
        build: |p| {
            Ok(effects(continuous(
                Target::This,
                ContinuousEffect::CannotUseAttack(p.attack(0)?),
                Duration::WhileInPlay,
            )))
        },
    },
    // 全体 このワザを受けたポケモンは、ワザを使うためのエネルギーが無色エネルギー{n}個ぶん多くなり、にげられない。この効果は、この「{card_name}」がバトル場をはなれるまで続き、重ならない。（値 2）
    Entry {
        key: "このワザを受けたポケモンは、\
              ワザを使うためのエネルギーが無色エネルギー2個ぶん多くなり、\
              にげられない。\
              この効果は、この「{card_name}」がバトル場をはなれるまで続き、\
              重ならない。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::Matches(Target::This, PokemonFilter::SameName(p.card(0)?)),
                Effect::seq([
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::AttackCost(2),
                        Duration::WhileUserActive,
                    ),
                    continuous(
                        Target::Active(PlayerSpec::Opponent),
                        ContinuousEffect::Cannot(PokemonAction::Retreat),
                        Duration::WhileUserActive,
                    ),
                ]),
            )))
        },
    },
    // 全体 この対戦が終わるまで、相手のポケモンはGXワザが使えない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "この対戦が終わるまで、相手のポケモンはGXワザが使えない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::CannotUseGxAttacks,
                duration: Duration::RestOfGame,
                per: None,
            })
            .and(gx_attack()))
        },
    },
    // 全体 この番、このポケモンがベンチからバトル場に出ていたなら、このワザは{type}エネルギー{n}個で使える。（値 草、1）
    Entry {
        key: "この番、このポケモンがベンチからバトル場に出ていたなら、\
              このワザは草エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::MovedFromBench(Target::This),
                [EnergyType::Grass],
            ))
        },
    },
    // 句 この番が終わったら、もう{n}回自分の番を始める。（値 1）
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 フェアリー、14） ＋ 句 相手のベンチポケモン全員と、そのポケモンについているすべてのカードを、相手の山札にもどして切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "この番が終わったら、もう1回自分の番を始める。\
              追加でフェアリーエネルギーが14個ついているなら、\
              相手のベンチポケモン全員と、そのポケモンについているすべてのカードを、\
              相手の山札にもどして切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::Compare(
                    Expr::EnergiesOverCostOf(EnergyType::Fairy),
                    Cmp::Ge,
                    n(14),
                ))),
                store: Var(1),
            })
            .and(effects(Effect::seq([
                Effect::ExtraTurn,
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::Bench(PlayerSpec::Opponent),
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
                ),
            ])))
            .and(gx_attack()))
        },
    },
    // 句 この番が終わったら、もう{n}回自分の番を始める。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "この番が終わったら、もう1回自分の番を始める。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(effects(Effect::ExtraTurn).and(gx_attack())),
    },
    // 句 この番が終わったら、もう{n}回自分の番を始める。（値 1）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "この番が終わったら、もう1回自分の番を始める。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| Ok(effects(Effect::ExtraTurn).and(vstar_power())),
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "のぞむなら、このポケモンと、ついているすべてのカードを、\
              手札にもどしてよい。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "のぞむなら、このポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンについている「ポケモンのどうぐ」を、トラッシュする。
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 90）
    Entry {
        key: "のぞむなら、このポケモンについている「ポケモンのどうぐ」を、\
              トラッシュする。その場合、90ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::This),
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
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(90))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::This),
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
    // 規則 のぞむなら、 ＋ 句 このポケモンをベンチの「{card_name}」と入れ替える。
    Entry {
        key: "のぞむなら、\
              このポケモンをベンチの「{card_name}」と入れ替える。",
        build: |p| {
            Ok(effects(optional(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::You,
                    with: Var(0),
                    receiver: SwitchReceiver::Active,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "のぞむなら、このポケモンをベンチポケモンと入れ替えてよい。",
        build: |_| Ok(effects(optional(Effect::switch_own_active(Var(0))))),
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "のぞむなら、このポケモンをベンチポケモンと入れ替える。",
        build: |_| Ok(effects(optional(Effect::switch_own_active(Var(0))))),
    },
    // 全体 のぞむなら、このポケモンを手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "のぞむなら、このポケモンを手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(effects(optional(Effect::ReturnToHand {
                target: Target::This,
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 場に出ているスタジアムをトラッシュする。
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "のぞむなら、場に出ている「スタジアム」をトラッシュしてよい。\
              その場合、40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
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
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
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
    // 規則 のぞむなら、 ＋ 句 場に出ているスタジアムをトラッシュする。
    Entry {
        key: "のぞむなら、場に出ているスタジアムをトラッシュしてよい。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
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
    // 規則 のぞむなら、 ＋ 句 場に出ているスタジアムをトラッシュする。
    Entry {
        key: "のぞむなら、場に出ているスタジアムをトラッシュする。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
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
    // 規則 のぞむなら、 ＋ 句 場に出ているスタジアムをトラッシュする。
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 120）
    Entry {
        key: "のぞむなら、場に出ているスタジアムをトラッシュする。\
              その場合、120ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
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
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(120))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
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
    // 規則 のぞむなら、 ＋ 句 場に出ているスタジアムをトラッシュする。
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 140）
    Entry {
        key: "のぞむなら、場に出ているスタジアムをトラッシュする。\
              その場合、140ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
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
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(140))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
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
    // 全体 のぞむなら、相手のバトルポケモンについている特殊エネルギーを1個、または場に出ているスタジアムのどちらかを選び、トラッシュしてよい。
    Entry {
        key: "のぞむなら、相手のバトルポケモンについている特殊エネルギーを1個、\
              または場に出ているスタジアムのどちらかを選び、トラッシュしてよい。",
        build: |_| {
            Ok(effects(optional(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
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
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Attached(Target::Active(
                                        PlayerSpec::Opponent,
                                    )),
                                    filter: CardFilter::AllOf(vec![
                                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                            CardFilter::Pokemon,
                                            CardFilter::AnyTrainer,
                                        ]))),
                                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                    ]),
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(0),
                                },
                                Effect::MoveCards {
                                    cards: Var(0),
                                    to: Destination::Discard,
                                },
                            ]),
                            Effect::seq([
                                Effect::CollectCards {
                                    from: CardSource::Stadium,
                                    filter: CardFilter::Any,
                                    store: Var(1),
                                },
                                Effect::MoveCards {
                                    cards: Var(1),
                                    to: Destination::Discard,
                                },
                            ]),
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::seq([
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
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]))),
                }),
                otherwise: Some(Box::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]))),
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "のぞむなら、相手のバトルポケモンをベンチポケモンと入れ替えてよい。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(effects(optional(Effect::switch_opponent_active(Var(0))))),
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "のぞむなら、相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(effects(optional(Effect::switch_opponent_active(Var(0))))),
    },
    // 全体 ウラになっている相手のサイドを1枚選び、そのカードのオモテを見て、もとにもどす。
    Entry {
        key: "ウラになっている相手のサイドを1枚選び、そのカードのオモテを見て、\
              もとにもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::Opponent,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: false,
                },
            ])))
        },
    },
    // 全体 ウラになっている相手のサイドを1枚選び、そのカードのオモテを見て、もとにもどす。
    Entry {
        key: "ウラになっている相手のサイドを1枚選び、そのカードのオモテを見てから、\
              もとにもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::Opponent,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: false,
                },
            ])))
        },
    },
    // 全体 ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。
    Entry {
        key: "ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::LookAtPrizes {
                player: PlayerSpec::You,
                store: Var(0),
            })))
        },
    },
    // 句 ウラになっている自分のサイドを{n}枚選び、そのカードのオモテを見て、もとにもどす。（値 1）
    Entry {
        key: "ウラになっている自分のサイドを1枚選び、そのカードのオモテを見てから、\
              もとにもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: false,
                },
            ])))
        },
    },
    // 全体 ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。
    Entry {
        key: "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、\
              もとにもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: false,
                },
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "コインを1回投げウラなら、このポケモンと、ついているすべてのカードを、\
              手札にもどす。",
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
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 このポケモンについている{type}エネルギーと{type}エネルギーを、{n}個ずつトラッシュする。（値 炎、超、1）
    Entry {
        key: "コインを1回投げウラなら、\
              このポケモンについている炎エネルギーと超エネルギーを、\
              1個ずつトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::discard_energy(
                        Target::This,
                        Selection::OneOfEach(vec![EnergyType::Fire, EnergyType::Psychic]),
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "コインを1回投げオモテなら、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(Cond::heads(Var(1)), Effect::switch_own_active(Var(0))),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンが持っているワザを1つ選び、このワザとして使う。",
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
                        Effect::ChooseAttack {
                            chooser: PlayerSpec::You,
                            from: AttackSource::Pokemon(
                                PokemonGroup::Active(PlayerSpec::Opponent),
                                PokemonFilter::Any,
                            ),
                            optional: false,
                            store: Var(0),
                        },
                        Effect::UseAttack(Var(0)),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンが持つワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンが持つワザを1つ選び、\
              このワザとして使う。",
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
                        Effect::ChooseAttack {
                            chooser: PlayerSpec::You,
                            from: AttackSource::Pokemon(
                                PokemonGroup::Active(PlayerSpec::Opponent),
                                PokemonFilter::Any,
                            ),
                            optional: false,
                            store: Var(0),
                        },
                        Effect::UseAttack(Var(0)),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンと、\
              ついているすべてのカードを、トラッシュする。",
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
                        Effect::CollectPokemon {
                            target: Target::Active(PlayerSpec::Opponent),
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
    // 全体 コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンと、\
              ついているすべてのカードを、相手の手札にもどす。",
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
                        Effect::CollectPokemon {
                            target: Target::Active(PlayerSpec::Opponent),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Hand,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトル場の{kind}をきぜつさせる。（値 たねポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 相手のベンチの{kind}を{n}匹選び、きぜつさせる。（値 1、たねポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトル場のたねポケモンをきぜつさせる。\
              ウラなら、相手のベンチのたねポケモンを1匹選び、きぜつさせる。",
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
                        Effect::when(
                            Cond::has_pokemon(
                                PokemonGroup::Active(PlayerSpec::Opponent),
                                PokemonFilter::OfStage(Stage::Basic),
                            ),
                            Effect::KnockOut {
                                target: Target::Active(PlayerSpec::Opponent),
                            },
                        ),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::Opponent),
                            filter: PokemonFilter::OfStage(Stage::Basic),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::KnockOut {
                            target: Target::Chosen(Var(1)),
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(Cond::heads(Var(1)), Effect::gust_opponent(Var(0))),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の場のポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。",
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
                        Effect::ChooseAttack {
                            chooser: PlayerSpec::You,
                            from: AttackSource::Pokemon(
                                PokemonGroup::Field(PlayerSpec::Opponent),
                                PokemonFilter::Any,
                            ),
                            optional: false,
                            store: Var(0),
                        },
                        Effect::UseAttack(Var(0)),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のベンチポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のベンチポケモンが持っているワザを1つ選び、このワザとして使う。",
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
                        Effect::ChooseAttack {
                            chooser: PlayerSpec::You,
                            from: AttackSource::Pokemon(
                                PokemonGroup::Bench(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
                            optional: false,
                            store: Var(0),
                        },
                        Effect::UseAttack(Var(0)),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 相手のバトルポケモンをきぜつさせる。
    Entry {
        key: "コインを2回投げ、すべてオモテなら、相手のバトルポケモンをきぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(0)), Cmp::Ge, n(2)),
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 3） ＋ 句 相手のポケモンを{n}匹選び、きぜつさせる。（値 1）
    Entry {
        key: "コインを3回投げ、すべてオモテなら、相手のポケモンを1匹選び、\
              きぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(1)), Cmp::Ge, n(3)),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::KnockOut {
                            target: Target::Chosen(Var(0)),
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 ダメージを与える前に、 ＋ 句 相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。
    Entry {
        key: "ダメージを与える前に、\
              相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。",
        build: |_| {
            Ok(before_damage(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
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
    // 規則 ダメージを与える前に、 ＋ 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "ダメージを与える前に、相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(before_damage(Effect::switch_opponent_active(Var(0)))),
    },
    // 全体 前の相手の番に、相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、そのワザをこのワザとして使う。
    Entry {
        key: "前の相手の番に、\
              相手のポケモンがワザ(GXワザをのぞく)を使っていたなら、\
              そのワザをこのワザとして使う。",
        build: |_| {
            Ok(effects(Effect::UseRecordedAttack {
                player: PlayerSpec::Opponent,
                except_gx: true,
                order: None,
            }))
        },
    },
    // 全体 前の相手の番に、相手のポケモンがワザを使っていたなら、そのワザをこのワザとして使う。
    Entry {
        key: "前の相手の番に、相手のポケモンがワザを使っていたなら、\
              そのワザをこのワザとして使う。",
        build: |_| {
            Ok(effects(Effect::UseRecordedAttack {
                player: PlayerSpec::Opponent,
                except_gx: false,
                order: None,
            }))
        },
    },
    // 全体 前の相手の番に、相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、そのワザをこのワザとして使う。
    Entry {
        key: "前の相手の番に、\
              相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、\
              そのワザをこのワザとして使う。",
        build: |_| {
            Ok(effects(Effect::UseRecordedAttack {
                player: PlayerSpec::Opponent,
                except_gx: true,
                order: None,
            }))
        },
    },
    // 句 場に出ているスタジアムをトラッシュする。
    Entry {
        key: "場に出ている「スタジアム」をトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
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
    // 句 場に出ているスタジアムをトラッシュする。
    Entry {
        key: "場に出ているスタジアムをトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Stadium,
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
    // 句 場に出ている相手のスタジアムをトラッシュする。
    Entry {
        key: "場に出ている相手のスタジアムをトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::StadiumOf(PlayerSpec::Opponent),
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
    // 句 相手の{kind}を{n}匹選び、きぜつさせる。（値 1、たねポケモン（「ポケモンGX」をのぞく））
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のたねポケモン（「ポケモンGX」をのぞく）を1匹、きぜつさせる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        stage: Some(Stage::Basic),
                        except_tag: Some(CardTag::Gx),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::KnockOut {
                    target: Target::Chosen(Var(0)),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 相手のトラッシュにあるサポートを1枚選び、このワザの効果として使う。
    Entry {
        key: "相手のトラッシュにあるサポートを1枚選び、このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::UseTrainerEffect(Var(0)),
            ])))
        },
    },
    // 全体 相手のトラッシュにあるサポートを1枚選び、その効果を、このワザの効果として使う。
    Entry {
        key: "相手のトラッシュにあるサポートを1枚選び、その効果を、\
              このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::UseTrainerEffect(Var(0)),
            ])))
        },
    },
    // 全体 相手のトラッシュにある好きなカードを{n}枚、相手に見せてから、ウラにして相手のサイドとして置く。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のトラッシュにある好きなカードを1枚、相手に見せてから、\
              ウラにして相手のサイドとして置く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::PutInPrizes { cards: Var(0) },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手のトラッシュにある好きなカードを{n}枚、ロストゾーンに置く。（値 2）
    Entry {
        key: "相手のトラッシュにある好きなカードを2枚、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::WholeDiscard(PlayerSpec::Opponent),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ウルトラビースト」） ＋ 句 そのポケモンをきぜつさせる。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンが「ウルトラビースト」なら、\
              そのポケモンをきぜつさせる。［対戦中、自分はGXワザを1回しか使えない。\
              ］",
        build: |_| {
            Ok(unprinted()
                .and(effects(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::WithTag(CardTag::UltraBeast),
                    ),
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                )))
                .and(gx_attack()))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンEX」） ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のバトルポケモンが「ポケモンEX」なら、\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::OldEx),
                ),
                Effect::switch_own_active(Var(0)),
            )))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンがたねポケモンなら、そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::Opponent),
                    PokemonFilter::OfStage(Stage::Basic),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 ねむり、相手のバトルポケモン） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンがねむりなら、そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::InCondition(
                    Target::Active(PlayerSpec::Opponent),
                    Some(SpecialCondition::Asleep),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 句 相手のバトルポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "相手のバトルポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。
    Entry {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::ForbidAttack {
                    target: Target::Active(PlayerSpec::Opponent),
                    attack: Var(0),
                    others: false,
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。
    Entry {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              次の相手の番、このワザを受けたポケモンは、選ばれたワザを使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::ForbidAttack {
                    target: Target::Active(PlayerSpec::Opponent),
                    attack: Var(0),
                    others: false,
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けた相手のバトルポケモンは、選ばれたワザしか使えない。
    Entry {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              次の相手の番、このワザを受けた相手のバトルポケモンは、\
              選ばれたワザしか使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::ForbidAttack {
                    target: Target::Active(PlayerSpec::Opponent),
                    attack: Var(0),
                    others: true,
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。
    Entry {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              次の相手の番、このワザを受けた相手のバトルポケモンは、\
              選ばれたワザを使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::ForbidAttack {
                    target: Target::Active(PlayerSpec::Opponent),
                    attack: Var(0),
                    others: false,
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持っているワザを1つ選ぶ。選んだワザに必要なエネルギーが、このポケモンについているなら、選んだワザをこのワザとして使う。
    Entry {
        key: "相手のバトルポケモンが持っているワザを1つ選ぶ。\
              選んだワザに必要なエネルギーが、このポケモンについているなら、\
              選んだワザをこのワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::when(
                    Cond::Not(Box::new(Cond::HasEnergyFor(Var(0)))),
                    Effect::FailAttack,
                ),
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。
    Entry {
        key: "相手のバトルポケモンが持っているワザ（GXワザをのぞく）を1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::ExceptGx(Box::new(AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ))),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 相手のバトルポケモンが持つワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "相手のバトルポケモンが持つワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 全体 相手のバトルポケモンが持つワザを1つ選ぶ。次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。
    Entry {
        key: "相手のバトルポケモンが持つワザを1つ選ぶ。\
              次の相手の番、このワザを受けたポケモンは、選ばれたワザが使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::ForbidAttack {
                    target: Target::Active(PlayerSpec::Opponent),
                    attack: Var(0),
                    others: false,
                    duration: Duration::OpponentsNextTurn,
                },
            ])))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::InCondition(Target::Active(PlayerSpec::Opponent), None),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 規則 〜なら、：{who}が特殊状態（値 相手のバトルポケモン） ＋ 句 そのポケモンをきぜつさせる。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンが特殊状態なら、そのポケモンをきぜつさせる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(unprinted()
                .and(effects(Effect::when(
                    Cond::InCondition(Target::Active(PlayerSpec::Opponent), None),
                    Effect::KnockOut {
                        target: Target::Active(PlayerSpec::Opponent),
                    },
                )))
                .and(gx_attack()))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 進化ポケモン） ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のバトルポケモンが進化ポケモンなら、\
              このポケモンをベンチポケモンと入れ替える。",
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
                Effect::switch_own_active(Var(0)),
            )))
        },
    },
    // 句 相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していない ＋ 句 このワザは失敗。
    Entry {
        key: "相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。\
              この番、このポケモンが「{card_name}」から進化していないなら、\
              このワザは失敗。",
        build: |p| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                Effect::FailAttack,
            ))
            .and(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))))
        },
    },
    // 句 相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンと、ついているすべてのカードを、トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::Opponent),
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
    // 句 相手のバトルポケモンと、ついているすべてのカードを、ロストゾーンに置く。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンと、ついているすべてのカードを、ロストゾーンに置く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。
    Entry {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::Opponent),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を1枚ずつ選び、トラッシュする。
    Entry {
        key: "相手のバトルポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」\
              を1枚ずつ選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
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
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。
    Entry {
        key: "相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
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
    // 規則 〜なら、：相手のバトルポケモンにのっているダメカンが{n}個（値 4） ＋ 句 そのポケモンをきぜつさせる。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手のバトルポケモンにのっているダメカンが4個なら、\
              そのポケモンをきぜつさせる。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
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
                .and(vstar_power()))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンにのっているダメカンが{n}個（値 6） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンにのっているダメカンが6個なら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Eq,
                    n(6),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンにのっているダメカンが{n}個（値 9） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンにのっているダメカンが9個なら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Eq,
                    n(9),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 3、相手のバトルポケモン） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンにダメカンが3個以上のっているなら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(3),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 規則 〜なら、：{who}にダメカンが{n}個以上のっている（値 4、相手のバトルポケモン） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンにダメカンが4個以上のっているなら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::Compare(
                    Expr::DamageCounters(Target::Active(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(4),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンに特殊エネルギーがついている ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンに特殊エネルギーがついているなら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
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
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 句 相手の進化しているバトルポケモンから、「進化カード」を{n}枚はがして退化させる。（値 1）
    // 規則 注記 はがしたカードは、相手の手札にもどす。
    Entry {
        key: "相手のバトルポケモンの上から「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::Devolve {
                target: Target::Active(PlayerSpec::Opponent),
                to: Destination::Hand,
            }))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンの残りHPが「{n}」以下（値 100） ＋ 句 そのポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンの残りHPが「100」以下なら、\
              そのポケモンをきぜつさせる。",
        build: |_| {
            Ok(unprinted().and(effects(Effect::when(
                Cond::Matches(
                    Target::Active(PlayerSpec::Opponent),
                    PokemonFilter::RemainingHpAtMost(Hp(100)),
                ),
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                },
            ))))
        },
    },
    // 句 相手のバトルポケモンをきぜつさせる。
    Entry {
        key: "相手のバトルポケモンをきぜつさせる。",
        build: |_| {
            Ok(effects(Effect::KnockOut {
                target: Target::Active(PlayerSpec::Opponent),
            }))
        },
    },
    // 句 相手のバトルポケモンをきぜつさせる。
    // 規則 その後、 ＋ 句 このポケモンに{n}ダメージ。（値 200）
    Entry {
        key: "相手のバトルポケモンをきぜつさせる。\
              その後、このポケモンに200ダメージ。",
        build: |_| {
            Ok(effects(
                Effect::KnockOut {
                    target: Target::Active(PlayerSpec::Opponent),
                }
                .and_then(Effect::Damage(DamageSpec::new(Target::This, n(200)))),
            ))
        },
    },
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(effects(Effect::switch_opponent_active(Var(0)))),
    },
    // 句 相手のバトル場の{kind}が持つワザを{n}つ選び、このワザとして使う。（値 1、「テラスタル」のポケモン）
    Entry {
        key: "相手のバトル場の「テラスタル」のポケモンが持つワザを1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::WithTag(CardTag::Terastal),
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 相手のバトル場の{kind}が持つワザを{n}つ選び、このワザとして使う。（値 1、「メガシンカex」）
    Entry {
        key: "相手のバトル場の「メガシンカex」が持つワザを1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::WithTag(CardTag::MegaEx),
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の手札にもどす。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン1匹と、そのポケモンについているすべてのカードを、\
              相手の手札にもどす。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Chosen(Var(0)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                ]),
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の手札にもどす。（値 2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン2匹と、そのポケモンについているすべてのカードを、\
              相手の手札にもどす。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Chosen(Var(0)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                ]),
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| Ok(effects(Effect::gust_opponent(Var(0)))),
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(
                Effect::gust_opponent(Var(0)).and_then(Effect::switch_own_active(Var(1))),
            ))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 120）
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていない ＋ 句 このワザは失敗。
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに120ダメージ。\
              この番、手札から「{card_name}」を出して使っていないなら、\
              このワザは失敗。",
        build: |p| {
            Ok(before_damage(Effect::when(
                Cond::Not(Box::new(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                ))),
                Effect::FailAttack,
            ))
            .and(unprinted())
            .and(effects(Effect::gust_opponent(Var(0)).and_then(
                Effect::Damage(DamageSpec::new(
                    Target::Active(PlayerSpec::Opponent),
                    n(120),
                )),
            ))))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 20）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに20ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(Target::Active(PlayerSpec::Opponent), n(20))),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 30）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに30ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(Target::Active(PlayerSpec::Opponent), n(30))),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 40）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに40ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(Target::Active(PlayerSpec::Opponent), n(40))),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 50）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに50ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(Target::Active(PlayerSpec::Opponent), n(50))),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 60）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに60ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(Target::Active(PlayerSpec::Opponent), n(60))),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンに{n}ダメージ。（値 70）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンに70ダメージ。",
        build: |_| {
            Ok(
                unprinted().and(effects(Effect::gust_opponent(Var(0)).and_then(
                    Effect::Damage(DamageSpec::new(Target::Active(PlayerSpec::Opponent), n(70))),
                ))),
            )
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}にする。（値 こんらん）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをこんらんにする。",
        build: |_| {
            Ok(effects(Effect::gust_opponent(Var(0)).and_then(
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            )))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}と{condition}と{condition}にする。（値 どく、やけど、マヒ）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをどくとやけどとマヒにする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::gust_opponent(Var(0)).and_then(Effect::seq([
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
            ])))
            .and(gx_attack()))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}にする。（値 どく）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをどくにする。",
        build: |_| {
            Ok(effects(Effect::gust_opponent(Var(0)).and_then(
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
            )))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}にする。（値 ねむり）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::gust_opponent(Var(0)).and_then(
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            )))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}と{condition}にする。（値 やけど、こんらん）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをやけどとこんらんにする。",
        build: |_| {
            Ok(effects(Effect::gust_opponent(Var(0)).and_then(
                Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Burned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ]),
            )))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}にする。（値 やけど）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをやけどにする。",
        build: |_| {
            Ok(effects(Effect::gust_opponent(Var(0)).and_then(
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            )))
        },
    },
    // 全体 相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。次の相手の番、このワザを受けたポケモンは、にげられない。
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              次の相手の番、このワザを受けたポケモンは、にげられない。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::Opponent,
                    with: Var(0),
                    receiver: SwitchReceiver::Benched,
                },
                continuous(
                    Target::Chosen(Var(0)),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                    Duration::OpponentsNextTurn,
                ),
            ])))
        },
    },
    // 全体 相手のポケモン{n}匹と、ついているすべてのカードを、トラッシュする。追加で{type}エネルギーが{n}個ついているなら、トラッシュするポケモンの数は{n}匹になる。（値 1、闘、3、2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のポケモン1匹と、ついているすべてのカードを、トラッシュする。\
              追加で闘エネルギーが3個ついているなら、\
              トラッシュするポケモンの数は2匹になる。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(add(
                        n(1),
                        mul(
                            min(
                                sub(
                                    add(Expr::EnergiesOverCostOf(EnergyType::Fighting), n(1)),
                                    n(3),
                                ),
                                n(1),
                            ),
                            n(1),
                        ),
                    )),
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
    // 句 相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。
    Entry {
        key: "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」を\
              、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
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
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。
    Entry {
        key: "相手のポケモン全員についている「ポケモンのどうぐ」をすべてトラッシュする\
              。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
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
    // 全体 相手のポケモン全員についている特殊エネルギーを、すべてトラッシュする。
    Entry {
        key: "相手のポケモン全員についている特殊エネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手の場の「かがやくポケモン」を1匹選び、きぜつさせる。
    Entry {
        key: "相手の場の「かがやくポケモン」を1匹選び、きぜつさせる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::Radiant),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::KnockOut {
                    target: Target::Chosen(Var(0)),
                },
            ])))
        },
    },
    // 句 相手の場のポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 相手の場のポケモンが持っているワザを{n}つ選び、このワザとして使う。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」を、すべてトラッシュする。
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を\
              、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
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
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 相手の場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を1枚選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手の場のポケモンについている「ポケモンのどうぐ」を{n}枚まで選び、トラッシュする。（値 2）
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を2枚まで選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を、\
              1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」を、\
              すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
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
    // 句 相手の場のポケモンについている特殊エネルギーを{n}枚まで選び、トラッシュする。（値 3）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを3枚まで選び、\
              トラッシュする。",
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
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている特殊エネルギーを、すべてトラッシュする。
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている特殊エネルギーを、すべてトラッシュする。
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の場のポケモンについている特殊エネルギーを好きなだけ選び、相手の場のポケモンに好きなようにつけ替える。
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを好きなだけ選び、\
              相手の場のポケモンに好きなようにつけ替える。",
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
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::attach_freely(
                    Var(0),
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    Var(1),
                    Var(2),
                ),
            ])))
        },
    },
    // 句 相手の進化しているバトルポケモンから、「進化カード」を{n}枚はがして退化させる。（値 1）
    // 規則 注記 はがしたカードは、相手の手札にもどす。
    Entry {
        key: "相手の進化しているバトルポケモンから、\
              「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::Devolve {
                target: Target::Active(PlayerSpec::Opponent),
                to: Destination::Hand,
            }))
        },
    },
    // 全体 相手の進化しているバトルポケモンから、「進化カード」をすべてはがして退化させる。はがしたカードは、相手の手札にもどす。
    Entry {
        key: "相手の進化しているバトルポケモンから、\
              「進化カード」をすべてはがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::Repeat {
                times: n(3),
                body: Box::new(Effect::when(
                    Cond::HasPreEvolution(Target::Active(PlayerSpec::Opponent)),
                    Effect::Devolve {
                        target: Target::Active(PlayerSpec::Opponent),
                        to: Destination::Hand,
                    },
                )),
            }))
        },
    },
    // 句 相手の進化しているポケモンを{n}匹選び、「進化カード」を{n}枚はがして退化させる。（値 1、1）
    // 規則 注記 はがしたカードは、相手の手札にもどす。
    Entry {
        key: "相手の進化しているポケモンを1匹選び、\
              「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Evolved,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Devolve {
                    target: Target::Chosen(Var(0)),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 相手の進化しているポケモン全員の上から、それぞれ「進化カード」を{n}枚ずつはがして退化させる。（値 1）
    // 規則 注記 はがしたカードは、相手の手札にもどす。
    Entry {
        key: "相手の進化しているポケモン全員の上から、\
              それぞれ「進化カード」を1枚ずつはがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Evolved,
                    store: Var(0),
                },
                Effect::Devolve {
                    target: Target::Chosen(Var(0)),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 全体 相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。選ばれたワザをこのワザとして使う。
    Entry {
        key: "相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。\
              選ばれたワザをこのワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::Opponent,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 自分のサイドを{n}枚とる。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のサイドを1枚とる。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::TakePrizes {
                player: PlayerSpec::You,
                count: 1,
            })
            .and(gx_attack()))
        },
    },
    // 全体 自分のサイドを{n}枚トラッシュし、そのカードがエネルギーなら、自分のポケモンにつける。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のサイドを1枚トラッシュし、そのカードがエネルギーなら、\
              自分のポケモンにつける。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePrizes {
                    up_to: 1,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::AttachEnergy {
                                cards: Var(1),
                                to: Target::Chosen(Var(2)),
                            },
                        ]),
                    ),
                ),
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のサイドをすべてオモテにする。\
              （対戦が終わるまで、そのサイドはオモテのまま。\
              ）［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPrizes {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: true,
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 自分のサイドをすべてオモテにする（対戦が終わるまで、そのサイドはオモテのまま）。追加で{type}エネルギーと{type}エネルギーが1個ずつついているなら、自分のサイドを{n}枚とる。（値 超、悪、2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のサイドをすべてオモテにする（対戦が終わるまで、\
              そのサイドはオモテのまま）。\
              追加で超エネルギーと悪エネルギーが1個ずつついているなら、\
              自分のサイドを2枚とる。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPrizes {
                        player: PlayerSpec::You,
                        store: Var(0),
                    },
                    Effect::ShowPrize {
                        prize: Var(0),
                        face_up: true,
                    },
                ]),
                Effect::when(
                    Cond::EnergiesOverCostOfEach(vec![EnergyType::Psychic, EnergyType::Darkness]),
                    Effect::TakePrizes {
                        player: PlayerSpec::You,
                        count: 2,
                    },
                ),
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 自分のトラッシュにある「{card_name}」から進化するポケモンを好きなだけ、ベンチに出す。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある「{card_name}」から進化するポケモンを好\
              きなだけ、ベンチに出す。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::EvolvesFromCard(p.card(0)?),
                        CardFilter::CanBeBenched,
                    ]),
                    selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Bench,
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」をすべて、相手に見せて、手札に加える。
    Entry {
        key: "自分のトラッシュにある「{card_name}」をすべて、\
              相手に見せてから、手札に加える。",
        build: |p| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::SameName(p.card(0)?),
                Selection::All,
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分のトラッシュにある{type}ポケモンが持っているワザを1つ選び、このワザとして使う。（値 ドラゴン）
    Entry {
        key: "自分のトラッシュにあるドラゴンポケモンが持っているワザを1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Dragon),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseAttack {
                        chooser: PlayerSpec::You,
                        from: AttackSource::Cards(Var(0), CardFilter::Any),
                        optional: false,
                        store: Var(1),
                    },
                    Effect::UseAttack(Var(1)),
                ]),
            ])))
        },
    },
    // 句 自分のベンチの{kind}が持つワザを{n}つ選び、このワザとして使う。（値 1、「Nのポケモン」）
    Entry {
        key: "自分のベンチの「Nのポケモン」が持つワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::WithTag(owned_by("N")?),
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 全体 自分のベンチの「フュージョン」のポケモンが持っているワザを1つ選び、このワザとして使う。
    Entry {
        key: "自分のベンチの「フュージョン」のポケモンが持っているワザを1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::FusionStrike),
                    ),
                    optional: false,
                    store: Var(0),
                },
                Effect::UseAttack(Var(0)),
            ])))
        },
    },
    // 句 自分のベンチのドラゴンタイプのたねポケモン全員に、トラッシュにある基本エネルギーを{n}枚ずつつける。（値 1）
    Entry {
        key: "自分のベンチのドラゴンタイプのたねポケモン全員に、\
              トラッシュにある基本エネルギーを1枚ずつつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(Expr::PokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            energy_type: Some(EnergyType::Dragon),
                            stage: Some(Stage::Basic),
                            ..PokemonTraits::default()
                        }),
                    }),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Dragon),
                        stage: Some(Stage::Basic),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(Expr::Count(Var(0))),
                    store: Var(1),
                },
                Effect::AttachEnergyToEach {
                    cards: Var(0),
                    to: Var(1),
                },
            ])))
        },
    },
    // 全体 自分のベンチの進化しているポケモンを好きなだけ選ぶ。その後、選んだポケモン全員の上から、それぞれ「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。
    Entry {
        key: "自分のベンチの進化しているポケモンを好きなだけ選ぶ。\
              その後、選んだポケモン全員の上から、\
              それぞれ「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Evolved,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::seq([
                        Effect::Devolve {
                            target: Target::Chosen(Var(1)),
                            to: Destination::Hand,
                        },
                        Effect::when(
                            Cond::HasPreEvolution(Target::Chosen(Var(1))),
                            optional(Effect::seq([
                                Effect::Devolve {
                                    target: Target::Chosen(Var(1)),
                                    to: Destination::Hand,
                                },
                                Effect::when(
                                    Cond::HasPreEvolution(Target::Chosen(Var(1))),
                                    optional(Effect::Devolve {
                                        target: Target::Chosen(Var(1)),
                                        to: Destination::Hand,
                                    }),
                                ),
                            ])),
                        ),
                    ])),
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 1）
    Entry {
        key: "自分のベンチポケモン1匹と、ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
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
    // 句 自分のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 1）
    Entry {
        key: "自分のベンチポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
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
    // 全体 自分の場のポケモンについている{type}エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。（値 草）
    Entry {
        key: "自分の場のポケモンについている草エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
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
    // 全体 自分の場のポケモンについている{type}エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。（値 超）
    Entry {
        key: "自分の場のポケモンについている超エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Psychic),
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
    // 全体 自分の場のポケモンについている{type}エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。（値 鋼）
    Entry {
        key: "自分の場のポケモンについている鋼エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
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
    // 全体 自分の場のポケモンについている{type}エネルギーを{n}個選び、トラッシュする。（値 雷、3）
    Entry {
        key: "自分の場のポケモンについている雷エネルギーを3個選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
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
    // 全体 自分の場のポケモンを好きなだけ選び、選んだポケモンと、ついているすべてのカードを、手札にもどす。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の場のポケモンを好きなだけ選び、選んだポケモンと、\
              ついているすべてのカードを、手札にもどす。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：自分の手札が1枚もない ＋ 句 相手の場のポケモンが持つワザを{n}つ選び、このワザとして使う。（値 1）
    Entry {
        key: "自分の手札が1枚もないなら、相手の場のポケモンが持つワザを1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                ))),
                Effect::seq([
                    Effect::ChooseAttack {
                        chooser: PlayerSpec::You,
                        from: AttackSource::Pokemon(
                            PokemonGroup::Field(PlayerSpec::Opponent),
                            PokemonFilter::Any,
                        ),
                        optional: false,
                        store: Var(0),
                    },
                    Effect::UseAttack(Var(0)),
                ]),
            )))
        },
    },
    // 全体 草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このポケモンは選ばれたタイプになる。
    Entry {
        key: "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。\
              次の自分の番の終わりまで、このポケモンは選ばれたタイプになる。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Grass),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Fire),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Water),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Lightning),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Psychic),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Fighting),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Darkness),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Metal),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Fairy),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::TypeIs(EnergyType::Dragon),
                        Duration::UntilEndOfOwnNextTurn,
                    ),
                ],
            }))
        },
    },
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| Ok(gx_attack()),
    },
    // 全体 ［相手］についている「エネルギー」の数ぶんコインを投げる。1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、相手をその状態にする。
    Entry {
        key: "［相手］についている「エネルギー」の数ぶんコインを投げる。\
              1枚でも「おもて」なら、「どく・ねむり・こんらん」の中から1つを選び、\
              相手をその状態にする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::Energies(Target::Active(PlayerSpec::Opponent))),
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
                                SpecialCondition::Asleep,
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
];
