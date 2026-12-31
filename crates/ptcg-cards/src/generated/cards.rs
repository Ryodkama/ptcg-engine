//! 自動で組み立てたワザの登録：山札、手札、トラッシュの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AttackSource, CardFilter, CardSource, CardTag, CardZone, Cmp, Cond, ContinuousEffect,
    DamageCondition, DeckEnd, Destination, Duration, Effect, EnergyType, EvolveTiming, Expr, Flips,
    LastAttacker, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Recipients, RetreatCost,
    Selection, SpecialCondition, Stage, Target, TrainerKind, Var, Whose,
};

use super::{add, attack_named, continuous, min, mul, n, name_part, optional, owned_by, sub};
use crate::registry::{
    AttackText, Entry, also_damage, alternate_cost, before_damage, bonus_damage, effects,
    gx_attack, unprinted, usable_when, vstar_power,
};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 全体 「{card_name}」から進化する、それぞれちがうタイプのポケモンを、自分の山札から{n}枚選び、相手に見せて、手札に加える。そして山札を切る。（値 3）
    Entry {
        key: "「{card_name}」から進化する、\
              それぞれちがうタイプのポケモンを、自分の山札から3枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::EvolvesFromCard(p.card(0)?),
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 「{card_name}」から進化するカードを、自分の山札から{n}枚選び、相手に見せて、手札に加える。そして山札を切る。（値 1）
    Entry {
        key: "「{card_name}」から進化するカードを、自分の山札から1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EvolvesFromCard(p.card(0)?),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 「{card_name}」がついている自分のポケモン全員に、山札から{cards}を1枚ずつつける。（値 基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "「{card_name}」がついている自分のポケモン全員に、\
              山札から基本エネルギーを1枚ずつつける。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        tool: Some(p.card(0)?),
                        ..PokemonTraits::default()
                    }),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    tool: Some(p.card(0)?),
                                    ..PokemonTraits::default()
                                }),
                            }),
                            store: Var(0),
                        },
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::AllOf(PokemonTraits {
                                tool: Some(p.card(0)?),
                                ..PokemonTraits::default()
                            }),
                            selection: Selection::Exactly(Expr::Count(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergyToEach {
                            cards: Var(0),
                            to: Var(1),
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 全体 「ポケモンのどうぐ」がついていない自分のベンチポケモンを{n}匹まで選ぶ。その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、選んだポケモンそれぞれにつける。そして山札を切る。（値 2）
    Entry {
        key: "「ポケモンのどうぐ」がついていない自分のベンチポケモンを2匹まで選ぶ。\
              その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、\
              選んだポケモンそれぞれにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        with_tool: true,
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Other(Var(0)),
                    selection: Selection::UpTo(n(2)),
                    store: Var(1),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(1),
                    each: Var(2),
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::Trainer(TrainerKind::Tool),
                                CardFilter::Not(Box::new(CardFilter::WithTag(CardTag::FlareGear))),
                            ]),
                            selection: Selection::UpTo(n(1)),
                            store: Var(3),
                        },
                        Effect::AttachTool {
                            cards: Var(3),
                            to: Target::Chosen(Var(2)),
                        },
                    ])),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 全体 「ポケモンのどうぐ」がついていない自分のベンチポケモンを好きなだけ選ぶ。その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、選んだポケモンにそれぞれつける。そして山札を切る。
    Entry {
        key: "「ポケモンのどうぐ」がついていない自分のベンチポケモンを好きなだけ選ぶ。\
              その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、\
              選んだポケモンにそれぞれつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        without_tool: true,
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ForEachPokemon {
                            pokemon: Var(0),
                            each: Var(1),
                            body: Box::new(Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::Trainer(TrainerKind::Tool),
                                    selection: Selection::UpTo(n(1)),
                                    store: Var(2),
                                },
                                Effect::AttachTool {
                                    cards: Var(2),
                                    to: Target::Chosen(Var(1)),
                                },
                            ])),
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 1）
    Entry {
        key: "おたがい、はくしゅをしよう！その後、おたがいのプレイヤーは、\
              それぞれ山札を1枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
                Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                },
            ])))
        },
    },
    // 全体 おたがいのバトルポケモンと、ついているすべてのカードを、それぞれの山札にもどして切る。［バトル場に次のポケモンを出すのは自分から。］
    Entry {
        key: "おたがいのバトルポケモンと、ついているすべてのカードを、\
              それぞれの山札にもどして切る。\
              ［バトル場に次のポケモンを出すのは自分から。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::You),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    }),
                ]),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::Opponent),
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
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(2),
                },
                Effect::PutInActive { card: Var(2) },
            ])))
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分の手札を{n}枚にする。（多いなら手札をトラッシュし、少ないなら山札を引く。{n}枚にするのは相手から。）（値 4、4）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札を4枚にする。\
              （多いなら手札をトラッシュし、少ないなら山札を引く。\
              4枚にするのは相手から。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::If {
                    cond: Cond::Compare(
                        sub(
                            Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            n(4),
                        ),
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::Opponent,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(sub(
                                Expr::CardsIn {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                n(4),
                            )),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: sub(
                            n(4),
                            Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                        ),
                    })),
                },
                Effect::If {
                    cond: Cond::Compare(
                        sub(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            n(4),
                        ),
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(sub(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            n(4),
                        )),
                        Destination::Discard,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(4),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    })),
                },
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ、自分の手札をオモテにして、おたがいに見せ合う。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札をオモテにして、\
              おたがいに見せ合う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(1),
                },
                Effect::Reveal { cards: Var(1) },
            ])))
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれの山札からカードを{n}枚、オモテを見せ合いながら引く。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれの山札からカードを2枚、\
              オモテを見せ合いながら引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(2),
                        store: Var(0),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                        store: Var(1),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                ]),
            ])))
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれサイドをすべて山札にもどして切る。その後、それぞれ山札を上から{n}枚、サイドとして置く。（値 3）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "おたがいのプレイヤーは、それぞれサイドをすべて山札にもどして切る。\
              その後、それぞれ山札を上から3枚、サイドとして置く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPrizes {
                        player: PlayerSpec::You,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    }),
                ]),
                Effect::seq([
                    Effect::CollectPrizes {
                        player: PlayerSpec::Opponent,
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
                Effect::PutDeckTopInPrizes {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                Effect::PutDeckTopInPrizes {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ山札を1枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
                Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                },
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ山札を2枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                },
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 3）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ山札を3枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                },
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ自分の山札を上から{n}枚オモテにして、相手に見せて、手札に加える。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ山札を上から1枚とり、\
              オモテを相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(0),
                    to: Destination::Hand,
                },
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 それぞれ山札を{n}枚引く。（値 4）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、それぞれ山札を4枚引く。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::You,
                    },
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::Opponent,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(4),
                    },
                ])),
            ))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                },
            ])))
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ自分の山札を上から{n}枚オモテにして、相手に見せて、手札に加える。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の山札を上から1枚オモテにして、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(0),
                    to: Destination::Hand,
                },
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 全体 おたがいのプレイヤーは、のぞむなら、それぞれ自分の手札から基本エネルギーを{n}枚まで選び、自分のポケモンに好きなようにつける。（相手から行う。）（値 3）
    Entry {
        key: "おたがいのプレイヤーは、のぞむなら、\
              それぞれ自分の手札から基本エネルギーを3枚まで選び、\
              自分のポケモンに好きなようにつける。（相手から行う。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::Opponent,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(3)),
                        store: Var(0),
                    },
                    Effect::Repeat {
                        times: Expr::Count(Var(0)),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::Opponent,
                                from: CardSource::Chosen(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::Opponent,
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::AttachEnergy {
                                cards: Var(1),
                                to: Target::Chosen(Var(2)),
                            },
                            Effect::Exclude {
                                cards: Var(1),
                                from: Var(0),
                            },
                        ])),
                    },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(3)),
                        store: Var(3),
                    },
                    Effect::Repeat {
                        times: Expr::Count(Var(3)),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Chosen(Var(3)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(4),
                            },
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(5),
                            },
                            Effect::AttachEnergy {
                                cards: Var(4),
                                to: Target::Chosen(Var(5)),
                            },
                            Effect::Exclude {
                                cards: Var(4),
                                from: Var(3),
                            },
                        ])),
                    },
                ]),
            ])))
        },
    },
    // 全体 おたがいのポケモン全員についているすべてのカードを、持ち主の山札にもどす。そして、それぞれ山札を切る。
    Entry {
        key: "おたがいのポケモン全員についているすべてのカードを、\
              持ち主の山札にもどす。そして、それぞれ山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(2),
                },
                Effect::MoveCards {
                    cards: Var(2),
                    to: Destination::DeckTop,
                },
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(3),
                },
                Effect::MoveCards {
                    cards: Var(3),
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
            ])))
        },
    },
    // 句 おたがいの山札を上から{n}枚ずつトラッシュする。（値 1）
    Entry {
        key: "おたがいの山札を上から1枚ずつトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、山札にもどして切る。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    // 句 次の相手の番、相手は手札からグッズを出して使えない。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。\
              次の相手の番、相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(effects(Effect::seq([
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
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    // 規則 〜なら、：追加で{type}と{type}と{type}エネルギーが1個ずつついている（値 炎、水、雷） ＋ 句 相手のポケモン{n}匹に、それぞれ{n}ダメージ。（値 3、110）
    // 規則 注記 ベンチは弱点・抵抗力を計算しない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。\
              追加で炎水雷エネルギーが1個ずつついているなら、相手のポケモン3匹に、\
              それぞれ110ダメージ。［ベンチは弱点・抵抗力を計算しない。\
              ］［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::EnergiesOverCostOfEach(vec![
                    EnergyType::Fire,
                    EnergyType::Water,
                    EnergyType::Lightning,
                ]))),
                store: Var(2),
            })
            .and(before_damage(Effect::when(
                Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)),
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(3)),
                    store: Var(1),
                },
            )))
            .and(also_damage(Target::Chosen(Var(1)), 110))
            .and(unprinted())
            .and(effects(Effect::seq([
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
            ])))
            .and(gx_attack()))
        },
    },
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどす。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 全体 このポケモンと、ついているすべてのカードを、自分の山札にもどす。その後、山札から好きなカードを{n}枚まで選び、手札に加える。そして山札を切る。（値 3）
    Entry {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどす。\
              その後、山札から好きなカードを3枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ])
                .and_then(Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(1),
                )),
            ))
        },
    },
    // 全体 このポケモンと、ついているすべてのカードを、自分の山札にもどす。その後、自分の山札から好きなカードを{n}枚選び、手札に加える。そして山札を切る。（値 1）
    Entry {
        key: "このポケモンと、ついているすべてのカードを、自分の山札にもどす。\
              その後、自分の山札から好きなカードを1枚選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ])
                .and_then(Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(1),
                )),
            ))
        },
    },
    // 句 このポケモンについている「{card_name}」の数ぶん、相手の山札を上からトラッシュする。
    Entry {
        key: "このポケモンについている「{card_name}」の数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |p| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: Expr::CardsMatching {
                    from: CardSource::Attached(Target::This),
                    filter: CardFilter::SameName(p.card(0)?),
                },
                store: Var(0),
            }))
        },
    },
    // 句 {count}ぶん、自分の山札から{cards}を選び、ベンチに出す。（値 このポケモンについているエネルギーの数、2進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンについているエネルギーの数ぶん、\
              自分の山札から2進化ポケモンを選び、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::Energies(Target::This), Cmp::Ge, n(1)),
                Effect::search_deck(
                    CardFilter::PokemonOfStage(Stage::Stage2),
                    Selection::Exactly(Expr::Energies(Target::This)),
                    Destination::Bench,
                    Var(0),
                ),
            )))
        },
    },
    // 句 {count}ぶんまで、自分の山札から{cards}を選び、相手に見せて、手札に加える。（値 このポケモンについているエネルギーの数、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンについているエネルギーの数ぶんまで、\
              自分の山札からトレーナーズを選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::UpTo(Expr::Energies(Target::This)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 {count}ぶん、相手の山札を上からトラッシュする。（値 炎、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている炎エネルギーの数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: Expr::EnergiesOf(Target::This, EnergyType::Fire),
                store: Var(0),
            }))
        },
    },
    // 全体 このポケモンについている{type}エネルギーをすべてトラッシュし、そのエネルギーの数ぶん、相手の山札をトラッシュする。（値 炎）
    Entry {
        key: "このポケモンについている炎エネルギーをすべてトラッシュし、\
              そのエネルギーの数ぶん、相手の山札をトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::SetNumber {
                    value: Expr::EnergiesOf(Target::This, EnergyType::Fire),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Count(Var(0)),
                    store: Var(2),
                },
            ])))
        },
    },
    // 句 {count}ぶん、相手の山札を上からトラッシュする。（値 超、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: Expr::EnergiesOf(Target::This, EnergyType::Psychic),
                store: Var(0),
            }))
        },
    },
    // 句 {count}ぶん、自分の山札を引く。（値 超、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている超エネルギーの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::EnergiesOf(Target::This, EnergyType::Psychic),
            }))
        },
    },
    // 句 {count}ぶん、相手の山札を上からトラッシュする。（値 闘、このポケモンについている{type}エネルギーの数）
    Entry {
        key: "このポケモンについている闘エネルギーの数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: Expr::EnergiesOf(Target::This, EnergyType::Fighting),
                store: Var(0),
            }))
        },
    },
    // 全体 このポケモンにダメカンがのっているなら、相手の山札を上から{n}枚トラッシュする。（値 4）
    Entry {
        key: "このポケモンにダメカンがのっているなら、\
              相手の山札を上から4枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(1)),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                    store: Var(0),
                },
            )))
        },
    },
    // 全体 このワザは、自分の手札が1枚もないなら、このワザを使うためのエネルギーがこのポケモンについていなくても、使える。
    Entry {
        key: "このワザは、自分の手札が1枚もないなら、\
              このワザに必要なエネルギーがこのポケモンについていなくても、使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Eq,
                    n(0),
                ),
                [],
            ))
        },
    },
    // 全体 このワザは、自分の手札が1枚もないなら、{type}エネルギー{n}個で使える。（値 水、1）
    Entry {
        key: "このワザは、自分の手札が1枚もないなら、水エネルギー1個で使える。",
        build: |_| {
            Ok(alternate_cost(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Eq,
                    n(0),
                ),
                [EnergyType::Water],
            ))
        },
    },
    // 規則 〜なら、：この番に、手札から「{card_name}」を出して使っていた ＋ 句 相手の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "この番に、手札から「{card_name}」を出して使っていたなら、\
              相手の山札を上から3枚トラッシュする。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::PlayedThisTurn(PlayerSpec::You, CardFilter::SameName(p.card(0)?)),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(0),
                },
            )))
        },
    },
    // 全体 のぞむなら、おたがいのバトルポケモンについているすべてのカードを、それぞれの山札にもどして切る。
    Entry {
        key: "のぞむなら、おたがいのバトルポケモンについているすべてのカードを、\
              それぞれの山札にもどして切る。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Active(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Active(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    store: Var(1),
                },
                Effect::seq([
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ])
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
                Effect::CollectCards {
                    from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(2),
                },
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(3),
                },
                Effect::seq([
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::DeckTop,
                    },
                    Effect::MoveCards {
                        cards: Var(3),
                        to: Destination::DeckTop,
                    },
                ])
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンと、ついているすべてのカードを、山札にもどして切る。
    Entry {
        key: "のぞむなら、このポケモンと、ついているすべてのカードを、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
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
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "のぞむなら、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどして切る。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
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
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 相手に相手自身の山札を切らせる。
    Entry {
        key: "のぞむなら、相手に相手自身の山札を切らせる。",
        build: |_| {
            Ok(effects(optional(Effect::ShuffleDeck {
                player: PlayerSpec::Opponent,
            })))
        },
    },
    // 全体 のぞむなら、相手に相手自身の手札をすべて山札にもどして切らせる。その場合、相手は山札を{n}枚引く。（値 4）
    Entry {
        key: "のぞむなら、相手に相手自身の手札をすべて山札にもどして切らせる。\
              その場合、相手は山札を4枚引く。",
        build: |_| {
            Ok(effects(optional(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                }),
            )))
        },
    },
    // 全体 のぞむなら、相手のバトルポケモンを{condition}にしてよい。その場合、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。（値 マヒ）
    Entry {
        key: "のぞむなら、相手のバトルポケモンをマヒにしてよい。\
              その場合、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "のぞむなら、自分の山札から好きなカードを1枚選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(optional(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "のぞむなら、自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(optional(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "のぞむなら、自分の山札から好きなカードを3枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(optional(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、草エネルギー、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "のぞむなら、自分の山札から草エネルギーを2枚選び、\
              ベンチポケモン1匹につけてよい。そして山札を切る。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Grass),
                            selection: Selection::Exactly(n(2)),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "のぞむなら、自分の山札にある好きなカードを3枚まで、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(optional(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の山札を{n}枚引く。（値 5）
    Entry {
        key: "のぞむなら、自分の山札を5枚引く。",
        build: |_| {
            Ok(effects(optional(Effect::Draw {
                player: PlayerSpec::You,
                count: n(5),
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、、名前に「化石」とつくグッズ）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 50）
    Entry {
        key: "のぞむなら、自分の手札から、名前に「化石」とつく「グッズ」を1枚選び、\
              トラッシュしてよい。その場合、50ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Trainer(TrainerKind::Item),
                            CardFilter::NameContains(name_part("化石")?),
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
            .and(bonus_damage(mul(Expr::Count(Var(1)), n(50))))
            .and(effects(Effect::when(
                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Item),
                        CardFilter::NameContains(name_part("化石")?),
                    ]),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                ),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、エネルギー、ベンチポケモン）
    Entry {
        key: "のぞむなら、自分の手札からエネルギーを1枚選び、\
              自分のベンチポケモンにつけてよい。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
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
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、グッズ）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 40）
    Entry {
        key: "のぞむなら、自分の手札からグッズを1枚選び、トラッシュしてよい。\
              その場合、40ダメージを追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Item),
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
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                ),
            ))))
        },
    },
    // 全体 のぞむなら、自分の手札から基本エネルギーを{n}枚まで選び、ベンチポケモンに好きなようにつける。その後、つけたポケモンのHPをすべて回復する。（値 2）
    Entry {
        key: "のぞむなら、自分の手札から基本エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。\
              その後、つけたポケモンのHPをすべて回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::Repeat {
                        times: Expr::Count(Var(0)),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Chosen(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::ChooseReceiver {
                                energy: Var(1),
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                store: Var(2),
                            },
                            Effect::seq([
                                Effect::SetNumber {
                                    value: Expr::CardsMatching {
                                        from: CardSource::Attached(Target::Chosen(Var(2))),
                                        filter: CardFilter::Any,
                                    },
                                    store: Var(3),
                                },
                                Effect::AttachEnergy {
                                    cards: Var(1),
                                    to: Target::Chosen(Var(2)),
                                },
                                Effect::when(
                                    Cond::Compare(
                                        Expr::CardsMatching {
                                            from: CardSource::Attached(Target::Chosen(Var(2))),
                                            filter: CardFilter::Any,
                                        },
                                        Cmp::Gt,
                                        Expr::Count(Var(3)),
                                    ),
                                    Effect::Heal {
                                        target: Target::Chosen(Var(2)),
                                        amount: mul(
                                            Expr::DamageCounters(Target::Chosen(Var(2))),
                                            n(10),
                                        ),
                                    },
                                ),
                            ]),
                            Effect::Exclude {
                                cards: Var(1),
                                from: Var(0),
                            },
                        ])),
                    },
                ]),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    Entry {
        key: "のぞむなら、自分の手札から基本エネルギーを2枚まで選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、悪エネルギー、ベンチポケモン）
    Entry {
        key: "のぞむなら、自分の手札から悪エネルギーを1枚選び、\
              ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::Exactly(n(1)),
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
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    Entry {
        key: "のぞむなら、自分の手札から炎エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ]))))
        },
    },
    // 全体 のぞむなら、自分の手札から{type}エネルギーを{n}枚まで選び、ベンチポケモンに好きなようにつけてよい。その後、つけたポケモンのHPをすべて回復する。（値 草、2）
    Entry {
        key: "のぞむなら、自分の手札から草エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつけてよい。\
              その後、つけたポケモンのHPをすべて回復する。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::Repeat {
                        times: Expr::Count(Var(0)),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Chosen(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::ChooseReceiver {
                                energy: Var(1),
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                store: Var(2),
                            },
                            Effect::seq([
                                Effect::SetNumber {
                                    value: Expr::CardsMatching {
                                        from: CardSource::Attached(Target::Chosen(Var(2))),
                                        filter: CardFilter::Any,
                                    },
                                    store: Var(3),
                                },
                                Effect::AttachEnergy {
                                    cards: Var(1),
                                    to: Target::Chosen(Var(2)),
                                },
                                Effect::when(
                                    Cond::Compare(
                                        Expr::CardsMatching {
                                            from: CardSource::Attached(Target::Chosen(Var(2))),
                                            filter: CardFilter::Any,
                                        },
                                        Cmp::Gt,
                                        Expr::Count(Var(3)),
                                    ),
                                    Effect::Heal {
                                        target: Target::Chosen(Var(2)),
                                        amount: mul(
                                            Expr::DamageCounters(Target::Chosen(Var(2))),
                                            n(10),
                                        ),
                                    },
                                ),
                            ]),
                            Effect::Exclude {
                                cards: Var(1),
                                from: Var(0),
                            },
                        ])),
                    },
                ]),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、鋼エネルギー）
    Entry {
        key: "のぞむなら、自分の手札から鋼エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、雷エネルギー、ベンチポケモン）
    Entry {
        key: "のぞむなら、自分の手札から雷エネルギーを1枚選び、\
              ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::Exactly(n(1)),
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
    // 規則 のぞむなら、 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 5）
    Entry {
        key: "のぞむなら、自分の手札が5枚になるように、山札を引く。",
        build: |_| {
            Ok(effects(optional(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(5),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "のぞむなら、自分の手札が6枚になるように、山札を引いてよい。",
        build: |_| {
            Ok(effects(optional(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(6),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "のぞむなら、自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(effects(optional(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(6),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "のぞむなら、自分の手札にある基本エネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分の手札、基本エネルギー、ベンチポケモン）
    Entry {
        key: "のぞむなら、自分の手札にある基本エネルギーを2枚まで、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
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
    // 規則 のぞむなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、炎エネルギー、ベンチポケモン）
    Entry {
        key: "のぞむなら、自分の手札にある炎エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(1)),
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
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、炎エネルギー）
    Entry {
        key: "のぞむなら、自分の手札にある炎エネルギーを3枚まで、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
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
            ))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 5、炎エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "のぞむなら、自分の手札にある炎エネルギーを5枚まで、\
              自分のポケモンに好きなようにつける。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(5)),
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
            .and(gx_attack()))
        },
    },
    // 規則 のぞむなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、草エネルギー、自分のポケモン）
    Entry {
        key: "のぞむなら、自分の手札にある草エネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(effects(optional(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 規則 のぞむなら、 ＋ 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その場合、 ＋ 句 {n}ダメージ追加。（値 70）
    Entry {
        key: "のぞむなら、自分の手札を1枚選び、トラッシュする。\
              その場合、70ダメージ追加。",
        build: |_| {
            Ok(before_damage(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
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
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                ),
            ))))
        },
    },
    // 全体 ウラが出るまでコインを投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。（値 2）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数×2枚ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: mul(Expr::Heads(Var(0)), n(2)),
                        store: Var(1),
                    },
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の山札を上からトラッシュする。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、相手の山札をトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Heads(Var(0)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の山札を上からトラッシュする。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Heads(Var(0)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の手札からオモテを見ないで選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、\
              相手の手札からオモテを見ないで選び、そのカードのオモテを見て、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: Expr::Heads(Var(0)),
                        store: Var(1),
                    },
                    Effect::Reveal { cards: Var(1) },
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
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の手札からオモテを見ないで選び、トラッシュする。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、\
              相手の手札からオモテを見ないで選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: Expr::Heads(Var(0)),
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
    // 句 {coins}オモテの数ぶん、自分の山札を引く。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Heads(Var(0)),
                },
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、このポケモンにつける。（値 ウラが出るまでコインを投げ、、「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、\
              自分の山札から「基本雷エネルギー」を選び、このポケモンにつける。\
              そして山札を切る。",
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
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                            selection: Selection::UpTo(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::This,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、このポケモンにつける。（値 ウラが出るまでコインを投げ、、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、\
              自分の山札から基本エネルギーを選び、このポケモンにつける。\
              そして山札を切る。",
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
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::This,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、手札に加える。（値 ウラが出るまでコインを投げ、、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、\
              自分の山札から好きなカードを選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::UpTo(Expr::Heads(Var(0))),
                        Destination::Hand,
                        Var(1),
                    ),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、このポケモンにつける。（値 ウラが出るまでコインを投げ、、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、\
              自分の山札から水エネルギーを選び、このポケモンにつける。\
              そして山札を切る。",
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
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::UpTo(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::This,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、手札に加える。（値 ウラが出るまでコインを投げ、、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、\
              自分の山札にある好きなカードを、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::UpTo(Expr::Heads(Var(0))),
                        Destination::Hand,
                        Var(1),
                    ),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の山札を上からトラッシュする。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Heads(Var(0)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 規則 コインを1回投げウラなら、 ＋ 句 自分の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "コインを1回投げウラなら、自分の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
                        store: Var(0),
                    },
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、このポケモンから進化するカードを、自分のトラッシュから1枚選び、このポケモンにのせて進化させる。
    Entry {
        key: "コインを1回投げオモテなら、このポケモンから進化するカードを、\
              自分のトラッシュから1枚選び、このポケモンにのせて進化させる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(2),
                },
                Effect::when(
                    Cond::heads(Var(2)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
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
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、次の相手の番のはじめに、相手は山札を引けない。
    Entry {
        key: "コインを1回投げオモテなら、次の相手の番のはじめに、\
              相手は山札を引けない。",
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
                        effect: ContinuousEffect::TurnDraw(0),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、相手のバトルポケモンと、ついているすべてのカードを、すべてウラにして切り、相手の山札の下にもどす。
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンと、\
              ついているすべてのカードを、すべてウラにして切り、\
              相手の山札の下にもどす。",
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
                        Effect::SetNumber {
                            value: Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Deck,
                            },
                            store: Var(1),
                        },
                        Effect::seq([
                            Effect::CollectPokemon {
                                target: Target::Active(PlayerSpec::Opponent),
                                store: Var(3),
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::DeckTop,
                            },
                        ]),
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::Opponent,
                            count: sub(
                                Expr::CardsIn {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Deck,
                                },
                                Expr::Count(Var(1)),
                            ),
                            store: Var(2),
                        },
                        Effect::ShuffleToDeckBottom { cards: Var(2) },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンと、\
              ついているすべてのカードを、相手の山札にもどして切る。",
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
                            to: Destination::DeckTop,
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::ShuffleDeck {
                                player: PlayerSpec::Opponent,
                            },
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。",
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
                    ]),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、相手のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
    Entry {
        key: "コインを1回投げオモテなら、相手のポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、相手の山札にもどして切る。",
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
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::seq([
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::DeckTop,
                            },
                            Effect::ShuffleDeck {
                                player: PlayerSpec::Opponent,
                            },
                        ]),
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手の山札を上から1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                        store: Var(0),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "コインを1回投げオモテなら、相手の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                        store: Var(0),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の山札を上から{n}枚トラッシュする。（値 5）
    // 規則 （同じコインの）ウラなら、 ＋ 句 自分の山札を上から{n}枚トラッシュする。（値 5）
    Entry {
        key: "コインを1回投げオモテなら、相手の山札を上から5枚トラッシュする。\
              ウラなら、自分の山札を上から5枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(
                        Cond::heads(Var(1)),
                        Effect::DiscardDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(5),
                            store: Var(0),
                        },
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(2),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手の手札からオモテを見ないで1枚選び、\
              トラッシュする。",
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
                        Effect::PickUnseen {
                            player: PlayerSpec::Opponent,
                            count: n(1),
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手の手札からオモテを見ないで1枚選ぶ。\
              その後、そのカードを見てから相手の山札にもどし、山札を切る。",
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
                        Effect::PickUnseen {
                            player: PlayerSpec::Opponent,
                            count: n(1),
                            store: Var(0),
                        },
                        Effect::Reveal { cards: Var(0) },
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 3）
    Entry {
        key: "コインを1回投げオモテなら、相手の手札からオモテを見ないで3枚選ぶ。\
              その後、そのカードを見てから相手の山札にもどし、山札を切る。",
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
                        Effect::PickUnseen {
                            player: PlayerSpec::Opponent,
                            count: n(3),
                            store: Var(0),
                        },
                        Effect::Reveal { cards: Var(0) },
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュからエネルギーを1枚選び、\
              このポケモンにつける。",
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
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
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
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュからグッズを1枚選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Trainer(TrainerKind::Item),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のトラッシュから基本エネルギーを1枚選び、このポケモンにつける。",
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
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のトラッシュから基本エネルギーを1枚選び、ベンチポケモンにつける。",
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
                        Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::BasicEnergy,
                                selection: Selection::Exactly(n(1)),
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
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、好きなカード）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュから好きなカードを1枚選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、好きなカード）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュから好きなカードを1枚選び、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュから炎エネルギーを1枚選び、\
              このポケモンにつける。",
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
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fire),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュにあるグッズを1枚、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Trainer(TrainerKind::Item),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の場のポケモン{n}匹から進化するカードを、自分の山札から{n}枚選び、そのポケモンにのせて進化させる。（値 1、1）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の場のポケモン1匹から進化するカードを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させる。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(2),
                },
                Effect::when(
                    Cond::heads(Var(2)),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::Field(PlayerSpec::You),
                                    EvolveTiming::AnyTime,
                                ),
                                selection: Selection::Exactly(n(1)),
                                store: Var(0),
                            },
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::EvolvesInto(Var(0), EvolveTiming::AnyTime),
                                selection: Selection::Exactly(n(1)),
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、M進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からM進化ポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::PokemonWithTag(CardTag::MegaEvolution),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、自分の山札から「{card_name}」を1枚選び、この「{card_name}」にのせて進化させる。そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、\
              自分の山札から「{card_name}」を1枚選び、\
              この「{card_name}」にのせて進化させる。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::SameName(p.card(0)?),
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
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、\
              自分の山札から「{card_name}」を1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::SameName(p.card(0)?),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、\
              自分の山札から「ポケモンのどうぐ」を1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Tool),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本水エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、\
              自分の山札から「基本水エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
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
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                                selection: Selection::UpTo(n(2)),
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からグッズを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Item),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からサポートを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Supporter),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、\
              このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果など\
              は、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。\
              そして山札を切る。",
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
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::CanBeBenched,
                            ]),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::ReplaceCard {
                            card: Var(1),
                            pokemon: Target::This,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Pokemon,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から基本エネルギーを3枚まで選び、\
              このポケモンにつける。そして山札を切る。",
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
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::This,
                            },
                        ]),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。ウラなら、自分の手札を1枚選び、トラッシュする。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、\
              手札に加える。そして山札を切る。\
              ウラなら、自分の手札を1枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::If {
                    cond: Cond::heads(Var(0)),
                    then: Box::new(Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(2),
                    ))),
                },
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 5、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から水エネルギーを5枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(3),
                },
                Effect::when(
                    Cond::heads(Var(3)),
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::EnergyOf(EnergyType::Water),
                                    selection: Selection::UpTo(n(5)),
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
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から炎エネルギーを1枚選び、\
              このポケモンにつける。そして山札を切る。",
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
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Fire),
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から炎エネルギーを2枚まで選び、\
              このポケモンにつける。そして山札を切る。",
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
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Fire),
                                selection: Selection::UpTo(n(2)),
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
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 5、草エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から草エネルギーを5枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(3),
                },
                Effect::when(
                    Cond::heads(Var(3)),
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                                    selection: Selection::UpTo(n(5)),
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
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 2、超エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から超エネルギーを2枚選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(3),
                },
                Effect::when(
                    Cond::heads(Var(3)),
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                                    selection: Selection::Exactly(n(2)),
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
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを1回投げオモテなら、自分の山札にある「{card_name}」を1枚、この「{card_name}」にのせて進化させる。そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、\
              自分の山札にある「{card_name}」を1枚、\
              この「{card_name}」にのせて進化させる。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(2),
                },
                Effect::when(
                    Cond::heads(Var(2)),
                    Effect::seq([
                        Effect::when(
                            Cond::Matches(Target::This, PokemonFilter::SameName(p.card(1)?)),
                            Effect::seq([
                                Effect::CollectPokemon {
                                    target: Target::This,
                                    store: Var(1),
                                },
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::SameName(p.card(0)?),
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(0),
                                },
                                Effect::when(
                                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                    Effect::Evolve {
                                        card: Var(0),
                                        pokemon: Var(1),
                                    },
                                ),
                            ]),
                        ),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にあるグッズを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Item),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にあるサポートを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Supporter),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、ドラゴンポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にあるドラゴンポケモンを1枚、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck(
                        CardFilter::PokemonOfType(EnergyType::Dragon),
                        Selection::Exactly(n(1)),
                        Destination::Bench,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にあるポケモンを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck_revealed(
                        CardFilter::Pokemon,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にある好きなカードを1枚、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::heads(Var(1)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、自分の山札を1枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 {count}ぶん、相手の山札を上からトラッシュする。（値 このポケモンにのっているダメカンの数）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、\
              このポケモンにのっているダメカンの数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(1)), Cmp::Ge, n(2)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: Expr::DamageCounters(Target::This),
                        store: Var(0),
                    },
                ),
            ])))
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを2回投げ、すべてオモテなら、自分の山札からポケモンを1枚選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(1)), Cmp::Ge, n(2)),
                    Effect::search_deck(
                        CardFilter::Pokemon,
                        Selection::Exactly(n(1)),
                        Destination::Bench,
                        Var(0),
                    ),
                ),
            ])))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。（値 2、2）
    Entry {
        key: "コインを2回投げ、オモテの数×2枚ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: mul(Expr::Heads(Var(0)), n(2)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の山札を上からトラッシュする。（値 2、コインを{n}回投げ、）
    Entry {
        key: "コインを2回投げ、オモテの数ぶん、相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Heads(Var(0)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 コインを{n}回投げ、オモテの数ぶん、自分のトラッシュから{cards}を選び、相手に見せて、手札に加える。（値 2、好きなカード）
    Entry {
        key: "コインを2回投げ、オモテの数ぶん、自分のトラッシュにある好きなカードを、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::Exactly(Expr::Heads(Var(0))),
                    Destination::Hand,
                    Var(1),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数ぶんまで、自分の山札から{type}ポケモンを選び、ベンチに出す。そして山札を切る。（値 2、草）
    Entry {
        key: "コインを2回投げ、オモテの数ぶんまで、自分の山札から草ポケモンを選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck(
                        CardFilter::PokemonOfType(EnergyType::Grass),
                        Selection::UpTo(Expr::Heads(Var(0))),
                        Destination::Bench,
                        Var(1),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げる。1回でもオモテなら、相手の手札を見て、オモテの数ぶんのカードを、相手の山札にもどして切る。（値 2）
    Entry {
        key: "コインを2回投げる。\
              1回でもオモテなら、相手の手札を見て、オモテの数ぶんのカードを、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                store: Var(1),
                            },
                            Effect::Reveal { cards: Var(1) },
                        ]),
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(Expr::Heads(Var(0))),
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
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
    // 全体 コインを{n}回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、選んだカードを好きな順番に入れ替えて、相手の山札の下にもどす。（値 2）
    Entry {
        key: "コインを2回投げる。\
              オモテが出たなら、相手の手札を見て、\
              その中からカードをオモテの数ぶん選び、\
              選んだカードを好きな順番に入れ替えて、相手の山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                store: Var(1),
                            },
                            Effect::Reveal { cards: Var(1) },
                        ]),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(Expr::Heads(Var(0))),
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::DeckBottom,
                            },
                        ]),
                    ]),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、自分の山札を引く。（値 2、コインを{n}回投げ、）
    Entry {
        key: "コインを2回投げオモテの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Heads(Var(0)),
                },
            ])))
        },
    },
    // 全体 コインを{n}回投げ、1回でもオモテなら、相手の手札を見る。その後、その中のカードをオモテの数ぶん選び、トラッシュする。（値 3）
    Entry {
        key: "コインを3回投げ、1回でもオモテなら、相手の手札を見る。\
              その後、その中のカードをオモテの数ぶん選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                store: Var(1),
                            },
                            Effect::Reveal { cards: Var(1) },
                        ]),
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Chosen(Var(1)),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(Expr::Heads(Var(0))),
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::Discard,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}枚ぶんまで、自分の山札から基本エネルギーを選び、自分のポケモンに好きなようにつける。（値 3、2）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを3回投げ、オモテの数×2枚ぶんまで、\
              自分の山札から基本エネルギーを選び、自分のポケモンに好きなようにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(3)),
                        store: Var(0),
                    },
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(mul(Expr::Heads(Var(0)), n(2))),
                            store: Var(1),
                        },
                        Effect::attach_freely(
                            Var(1),
                            PokemonGroup::Field(PlayerSpec::You),
                            Var(2),
                            Var(3),
                        ),
                    ]),
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。（値 3、3）
    Entry {
        key: "コインを3回投げ、オモテの数×3枚ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: mul(Expr::Heads(Var(0)), n(3)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、相手の山札を上からトラッシュする。（値 3、コインを{n}回投げ、）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: Expr::Heads(Var(0)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数ぶん、相手の手札からオモテを見ないでカードを選ぶ。その後、そのカードを見てから相手の山札にもどし、山札を切る。（値 3）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、\
              相手の手札からオモテを見ないでカードを選ぶ。\
              その後、そのカードを見てから相手の山札にもどし、山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::PickUnseen {
                            player: PlayerSpec::Opponent,
                            count: Expr::Heads(Var(0)),
                            store: Var(1),
                        },
                        Effect::Reveal { cards: Var(1) },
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
    // 句 {coins}オモテの数ぶん、相手の手札からオモテを見ないで選び、トラッシュする。（値 3、コインを{n}回投げ、）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、相手の手札からオモテを見ないで選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: Expr::Heads(Var(0)),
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
    // 句 {coins}オモテの数ぶん、自分のトラッシュから{cards}を選び、ベンチの{kind}に好きなようにつける。（値 3、コインを{n}回投げ、、基本エネルギー、「ポケモンEX」）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、\
              自分のトラッシュから基本エネルギーを選び、\
              ベンチの「ポケモンEX」に好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::OldEx),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::attach_freely_among(
                            Var(1),
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::OldEx),
                            Var(2),
                            Var(3),
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 句 コインを{n}回投げ、オモテの数ぶん、自分のトラッシュから{cards}を選び、相手に見せて、手札に加える。（値 3、好きなカード）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、\
              自分のトラッシュから好きなカードを選び、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::Exactly(Expr::Heads(Var(0))),
                    Destination::Hand,
                    Var(1),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、自分のトラッシュから{cards}を選び、ベンチポケモンに好きなようにつける。（値 3、コインを{n}回投げ、、水エネルギー）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、\
              自分のトラッシュから水エネルギーを選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::Exactly(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::attach_freely(
                            Var(1),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(2),
                            Var(3),
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数ぶんまで、自分のトラッシュから「基本{type}エネルギー」を選び、ベンチポケモンに好きなようにつける。（値 3、雷）
    Entry {
        key: "コインを3回投げ、オモテの数ぶんまで、\
              自分のトラッシュから「基本雷エネルギー」を選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                                selection: Selection::UpTo(Expr::Heads(Var(0))),
                                store: Var(1),
                            },
                            Effect::attach_freely(
                                Var(1),
                                PokemonGroup::Bench(PlayerSpec::You),
                                Var(2),
                                Var(3),
                            ),
                        ]),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数ぶんまで、自分のトラッシュから基本エネルギーを選び、ベンチポケモンに好きなようにつける。（値 3）
    Entry {
        key: "コインを3回投げ、オモテの数ぶんまで、\
              自分のトラッシュから基本エネルギーを選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::BasicEnergy,
                                selection: Selection::UpTo(Expr::Heads(Var(0))),
                                store: Var(1),
                            },
                            Effect::attach_freely(
                                Var(1),
                                PokemonGroup::Bench(PlayerSpec::You),
                                Var(2),
                                Var(3),
                            ),
                        ]),
                    ),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分のトラッシュから{cards}を選び、相手に見せて、手札に加える。（値 3、コインを{n}回投げ、、好きなカード）
    Entry {
        key: "コインを3回投げ、オモテの数ぶんまで、\
              自分のトラッシュから好きなカードを選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::UpTo(Expr::Heads(Var(0))),
                    Destination::Hand,
                    Var(1),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から「{card_name}」を選び、ベンチに出す。（値 3、コインを{n}回投げ、）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを3回投げ、オモテの数ぶんまで、\
              自分の山札から「{card_name}」を選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck(
                        CardFilter::SameName(p.card(0)?),
                        Selection::UpTo(Expr::Heads(Var(0))),
                        Destination::Bench,
                        Var(1),
                    ),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、相手に見せて、手札に加える。（値 3、コインを{n}回投げ、、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを3回投げ、オモテの数ぶんまで、自分の山札にあるエネルギーを、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck_revealed(
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        Selection::UpTo(Expr::Heads(Var(0))),
                        Destination::Hand,
                        Var(1),
                    ),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数ぶんまで自分のポケモンを選ぶ。その後、選んだポケモンから進化するカードを、自分の山札から1枚ずつ選び、それぞれにのせて進化させる。そして山札を切る。（値 3）
    Entry {
        key: "コインを3回投げ、オモテの数ぶんまで自分のポケモンを選ぶ。\
              その後、選んだポケモンから進化するカードを、自分の山札から1枚ずつ選び、\
              それぞれにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                            selection: Selection::UpTo(Expr::Heads(Var(0))),
                            store: Var(1),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ForEachPokemon {
                                    pokemon: Var(1),
                                    each: Var(2),
                                    body: Box::new(Effect::seq([
                                        Effect::ChooseCards {
                                            chooser: PlayerSpec::You,
                                            from: CardSource::Zone {
                                                player: PlayerSpec::You,
                                                zone: CardZone::Deck,
                                            },
                                            filter: CardFilter::EvolvesFrom(
                                                Target::Chosen(Var(2)),
                                                EvolveTiming::AnyTime,
                                            ),
                                            selection: Selection::Exactly(n(1)),
                                            store: Var(3),
                                        },
                                        Effect::Evolve {
                                            card: Var(3),
                                            pokemon: Var(2),
                                        },
                                    ])),
                                },
                                Effect::ShuffleDeck {
                                    player: PlayerSpec::You,
                                },
                            ]),
                        ),
                    ]),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げる。オモテが出たなら、相手の手札を見て、その中からカードをオモテの数ぶん選び、相手の山札にもどして切る。（値 3）
    Entry {
        key: "コインを3回投げる。\
              オモテが出たなら、相手の手札を見て、\
              その中からカードをオモテの数ぶん選び、相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                store: Var(1),
                            },
                            Effect::Reveal { cards: Var(1) },
                        ]),
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(Expr::Heads(Var(0))),
                            store: Var(2),
                        },
                        Effect::seq([
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::DeckTop,
                            },
                            Effect::ShuffleDeck {
                                player: PlayerSpec::Opponent,
                            },
                        ]),
                    ]),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げる。オモテが出たなら、相手の手札を見て、その中からトレーナーズをオモテの数ぶん選び、トラッシュする。（値 3）
    Entry {
        key: "コインを3回投げる。\
              オモテが出たなら、相手の手札を見て、\
              その中からトレーナーズをオモテの数ぶん選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::seq([
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                store: Var(1),
                            },
                            Effect::Reveal { cards: Var(1) },
                        ]),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::AnyTrainer,
                                selection: Selection::Exactly(Expr::Heads(Var(0))),
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::Discard,
                            },
                        ]),
                    ]),
                ),
            ])))
        },
    },
    // 全体 コインを{n}回投げ、オモテの数ぶんまで、自分の山札にある{type}エネルギーを、自分の{kind}1匹につける。そして山札を切る。（値 4、雷、「ポケモンGX・EX」）
    Entry {
        key: "コインを4回投げ、オモテの数ぶんまで、自分の山札にある雷エネルギーを、\
              自分の「ポケモンGX・EX」1匹につける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(4)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::GxOrOldEx),
                        ),
                        Effect::seq([
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                                    selection: Selection::UpTo(Expr::Heads(Var(0))),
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
                                                filter: PokemonFilter::WithTag(CardTag::GxOrOldEx),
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
                            ]),
                            Effect::ShuffleDeck {
                                player: PlayerSpec::You,
                            },
                        ]),
                    ),
                ),
            ])))
        },
    },
    // 句 {coins}オモテの数ぶん、自分の山札を引く。（値 5、コインを{n}回投げ、）
    Entry {
        key: "コインを5回投げ、オモテの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(5)),
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Heads(Var(0)),
                },
            ])))
        },
    },
    // 全体 ジャンケンをして、勝ったプレイヤーは、自身の山札を{n}枚引く。負けたプレイヤーは、自身の山札を上から{n}枚トラッシュする。（値 3、3）
    Entry {
        key: "ジャンケンをして、勝ったプレイヤーは、自身の山札を3枚引く。\
              負けたプレイヤーは、自身の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PlayRockPaperScissors { store: Var(0) },
                Effect::If {
                    cond: Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    then: Box::new(Effect::seq([
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(3),
                        },
                        Effect::DiscardDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(3),
                            store: Var(1),
                        },
                    ])),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::Draw {
                            player: PlayerSpec::Opponent,
                            count: n(3),
                        },
                        Effect::DiscardDeckTop {
                            player: PlayerSpec::You,
                            count: n(3),
                            store: Var(2),
                        },
                    ]))),
                },
            ])))
        },
    },
    // 全体 ダメカン{n}個を、相手のポケモンに好きなようにのせる。この番、自分の手札から「{card_name}」を出して使っていたなら、のせるダメカンの数は{n}個になる。（値 4、13）
    Entry {
        key: "ダメカン4個を、相手のポケモンに好きなようにのせる。\
              この番、自分の手札から「{card_name}」を出して使っていたなら、\
              のせるダメカンの数は13個になる。",
        build: |p| {
            Ok(effects(Effect::distribute_damage_counters(
                PokemonGroup::Field(PlayerSpec::Opponent),
                add(
                    n(4),
                    mul(
                        Expr::Holds(Box::new(Cond::PlayedThisTurn(
                            PlayerSpec::You,
                            CardFilter::SameName(p.card(0)?),
                        ))),
                        n(9),
                    ),
                ),
                Var(0),
            )))
        },
    },
    // 句 ダメカンがのっている相手のベンチポケモン{n}匹と、ついているすべてのカードを、山札にもどして切る。（値 1）
    Entry {
        key: "ダメカンがのっている相手のベンチポケモン1匹と、\
              ついているすべてのカードを、山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Damaged,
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
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    }),
                ]),
            ])))
        },
    },
    // 規則 〜なら、：前の相手の番に、相手のポケモンがGXワザを使っていた ＋ 句 相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
    Entry {
        key: "前の相手の番に、相手のポケモンがGXワザを使っていたなら、\
              相手のバトルポケモンと、ついているすべてのカードを、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::GxAttackedLastTurn(PlayerSpec::Opponent),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::Opponent),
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
                ]),
            )))
        },
    },
    // 全体 場に出ている相手のスタジアムをトラッシュする。トラッシュした場合、次の相手の番、相手は手札からスタジアムを出せない。
    Entry {
        key: "場に出ている相手のスタジアムをトラッシュする。\
              トラッシュした場合、次の相手の番、相手は手札からスタジアムを出せない。",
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
                .and_then(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::Opponent,
                    recipients: Recipients::Players(Whose::Own),
                    effect: ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                }),
            ))
        },
    },
    // 全体 相手がすでにとったサイドの枚数ぶんまで、自分のトラッシュから「基本{type}エネルギー」を選び、自分のポケモンに好きなようにつける。（値 雷）
    Entry {
        key: "相手がすでにとったサイドの枚数ぶんまで、\
              自分のトラッシュから「基本雷エネルギー」を選び、\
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
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(sub(
                            n(6),
                            Expr::PrizesRemaining(PlayerSpec::Opponent),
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
    // 全体 相手のトラッシュからたねポケモンの「ポケモンV」を1枚選び、相手のベンチに出す。その後、そのポケモンの残りHPが「{n}」になるように、ダメカンをのせる。（値 30）
    Entry {
        key: "相手のトラッシュからたねポケモンの「ポケモンV」を1枚選び、\
              相手のベンチに出す。\
              その後、そのポケモンの残りHPが「30」になるように、ダメカンをのせる。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::AllOf(vec![
                                CardFilter::BasicPokemon,
                                CardFilter::PokemonWithTag(CardTag::V),
                            ]),
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ])
                .and_then(Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: sub(Expr::RemainingCounters(Target::Chosen(Var(0))), n(3)),
                }),
            )))
        },
    },
    // 句 相手のトラッシュからたねポケモンを{n}枚選び、相手のベンチに出す。（値 1）
    Entry {
        key: "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。",
        build: |_| {
            Ok(effects(Effect::when(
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
                        selection: Selection::Exactly(min(
                            n(1),
                            Expr::BenchRoom(PlayerSpec::Opponent),
                        )),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ]),
            )))
        },
    },
    // 全体 相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。その後、そのポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。\
              その後、そのポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(effects(Effect::when(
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
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ])
                .and_then(Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(0)),
                    count: n(3),
                }),
            )))
        },
    },
    // 全体 相手のトラッシュからエネルギーを{n}枚まで選び、相手のポケモンに好きなようにつける。（値 3）
    Entry {
        key: "相手のトラッシュからエネルギーを3枚まで選び、\
              相手のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::UpTo(n(3)),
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
    // 句 相手のトラッシュからエネルギーを{n}枚選び、相手のポケモンに好きなようにつける。（値 3）
    Entry {
        key: "相手のトラッシュからエネルギーを3枚選び、\
              相手のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::Exactly(n(3)),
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
    // 句 相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
    Entry {
        key: "相手のバトルポケモンと、ついているすべてのカードを、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::Opponent),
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
            ])))
        },
    },
    // 句 相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。
    Entry {
        key: "相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどす。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::Opponent),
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
            ])))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、相手の山札にもどして切る。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のベンチポケモン1匹と、そのポケモンについているすべてのカードを、\
              相手の山札にもどして切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。（値 2）
    // 規則 〜なら、：前の自分の番に、自分のポケモンが「{card_name}」を使っていた ＋ 句 このワザは使えない。
    Entry {
        key: "相手のベンチポケモンを2匹選び、そのポケモンと、\
              ついているすべてのカードを、山札にもどして切る。\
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
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(2)),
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
            ]))))
        },
    },
    // 全体 相手のベンチポケモンを{n}匹選ぶ。その後、選んでいない相手のベンチポケモン全員と、ついているすべてのカードを、相手の山札にもどして切る。（値 3）
    Entry {
        key: "相手のベンチポケモンを3匹選ぶ。\
              その後、選んでいない相手のベンチポケモン全員と、\
              ついているすべてのカードを、相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
                Effect::CollectPokemon {
                    target: Target::Bench(PlayerSpec::Opponent),
                    store: Var(1),
                },
                Effect::Exclude {
                    cards: Var(0),
                    from: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::Opponent,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 相手のポケモン{n}匹と、ついているすべてのカードを、相手の山札にもどして切る。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手のポケモン1匹と、ついているすべてのカードを、\
              相手の山札にもどして切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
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
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    }),
                ]),
            ]))
            .and(gx_attack()))
        },
    },
    // 全体 相手の山札を上から{n}枚オモテにする。のぞむなら、その中にあるポケモンが持つワザを1つ選び、このワザとして使う。オモテにしたカードは山札にもどして切る。（値 10）
    Entry {
        key: "相手の山札を上から10枚オモテにする。\
              のぞむなら、その中にあるポケモンが持つワザを1つ選び、\
              このワザとして使う。オモテにしたカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(10),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Cards(Var(0), CardFilter::Pokemon),
                    optional: true,
                    store: Var(1),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
                Effect::UseAttack(Var(1)),
            ])))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 10）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の山札を上から10枚トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(10),
                store: Var(0),
            })
            .and(gx_attack()))
        },
    },
    // 句 相手の山札を上から{n}枚、ロストゾーンに置く。（値 1）
    Entry {
        key: "相手の山札を上から1枚、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::LoseDeckTop {
                player: PlayerSpec::Opponent,
                count: n(1),
                store: Var(0),
            }))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    Entry {
        key: "相手の山札を上から1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(1),
                store: Var(0),
            }))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 さらに{n}枚トラッシュする。（値 2）
    Entry {
        key: "相手の山札を上から1枚トラッシュする。\
              このポケモンに「{card_name}」がついているなら、\
              さらに2枚トラッシュする。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::when(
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
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                        store: Var(1),
                    },
                ),
            ])))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    // 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた ＋ 句 さらに{n}枚トラッシュする。（値 4）
    Entry {
        key: "相手の山札を上から1枚トラッシュする。\
              この番、手札から「{card_name}」を出して使っていたなら、\
              さらに4枚トラッシュする。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::when(
                    Cond::PlayedThisTurn(PlayerSpec::You, CardFilter::SameName(p.card(0)?)),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(4),
                        store: Var(1),
                    },
                ),
            ])))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 「古代」のサポート） ＋ 句 さらに{n}枚トラッシュする。（値 3）
    Entry {
        key: "相手の山札を上から1枚トラッシュする。\
              この番、手札から「古代」のサポートを出して使っていたなら、\
              さらに3枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::when(
                    Cond::PlayedThisTurn(
                        PlayerSpec::You,
                        CardFilter::AllOf(vec![
                            CardFilter::Trainer(TrainerKind::Supporter),
                            CardFilter::WithTag(CardTag::Ancient),
                        ]),
                    ),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                        store: Var(1),
                    },
                ),
            ])))
        },
    },
    // 句 相手の山札を上から{n}枚見て、もとにもどす。（値 1）
    Entry {
        key: "相手の山札を上から1枚見て、もとにもどす。",
        build: |_| {
            Ok(effects(Effect::LookAtDeckTop {
                player: PlayerSpec::Opponent,
                count: n(1),
                store: Var(0),
            }))
        },
    },
    // 全体 相手の山札を上から{n}枚見て、もとにもどす。のぞむなら、その山札を切る。（値 1）
    Entry {
        key: "相手の山札を上から1枚見て、もとにもどす。\
              のぞむなら、その山札を切ってよい。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                optional(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ])))
        },
    },
    // 全体 相手の山札を上から{n}枚見て、もとにもどす。のぞむなら、その山札を切る。（値 1）
    Entry {
        key: "相手の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                optional(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ])))
        },
    },
    // 全体 相手の山札を上から{n}枚、相手のサイドとして置く。（値 2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の山札を上から2枚、相手のサイドとして置く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::PutDeckTopInPrizes {
                player: PlayerSpec::Opponent,
                count: n(2),
            })
            .and(gx_attack()))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "相手の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(2),
                store: Var(0),
            }))
        },
    },
    // 句 相手の山札を上から{n}枚見て、どちらか1枚をトラッシュし、残りのカードは山札の上にもどす。（値 2）
    Entry {
        key: "相手の山札を上から2枚見て、どちらか1枚をトラッシュし、\
              残りのカードは山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "相手の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(3),
                store: Var(0),
            }))
        },
    },
    // 句 相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 3）
    Entry {
        key: "相手の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 全体 相手の山札を上から{n}枚オモテにして、その中からたねポケモンを好きなだけ選び、相手のベンチに出す。残りのカードは山札にもどして切る。（値 5）
    Entry {
        key: "相手の山札を上から5枚オモテにして、\
              その中からたねポケモンを好きなだけ選び、相手のベンチに出す。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(5),
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::Opponent)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Bench,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    },
                ]),
            )))
        },
    },
    // 句 相手の山札を上から{n}枚トラッシュする。（値 5）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の山札を上から5枚トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: n(5),
                store: Var(0),
            })
            .and(gx_attack()))
        },
    },
    // 句 相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 5）
    Entry {
        key: "相手の山札を上から5枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(5),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見て、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで1枚選び、トラッシュする。",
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    // 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで1枚選び、トラッシュする。\
              相手の山札を上から1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、ロストゾーンに置く。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで1枚選び、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで1枚選ぶ。\
              その後、そのカードを見てから相手の山札にもどし、山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 2）
    Entry {
        key: "相手の手札からオモテを見ないで2枚選び、そのカードのオモテを見て、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 2）
    Entry {
        key: "相手の手札からオモテを見ないで2枚選び、そのカードのオモテを見てから、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手の手札からオモテを見ないで、1枚トラッシュする。",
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
            ])))
        },
    },
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手の手札からオモテを見ないで、1枚トラッシュする。\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::switch_own_active(Var(1)),
            ])))
        },
    },
    // 全体 相手の手札からオモテを見ないで、1枚トラッシュする。この番、このポケモンが「{card_name}」から進化していたなら、さらに1枚トラッシュする。
    Entry {
        key: "相手の手札からオモテを見ないで、1枚トラッシュする。\
              この番、このポケモンが「{card_name}」から進化していたなら、\
              さらに1枚トラッシュする。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: add(
                        n(1),
                        mul(
                            Expr::Holds(Box::new(Cond::EvolvedFrom(Target::This, p.card(0)?))),
                            n(1),
                        ),
                    ),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 規則 〜なら、：相手の手札が{n}枚以上（値 4） ＋ 句 相手の手札を見て、その枚数が{n}枚になるまでトラッシュする。（値 4）
    Entry {
        key: "相手の手札が4枚以上なら、相手の手札を見て、\
              その枚数が4枚になるまでトラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(4),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::Reveal { cards: Var(0) },
                    ]),
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(sub(
                            Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            n(4),
                        )),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            )))
        },
    },
    // 句 相手の手札を、オモテを見ないで{n}枚になるまで、トラッシュする。（値 3）
    Entry {
        key: "相手の手札を、オモテを見ないで3枚になるまで、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: sub(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        n(3),
                    ),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の手札を、オモテを見ないで{n}枚になるまで、トラッシュする。（値 4）
    Entry {
        key: "相手の手札を、オモテを見ないで4枚になるまで選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: sub(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        n(4),
                    ),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の手札を、オモテを見ないで{n}枚になるまで、トラッシュする。（値 5）
    Entry {
        key: "相手の手札を、オモテを見ないで5枚になるまで、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: sub(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        n(5),
                    ),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手の手札を、オモテを見ないで{n}枚になるように、トラッシュする。（値 5）
    Entry {
        key: "相手の手札を、オモテを見ないで5枚になるように、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: sub(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        n(5),
                    ),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、好きなカード）
    Entry {
        key: "相手の手札を見て、その中から1枚選び、相手の山札の一番下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ])))
        },
    },
    // 全体 相手の手札を見て、その中からカードを1枚選び、相手の山札の下にもどす。
    Entry {
        key: "相手の手札を見て、その中から1枚選び、相手の山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckBottom,
                    },
                ]),
            ])))
        },
    },
    // 全体 相手の手札を見て、その中からサポートを1枚選び、トラッシュする。その後、そのカードの効果を、このワザの効果として使う。
    Entry {
        key: "相手の手札を見て、その中から「サポート」を1枚選び、トラッシュする。\
              その後、そのカードの効果を、このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
                Effect::UseTrainerEffect(Var(1)),
            ])))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚まで選び、相手のベンチに出す。（値 2、たねポケモン）
    Entry {
        key: "相手の手札を見て、その中からたねポケモンを2枚まで選び、\
              相手のベンチに出す。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(min(
                            n(2),
                            Expr::BenchRoom(PlayerSpec::Opponent),
                        )),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ]),
            )))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚まで選び、相手のベンチに出す。（値 3、たねポケモン）
    Entry {
        key: "相手の手札を見て、その中からたねポケモンを3枚まで選び、\
              相手のベンチに出す。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(min(
                            n(3),
                            Expr::BenchRoom(PlayerSpec::Opponent),
                        )),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ]),
            )))
        },
    },
    // 句 相手の手札を見て、その中からカードを{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手の手札を見て、その中からカードを1枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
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
    // 全体 相手の手札を見て、その中からカードを1枚選び、相手の山札の下にもどす。
    Entry {
        key: "相手の手札を見て、その中からカードを1枚選び、相手の山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckBottom,
                    },
                ]),
            ])))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、グッズ）
    Entry {
        key: "相手の手札を見て、その中からグッズを1枚選び、相手の山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ])))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、サポート）
    Entry {
        key: "相手の手札を見て、その中からサポートを1枚選び、相手の山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ])))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、トラッシュする。（値 1、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中からトレーナーズを1枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AnyTrainer,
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
    // 全体 相手の手札を見て、その中にある「グッズ」と「ポケモンのどうぐ」を、すべてトラッシュする。
    Entry {
        key: "相手の手札を見て、その中にある「グッズ」と「ポケモンのどうぐ」を、\
              すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AnyOf(vec![
                            CardFilter::Trainer(TrainerKind::Item),
                            CardFilter::Trainer(TrainerKind::Tool),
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
    // 全体 相手の手札を見て、その中にあるカードを{n}枚、ウラにして相手のサイドとして置く。（値 1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の手札を見て、その中にあるカードを1枚、\
              ウラにして相手のサイドとして置く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::PutInPrizes { cards: Var(1) },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 相手の手札を見て、その中にあるカードを{n}枚、ロストゾーンに置く。（値 1）
    Entry {
        key: "相手の手札を見て、その中にあるカードを1枚、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 相手の手札を見て、その中からカードを{n}枚選び、トラッシュする。（値 2）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の手札を見て、その中にあるカードを、2枚トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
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
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、トラッシュする。（値 1、グッズ）
    Entry {
        key: "相手の手札を見て、その中にあるグッズを、1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Item),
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
    // 句 相手の手札を見て、その中にある{cards}を、すべてトラッシュする。（値 グッズ）
    Entry {
        key: "相手の手札を見て、その中にあるグッズを、すべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Item),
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
    // 句 相手の手札を見て、その中にある{cards}を{n}枚、相手の山札にもどして切る。（値 1、サポート）
    Entry {
        key: "相手の手札を見て、その中にあるサポートを1枚、相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ])))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}を、すべてトラッシュする。（値 サポート）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手の手札を見て、その中にあるサポートを、すべてトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Supporter),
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
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、トラッシュする。（値 1、ポケモン）
    Entry {
        key: "相手の手札を見て、その中にあるポケモンを、1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Pokemon,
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
    // 全体 相手の手札を見て、その中にエネルギーがあるなら、相手のバトルポケモンを{condition}にする。（値 マヒ）
    Entry {
        key: "相手の手札を見て、その中にエネルギーがあるなら、\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    ),
                ),
            ])))
        },
    },
    // 句 相手の手札を見て、その中にある{cards}を、すべてトラッシュする。（値 グッズ）
    Entry {
        key: "相手の手札を見て、その中の「グッズ」をすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Item),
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
    // 句 相手の手札を見て、その中にある{cards}を{n}枚、相手の山札にもどして切る。（値 1、グッズ）
    Entry {
        key: "相手の手札を見て、その中のグッズを1枚選び、相手の山札にもどす。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ])))
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、トラッシュする。（値 1、トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中のトレーナーズを1枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AnyTrainer,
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
    // 句 相手の手札を見る。
    Entry {
        key: "相手の手札を見る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
            ])))
        },
    },
    // 全体 相手の手札を見る。のぞむなら、その中からサポートを1枚選んでよい。その場合、そのサポートを相手プレイヤーに使わせる。ただし、そのサポートの効果で選ぶカードやポケモンなどは、このワザを使ったプレイヤーが決める。（使ったサポートはトラッシュする。）
    Entry {
        key: "相手の手札を見る。のぞむなら、その中からサポートを1枚選んでよい。\
              その場合、そのサポートを相手プレイヤーに使わせる。\
              ただし、そのサポートの効果で選ぶカードやポケモンなどは、\
              このワザを使ったプレイヤーが決める。（使ったサポートはトラッシュする。）",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::UsableSupporter,
                    selection: Selection::UpTo(n(1)),
                    store: Var(1),
                },
                Effect::LetOpponentUse(Var(1)),
            ])))
        },
    },
    // 全体 相手の手札を見る。のぞむなら、その中にあるサポートを1枚選び、その効果を、このワザの効果として使う。
    Entry {
        key: "相手の手札を見る。\
              のぞむなら、その中にあるサポートを1枚選び、その効果を、\
              このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    selection: Selection::UpTo(n(1)),
                    store: Var(1),
                },
                Effect::Reveal { cards: Var(1) },
                Effect::UseTrainerEffect(Var(1)),
            ])))
        },
    },
    // 全体 相手の手札を見る。のぞむなら、その中にあるサポートを、1枚トラッシュする。その場合、そのサポートの効果を、このワザの効果として使う。
    Entry {
        key: "相手の手札を見る。\
              のぞむなら、その中にあるサポートを、1枚トラッシュする。\
              その場合、そのサポートの効果を、このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            store: Var(1),
                        },
                        Effect::Reveal { cards: Var(1) },
                    ]),
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Chosen(Var(1)),
                        filter: CardFilter::Trainer(TrainerKind::Supporter),
                        selection: Selection::UpTo(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::UseTrainerEffect(Var(0)),
            ])))
        },
    },
    // 全体 相手の手札を見る。のぞむなら、その中にあるポケモンを、1枚トラッシュする。その場合、そのポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。
    Entry {
        key: "相手の手札を見る。\
              のぞむなら、その中にあるポケモンを、1枚トラッシュする。\
              その場合、そのポケモンが持っているワザ（GXワザをのぞく）を1つ選び、\
              このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            store: Var(2),
                        },
                        Effect::Reveal { cards: Var(2) },
                    ]),
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Chosen(Var(2)),
                        filter: CardFilter::Pokemon,
                        selection: Selection::UpTo(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::seq([
                    Effect::ChooseAttack {
                        chooser: PlayerSpec::You,
                        from: AttackSource::ExceptGx(Box::new(AttackSource::Cards(
                            Var(0),
                            CardFilter::Any,
                        ))),
                        optional: false,
                        store: Var(1),
                    },
                    Effect::UseAttack(Var(1)),
                ]),
            ])))
        },
    },
    // 全体 相手の手札を見る。相手の手札が{n}枚以上あるなら、その枚数が{n}枚になるまでカードを選び、選んだカードを相手の山札にもどして切る。（値 4、3）
    Entry {
        key: "相手の手札を見る。\
              相手の手札が4枚以上あるなら、その枚数が3枚になるまでカードを選び、\
              選んだカードを相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::when(
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(4),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(sub(
                                Expr::CardsIn {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                n(3),
                            )),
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
    // 全体 相手の進化しているポケモン1匹から、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の山札にもどして切る。
    Entry {
        key: "相手の進化しているポケモン1匹から、\
              「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の山札にもどして切る。",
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
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                }),
            ])))
        },
    },
    // 全体 相手の進化しているポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、相手の山札にもどして切る。
    Entry {
        key: "相手の進化しているポケモンを1匹選び、\
              「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、相手の山札にもどして切る。",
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
                    to: Destination::DeckTop,
                }
                .and_then(Effect::seq([
                    Effect::when(
                        Cond::HasPreEvolution(Target::Chosen(Var(0))),
                        optional(Effect::Devolve {
                            target: Target::Chosen(Var(0)),
                            to: Destination::DeckTop,
                        }),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    },
                ])),
            ])))
        },
    },
    // 全体 相手の進化しているポケモン全員の上から、それぞれ「進化カード」を1枚ずつはがして退化させる。はがしたカードは、相手の山札にもどして切る。
    Entry {
        key: "相手の進化しているポケモン全員の上から、\
              それぞれ「進化カード」を1枚ずつはがして退化させる。\
              はがしたカードは、相手の山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Evolved,
                        store: Var(0),
                    },
                    Effect::Devolve {
                        target: Target::Chosen(Var(0)),
                        to: Destination::DeckBottom,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
            ])))
        },
    },
    // 全体 相手は、相手自身の山札を上から{n}枚トラッシュする。または、相手は相手自身の手札を{n}枚選び、トラッシュする。（値 3、3）
    Entry {
        key: "相手は、相手自身の山札を上から3枚トラッシュする。\
              または、相手は相手自身の手札を3枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::Opponent,
                    options: vec![
                        Effect::DiscardDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(3),
                            store: Var(0),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::Opponent,
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(3)),
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::Discard,
                            },
                        ]),
                    ],
                }),
                otherwise: Some(Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::Opponent,
                    options: vec![Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                        store: Var(0),
                    }],
                })),
            }))
        },
    },
    // 全体 相手はコインを{n}回投げ、ウラの数ぶん、相手は相手自身の手札を選び、トラッシュする。（値 4）
    Entry {
        key: "相手はコインを4回投げ、ウラの数ぶん、相手は相手自身の手札を選び、\
              トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::Opponent,
                    flips: Flips::Times(n(4)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(Expr::Tails(Var(0))),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手は山札を{n}枚引く。（値 1）
    Entry {
        key: "相手は山札を1枚引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::Opponent,
                count: n(1),
            }))
        },
    },
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 4）
    Entry {
        key: "相手は手札をすべて山札にもどし、山札を切る。\
              その後、相手は山札を4枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                }),
            ))
        },
    },
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手は相手自身の手札を1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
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
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "相手は相手自身の手札を1枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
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
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 1）
    // 規則 〜なら、：この番、このポケモンが「{card_name}」から進化していた ＋ 句 さらに{n}枚トラッシュする。（値 2）
    Entry {
        key: "相手は相手自身の手札を1枚選び、トラッシュする。\
              この番、このポケモンが「{card_name}」から進化していたなら、\
              さらに2枚トラッシュする。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::Opponent,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::when(
                    Cond::EvolvedFrom(Target::This, p.card(0)?),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::Opponent,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(2)),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Discard,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 相手は相手自身の手札を{n}枚選び、山札の下にもどす。（値 1）
    Entry {
        key: "相手は相手自身の手札を1枚選び、山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ])))
        },
    },
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 2）
    Entry {
        key: "相手は相手自身の手札を2枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 全体 相手は相手自身の手札を{n}枚選び、山札にもどして切る。（値 3）
    Entry {
        key: "相手は相手自身の手札を3枚選び、山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::DeckTop,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::Opponent,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 2）
    Entry {
        key: "相手は相手自身の手札を、2枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ])))
        },
    },
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 4）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "相手は相手自身の手札を、4枚トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(4)),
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
    // 句 相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 3）
    Entry {
        key: "相手は相手自身の手札をすべてウラにして切り、相手の山札の下にもどす。\
              その後、相手は山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::ShuffleToDeckBottom { cards: Var(0) },
                ])
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 4）
    Entry {
        key: "相手は相手自身の手札をすべて山札にもどし、山札を切る。\
              その後、相手は山札を4枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                }),
            ))
        },
    },
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 3）
    Entry {
        key: "相手は相手自身の手札をすべて山札にもどして切る。\
              その後、相手は山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 4）
    Entry {
        key: "相手は相手自身の手札をすべて山札にもどして切る。\
              その後、相手は山札を4枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                }),
            ))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚・{n}枚・{n}枚（値 6、4、2） ＋ 句 自分の山札を上から{n}枚トラッシュする。（値 10）
    Entry {
        key: "自分のサイドの残り枚数が6枚・4枚・2枚なら、\
              自分の山札を上から10枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Or(vec![
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(6)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(4)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(2)),
                ]),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(10),
                    store: Var(0),
                },
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、、名前に「化石」とつくグッズ）
    Entry {
        key: "自分のトラッシュから、名前に「化石」とつく「グッズ」を2枚選び、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![
                    CardFilter::Trainer(TrainerKind::Item),
                    CardFilter::NameContains(name_part("化石")?),
                ]),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分のトラッシュから「{card_name}」と「{card_name}」を合計{n}枚まで選び、相手に見せて、山札にもどして切る。（値 4）
    Entry {
        key: "自分のトラッシュから「{card_name}」と「{card_name}\
              」を合計4枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![
                        CardFilter::SameName(p.card(0)?),
                        CardFilter::SameName(p.card(1)?),
                    ]),
                    selection: Selection::UpTo(n(4)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ])))
        },
    },
    // 全体 自分のトラッシュから「{card_name}」を{n}枚選び、ベンチに出す。その後、自分のトラッシュからエネルギーを{n}枚選び、そのポケモンにつける。（値 1、1）
    Entry {
        key: "自分のトラッシュから「{card_name}」を1枚選び、ベンチに出す。\
              その後、自分のトラッシュからエネルギーを1枚選び、そのポケモンにつける。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AnyOf(vec![
                            CardFilter::BasicEnergy,
                            CardFilter::AllOf(vec![
                                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                                CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                            ]),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::Chosen(Var(0)),
                    },
                ])),
            )))
        },
    },
    // 句 自分のトラッシュから「{card_name}」を{n}枚まで選び、ベンチに出す。（値 3）
    Entry {
        key: "自分のトラッシュから「{card_name}」を3枚まで選び、\
              ベンチに出す。",
        build: |p| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 2、「グッズ」と「ポケモンのどうぐ」）
    Entry {
        key: "自分のトラッシュから「グッズ」と「ポケモンのどうぐ」を合計2枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::Trainer(TrainerKind::Item),
                    CardFilter::Trainer(TrainerKind::Tool),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    Entry {
        key: "自分のトラッシュから「グッズ」を1枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、グッズ）
    Entry {
        key: "自分のトラッシュから「グッズ」を2枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「フュージョン」のトレーナーズ）
    Entry {
        key: "自分のトラッシュから「フュージョン」のトレーナーズを2枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![
                    CardFilter::AnyTrainer,
                    CardFilter::WithTag(CardTag::FusionStrike),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}と、{cards}と、{cards}を、それぞれ{n}枚ずつ選び、相手に見せて、手札に加える。（値 1、「プラズマ団」のポケモン、「プラズマ団」のトレーナーズ、「プラズマ団」のエネルギー）
    Entry {
        key: "自分のトラッシュから「プラズマ団」のポケモンと、\
              「プラズマ団」のトレーナーズと、「プラズマ団」のエネルギーを、\
              それぞれ1枚ずつ選び、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::PokemonWithTag(CardTag::TeamPlasma),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::AllOf(vec![
                        CardFilter::AnyTrainer,
                        CardFilter::WithTag(CardTag::TeamPlasma),
                    ]),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(1),
                ),
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::WithTag(CardTag::TeamPlasma),
                    ]),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(2),
                ),
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「ポケモンのどうぐ」）
    Entry {
        key: "自分のトラッシュから「ポケモンのどうぐ」を1枚選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本水エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本水エネルギー」を2枚まで選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、「基本水エネルギー」、自分のポケモン）
    Entry {
        key: "自分のトラッシュから「基本水エネルギー」を2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 3、「基本水エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本水エネルギー」を3枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「基本水エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本水エネルギー」を3枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergyOf(EnergyType::Water),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本炎エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本炎エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、「基本炎エネルギー」、自分のドラゴンポケモン）
    Entry {
        key: "自分のトラッシュから「基本炎エネルギー」を1枚選び、\
              自分のドラゴンポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Dragon),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本炎エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本炎エネルギー」を2枚まで選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、「基本炎エネルギー」、自分のポケモン）
    Entry {
        key: "自分のトラッシュから「基本炎エネルギー」を2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本草エネルギー」、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから「基本草エネルギー」を1枚選び、\
              ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        selection: Selection::Exactly(n(1)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「基本草エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本草エネルギー」を1枚選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergyOf(EnergyType::Grass),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、「基本草エネルギー」、自分のポケモン）
    Entry {
        key: "自分のトラッシュから「基本草エネルギー」を2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、「基本超エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本超エネルギー」を2枚まで選び、\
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
                        filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本鋼エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本鋼エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本鋼エネルギー」、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから「基本鋼エネルギー」を1枚選び、\
              ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                        selection: Selection::Exactly(n(1)),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本鋼エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本鋼エネルギー」を2枚まで選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「基本鋼エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本鋼エネルギー」を2枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergyOf(EnergyType::Metal),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本闘エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本闘エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本闘エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本闘エネルギー」を2枚まで選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、「基本闘エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本闘エネルギー」を2枚まで選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Bench(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、「基本闘エネルギー」、自分のポケモン）
    Entry {
        key: "自分のトラッシュから「基本闘エネルギー」を2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 3、「基本闘エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本闘エネルギー」を3枚まで選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(3)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Bench(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本雷エネルギー」）
    Entry {
        key: "自分のトラッシュから「基本雷エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本雷エネルギー」、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから「基本雷エネルギー」を1枚選び、\
              ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::Exactly(n(1)),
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
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、「基本雷エネルギー」、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから「基本雷エネルギー」を2枚まで選び、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    Entry {
        key: "自分のトラッシュからたねポケモンを1枚選び、ベンチに出す。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチに出す。（値 3、たねポケモン）
    Entry {
        key: "自分のトラッシュからたねポケモンを3枚まで選び、ベンチに出す。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicPokemon,
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、エネルギー）
    Entry {
        key: "自分のトラッシュからエネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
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
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、エネルギー、ベンチの「プラズマ団」のポケモン）
    Entry {
        key: "自分のトラッシュからエネルギーを1枚選び、\
              ベンチの「プラズマ団」のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::TeamPlasma),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(CardTag::TeamPlasma),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュからエネルギーを1枚選び、自分のポケモンにつける。",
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
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 2、エネルギー）
    Entry {
        key: "自分のトラッシュからエネルギーを2枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分の{kind}1匹につける。（値 2、エネルギー、闘ポケモン）
    Entry {
        key: "自分のトラッシュからエネルギーを2枚選び、自分の闘ポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Fighting),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Fighting),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 3、エネルギー）
    Entry {
        key: "自分のトラッシュからエネルギーを3枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    Entry {
        key: "自分のトラッシュからグッズを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    Entry {
        key: "自分のトラッシュからグッズを2枚まで選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Item),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、グッズ）
    Entry {
        key: "自分のトラッシュからグッズを2枚選び、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    Entry {
        key: "自分のトラッシュからサポートを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    Entry {
        key: "自分のトラッシュからサポートを1枚選び、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、スタジアム）
    Entry {
        key: "自分のトラッシュからスタジアムを2枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Stadium),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    Entry {
        key: "自分のトラッシュからトレーナーズを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    Entry {
        key: "自分のトラッシュからトレーナーズを1枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチに出す。（値 3、ドラゴンポケモン）
    Entry {
        key: "自分のトラッシュからドラゴンポケモンを3枚まで選び、ベンチに出す。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonOfType(EnergyType::Dragon),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 3、ポケモンとサポート）
    Entry {
        key: "自分のトラッシュからポケモンとサポートを合計3枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、山札にもどして切る。（値 3、ポケモンと基本エネルギー）
    Entry {
        key: "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、\
              相手に見せて、山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]),
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを1枚選び、ベンチに出す。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを2枚まで選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを2枚選び、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 3、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを3枚選び、相手に見せてから、山札にもどす。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを4枚まで選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、自分のポケモンにつける。",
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
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Bench(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、\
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
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚選び、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 3、1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを3枚まで選び、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(3)),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを3枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 3、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを3枚選び、相手に見せてから、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 5、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを5枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::UpTo(n(5)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、好きなカード）
    Entry {
        key: "自分のトラッシュから好きなカードを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 1、好きなカード）
    Entry {
        key: "自分のトラッシュから好きなカードを1枚選び、相手に見せてから、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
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
                        player: PlayerSpec::You,
                    },
                ),
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。（値 1、好きなカード）
    Entry {
        key: "自分のトラッシュから好きなカードを1枚選び、相手に見せてから、\
              山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::DeckTop,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、好きなカード）
    Entry {
        key: "自分のトラッシュから好きなカードを1枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、好きなカード）
    Entry {
        key: "自分のトラッシュから好きなカードを2枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 3、好きなカード）
    Entry {
        key: "自分のトラッシュから好きなカードを3枚選び、相手に見せてから、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、悪エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから悪エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 2、悪エネルギー）
    Entry {
        key: "自分のトラッシュから悪エネルギーを2枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Darkness),
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、水エネルギー）
    Entry {
        key: "自分のトラッシュから水エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 3、水エネルギー）
    Entry {
        key: "自分のトラッシュから水エネルギーを3枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、水エネルギー）
    Entry {
        key: "自分のトラッシュから水エネルギーを3枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分のトラッシュから{type}ポケモンを1枚選び、ベンチに出す。その後、自分のトラッシュから{type}エネルギーを{n}枚まで選び、出したポケモンにつける。（値 水、水、3）
    Entry {
        key: "自分のトラッシュから水ポケモンを1枚選び、ベンチに出す。\
              その後、自分のトラッシュから水エネルギーを3枚まで選び、\
              出したポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::PokemonOfType(EnergyType::Water),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::UpTo(n(3)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、水ポケモン）
    Entry {
        key: "自分のトラッシュから水ポケモンを2枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonOfType(EnergyType::Water),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチに出す。（値 3、水ポケモン）
    Entry {
        key: "自分のトラッシュから水ポケモンを3枚まで選び、ベンチに出す。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonOfType(EnergyType::Water),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、炎エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから炎エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(1)),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、炎エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから炎エネルギーを1枚選び、自分のポケモンにつける。",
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
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、炎エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから炎エネルギーを2枚まで選び、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを2枚まで選び、\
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
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 2、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを2枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを2枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを3枚まで選び、\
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
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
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
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを3枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 3、炎エネルギー）
    Entry {
        key: "自分のトラッシュから炎エネルギーを3枚選び、\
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
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(3)),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、草エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから草エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
                        selection: Selection::Exactly(n(1)),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、草エネルギー）
    Entry {
        key: "自分のトラッシュから草エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Bench(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、草エネルギー）
    Entry {
        key: "自分のトラッシュから草エネルギーを3枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Grass),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、超エネルギー）
    Entry {
        key: "自分のトラッシュから超エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、超エネルギー）
    Entry {
        key: "自分のトラッシュから超エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、超エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから超エネルギーを2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、鋼エネルギー）
    Entry {
        key: "自分のトラッシュから鋼エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、鋼エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから鋼エネルギーを1枚選び、自分のポケモンにつける。",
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
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、鋼エネルギー）
    Entry {
        key: "自分のトラッシュから鋼エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、鋼エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから鋼エネルギーを2枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 3、鋼エネルギー）
    Entry {
        key: "自分のトラッシュから鋼エネルギーを3枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、闘エネルギー）
    Entry {
        key: "自分のトラッシュから闘エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 2、闘エネルギー）
    // 規則 その後、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分のトラッシュから闘エネルギーを2枚選び、このポケモンにつける。\
              その後、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ])
                .and_then(Effect::switch_own_active(Var(1))),
            ))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、雷エネルギー）
    Entry {
        key: "自分のトラッシュから雷エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、雷エネルギー）
    Entry {
        key: "自分のトラッシュから雷エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 3、1、自分のトラッシュ、雷エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュから雷エネルギーを3枚まで選び、\
              自分のポケモン1匹につける。",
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
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(3)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、「ポケモンのどうぐ」）
    Entry {
        key: "自分のトラッシュにある「ポケモンのどうぐ」を3枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分のトラッシュにある「基本{type}エネルギー」をすべて相手に見せ、その枚数×{n}個ぶんのダメカンを、相手のポケモン1匹にのせる。その後、見せたエネルギーを山札にもどして切る。（値 草、2）
    Entry {
        key: "自分のトラッシュにある「基本草エネルギー」をすべて相手に見せ、\
              その枚数×2個ぶんのダメカンを、相手のポケモン1匹にのせる。\
              その後、見せたエネルギーを山札にもどして切る。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        store: Var(0),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: mul(Expr::Count(Var(0)), n(2)),
                    },
                ])
                .and_then(Effect::seq([
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            ))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    Entry {
        key: "自分のトラッシュにあるたねポケモンを1枚、ベンチに出す。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、エネルギー）
    Entry {
        key: "自分のトラッシュにあるエネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、エネルギー）
    Entry {
        key: "自分のトラッシュにあるエネルギーを1枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、エネルギー）
    Entry {
        key: "自分のトラッシュにあるエネルギーを3枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 4、グッズ）
    Entry {
        key: "自分のトラッシュにあるグッズを4枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    selection: Selection::Exactly(n(4)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    Entry {
        key: "自分のトラッシュにあるサポートを1枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、サポート）
    Entry {
        key: "自分のトラッシュにあるサポートを2枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    Entry {
        key: "自分のトラッシュにあるトレーナーズを1枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 3、ドラゴンポケモン）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにあるドラゴンポケモンを3枚、ベンチに出す。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonOfType(EnergyType::Dragon),
                Selection::Exactly(n(3)),
                Destination::Bench,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚選び、相手に見せて、山札にもどして切る。（値 3、ポケモンと基本エネルギー）
    Entry {
        key: "自分のトラッシュにあるポケモンと基本エネルギーを合計3枚、\
              相手に見せてから、山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]),
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    Entry {
        key: "自分のトラッシュにあるポケモンを1枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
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
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、基本エネルギー、自分のドラゴンポケモン）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを1枚、\
              自分のドラゴンポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Dragon),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを2枚、ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを2枚、\
              自分のベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチポケモンに好きなようにつける。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを2枚、\
              自分のベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Bench(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを2枚、\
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
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、基本エネルギー）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを3枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 5、基本エネルギー）
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 1） ＋ 句 次の相手の番、このポケモンはワザのダメージや効果を受けない。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある基本エネルギーを5枚、\
              自分のポケモンに好きなようにつける。\
              追加でエネルギーが1個ついているなら、次の相手の番、\
              このポケモンはワザのダメージや効果を受けない。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::EnergiesOverCost(1))),
                store: Var(3),
            })
            .and(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(5)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(3)), Cmp::Ge, n(1)),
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
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 5、基本エネルギー）
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 1） ＋ 句 相手のバトルポケモンを{condition}と{condition}にする。（値 やけど、こんらん）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある基本エネルギーを5枚、\
              自分のポケモンに好きなようにつける。\
              追加でエネルギーが1個ついているなら、\
              相手のバトルポケモンをやけどとこんらんにする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(before_damage(Effect::SetNumber {
                value: Expr::Holds(Box::new(Cond::EnergiesOverCost(1))),
                store: Var(3),
            })
            .and(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(5)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(3)), Cmp::Ge, n(1)),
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
                ),
            ])))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 5、基本エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある基本エネルギーを5枚、\
              自分のポケモンに好きなようにつける。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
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
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(5)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 10、好きなカード）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある好きなカードを10枚、相手に見せてから、\
              山札にもどして切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(10)),
                    store: Var(0),
                },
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
            ]))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 1、好きなカード）
    Entry {
        key: "自分のトラッシュにある好きなカードを1枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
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
                        player: PlayerSpec::You,
                    },
                ),
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、好きなカード）
    Entry {
        key: "自分のトラッシュにある好きなカードを1枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから好きなカードを{n}枚選び、相手に見せて、好きな順番に入れ替えて、山札の下にもどす。（値 3）
    Entry {
        key: "自分のトラッシュにある好きなカードを3枚、相手に見せてから、\
              好きな順番に入れ替えて、山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::All,
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckBottom,
                },
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、好きなカード）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある好きなカードを3枚、相手に見せてから、\
              手札に加える。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 4、好きなカード）
    Entry {
        key: "自分のトラッシュにある好きなカードを4枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(4)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、悪エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある悪エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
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
    // 全体 自分のトラッシュから{type}タイプの「ポケモンGX・EX」を{n}枚選び、ベンチに出す。追加でエネルギーが{n}個ついているなら、新しく出したポケモンに、トラッシュにあるエネルギーを2枚ずつつける。（値 悪、2、1）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある悪タイプの「ポケモンGX・EX」を2枚、\
              ベンチに出す。\
              追加でエネルギーが1個ついているなら、新しく出したポケモンに、\
              トラッシュにあるエネルギーを2枚ずつつける。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::AllOf(vec![
                            CardFilter::PokemonOfType(EnergyType::Darkness),
                            CardFilter::PokemonWithTag(CardTag::GxOrOldEx),
                        ]),
                        CardFilter::CanBeBenched,
                    ]),
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Bench,
                },
                Effect::when(
                    Cond::EnergiesOverCost(1),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                                selection: Selection::Exactly(Expr::Count(Var(0))),
                                store: Var(1),
                            },
                            Effect::AttachEnergyToEach {
                                cards: Var(1),
                                to: Var(0),
                            },
                        ]),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                                selection: Selection::Exactly(Expr::Count(Var(0))),
                                store: Var(2),
                            },
                            Effect::AttachEnergyToEach {
                                cards: Var(2),
                                to: Var(0),
                            },
                        ]),
                    ]),
                ),
            ]))
            .and(gx_attack()))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、水エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュにある水エネルギーを2枚、自分のポケモン1匹につける。",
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
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 5、水エネルギー）
    Entry {
        key: "自分のトラッシュにある水エネルギーを5枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Exactly(n(5)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、水ポケモン）
    Entry {
        key: "自分のトラッシュにある水ポケモンを1枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonOfType(EnergyType::Water),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    Entry {
        key: "自分のトラッシュにある炎エネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、炎エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある炎エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(1)),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分のトラッシュ、炎エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある炎エネルギーを2枚、ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(2)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 4、炎エネルギー）
    Entry {
        key: "自分のトラッシュにある炎エネルギーを4枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::Exactly(n(4)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 5、炎エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある炎エネルギーを5枚、\
              自分のポケモンに好きなようにつける。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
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
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(5)),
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
    // 句 自分のトラッシュから{cards}を、{count}ぶん選び、自分のポケモンに好きなようにつける。（値 炎エネルギー、相手のポケモン全員についているエネルギーの数）
    Entry {
        key: "自分のトラッシュにある炎エネルギーを、\
              相手の場のポケモンについているエネルギーの数ぶん、\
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
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(Expr::Energies(Target::Field(
                            PlayerSpec::Opponent,
                        ))),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 3、炎タイプの「ポケモンGX・EX」）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある炎タイプの「ポケモンGX・EX」を3枚、\
              ベンチに出す。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Fire),
                    CardFilter::PokemonWithTag(CardTag::GxOrOldEx),
                ]),
                Selection::Exactly(n(3)),
                Destination::Bench,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{cards}を、{count}ぶん選び、自分のポケモンに好きなようにつける。（値 超エネルギー、相手の場のポケモンの数）
    Entry {
        key: "自分のトラッシュにある超エネルギーを、相手の場のポケモンの数ぶん、\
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
                        selection: Selection::Exactly(Expr::PokemonCount(Target::Field(
                            PlayerSpec::Opponent,
                        ))),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 5、超ポケモン）
    Entry {
        key: "自分のトラッシュにある超ポケモンを5枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Psychic),
                    selection: Selection::Exactly(n(5)),
                    store: Var(0),
                },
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
            ])))
        },
    },
    // 句 自分のトラッシュから{cards}を、{count}ぶん選び、自分のポケモンに好きなようにつける。（値 鋼エネルギー、相手の場のポケモンの数）
    Entry {
        key: "自分のトラッシュにある鋼エネルギーを、相手の場のポケモンの数ぶん、\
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
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                        selection: Selection::Exactly(Expr::PokemonCount(Target::Field(
                            PlayerSpec::Opponent,
                        ))),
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
    // 句 自分のトラッシュから{cards}を好きなだけ選び、このポケモンにつける。（値 鋼エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のトラッシュにある鋼エネルギーを好きなだけ、このポケモンにつける。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、闘エネルギー）
    Entry {
        key: "自分のトラッシュにある闘エネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、闘エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある闘エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::Exactly(n(1)),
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
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 2、闘エネルギー）
    Entry {
        key: "自分のトラッシュにある闘エネルギーを2枚、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、雷エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュにある雷エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::Exactly(n(1)),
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
    // 全体 自分のベンチに「{card_name}」がいるなら、山札を{n}枚引く。（値 3）
    Entry {
        key: "自分のベンチに「{card_name}」がいるなら、山札を3枚引く。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
            )))
        },
    },
    // 全体 自分のベンチにいるワザ「{card_name}」を持つポケモン全員に、山札にある{type}エネルギーを1枚ずつつける。そして山札を切る。（値 雷）
    Entry {
        key: "自分のベンチにいるワザ「{card_name}」を持つポケモン全員に、\
              山札にある雷エネルギーを1枚ずつつける。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::WithSkill(attack_named(p.card_name(0)?)?),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Lightning),
                            selection: Selection::Exactly(Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::WithSkill(attack_named(p.card_name(0)?)?),
                            }),
                            store: Var(0),
                        },
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::WithSkill(attack_named(p.card_name(0)?)?),
                            selection: Selection::Exactly(Expr::Count(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergyToEach {
                            cards: Var(0),
                            to: Var(1),
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 〜なら、：自分のベンチに{kind}がいる（値 悪ポケモン） ＋ 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチに悪ポケモンがいるなら、このポケモンから進化するカードを、\
              自分の山札から1枚選び、このポケモンにのせて進化させる。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Darkness),
                ),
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
                ]),
            )))
        },
    },
    // 全体 自分のベンチの「{card_name}」の数ぶん、自分の山札にある「{card_name}」または「{card_name}」を選び、ベンチの「{card_name}」それぞれにのせて進化させる。そして山札を切る。
    Entry {
        key: "自分のベンチの「{card_name}」の数ぶん、\
              自分の山札にある「{card_name}」または「{card_name}\
              」を選び、ベンチの「{card_name}」それぞれにのせて進化させる。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::SameName(p.card(0)?),
                        store: Var(0),
                    },
                    Effect::ForEachPokemon {
                        pokemon: Var(0),
                        each: Var(1),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::AnyOf(vec![
                                        CardFilter::SameName(p.card(1)?),
                                        CardFilter::SameName(p.card(2)?),
                                    ]),
                                    CardFilter::EvolvesFrom(
                                        Target::Chosen(Var(1)),
                                        EvolveTiming::AnyTime,
                                    ),
                                ]),
                                selection: Selection::UpTo(n(1)),
                                store: Var(2),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)),
                                Effect::Evolve {
                                    card: Var(2),
                                    pokemon: Var(1),
                                },
                            ),
                        ])),
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分のベンチの「{card_name}」全員に、山札から{cards}を1枚ずつつける。（値 「基本悪エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチの「{card_name}」全員に、\
              山札から「基本悪エネルギー」を1枚ずつつける。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Darkness),
                            selection: Selection::Exactly(Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            }),
                            store: Var(0),
                        },
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::SameName(p.card(0)?),
                            selection: Selection::Exactly(Expr::Count(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergyToEach {
                            cards: Var(0),
                            to: Var(1),
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 全体 自分のベンチの「れんげき」のポケモンを{n}匹まで選び、自分のトラッシュからエネルギーを1枚ずつつける。（値 2）
    Entry {
        key: "自分のベンチの「れんげき」のポケモンを2匹まで選び、\
              自分のトラッシュからエネルギーを1枚ずつつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::RapidStrike),
                ),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::WithTag(CardTag::RapidStrike),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(Expr::Count(Var(0))),
                        store: Var(1),
                    },
                    Effect::AttachEnergyToEach {
                        cards: Var(1),
                        to: Var(0),
                    },
                ]),
            )))
        },
    },
    // 句 自分のベンチのたねポケモン全員からそれぞれ進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分のベンチのたねポケモン全員からそれぞれ進化するカードを、\
              自分の山札から1枚ずつ選び、それぞれにのせて進化させる。\
              そして山札を切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EvolvesFrom(
                                Target::Chosen(Var(1)),
                                EvolveTiming::AnyTime,
                            ),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::Evolve {
                            card: Var(2),
                            pokemon: Var(1),
                        },
                    ])),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 {count}ぶんまで、自分の山札から{cards}を選び、手札に加える。（値 自分のベンチポケモンの数、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモンの数ぶんまで、自分の山札から好きなカードを選び、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(Expr::PokemonCount(Target::Bench(PlayerSpec::You))),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 句 {count}ぶんコインを投げ、オモテの数ぶん、山札を引く。（値 自分のベンチポケモンの数）
    Entry {
        key: "自分のベンチポケモンの数ぶんコインを投げ、オモテの数ぶん、山札を引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::PokemonCount(Target::Bench(PlayerSpec::You))),
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Heads(Var(0)),
                },
            ])))
        },
    },
    // 全体 自分のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。
    Entry {
        key: "自分のベンチポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::DeckTop,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹まで選び、そのポケモンから進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。（値 2、1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモンを2匹まで選び、そのポケモンから進化するカードを、\
              自分の山札から1枚ずつ選び、それぞれにのせて進化させる。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::ForEachPokemon {
                        pokemon: Var(0),
                        each: Var(1),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::Chosen(Var(1)),
                                    EvolveTiming::AnyTime,
                                ),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::Evolve {
                                card: Var(2),
                                pokemon: Var(1),
                            },
                        ])),
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分のベンチポケモンを{n}匹まで選び、トラッシュから{cards}を1枚ずつつける。（値 2、「基本炎エネルギー」）
    Entry {
        key: "自分のベンチポケモンを2匹まで選び、\
              トラッシュから「基本炎エネルギー」を1枚ずつつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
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
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(Expr::Count(Var(0))),
                        store: Var(1),
                    },
                    Effect::AttachEnergyToEach {
                        cards: Var(1),
                        to: Var(0),
                    },
                ]),
            )))
        },
    },
    // 句 自分のベンチポケモンを{n}匹まで選び、山札から{cards}を1枚ずつつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモンを2匹まで選び、\
              山札から基本エネルギーを1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
            )))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、トラッシュから{cards}を1枚ずつつける。（値 2、炎エネルギー）
    Entry {
        key: "自分のベンチポケモンを2匹選び、トラッシュから炎エネルギーを、\
              選んだポケモンにそれぞれ1枚ずつつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(Expr::Count(Var(0))),
                        store: Var(1),
                    },
                    Effect::AttachEnergyToEach {
                        cards: Var(1),
                        to: Var(0),
                    },
                ]),
            )))
        },
    },
    // 句 自分のベンチポケモンを{n}匹選び、山札から{cards}を1枚ずつつける。（値 2、フェアリーエネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモンを2匹選び、山札からフェアリーエネルギーを、\
              選んだポケモンにそれぞれ1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(2)),
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fairy),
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
            )))
        },
    },
    // 句 自分のベンチポケモンを{n}匹まで選び、山札から{cards}を1枚ずつつける。（値 3、「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモンを3匹まで選び、\
              山札から「基本炎エネルギー」を1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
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
            )))
        },
    },
    // 句 自分のベンチポケモン全員からそれぞれ進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモン全員からそれぞれ進化するカードを、\
              自分の山札から1枚ずつ選び、それぞれにのせて進化させる。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Bench(PlayerSpec::You),
                        store: Var(0),
                    },
                    Effect::ForEachPokemon {
                        pokemon: Var(0),
                        each: Var(1),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::Chosen(Var(1)),
                                    EvolveTiming::AnyTime,
                                ),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::Evolve {
                                card: Var(2),
                                pokemon: Var(1),
                            },
                        ])),
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分のベンチポケモン全員に、トラッシュから{cards}を1枚ずつつける。（値 「基本闘エネルギー」）
    Entry {
        key: "自分のベンチポケモン全員に、\
              トラッシュから「基本闘エネルギー」を1枚ずつつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                    selection: Selection::Exactly(Expr::PokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                    }),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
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
    // 句 自分のベンチポケモン全員に、山札から{cards}を1枚ずつつける。（値 「基本超エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモン全員に、\
              山札から「基本超エネルギー」を1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                            selection: Selection::Exactly(Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                            }),
                            store: Var(0),
                        },
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(Expr::Count(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergyToEach {
                            cards: Var(0),
                            to: Var(1),
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分のベンチポケモン全員に、山札から{cards}を1枚ずつつける。（値 超エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のベンチポケモン全員に、山札から超エネルギーを1枚ずつつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Psychic),
                            selection: Selection::Exactly(Expr::PokemonMatching {
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                            }),
                            store: Var(0),
                        },
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(Expr::Count(Var(0))),
                            store: Var(1),
                        },
                        Effect::AttachEnergyToEach {
                            cards: Var(0),
                            to: Var(1),
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 全体 自分のベンチポケモン全員のHPを、すべて回復する。その後、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "自分のベンチポケモン全員のHPを、すべて回復する。\
              その後、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどして切る。",
        build: |_| {
            Ok(effects(
                Effect::Heal {
                    target: Target::Bench(PlayerSpec::You),
                    amount: mul(Expr::DamageCounters(Target::Bench(PlayerSpec::You)), n(10)),
                }
                .and_then(Effect::seq([
                    Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::DeckTop,
                        },
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            ))
        },
    },
    // 句 自分の場のポケモン{n}匹から進化するカードを、自分の山札から{n}枚選び、そのポケモンにのせて進化させる。（値 1、1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EvolvesFrom(
                            Target::Field(PlayerSpec::You),
                            EvolveTiming::AnyTime,
                        ),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::EvolvesInto(Var(0), EvolveTiming::AnyTime),
                        selection: Selection::Exactly(n(1)),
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
            ])))
        },
    },
    // 全体 自分のポケモンを{n}匹選ぶ。その後、選んだ数ぶんまでの、ちがうタイプの基本エネルギーを自分の山札から選び、選んだポケモンにそれぞれ1枚ずつつける。そして山札を切る。（値 3）
    Entry {
        key: "自分のポケモンを3匹選ぶ。\
              その後、選んだ数ぶんまでの、\
              ちがうタイプの基本エネルギーを自分の山札から選び、\
              選んだポケモンにそれぞれ1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(3)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::BasicEnergy,
                        CardFilter::DifferentTypeFromPicked,
                    ]),
                    selection: Selection::UpTo(Expr::Count(Var(0))),
                    store: Var(1),
                },
                Effect::AttachEnergyToEach {
                    cards: Var(1),
                    to: Var(0),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の場の「{card_name}」の数ぶん、相手の山札を上からトラッシュする。
    Entry {
        key: "自分の場にいる「{card_name}」の数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |p| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                store: Var(0),
            }))
        },
    },
    // 句 自分の場の「{card_name}」の数ぶん、相手の山札を上からトラッシュする。
    Entry {
        key: "自分の場の「{card_name}」の数ぶん、\
              相手の山札を上からトラッシュする。",
        build: |p| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::Opponent,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
                store: Var(0),
            }))
        },
    },
    // 句 自分の場の「{card_name}」の数ぶん、自分の山札を引く。
    Entry {
        key: "自分の場の「{card_name}」の数ぶん、自分の山札を引く。",
        build: |p| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SameName(p.card(0)?),
                },
            }))
        },
    },
    // 全体 自分の場の「{card_name}」の数ぶんコインを投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。（値 2）
    Entry {
        key: "自分の場の「{card_name}」の数ぶんコインを投げ、\
              オモテの数×2枚ぶん、相手の山札を上からトラッシュする。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::SameName(p.card(0)?),
                    }),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: mul(Expr::Heads(Var(0)), n(2)),
                    store: Var(1),
                },
            ])))
        },
    },
    // 全体 自分の場のにげるためのエネルギーが{n}個のポケモンの数ぶん、山札を引く。（値 4）
    Entry {
        key: "自分の場のにげるためのエネルギーが4個のポケモンの数ぶん、山札を引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        retreat_cost: Some(RetreatCost(4)),
                        ..PokemonTraits::default()
                    }),
                },
            }))
        },
    },
    // 句 自分の場のポケモン{n}匹から進化するカードを、自分の山札から{n}枚選び、そのポケモンにのせて進化させる。（値 1、1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EvolvesFrom(
                            Target::Field(PlayerSpec::You),
                            EvolveTiming::AnyTime,
                        ),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::EvolvesInto(Var(0), EvolveTiming::AnyTime),
                        selection: Selection::Exactly(n(1)),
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
            ])))
        },
    },
    // 全体 自分の場のポケモンのタイプの数ぶんまで、自分の山札から好きなカードを選び、手札に加える。そして山札を切る。
    Entry {
        key: "自分の場のポケモンのタイプの数ぶんまで、\
              自分の山札から好きなカードを選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(add(
                    add(
                        add(
                            add(
                                add(
                                    add(
                                        add(
                                            add(
                                                add(
                                                    add(
                                                        min(
                                                            sub(
                                                                add(
                                                                    Expr::PokemonMatching {
                                                                        from: PokemonGroup::Field(
                                                                            PlayerSpec::You,
                                                                        ),
                                                                        filter:
                                                                            PokemonFilter::OfType(
                                                                                EnergyType::Grass,
                                                                            ),
                                                                    },
                                                                    n(1),
                                                                ),
                                                                n(1),
                                                            ),
                                                            n(1),
                                                        ),
                                                        min(
                                                            sub(
                                                                add(
                                                                    Expr::PokemonMatching {
                                                                        from: PokemonGroup::Field(
                                                                            PlayerSpec::You,
                                                                        ),
                                                                        filter:
                                                                            PokemonFilter::OfType(
                                                                                EnergyType::Fire,
                                                                            ),
                                                                    },
                                                                    n(1),
                                                                ),
                                                                n(1),
                                                            ),
                                                            n(1),
                                                        ),
                                                    ),
                                                    min(
                                                        sub(
                                                            add(
                                                                Expr::PokemonMatching {
                                                                    from: PokemonGroup::Field(
                                                                        PlayerSpec::You,
                                                                    ),
                                                                    filter: PokemonFilter::OfType(
                                                                        EnergyType::Water,
                                                                    ),
                                                                },
                                                                n(1),
                                                            ),
                                                            n(1),
                                                        ),
                                                        n(1),
                                                    ),
                                                ),
                                                min(
                                                    sub(
                                                        add(
                                                            Expr::PokemonMatching {
                                                                from: PokemonGroup::Field(
                                                                    PlayerSpec::You,
                                                                ),
                                                                filter: PokemonFilter::OfType(
                                                                    EnergyType::Lightning,
                                                                ),
                                                            },
                                                            n(1),
                                                        ),
                                                        n(1),
                                                    ),
                                                    n(1),
                                                ),
                                            ),
                                            min(
                                                sub(
                                                    add(
                                                        Expr::PokemonMatching {
                                                            from: PokemonGroup::Field(
                                                                PlayerSpec::You,
                                                            ),
                                                            filter: PokemonFilter::OfType(
                                                                EnergyType::Psychic,
                                                            ),
                                                        },
                                                        n(1),
                                                    ),
                                                    n(1),
                                                ),
                                                n(1),
                                            ),
                                        ),
                                        min(
                                            sub(
                                                add(
                                                    Expr::PokemonMatching {
                                                        from: PokemonGroup::Field(PlayerSpec::You),
                                                        filter: PokemonFilter::OfType(
                                                            EnergyType::Fighting,
                                                        ),
                                                    },
                                                    n(1),
                                                ),
                                                n(1),
                                            ),
                                            n(1),
                                        ),
                                    ),
                                    min(
                                        sub(
                                            add(
                                                Expr::PokemonMatching {
                                                    from: PokemonGroup::Field(PlayerSpec::You),
                                                    filter: PokemonFilter::OfType(
                                                        EnergyType::Darkness,
                                                    ),
                                                },
                                                n(1),
                                            ),
                                            n(1),
                                        ),
                                        n(1),
                                    ),
                                ),
                                min(
                                    sub(
                                        add(
                                            Expr::PokemonMatching {
                                                from: PokemonGroup::Field(PlayerSpec::You),
                                                filter: PokemonFilter::OfType(EnergyType::Metal),
                                            },
                                            n(1),
                                        ),
                                        n(1),
                                    ),
                                    n(1),
                                ),
                            ),
                            min(
                                sub(
                                    add(
                                        Expr::PokemonMatching {
                                            from: PokemonGroup::Field(PlayerSpec::You),
                                            filter: PokemonFilter::OfType(EnergyType::Dragon),
                                        },
                                        n(1),
                                    ),
                                    n(1),
                                ),
                                n(1),
                            ),
                        ),
                        min(
                            sub(
                                add(
                                    Expr::PokemonMatching {
                                        from: PokemonGroup::Field(PlayerSpec::You),
                                        filter: PokemonFilter::OfType(EnergyType::Fairy),
                                    },
                                    n(1),
                                ),
                                n(1),
                            ),
                            n(1),
                        ),
                    ),
                    min(
                        sub(
                            add(
                                Expr::PokemonMatching {
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfType(EnergyType::Colorless),
                                },
                                n(1),
                            ),
                            n(1),
                        ),
                        n(1),
                    ),
                )),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の場の{type}ポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。進化後が1進化なら、続けて2進化を1枚選び進化させる。そして山札を切る。（値 草）
    Entry {
        key: "自分の場の草ポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。\
              進化後が1進化なら、続けて2進化を1枚選び進化させる。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Grass),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EvolvesFrom(
                                Target::Chosen(Var(0)),
                                EvolveTiming::AnyTime,
                            ),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                            Effect::Evolve {
                                card: Var(1),
                                pokemon: Var(0),
                            },
                        ),
                    ]),
                    Effect::when(
                        Cond::And(vec![
                            Cond::Evolved(Target::Chosen(Var(0))),
                            Cond::Matches(
                                Target::Chosen(Var(0)),
                                PokemonFilter::OfStage(Stage::Stage1),
                            ),
                        ]),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::Chosen(Var(0)),
                                    EvolveTiming::AnyTime,
                                ),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)),
                                Effect::Evolve {
                                    card: Var(2),
                                    pokemon: Var(0),
                                },
                            ),
                        ]),
                    ),
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、1進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から1進化ポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::PokemonOfStage(Stage::Stage1),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、「サポート」の「{card_name}」を1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から、このポケモンについている基本エネルギーと同じタイプのポケモンを合計{n}枚まで選び、相手に見せて、手札に加える。そして山札を切る。（値 5）
    Entry {
        key: "自分の山札から、\
              このポケモンについている基本エネルギーと同じタイプのポケモンを合計5枚ま\
              で選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfBasicEnergyOn(Target::This),
                Selection::UpTo(n(5)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、、それぞれちがうタイプのポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプのポケモンを3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::BasicEnergy,
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚まで選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::BasicEnergy,
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 3、、それぞれちがうタイプの基本エネルギー、自分の「テラスタル」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚まで選び、\
              自分の「テラスタル」のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::Terastal),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::BasicEnergy,
                                CardFilter::DifferentTypeFromPicked,
                            ]),
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::Terastal),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::BasicEnergy,
                                CardFilter::DifferentTypeFromPicked,
                            ]),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、自分のポケモンに好きなようにつける。（値 3、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを3枚選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::BasicEnergy,
                                CardFilter::DifferentTypeFromPicked,
                            ]),
                            selection: Selection::Exactly(n(3)),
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
            )))
        },
    },
    // 句 自分の山札から、にげるためのエネルギーが{n}個のポケモンを{n}枚まで選び、相手に見せて、手札に加える。（値 4、3）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、にげるためのエネルギーが4個のポケモンを3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::RetreatCostIs(RetreatCost(4)),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を好きなだけ選び、ベンチに出す。（値 、名前に「ロトム」とつくポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、名前に「ロトム」とつくポケモンを好きなだけ選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::NameContains(name_part("ロトム")?),
                ]),
                Selection::AnyNumber,
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から、名前に「化石」とつくグッズから進化するポケモンを{n}枚まで選び、ベンチに出す。そして山札を切る。（値 2）
    Entry {
        key: "自分の山札から、\
              名前に「化石」とつくグッズから進化するポケモンを2枚まで選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::EvolvesFromNameContains(name_part("化石")?),
                    CardFilter::CanBeBenched,
                ]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から、抵抗力が{type}タイプのポケモンを{n}枚まで選び、相手に見せて、手札に加える。そして山札を切る。（値 闘、2）
    Entry {
        key: "自分の山札から、抵抗力が闘タイプのポケモンを2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::ResistsType(EnergyType::Fighting),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、、闘タイプの抵抗力を持つポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、闘タイプの抵抗力を持つポケモンを2枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::ResistsType(EnergyType::Fighting),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」を好きなだけ選び、相手に見せて、手札に加える。
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」「{card_name}」「{c\
              ard_name}」「{card_name}」「{card_name}」\
              を好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::SameName(p.card(0)?),
                    CardFilter::SameName(p.card(1)?),
                    CardFilter::SameName(p.card(2)?),
                    CardFilter::SameName(p.card(3)?),
                    CardFilter::SameName(p.card(4)?),
                ]),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を1枚選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、ベンチに出す。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を2枚まで選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、ベンチに出す。（値 3）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を好きなだけ選び、ベンチに出す。
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を好きなだけ選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を好きなだけ選び、相手に見せて、手札に加える。
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を好きなだけ選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から「{card_name}（『ポケモンex』をふくむ）」を{n}枚まで選び、ベンチに出す。そして山札を切る。（値 2）
    Entry {
        key: "自分の山札から「{card_name}（『ポケモンex』をふくむ）」を2\
              枚まで選び、ベンチに出す。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::AnyOf(vec![
                    CardFilter::SameName(p.card(0)?),
                    CardFilter::SameName(p.ex_card(0)?),
                ]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、「れんげき」のたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「れんげき」のたねポケモンを3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(CardTag::RapidStrike),
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「れんげき」のカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「れんげき」のカードを2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::WithTag(CardTag::RapidStrike),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「カスミのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「カスミのポケモン」を3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(owned_by("カスミ")?),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「サポート」を1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「ポケモンV」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンV」を3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::V),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンのどうぐ」を1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンのどうぐ」を2枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンのどうぐ」を2枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンのどうぐ」を3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、「マグマ団」のたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「マグマ団」のたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(owned_by("マグマ団")?),
                ]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本悪エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本悪エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Darkness),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 全体 自分の山札から「基本{type}エネルギー」を{n}枚まで選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンを{condition}にする。（値 悪、2、どく）
    Entry {
        key: "自分の山札から「基本悪エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。つけた場合、このポケモンをどくにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Darkness),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::apply_condition(Target::This, SpecialCondition::Poisoned),
                ),
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、「基本水エネルギー」、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本水エネルギー」を1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本水エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本水エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}{n}匹につける。（値 2、1、「基本水エネルギー」、自分のたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本水エネルギー」を2枚まで選び、\
              自分のたねポケモン1匹につける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfStage(Stage::Basic),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfStage(Stage::Basic),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本炎エネルギー」を1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、「基本炎エネルギー」、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本炎エネルギー」を1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本炎エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{each}をそれぞれ{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、「基本草エネルギー」と「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本草エネルギー」と「基本雷エネルギー」をそれぞれ2枚ま\
              で選び、自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本草エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本草エネルギー」を1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、「基本草エネルギー」、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本草エネルギー」を1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「基本草エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本草エネルギー」を3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergyOf(EnergyType::Grass),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本超エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本超エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、「基本超エネルギー」、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本超エネルギー」を2枚まで選び、\
              ベンチポケモン1匹につける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                            selection: Selection::UpTo(n(2)),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 4、「基本超エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本超エネルギー」を4枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                            selection: Selection::UpTo(n(4)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本鋼エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本鋼エネルギー」を1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本鋼エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本鋼エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、「基本闘エネルギー」、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本闘エネルギー」を1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本雷エネルギー」を1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本雷エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本雷エネルギー」を2枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、たねポケモンの「ダイゴのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンの「ダイゴのポケモン」を2枚まで選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(owned_by("ダイゴ")?),
                ]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を好きなだけ選び、ベンチに出す。（値 たねポケモンの「リーリエのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンの「リーリエのポケモン」を好きなだけ選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(owned_by("リーリエ")?),
                ]),
                Selection::AnyNumber,
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。相手のバトルポケモンが「ポケモンV」なら、ベンチに出せるたねポケモンの数は{n}枚までになる。（値 5）
    Entry {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。\
              相手のバトルポケモンが「ポケモンV」なら、\
              ベンチに出せるたねポケモンの数は5枚までになる。",
        build: |_| {
            Ok(effects(Effect::If {
                cond: Cond::Matches(
                    Target::Active(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::V),
                ),
                then: Box::new(Effect::search_deck(
                    CardFilter::BasicPokemon,
                    Selection::UpTo(n(5)),
                    Destination::Bench,
                    Var(1),
                )),
                otherwise: Some(Box::new(Effect::search_deck(
                    CardFilter::BasicPokemon,
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ))),
            }))
        },
    },
    // 全体 自分の山札からたねポケモンを1枚選び、ベンチに出す。その後、山札から基本エネルギーを{n}枚まで選び、出したポケモンにつける。そして山札を切る。（値 2）
    Entry {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。\
              その後、山札から基本エネルギーを2枚まで選び、出したポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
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
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::BasicEnergy,
                                selection: Selection::UpTo(n(2)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(1),
                                to: Target::Chosen(Var(0)),
                            },
                        ]),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを2枚選び、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::Exactly(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を好きなだけ選び、ベンチに出す。（値 たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::AnyNumber,
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{to}につける。（値 1、エネルギー、ベンチの草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを1枚選び、ベンチの草ポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Grass),
                ),
                Effect::seq([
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
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfType(EnergyType::Grass),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、エネルギー、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを1枚選び、ベンチポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{to}につける。（値 1、エネルギー、自分の「フュージョン」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを1枚選び、\
              自分の「フュージョン」のポケモンにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::FusionStrike),
                ),
                Effect::seq([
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
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::WithTag(CardTag::FusionStrike),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを2枚まで選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からエネルギーを4枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からグッズを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からグッズを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からグッズを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からグッズを2枚まで選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からグッズを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からサポートを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からサポートを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からサポートを2枚まで選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、スタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からスタジアムを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Stadium),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、スタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からスタジアムを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Stadium),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からトレーナーズを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からトレーナーズを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からトレーナーズを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 ポケモンとサポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンとサポートを1枚ずつ選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_one_of_each_revealed(vec![
                (CardFilter::Pokemon, Var(0)),
                (CardFilter::Trainer(TrainerKind::Supporter), Var(1)),
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを2枚まで選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergy,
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
            ])))
        },
    },
    // 全体 自分の山札から{energy}を1枚選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンのHPを「{n}」回復する。（値 40、基本エネルギー）
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。つけた場合、このポケモンのHPを「40」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(40),
                    },
                ),
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、基本エネルギー、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、ベンチポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(1)),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{to}につける。（値 1、基本エネルギー、自分のドラゴンポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、自分のドラゴンポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfType(EnergyType::Dragon),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、基本エネルギー、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、自分のベンチポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(1)),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、基本エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 2、基本エネルギー、自分の「未来」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、\
              自分の「未来」のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::Future),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::Future),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、基本エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、自分のポケモン1匹につける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
                            selection: Selection::UpTo(n(2)),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチポケモンに好きなようにつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを3枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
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
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 3、基本エネルギー、自分の「ポケモンV」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを3枚まで選び、\
              自分の「ポケモンV」に好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::V),
                ),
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
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::V),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを3枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを4枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 7、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを7枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
                            selection: Selection::UpTo(n(7)),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から好きなカードを1枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを山札の上にもどす。
    Entry {
        key: "自分の山札から好きなカードを1枚選ぶ。\
              残りの山札を切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを2枚まで選び、トラッシュする。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    // 規則 のぞむなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。のぞむなら、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
                optional(Effect::switch_own_active(Var(1))),
            ])))
        },
    },
    // 句 自分の山札から好きなカードを2枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを好きな順番に入れ替えて、山札の上にもどす。
    Entry {
        key: "自分の山札から好きなカードを2枚選ぶ。\
              残りの山札を切り、選んだカードを好きな順番に入れ替えて、\
              山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(0),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを3枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを3枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、悪エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から悪エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Darkness),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、悪エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から悪エネルギーを2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、悪ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から悪ポケモンを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Darkness),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、水エネルギー、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを2枚まで選び、ベンチポケモン1匹につける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::UpTo(n(2)),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 3、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを3枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを3枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 5、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを5枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::UpTo(n(5)),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、水タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水タイプのたねポケモンを3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonOfType(EnergyType::Water),
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、水ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水ポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Water),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から炎エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、炎エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から炎エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fire),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から炎エネルギーを3枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 3、炎ポケモンと「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から炎ポケモンと「基本炎エネルギー」を合計3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Fire),
                    CardFilter::BasicEnergyOf(EnergyType::Fire),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、特殊エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から特殊エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、特殊エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から特殊エネルギーを2枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草エネルギーを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Grass),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、草エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Grass),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、草エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Grass),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 3、草エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草エネルギーを3枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Grass),
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、草タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草タイプのたねポケモンを1枚選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonOfType(EnergyType::Grass),
                ]),
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、草タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草タイプのたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonOfType(EnergyType::Grass),
                ]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 2、草タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草タイプのたねポケモンを2枚選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonOfType(EnergyType::Grass),
                ]),
                Selection::Exactly(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から{type}ポケモンとスタジアムを合計{n}枚まで選び、相手に見せて、手札に加える。そして山札を切る。（値 草、3）
    Entry {
        key: "自分の山札から草ポケモンとスタジアムを合計3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Grass),
                    CardFilter::Trainer(TrainerKind::Stadium),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Grass),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から{type}ポケモンを{n}枚選び、相手に見せて、手札に加える。そして山札を切る。後攻プレイヤーの最初の番なら、手札に加えられる{type}ポケモンの枚数は{n}枚までになる。（値 草、1、草、3）
    Entry {
        key: "自分の山札から草ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。\
              後攻プレイヤーの最初の番なら、\
              手札に加えられる草ポケモンの枚数は3枚までになる。",
        build: |_| {
            Ok(effects(Effect::If {
                cond: Cond::SecondPlayersFirstTurn,
                then: Box::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Grass),
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(1),
                )),
                otherwise: Some(Box::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Grass),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))),
            }))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草ポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Grass),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草ポケモンを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Grass),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から草ポケモンを3枚まで選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Grass),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札から{type}エネルギーを{n}枚選び、自分のポケモンにつける。そして山札を切る。後攻プレイヤーの最初の番なら、つけられる枚数は{n}枚までになり、自分のポケモン1匹につける。（値 超、1、3）
    Entry {
        key: "自分の山札から超エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。\
              後攻プレイヤーの最初の番なら、つけられる枚数は3枚までになり、\
              自分のポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::If {
                cond: Cond::SecondPlayersFirstTurn,
                then: Box::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Psychic),
                                selection: Selection::UpTo(n(3)),
                                store: Var(2),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)),
                                Effect::seq([
                                    Effect::ChoosePokemon {
                                        chooser: PlayerSpec::You,
                                        from: PokemonGroup::Field(PlayerSpec::You),
                                        filter: PokemonFilter::Any,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(3),
                                    },
                                    Effect::AttachEnergy {
                                        cards: Var(2),
                                        to: Target::Chosen(Var(3)),
                                    },
                                ]),
                            ),
                        ]),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                )),
                otherwise: Some(Box::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Psychic),
                                selection: Selection::Exactly(n(1)),
                                store: Var(0),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                Effect::seq([
                                    Effect::ChoosePokemon {
                                        chooser: PlayerSpec::You,
                                        from: PokemonGroup::Field(PlayerSpec::You),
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
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ))),
            }))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、超タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から超タイプのたねポケモンを3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonOfType(EnergyType::Psychic),
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、鋼ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から鋼ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Metal),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、闘エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から闘エネルギーを2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、闘エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から闘エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fighting),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から雷エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 全体 自分の山札から{energy}を1枚選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンをベンチポケモンと入れ替える。（値 雷エネルギー）
    Entry {
        key: "自分の山札から雷エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。つけた場合、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::switch_own_active(Var(0)),
                ),
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から雷エネルギーを2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から雷エネルギーを2枚まで選び、\
              ベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Lightning),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、雷ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から雷ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Lightning),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、雷ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から雷ポケモンを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Lightning),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、、それぞれちがうタイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある、それぞれちがうタイプのたねポケモンを3枚まで、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある、それぞれちがうタイプの基本エネルギーを2枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::BasicEnergy,
                                CardFilter::DifferentTypeFromPicked,
                            ]),
                            selection: Selection::UpTo(n(2)),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、、それぞれちがう名前の「ポケモンGX」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある、それぞれちがう名前の「ポケモンGX」を3枚まで、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::PokemonWithTag(CardTag::Gx),
                    CardFilter::DifferentNameFromPicked,
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「TAGTEAM」のカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「TAGTEAM」のカードを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::WithTag(CardTag::TagTeam),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札にある「{card_name}」「{card_name}」「{card_name}」を1枚ずつ、ベンチに出す。そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」「{card_name}」「{\
              card_name}」を1枚ずつ、ベンチに出す。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::SameName(p.card(0)?),
                            selection: Selection::Exactly(min(
                                n(1),
                                Expr::BenchRoom(PlayerSpec::You),
                            )),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Bench,
                        },
                    ]),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::SameName(p.card(1)?),
                            selection: Selection::Exactly(min(
                                n(1),
                                Expr::BenchRoom(PlayerSpec::You),
                            )),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Bench,
                        },
                    ]),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::SameName(p.card(2)?),
                            selection: Selection::Exactly(min(
                                n(1),
                                Expr::BenchRoom(PlayerSpec::You),
                            )),
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::Bench,
                        },
                    ]),
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 全体 自分の山札にある「{card_name}」「{card_name}」「{card_name}」を1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」「{card_name}」「{\
              card_name}」を1枚ずつ、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_one_of_each_revealed(vec![
                (CardFilter::SameName(p.card(0)?), Var(0)),
                (CardFilter::SameName(p.card(1)?), Var(1)),
                (CardFilter::SameName(p.card(2)?), Var(2)),
            ])))
        },
    },
    // 全体 自分の山札から「{card_name}」または「{card_name}」を{n}枚まで選び、ベンチに出す。そして山札を切る。（値 4）
    Entry {
        key: "自分の山札にある「{card_name}」または「{card_name}\
              」を合計4枚まで、ベンチに出す。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::AnyOf(vec![
                        CardFilter::SameName(p.card(0)?),
                        CardFilter::SameName(p.card(1)?),
                    ]),
                    CardFilter::CanBeBenched,
                ]),
                Selection::UpTo(n(4)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」を1枚、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、ベンチに出す。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」を2枚まで、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」を2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、ベンチに出す。（値 3）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」を3枚まで、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札にある「{card_name}（GXをふくむ）」を{n}枚、相手に見せてから、手札に加える。そして山札を切る。（値 1）
    Entry {
        key: "自分の山札にある「{card_name}（GXをふくむ）」を1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::SameName(p.card(0)?),
                    CardFilter::SameName(p.gx_card(0)?),
                ]),
                Selection::UpTo(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札にある「{card_name}（GXをふくむ）」を好きなだけ、ベンチに出す。そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}（GXをふくむ）」を好きなだけ、\
              ベンチに出す。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::search_deck(
                CardFilter::AnyOf(vec![
                    CardFilter::SameName(p.card(0)?),
                    CardFilter::SameName(p.gx_card(0)?),
                ]),
                Selection::AnyNumber,
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるたねポケモンを1枚、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるたねポケモンを2枚まで、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるたねポケモンを3枚まで、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札からたねポケモンを{n}枚まで選び、ベンチに出す。そして山札を切る。ベンチに出した場合、のぞむなら、このポケモンをベンチポケモンと入れ替える。（値 3）
    Entry {
        key: "自分の山札にあるたねポケモンを3枚まで、ベンチに出す。そして山札を切る。\
              ベンチに出した場合、のぞむなら、\
              このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::search_deck(
                    CardFilter::AllOf(vec![CardFilter::BasicPokemon, CardFilter::CanBeBenched]),
                    Selection::UpTo(n(3)),
                    Destination::Bench,
                    Var(0),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    optional(Effect::switch_own_active(Var(1))),
                ),
            ])))
        },
    },
    // 句 {count}ぶんまで、自分の山札から{cards}を選び、ベンチに出す。（値 相手のベンチポケモンの数、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるたねポケモンを、相手のベンチポケモンの数ぶんまで、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::search_deck(
                    CardFilter::BasicPokemon,
                    Selection::UpTo(Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent))),
                    Destination::Bench,
                    Var(0),
                ),
            )))
        },
    },
    // 句 自分の山札から{cards}を好きなだけ選び、ベンチに出す。（値 たねポケモン）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札にあるたねポケモンを好きなだけ、ベンチに出す。\
              そして山札を切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::AnyNumber,
                Destination::Bench,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{to}につける。（値 1、エネルギー、自分の超ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるエネルギーを1枚、自分の超ポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Psychic),
                ),
                Effect::seq([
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
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::OfType(EnergyType::Psychic),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるエネルギーを2枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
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
                            selection: Selection::UpTo(n(2)),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 5、エネルギー）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札にあるエネルギーを5枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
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
                            selection: Selection::UpTo(n(5)),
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
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるグッズを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 全体 自分の山札にあるグッズを1枚、相手に見せてから、手札に加える。そして山札を切る。そのカードが「ポケモンのどうぐ」の場合、のぞむなら、手札に加える前に、自分の場の「ポケモンのどうぐ」がついていないポケモンに、そのカードをつける。
    Entry {
        key: "自分の山札にあるグッズを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。\
              そのカードが「ポケモンのどうぐ」の場合、のぞむなら、手札に加える前に、\
              自分の場の「ポケモンのどうぐ」がついていないポケモンに、\
              そのカードをつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AnyOf(vec![
                            CardFilter::Trainer(TrainerKind::Item),
                            CardFilter::Trainer(TrainerKind::Tool),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                    Effect::when(
                        Cond::And(vec![
                            Cond::Compare(
                                Expr::CountOf(Var(0), CardFilter::Trainer(TrainerKind::Tool)),
                                Cmp::Ge,
                                n(1),
                            ),
                            Cond::has_pokemon(
                                PokemonGroup::Field(PlayerSpec::You),
                                PokemonFilter::AllOf(PokemonTraits {
                                    without_tool: true,
                                    ..PokemonTraits::default()
                                }),
                            ),
                        ]),
                        optional(Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    without_tool: true,
                                    ..PokemonTraits::default()
                                }),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachTool {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ])),
                    ),
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Not(Box::new(CardFilter::NotChosen(Var(0)))),
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Hand,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるグッズを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 6、グッズ）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札にあるグッズを6枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Item),
                Selection::UpTo(n(6)),
                Destination::Hand,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 サポートとスタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるサポートとスタジアムを1枚ずつ、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_one_of_each_revealed(vec![
                (CardFilter::Trainer(TrainerKind::Supporter), Var(0)),
                (CardFilter::Trainer(TrainerKind::Stadium), Var(1)),
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるサポートを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、スタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるスタジアムを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Stadium),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、スタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるスタジアムを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Stadium),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるトレーナーズを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチポケモンに好きなようにつける。（値 2、フェアリーエネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるフェアリーエネルギーを2枚まで、\
              自分のベンチポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fairy),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::attach_freely(
                            Var(0),
                            PokemonGroup::Bench(PlayerSpec::You),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、フェアリーポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるフェアリーポケモンを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Fairy),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるポケモンを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 4、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるポケモンを4枚まで、トラッシュする。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Pokemon,
                Selection::UpTo(n(4)),
                Destination::Discard,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 7、ポケモン）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札にあるポケモンを7枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::UpTo(n(7)),
                Destination::Hand,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを1枚、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergy,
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを2枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
                            selection: Selection::UpTo(n(2)),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを3枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを3枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある好きなカードを1枚、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある好きなカードを2枚まで、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある好きなカードを3枚まで、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 5、好きなカード）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札にある好きなカードを5枚まで、手札に加える。そして山札を切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(5)),
                Destination::Hand,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 10、好きなカード）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札にある好きなカードを、10枚までトラッシュする。\
              そして山札を切る。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(10)),
                Destination::Discard,
                Var(0),
            ))
            .and(gx_attack()))
        },
    },
    // 句 {count}ぶんまで、自分の山札から{cards}を選び、手札に加える。（値 自分のベンチポケモンの数、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある好きなカードを、自分のベンチポケモンの数ぶんまで、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Ge,
                    n(1),
                ),
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(Expr::PokemonCount(Target::Bench(PlayerSpec::You))),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、悪ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある悪ポケモンを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Darkness),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 3、1、水または超エネルギー、ベンチポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある水または超エネルギーを3枚まで、\
              自分のベンチポケモン1匹につける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AnyOf(vec![
                                CardFilter::EnergyOf(EnergyType::Water),
                                CardFilter::EnergyOf(EnergyType::Psychic),
                            ]),
                            selection: Selection::UpTo(n(3)),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある水エネルギーを1枚、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある水エネルギーを3枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある炎エネルギーを1枚、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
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
            ])))
        },
    },
    // 全体 自分の山札から{type}エネルギーを1枚選び、自分のポケモンにつける。そして山札を切る。後攻プレイヤーの最初の番なら、つけられる枚数は{n}枚までになり、自分のポケモンに好きなようにつけられる。（値 炎、3）
    Entry {
        key: "自分の山札にある炎エネルギーを1枚、自分のポケモンにつける。\
              そして山札を切る。\
              後攻プレイヤーの最初の番に使ったなら、つけられる枚数は3枚までになり、\
              自分のポケモンに好きなようにつけられる。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::If {
                    cond: Cond::SecondPlayersFirstTurn,
                    then: Box::new(Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Fire),
                                selection: Selection::UpTo(n(3)),
                                store: Var(1),
                            },
                            Effect::attach_freely(
                                Var(1),
                                PokemonGroup::Field(PlayerSpec::You),
                                Var(3),
                                Var(4),
                            ),
                        ]),
                    )),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fire),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::Any,
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(2),
                                },
                                Effect::AttachEnergy {
                                    cards: Var(0),
                                    to: Target::Chosen(Var(2)),
                                },
                            ]),
                        ),
                    ]))),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある炎エネルギーを2枚まで、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある炎エネルギーを3枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある炎エネルギーを3枚まで、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fire),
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
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、炎タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある炎タイプのたねポケモンを3枚まで、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonOfType(EnergyType::Fire),
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、炎ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある炎ポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Fire),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、草エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある草エネルギーを1枚、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Grass),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある草ポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Grass),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある進化ポケモンを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfStage(Stage::Stage1),
                    CardFilter::PokemonOfStage(Stage::Stage2),
                    CardFilter::PokemonOfStage(Stage::Mega),
                    CardFilter::PokemonOfStage(Stage::Break),
                    CardFilter::PokemonOfStage(Stage::VMax),
                    CardFilter::PokemonOfStage(Stage::VStar),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、鋼エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある鋼エネルギーを1枚、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、鋼エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある鋼エネルギーを3枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Metal),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある雷エネルギーを1枚、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある雷エネルギーを2枚まで、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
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
            ])))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある雷エネルギーを3枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Lightning),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 3、1、雷エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある雷エネルギーを3枚まで、自分のポケモン1匹につける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Lightning),
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、雷ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある雷ポケモンを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Lightning),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            )))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の山札を1枚引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: n(1),
            }))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 1）
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分の山札を1枚引く。このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
                Effect::switch_own_active(Var(0)),
            ])))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 1）
    // 規則 その後、 ＋ 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "自分の山札を1枚引く。その後、このポケモンをねむりにする。",
        build: |_| {
            Ok(effects(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                }
                .and_then(Effect::apply_condition(
                    Target::This,
                    SpecialCondition::Asleep,
                )),
            ))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 1）
    // 規則 〜なら、：後攻プレイヤーの最初の番 ＋ 句 さらに{n}枚引く。（値 3）
    Entry {
        key: "自分の山札を1枚引く。後攻プレイヤーの最初の番なら、さらに3枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
                Effect::when(
                    Cond::SecondPlayersFirstTurn,
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ),
            ])))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 1）
    // 規則 〜なら、：自分のベンチに「{card_name}」がいる ＋ 句 さらに{n}枚引く。（値 1）
    Entry {
        key: "自分の山札を1枚引く。\
              自分のベンチに「{card_name}」がいるなら、さらに1枚引く。",
        build: |p| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                ),
            ])))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: n(2),
            }))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "自分の山札を2枚引く。その後、このポケモンをねむりにする。",
        build: |_| {
            Ok(effects(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::apply_condition(
                    Target::This,
                    SpecialCondition::Asleep,
                )),
            ))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 句 自分の手札を{n}枚選び、山札の下にもどす。（値 1）
    Entry {
        key: "自分の山札を2枚引く。その後、自分の手札を1枚選び、山札の下にもどす。",
        build: |_| {
            Ok(effects(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::DeckBottom,
                    Var(0),
                )),
            ))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: n(3),
            }))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "自分の山札を3枚引く。このポケモンをねむりにする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                Effect::apply_condition(Target::This, SpecialCondition::Asleep),
            ])))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 その後、 ＋ 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "自分の山札を3枚引く。その後、このポケモンをねむりにする。",
        build: |_| {
            Ok(effects(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }
                .and_then(Effect::apply_condition(
                    Target::This,
                    SpecialCondition::Asleep,
                )),
            ))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 のぞむなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分の山札を3枚引く。\
              のぞむなら、このポケモンをベンチポケモンと入れ替えてよい。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                optional(Effect::switch_own_active(Var(0))),
            ])))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の山札を4枚引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: n(4),
            }))
        },
    },
    // 句 自分の山札を{n}枚引く。（値 5）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札を5枚引く。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: n(5),
            })
            .and(gx_attack()))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、ベンチに出す。（値 10、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から10枚見て、その中からポケモンを好きなだけ選び、\
              ベンチに出す。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(10),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Bench,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 12、水または雷エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の山札を上から12枚見て、\
              その中から水または雷エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(12),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::AnyOf(vec![
                        CardFilter::EnergyOf(EnergyType::Water),
                        CardFilter::EnergyOf(EnergyType::Lightning),
                    ]),
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::attach_freely(Var(1), PokemonGroup::Field(PlayerSpec::You), Var(2), Var(3)),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .and(vstar_power()))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、ベンチに出す。（値 12、たねポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の山札を上から12枚見て、その中にあるたねポケモンを好きなだけ、\
              ベンチに出す。残りのカードは山札にもどして切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(12),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Bench,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))
            .and(gx_attack()))
        },
    },
    // 全体 自分の山札を上から1枚ずつオモテにして、最初に出た「グッズ」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。
    Entry {
        key: "自分の山札を上から1枚ずつオモテにして、最初に出た「グッズ」を、\
              相手に見せてから手札に加える。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(1),
                },
                Effect::Repeat {
                    times: Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    body: Box::new(Effect::when(
                        Cond::Not(Box::new(Cond::Compare(
                            Expr::CountOf(Var(1), CardFilter::Trainer(TrainerKind::Item)),
                            Cmp::Ge,
                            n(1),
                        ))),
                        Effect::seq([
                            Effect::SetNumber {
                                value: add(Expr::Count(Var(1)), n(1)),
                                store: Var(0),
                            },
                            Effect::LookAtDeckTop {
                                player: PlayerSpec::You,
                                count: Expr::Count(Var(0)),
                                store: Var(1),
                            },
                        ]),
                    )),
                },
                Effect::Reveal { cards: Var(1) },
                Effect::CollectCards {
                    from: CardSource::Looked(Var(1)),
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    store: Var(2),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(2),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 全体 自分の山札を上から{n}枚トラッシュし、そのカードがサポートなら、その効果を、このワザの効果として使う。（値 1）
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードがサポートなら、\
              その効果を、このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    store: Var(1),
                },
                Effect::UseTrainerEffect(Var(1)),
            ])))
        },
    },
    // 全体 自分の山札を上から1枚トラッシュし、そのカードがポケモン（「ルールを持つポケモン」をのぞく）なら、そのポケモンが持っているワザを1つ選び、このワザとして使う。
    Entry {
        key: "自分の山札を上から1枚トラッシュし、\
              そのカードがポケモン（「ルールを持つポケモン」をのぞく）なら、\
              そのポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::ChooseAttack {
                    chooser: PlayerSpec::You,
                    from: AttackSource::Cards(
                        Var(0),
                        CardFilter::AllOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::Not(Box::new(CardFilter::WithTag(CardTag::RuleBox))),
                        ]),
                    ),
                    optional: false,
                    store: Var(1),
                },
                Effect::UseAttack(Var(1)),
            ])))
        },
    },
    // 全体 自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、\
              自分のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    store: Var(1),
                },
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
            ])))
        },
    },
    // 全体 自分の山札を上から1枚トラッシュし、そのカードが{type}エネルギーなら、このポケモンにつける。（値 闘）
    Entry {
        key: "自分の山札を上から1枚トラッシュし、そのカードが闘エネルギーなら、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::EnergyOf(EnergyType::Fighting),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュする。（値 1）
    Entry {
        key: "自分の山札を上から1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(1),
                store: Var(0),
            }))
        },
    },
    // 句 自分の山札を上から{n}枚見て、もとにもどす。（値 1）
    // 規則 のぞむなら、 ＋ 句 そのカードをトラッシュする。
    Entry {
        key: "自分の山札を上から1枚見て、もとにもどす。\
              のぞむなら、そのカードをトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                optional(Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                }),
            ])))
        },
    },
    // 全体 自分の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードを山札の下にもどす。
    Entry {
        key: "自分の山札を上から1枚見て、もとにもどす。\
              のぞむなら、そのカードを山札の下にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    optional(Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckBottom,
                    }),
                ),
            ])))
        },
    },
    // 全体 自分の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切ってよい。
    Entry {
        key: "自分の山札を上から1枚見て、もとにもどす。\
              のぞむなら、その山札を切ってよい。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                optional(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ])))
        },
    },
    // 全体 自分の山札を上から{n}枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を{n}枚引く。（値 1、1）
    Entry {
        key: "自分の山札を上から1枚見る。そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を1枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::MoveCards {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                            Effect::seq([
                                Effect::MoveCards {
                                    cards: Var(0),
                                    to: Destination::Discard,
                                },
                                Effect::Draw {
                                    player: PlayerSpec::You,
                                    count: n(1),
                                },
                            ]),
                        ],
                    },
                ),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 20、エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から20枚見て、その中からエネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(20),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::attach_freely(Var(1), PokemonGroup::Field(PlayerSpec::You), Var(2), Var(3)),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "自分の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(2),
                store: Var(0),
            }))
        },
    },
    // 句 自分の山札を上から{n}枚、ロストゾーンに置く。（値 3）
    Entry {
        key: "自分の山札を上から3枚、ロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::LoseDeckTop {
                player: PlayerSpec::You,
                count: n(3),
                store: Var(0),
            }))
        },
    },
    // 全体 自分の山札を上から{n}枚トラッシュし、その中からカードを1枚選び、相手に見せて、手札に加える。（値 3）
    Entry {
        key: "自分の山札を上から3枚トラッシュし、その中からカードを1枚選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーをすべて、このポケモンにつける。（値 3）
    Entry {
        key: "自分の山札を上から3枚トラッシュし、その中にあるエネルギーをすべて、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        store: Var(1),
                    },
                ]),
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーをすべて、このポケモンにつける。（値 3）
    Entry {
        key: "自分の山札を上から3枚トラッシュし、その中のエネルギーをすべて、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        store: Var(1),
                    },
                ]),
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ])))
        },
    },
    // 全体 自分の山札を上から{n}枚トラッシュし、その中の{type}エネルギーの枚数×{n}枚ぶん、相手の山札を上からトラッシュする。（値 3、水、3）
    Entry {
        key: "自分の山札を上から3枚トラッシュし、\
              その中の水エネルギーの枚数×3枚ぶん、相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: mul(
                        Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Water)),
                        n(3),
                    ),
                    store: Var(1),
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "自分の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(3),
                store: Var(0),
            }))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、このポケモンにつける。（値 3、エネルギー）
    // 規則 注記 残りのカードは好きな順番に入れ替えて、山札の上にもどす。
    Entry {
        key: "自分の山札を上から3枚見て、その中からエネルギーを好きなだけ選び、\
              このポケモンにつける。\
              残りのカードは好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::All,
                    store: Var(2),
                },
                Effect::MoveCards {
                    cards: Var(2),
                    to: Destination::DeckTop,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 3）
    Entry {
        key: "自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 全体 自分の山札を上から{n}枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を{n}枚引く。（値 3、3）
    Entry {
        key: "自分の山札を上から3枚見る。そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::MoveCards {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                            Effect::seq([
                                Effect::MoveCards {
                                    cards: Var(0),
                                    to: Destination::Discard,
                                },
                                Effect::Draw {
                                    player: PlayerSpec::You,
                                    count: n(3),
                                },
                            ]),
                        ],
                    },
                ),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、自分のポケモンに好きなようにつける。（値 4、炎エネルギー）
    Entry {
        key: "自分の山札を上から4枚トラッシュし、その中にある炎エネルギーをすべて、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(4),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        store: Var(1),
                    },
                ]),
                Effect::attach_freely(Var(1), PokemonGroup::Field(PlayerSpec::You), Var(2), Var(3)),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、自分のポケモンに好きなようにつける。（値 4、炎エネルギー）
    Entry {
        key: "自分の山札を上から4枚トラッシュし、その中の炎エネルギーをすべて、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(4),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        store: Var(1),
                    },
                ]),
                Effect::attach_freely(Var(1), PokemonGroup::Field(PlayerSpec::You), Var(2), Var(3)),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュする。（値 4）
    Entry {
        key: "自分の山札を上から4枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(4),
                store: Var(0),
            }))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、2）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から4枚見て、その中から2枚選び、手札に加える。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、2）
    // 規則 注記 残りのカードはロストゾーンに置く。
    Entry {
        key: "自分の山札を上から4枚見て、その中からカードを2枚選び、手札に加える。\
              残りのカードはロストゾーンに置く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::CollectCards {
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    store: Var(2),
                },
                Effect::MoveCards {
                    cards: Var(2),
                    to: Destination::LostZone,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、1）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から4枚見て、その中にあるカードを1枚、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモン{n}匹につける。（値 4、1、鋼エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から4枚見て、その中にある鋼エネルギーを好きなだけ、\
              自分のポケモン1匹につける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::EnergyOf(EnergyType::Metal),
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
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
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、このポケモンにつける。（値 4、雷エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から4枚見て、その中の雷エネルギーを好きなだけ選び、\
              このポケモンにつける。残りのカードは山札にもどし、山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 4）
    Entry {
        key: "自分の山札を上から4枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーをすべて、このポケモンにつける。（値 5）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、その中にあるエネルギーをすべて、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        store: Var(1),
                    },
                ]),
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、このポケモンにつける。（値 5、闘エネルギー）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、その中の闘エネルギーをすべて、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        store: Var(1),
                    },
                ]),
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュする。（値 5）
    Entry {
        key: "自分の山札を上から5枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(5),
                store: Var(0),
            }))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、このポケモンにつける。（値 5、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から5枚見て、その中から基本エネルギーを好きなだけ選び、\
              このポケモンにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモン{n}匹につける。（値 5、1、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から5枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のポケモン1匹につける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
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
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中の{cards}をすべて、相手に見せて、手札に加える。（値 5、「プラズマ団」のカード）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から5枚見て、その中の「プラズマ団」のカードをすべて、\
              相手に見せてから、手札に加える。残りのカードはトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::WithTag(CardTag::TeamPlasma),
                    selection: Selection::All,
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 5）
    Entry {
        key: "自分の山札を上から5枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。（値 6、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から6枚見て、その中からポケモンを好きなだけ選び、\
              相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(6),
                CardFilter::Pokemon,
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
                Var(1),
            )))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 6、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から6枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::attach_freely(Var(1), PokemonGroup::Field(PlayerSpec::You), Var(2), Var(3)),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。（値 6、ポケモン）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から6枚見て、その中にあるポケモンを好きなだけ、\
              相手に見せてから、手札に加える。残りのカードはトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Pokemon,
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 6）
    Entry {
        key: "自分の山札を上から6枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    },
                ]),
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 7、1）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、その中から好きなカードを1枚選び、\
              手札に加える。残りのカードは山札にもどし、山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(7),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 7、1）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、その中にあるカードを1枚、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(7),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、このポケモンにつける。（値 8、炎エネルギー）
    Entry {
        key: "自分の山札を上から8枚トラッシュし、その中にある炎エネルギーをすべて、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(8),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        store: Var(1),
                    },
                ]),
                Effect::AttachEnergy {
                    cards: Var(1),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、ベンチに出す。（値 8、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から8枚見て、その中からポケモンを好きなだけ選び、\
              ベンチに出す。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(8),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Bench,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 8、エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から8枚見て、その中にあるエネルギーを好きなだけ、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(8),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::attach_freely(Var(1), PokemonGroup::Field(PlayerSpec::You), Var(2), Var(3)),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、ベンチに出す。（値 9、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から9枚見て、その中からポケモンを好きなだけ選び、\
              ベンチに出す。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(9),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::CanBeBenched,
                        ]),
                        selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::You)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Bench,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 句 自分の山札を下から{n}枚引く。（値 3）
    Entry {
        key: "自分の山札を下から3枚引く。",
        build: |_| {
            Ok(effects(Effect::DrawFromBottom {
                player: PlayerSpec::You,
                count: n(3),
            }))
        },
    },
    // 全体 自分の山札を見る。そして山札を切る。
    Entry {
        key: "自分の山札を見る。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    store: Var(0),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の{kind}を{n}匹まで選び、そのポケモンから進化するカードを、自分の山札から{n}枚ずつ選び、それぞれにのせて進化させる。（値 2、1、悪ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の悪ポケモンを2匹まで選び、そのポケモンから進化するカードを、\
              自分の山札から1枚ずつ選び、それぞれにのせて進化させる。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Darkness),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::ForEachPokemon {
                        pokemon: Var(0),
                        each: Var(1),
                        body: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::Chosen(Var(1)),
                                    EvolveTiming::AnyTime,
                                ),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::Evolve {
                                card: Var(2),
                                pokemon: Var(1),
                            },
                        ])),
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、「プラズマ団」のカード）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の手札から「プラズマ団」のカードを1枚選び、トラッシュする。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::WithTag(CardTag::TeamPlasma),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本草エネルギー」、ベンチポケモン）
    Entry {
        key: "自分の手札から「基本草エネルギー」を1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                        selection: Selection::Exactly(n(1)),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本草エネルギー」、ベンチポケモン）
    // 規則 その後、 ＋ 句 つけたポケモンのHPをすべて回復する。
    Entry {
        key: "自分の手札から「基本草エネルギー」を1枚選び、ベンチポケモンにつける。\
              その後、つけたポケモンのHPをすべて回復する。",
        build: |_| {
            Ok(effects(
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                            selection: Selection::Exactly(n(1)),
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
                )
                .and_then(Effect::Heal {
                    target: Target::Chosen(Var(1)),
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(1))), n(10)),
                }),
            ))
        },
    },
    // 句 自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、「基本超エネルギー」）
    Entry {
        key: "自分の手札から「基本超エネルギー」を2枚まで選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分の手札から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 「基本鋼エネルギー」）
    Entry {
        key: "自分の手札から「基本鋼エネルギー」を好きなだけ選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本闘エネルギー」、自分のポケモン）
    Entry {
        key: "自分の手札から「基本闘エネルギー」を1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、エネルギー）
    // 規則 その後、 ＋ 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    Entry {
        key: "自分の手札からエネルギーを1枚選び、このポケモンにつける。\
              その後、このポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ])
                .and_then(Effect::Heal {
                    target: Target::This,
                    amount: n(60),
                }),
            ))
        },
    },
    // 全体 自分の手札から{energy}を{n}枚選び、自分のベンチポケモンにつける。その後、そのポケモンのHPを「{n}」回復する。（値 1、120、エネルギー）
    Entry {
        key: "自分の手札からエネルギーを1枚選び、自分のベンチポケモンにつける。\
              その後、そのポケモンのHPを「120」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                                CardFilter::AttachableFromHand,
                            ]),
                            selection: Selection::Exactly(n(1)),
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
                ),
                Effect::Heal {
                    target: Target::Chosen(Var(1)),
                    amount: n(120),
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札からエネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分の手札、エネルギー、ベンチポケモン）
    Entry {
        key: "自分の手札からエネルギーを2枚まで選び、ベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::UpTo(n(2)),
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
    // 全体 自分の手札からポケモンを{n}枚、ウラにして置く。その後、相手はそのポケモンのタイプを答える。そのカードをオモテにして、正解なら、相手は山札を{n}枚引く。不正解なら、自分は山札を{n}枚引く。そして置いたカードを手札にもどす。（値 1、4、4）
    Entry {
        key: "自分の手札からポケモンを1枚、ウラにして置く。\
              その後、相手はそのポケモンのタイプを答える。\
              そのカードをオモテにして、正解なら、相手は山札を4枚引く。\
              不正解なら、自分は山札を4枚引く。そして置いたカードを手札にもどす。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::AnswerType {
                            chooser: PlayerSpec::Opponent,
                            card: Var(0),
                            store: Var(1),
                        },
                        Effect::Reveal { cards: Var(0) },
                        Effect::If {
                            cond: Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                            then: Box::new(Effect::Draw {
                                player: PlayerSpec::Opponent,
                                count: n(4),
                            }),
                            otherwise: Some(Box::new(Effect::Draw {
                                player: PlayerSpec::You,
                                count: n(4),
                            })),
                        },
                    ]),
                ),
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "自分の手札から基本エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、基本エネルギー）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の手札から基本エネルギーを1枚選び、トラッシュする。\
              その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::BasicEnergy,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }),
            ))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札から基本エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、基本エネルギー）
    Entry {
        key: "自分の手札から基本エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚選び、ベンチポケモンに好きなようにつける。（値 2、基本エネルギー）
    Entry {
        key: "自分の手札から基本エネルギーを2枚選び、\
              ベンチポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::attach_freely(
                        Var(0),
                        PokemonGroup::Bench(PlayerSpec::You),
                        Var(1),
                        Var(2),
                    ),
                ]),
            )))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}{n}匹につける。（値 2、1、自分の手札、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札から基本エネルギーを2枚選び、自分のポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分の手札から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 基本エネルギー）
    Entry {
        key: "自分の手札から基本エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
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
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、水エネルギー）
    Entry {
        key: "自分の手札から水エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、水エネルギー）
    // 規則 その後、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分の手札から水エネルギーを1枚選び、このポケモンにつける。\
              その後、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ])
                .and_then(Effect::switch_own_active(Var(1))),
            ))
        },
    },
    // 全体 自分の手札から{type}エネルギーを1枚選び、トラッシュする。その後、自分の山札を{n}枚引く。（値 水、3）
    Entry {
        key: "自分の手札から水エネルギーを1枚選び、トラッシュする。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::EnergyOf(EnergyType::Water),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 自分の手札から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 水エネルギー）
    Entry {
        key: "自分の手札から水エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
    // 全体 自分の手札から{type}エネルギーを1枚選び、トラッシュする。その後、自分の山札を{n}枚引く。（値 炎、2）
    Entry {
        key: "自分の手札から炎エネルギーを1枚選び、トラッシュする。\
              その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::EnergyOf(EnergyType::Fire),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }),
            ))
        },
    },
    // 全体 自分の手札から{type}エネルギーを1枚選び、トラッシュする。その後、自分の山札を{n}枚引く。（値 炎、3）
    Entry {
        key: "自分の手札から炎エネルギーを1枚選び、トラッシュする。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::EnergyOf(EnergyType::Fire),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、草エネルギー）
    Entry {
        key: "自分の手札から草エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 草エネルギー）
    Entry {
        key: "自分の手札から草エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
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
    // 全体 自分の手札から{energy}を{n}枚選び、自分のポケモンにつける。その後、そのポケモンのHPを「{n}」回復する。（値 1、120、闘エネルギー）
    Entry {
        key: "自分の手札から闘エネルギーを1枚選び、自分のポケモンにつける。\
              その後、そのポケモンのHPを「120」回復する。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fighting),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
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
                ),
                Effect::Heal {
                    target: Target::Chosen(Var(1)),
                    amount: n(120),
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、闘エネルギー）
    Entry {
        key: "自分の手札から闘エネルギーを2枚まで選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(2)),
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
    // 全体 自分の手札から{type}エネルギーを1枚選び、トラッシュする。その後、自分の山札を{n}枚引く。（値 雷、3）
    Entry {
        key: "自分の手札から雷エネルギーを1枚選び、トラッシュする。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::EnergyOf(EnergyType::Lightning),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 10）
    Entry {
        key: "自分の手札が10枚になるように、山札を引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(10),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            }))
        },
    },
    // 全体 自分の手札が{n}枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。（値 10）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の手札が10枚になるように、山札を引く。\
              のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::If {
                        cond: Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(10),
                        ),
                        then: Box::new(optional(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Between(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    n(9),
                                ),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                            Destination::Discard,
                            Var(0),
                        ))),
                        otherwise: Some(Box::new(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Between(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    n(9),
                                ),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                            Destination::Discard,
                            Var(0),
                        ))),
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(10),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    },
                ]),
            ))
            .and(gx_attack()))
        },
    },
    // 全体 自分の手札が{n}枚なら、自分のサイドを{n}枚とる。その後、自分の手札をすべて山札にもどして切る。（値 30、2）
    Entry {
        key: "自分の手札が30枚なら、自分のサイドを2枚とる。\
              その後、自分の手札をすべて山札にもどして切る。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Eq,
                    n(30),
                ),
                Effect::TakePrizes {
                    player: PlayerSpec::You,
                    count: 2,
                }
                .and_then(Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }),
            )))
        },
    },
    // 全体 自分の手札が{n}枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。（値 5）
    Entry {
        key: "自分の手札が5枚になるように、山札を引く。\
              のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::If {
                        cond: Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(5),
                        ),
                        then: Box::new(optional(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Between(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    n(4),
                                ),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                            Destination::Discard,
                            Var(0),
                        ))),
                        otherwise: Some(Box::new(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Between(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    n(4),
                                ),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                            Destination::Discard,
                            Var(0),
                        ))),
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(5),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    },
                ]),
            )))
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(6),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            }))
        },
    },
    // 全体 自分の手札が{n}枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。（値 6）
    Entry {
        key: "自分の手札が6枚になるように、山札を引く。\
              のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Effect::seq([
                    Effect::If {
                        cond: Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(6),
                        ),
                        then: Box::new(optional(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Between(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    n(5),
                                ),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                            Destination::Discard,
                            Var(0),
                        ))),
                        otherwise: Some(Box::new(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Between(
                                sub(
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    n(5),
                                ),
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                            ),
                            Destination::Discard,
                            Var(0),
                        ))),
                    },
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
                ]),
            )))
        },
    },
    // 句 自分の手札が{n}枚なら、相手のバトルポケモンを{condition}にする。（値 7、マヒ）
    Entry {
        key: "自分の手札が7枚なら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Eq,
                    n(7),
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(7),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            }))
        },
    },
    // 全体 自分の手札が、相手の手札と同じ枚数になるように、山札を引く。
    Entry {
        key: "自分の手札が、相手の手札と同じ枚数になるように、山札を引く。",
        build: |_| {
            Ok(effects(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            }))
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、エネルギー、ベンチポケモン）
    Entry {
        key: "自分の手札にあるエネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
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
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、エネルギー、自分の「TAGTEAM」のポケモン）
    Entry {
        key: "自分の手札にあるエネルギーを1枚、\
              自分の「TAGTEAM」のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::TagTeam),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(CardTag::TagTeam),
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
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札にあるエネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 全体 自分の手札からサポートを{n}枚トラッシュする。その後、そのサポートの効果を、このワザの効果として使う。（値 1）
    Entry {
        key: "自分の手札にあるサポートを1枚トラッシュする。\
              その後、そのサポートの効果を、このワザの効果として使う。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::UseTrainerEffect(Var(0)),
                ),
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分の手札、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分の手札にある基本エネルギーを2枚まで、\
              自分のベンチポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(2)),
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
    // 句 自分の手札から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 水エネルギー）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の手札にある水エネルギーを好きなだけ、\
              自分のポケモンに好きなようにつける。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
    // 句 自分の手札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、炎エネルギー）
    Entry {
        key: "自分の手札にある炎エネルギーを3枚まで、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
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
            )))
        },
    },
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、草エネルギー）
    Entry {
        key: "自分の手札にある草エネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、草エネルギー）
    Entry {
        key: "自分の手札にある草エネルギーを2枚まで、このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::EnergyOf(EnergyType::Grass),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::This,
                },
            ])))
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分の手札、闘エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札にある闘エネルギーを2枚まで、自分のポケモン1匹につける。",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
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
    // 句 自分の手札を{n}枚、ロストゾーンに置く。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の手札を1枚、ロストゾーンに置く。その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::LostZone,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            ))
        },
    },
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の手札を1枚トラッシュする。その後、山札を2枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }),
            ))
        },
    },
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の手札を1枚トラッシュする。その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }),
            ))
        },
    },
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の手札を1枚トラッシュする。その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            ))
        },
    },
    // 全体 自分の手札を1枚選び、トラッシュする。その後、相手は相手自身の手札を1枚選び、トラッシュする。
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。\
              その後、相手は相手自身の手札を1枚選び、トラッシュする。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::Opponent,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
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
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(effects(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }),
            ))
        },
    },
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 10）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の手札をすべてトラッシュし、山札を10枚引く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::seq([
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
                    count: n(10),
                },
            ]))
            .and(gx_attack()))
        },
    },
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 6）
    Entry {
        key: "自分の手札をすべてトラッシュし、山札を6枚引く。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 全体 自分の手札をすべてトラッシュする。
    Entry {
        key: "自分の手札をすべてトラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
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
            ])))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 {count}ぶん、自分の山札を引く。（値 おたがいのベンチポケモンの数）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。\
              その後、おたがいのベンチポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: add(
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                        Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    ),
                }),
            ))
        },
    },
    // 全体 自分の手札をすべて山札にもどして切る。その後、山札を{n}枚引く。自分のベンチに「{card_name}」がいるなら、さらに{n}枚引く。（値 4、4）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。その後、山札を4枚引く。\
              自分のベンチに「{card_name}」がいるなら、さらに4枚引く。",
        build: |p| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    },
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::SameName(p.card(0)?),
                        ),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(4),
                        },
                    ),
                ])),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 6）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。その後、山札を6枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(6),
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 7）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。その後、山札を7枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(7),
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 {count}ぶん、自分の山札を引く。（値 相手の手札の枚数）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。\
              その後、相手の手札の枚数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 {count}ぶん、山札を引く。（値 おたがいのベンチポケモンの数）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。\
              その後、おたがいのベンチポケモンの数ぶん、山札を引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: add(
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                        Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    ),
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 10）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を10枚引く。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(10),
                }),
            )
            .and(gx_attack()))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 5）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を5枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 6）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(6),
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 8）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を8枚引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(8),
                }),
            ))
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 {count}ぶん、自分の山札を引く。（値 相手の手札の枚数）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。\
              その後、相手の手札の枚数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(effects(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                }),
            ))
        },
    },
    // 句 自分の手札を好きなだけトラッシュし、その枚数ぶん、自分の山札を引く。
    Entry {
        key: "自分の手札を好きなだけトラッシュし、トラッシュした枚数ぶん、\
              自分の山札を引く。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Count(Var(0)),
                },
            ])))
        },
    },
    // 全体 自分の手札を好きなだけ選び、トラッシュする。
    Entry {
        key: "自分の手札を好きなだけ選び、トラッシュする。",
        build: |_| {
            Ok(effects(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Any,
                Selection::AnyNumber,
                Destination::Discard,
                Var(0),
            )))
        },
    },
    // 全体 自分はグッズまたはサポートのどちらかを選ぶ。次の相手の番、相手は選ばれたトレーナーズを手札から出して使えない。
    Entry {
        key: "自分はグッズまたはサポートのどちらかを選ぶ。\
              次の相手の番、相手は選ばれたトレーナーズを手札から出して使えない。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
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
                        effect: ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                        duration: Duration::OpponentsNextTurn,
                        per: None,
                    },
                ],
            }))
        },
    },
    // 全体 自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどして切る。その後、選ばれたプレイヤーは山札を{n}枚引く。（値 4）
    Entry {
        key: "自分または相手のどちらかを選び、選ばれたプレイヤーは、\
              手札をすべて山札にもどして切る。\
              その後、選ばれたプレイヤーは山札を4枚引く。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::You,
                    }
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    }),
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::Opponent,
                    }
                    .and_then(Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(4),
                    }),
                ],
            }))
        },
    },
    // 全体 自分または相手のトラッシュからたねポケモンを1枚選び、持ち主のベンチに出す。
    Entry {
        key: "自分または相手のトラッシュからたねポケモンを1枚選び、\
              持ち主のベンチに出す。",
        build: |_| {
            Ok(effects(Effect::If {
                cond: Cond::And(vec![
                    Cond::And(vec![
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::SelectableCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::CanBeBenched,
                                ]),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                    Cond::And(vec![
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::SelectableCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::CanBeBenched,
                                ]),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                ]),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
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
                    ],
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::And(vec![
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::SelectableCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::CanBeBenched,
                                ]),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                    then: Box::new(Effect::seq([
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
                    ])),
                    otherwise: Some(Box::new(Effect::when(
                        Cond::And(vec![
                            Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                            Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::AllOf(vec![
                                        CardFilter::BasicPokemon,
                                        CardFilter::CanBeBenched,
                                    ]),
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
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
                    ))),
                })),
            }))
        },
    },
    // 全体 自分または相手のトラッシュからたねポケモンを1枚選び、持ち主のベンチに出す。
    Entry {
        key: "自分または相手のトラッシュにあるたねポケモンを1枚、\
              持ち主のベンチに出す。",
        build: |_| {
            Ok(effects(Effect::If {
                cond: Cond::And(vec![
                    Cond::And(vec![
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::SelectableCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::CanBeBenched,
                                ]),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                    Cond::And(vec![
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::SelectableCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::CanBeBenched,
                                ]),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                ]),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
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
                    ],
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::And(vec![
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                        Cond::Compare(
                            Expr::SelectableCards {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::CanBeBenched,
                                ]),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                    then: Box::new(Effect::seq([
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
                    ])),
                    otherwise: Some(Box::new(Effect::when(
                        Cond::And(vec![
                            Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                            Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::AllOf(vec![
                                        CardFilter::BasicPokemon,
                                        CardFilter::CanBeBenched,
                                    ]),
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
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
                    ))),
                })),
            }))
        },
    },
    // 規則 〜なら、：自分または相手の場に「{card_name}」がいる ＋ 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分または相手の場に「{card_name}」がいるなら、\
              このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |p| {
            Ok(effects(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::BothFields,
                    PokemonFilter::SameName(p.card(0)?),
                ),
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
                ]),
            )))
        },
    },
    // 句 自分または相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 3）
    Entry {
        key: "自分または相手の山札を上から3枚見て、好きな順番に入れ替えて、\
              山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(3),
                            store: Var(0),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::All,
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ]),
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(3),
                            store: Var(2),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(2)),
                                filter: CardFilter::Any,
                                selection: Selection::All,
                                store: Var(3),
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ]),
                ],
            }))
        },
    },
    // 句 自分または相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 4）
    Entry {
        key: "自分または相手の山札を上から4枚見て、好きな順番に入れ替えて、\
              山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(4),
                            store: Var(0),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::All,
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ]),
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(4),
                            store: Var(2),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(2)),
                                filter: CardFilter::Any,
                                selection: Selection::All,
                                store: Var(3),
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ]),
                ],
            }))
        },
    },
    // 句 自分または相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 5）
    Entry {
        key: "自分または相手の山札を上から5枚見て、好きな順番に入れ替えて、\
              山札の上にもどす。",
        build: |_| {
            Ok(effects(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(5),
                            store: Var(0),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::All,
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ]),
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(5),
                            store: Var(2),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(2)),
                                filter: CardFilter::Any,
                                selection: Selection::All,
                                store: Var(3),
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ]),
                ],
            }))
        },
    },
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 1） ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 10）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "追加でエネルギーが1個ついているなら、自分の手札が10枚になるように、\
              山札を引く。［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::EnergiesOverCost(1),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(10),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                },
            ))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：追加でエネルギーが{n}個ついている（値 5） ＋ 句 相手の山札を上から{n}枚トラッシュする。（値 15）
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "追加でエネルギーが5個ついているなら、\
              相手の山札を上から15枚トラッシュする。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::EnergiesOverCost(5),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(15),
                    store: Var(0),
                },
            ))
            .and(gx_attack()))
        },
    },
    // 規則 〜なら、：追加で{type}エネルギーが{n}個ついている（値 フェアリー、3） ＋ 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 注記 ［対戦中、自分はGXワザを1回しか使えない。］
    Entry {
        key: "追加でフェアリーエネルギーが3個ついているなら、\
              相手の手札をすべて山札にもどして切る。\
              ［対戦中、自分はGXワザを1回しか使えない。］",
        build: |_| {
            Ok(effects(Effect::when(
                Cond::Compare(Expr::EnergiesOverCostOf(EnergyType::Fairy), Cmp::Ge, n(3)),
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                },
            ))
            .and(gx_attack()))
        },
    },
];
