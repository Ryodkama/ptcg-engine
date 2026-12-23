//! 自動で組み立てたワザの登録：山札、手札、トラッシュの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, Destination, Effect, EnergyType, Expr, Flips,
    PlayerSpec, PokemonFilter, PokemonGroup, Selection, Target, TrainerKind, Var,
};

use super::{n, optional, sub};
use crate::registry::{AttackText, Entry, effects};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手の山札を上から1枚トラッシュする。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本水エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、\
              自分の山札から「基本水エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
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
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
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
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                ),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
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
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを3枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                ),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ])))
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
];
