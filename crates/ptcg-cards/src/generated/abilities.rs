//! 自動で組み立てた特性の登録。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    Ability, AbilityHolder, AbilityLimit, AttackLender, AttackerKind, CardFilter, CardSource,
    CardTag, CardZone, Cmp, Cond, ConditionImmunity, ContinuousEffect, CounterChange,
    CounterCondition, DamageCondition, DamageReceiver, DamageSize, DeckEnd, Declared, DeclaredWhen,
    Destination, Duration, Effect, EnergyFilter, EnergyType, EvolveTiming, Expr, FieldFilter,
    FieldState, Flips, HandCondition, Hp, KnockOutCondition, MovedPokemon, Passive,
    PassiveCondition, PassiveCount, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup,
    PokemonTraits, Position, PrizeChange, PrizeCondition, PrizeSource, Recipients, Selection,
    SpecialCondition, Stage, SwitchReceiver, TagFilter, Target, TrainerKind, Trigger,
    TriggerPokemon, TriggerWhen, UseCost, UseEffect, Var, Whose,
};

use super::{
    ability_named, add, attack_name, attack_named, continuous, min, mul, n, name_part, optional,
    owned_by, sub,
};
use crate::registry::{
    Entry, activated_as_prize, activated_in_discard, activated_in_hand, activated_in_hand_once,
    activated_when, activated_when_drawn, active_in_setup, benched_from_hand, benched_only_by,
    declared, declared_and_triggered, only_by_replacing, passives, triggered, triggered_once,
};

pub(super) const ABILITIES: &[Entry<Ability>] = &[
    // 全体 このカードがトラッシュにあるなら、自分の番に1回使えて、使ったなら、自分の番は終わる。このカードをベンチに出す。その後、自分のトラッシュから基本エネルギーを{n}枚まで選び、このポケモンにつける。（値 4）
    Entry {
        key: "このカードがトラッシュにあるなら、自分の番に1回使えて、使ったなら、\
              自分の番は終わる。このカードをベンチに出す。\
              その後、自分のトラッシュから基本エネルギーを4枚まで選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(activated_in_discard(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::UpTo(n(4)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::Chosen(Var(0)),
                    },
                    Effect::EndTurn,
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、このポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードをベンチに出す。その後、このポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(activated_in_discard(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(3),
                    },
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、相手のベンチポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、1）
    Entry {
        key: "このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードをベンチに出す。\
              その後、相手のベンチポケモン2匹に、それぞれダメカンを1個のせる。",
        build: |_| {
            Ok(activated_in_discard(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: n(1),
                    },
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。その後、自分のトラッシュから{type}エネルギーを{n}枚選び、このカードにつける。（値 悪、1）
    Entry {
        key: "このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードをベンチに出す。\
              その後、自分のトラッシュにある悪エネルギーを1枚、このカードにつける。",
        build: |_| {
            Ok(activated_in_discard(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::Chosen(Var(0)),
                    },
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをトラッシュする。
    // 句 自分の山札を上から{n}枚見て、もとにもどす。（値 1）
    Entry {
        key: "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、\
              このカードをトラッシュする。自分の山札を上から1枚見て、もとにもどす。",
        build: |_| {
            Ok(activated_in_hand(
                UseEffect::new(Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                })
                .cost(UseCost::DiscardThis),
            ))
        },
    },
    // 全体 このカードが手札にあるなら、自分の番に1回使える。このカードを山札の下にもどす。その後、自分の山札を{n}枚引く。この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。（値 1）
    Entry {
        key: "このカードが手札にあるなら、自分の番に1回使える。\
              このカードを山札の下にもどす。その後、自分の山札を1枚引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_in_hand_once(UseEffect::new(
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckBottom,
                    },
                ])
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                }),
            )))
        },
    },
    // 全体 このカードは、「{card_name}」の特性「{card_name}」の効果によってしか場に出せない。
    Entry {
        key: "このカードは、\
              「{card_name}」の特性「{card_name}」の効果によって\
              しか場に出せない。",
        build: |_| Ok(only_by_replacing()),
    },
    // 全体 このカードは、テッカニンの特性「からぬけ」の効果によってしか場に出せない。（このカードは、対戦準備でも場に出せない。）
    Entry {
        key: "このカードは、\
              テッカニンの特性「からぬけ」の効果によってしか場に出せない。\
              （このカードは、対戦準備でも場に出せない。）",
        build: |_| Ok(benched_only_by("からぬけ")),
    },
    // 全体 このポケモンが、バトル場できぜつしたとき、自分はコインを1回投げる。オモテなら、とられるサイドは{n}枚少なくなる。（値 1）
    Entry {
        key: "このポケモンが、バトル場できぜつしたとき、自分はコインを1回投げる。\
              オモテなら、とられるサイドは1枚少なくなる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::heads(Var(0)),
                            Effect::ChangePrizes {
                                target: Target::EventPokemon,
                                change: PrizeChange::Fewer(1),
                            },
                        ),
                    ]),
                ),
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手の{kind}からワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。（値 「ポケモンGX・EX」）
    Entry {
        key: "このポケモンが、\
              バトル場で相手の「ポケモンGX・EX」からワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Matches(
                        Target::AttackUser,
                        PokemonFilter::WithTag(CardTag::GxOrOldEx),
                    ),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: Expr::CountersReceived,
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手の{kind}からワザのダメージを受けたとき、受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。（値 「ポケモンVMAX」）
    Entry {
        key: "このポケモンが、\
              バトル場で相手の「ポケモンVMAX」からワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Matches(Target::AttackUser, PokemonFilter::WithTag(CardTag::VMax)),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: Expr::CountersReceived,
                    },
                ),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 規則 〜なら、：{who}に「ポケモンのどうぐ」がついている（値 このポケモン） ＋ 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 5）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              このポケモンに「ポケモンのどうぐ」がついているなら、\
              ワザを使ったポケモンにダメカンを5個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Tools(Target::This),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(5),
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、このポケモンについている{type}エネルギーの数×{n}個ぶんのダメカンを、ワザを使ったポケモンにのせる。（値 草、3）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              このポケモンについている草エネルギーの数×3個ぶんのダメカンを、\
              ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: mul(Expr::EnergiesOf(Target::This, EnergyType::Grass), n(3)),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンについているエネルギーを{n}個選び、トラッシュする。（値 1）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::discard_energy(Target::AttackUser, Selection::Units(n(1)), Var(0)),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(2),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(3),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 4）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを4個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(4),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 5）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを5個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(5),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンを{condition}にする。（値 こんらん）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをこんらんにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::apply_condition(Target::AttackUser, SpecialCondition::Confused),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンを{condition}にする。（値 どく）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをどくにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::apply_condition(Target::AttackUser, SpecialCondition::Poisoned),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンを{condition}にする。（値 ねむり）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをねむりにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::apply_condition(Target::AttackUser, SpecialCondition::Asleep),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンを{condition}にする。（値 やけど）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをやけどにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::apply_condition(Target::AttackUser, SpecialCondition::Burned),
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、相手の山札の下にもどす。
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、\
              相手の山札の下にもどす。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(0),
                        to: Destination::DeckBottom,
                    },
                ]),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 2、自分のベンチポケモン全員）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分のベンチポケモン全員に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::Bench(PlayerSpec::You),
                    count: n(2),
                },
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の場の「{card_name}」と「{card_name}（『ポケモンex』をふくむ）」の数×{n}個ぶんのダメカンを、ワザを使ったポケモンにのせる。（値 3）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の場の「{card_name}」と「{card_name}（『ポケモ\
              ンex』をふくむ）」の数×3個ぶんのダメカンを、\
              ワザを使ったポケモンにのせる。",
        build: |p| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: mul(
                        add(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::SameName(p.card(0)?),
                            },
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::AllOf(PokemonTraits {
                                    name: Some(p.card(1)?),
                                    or_name: Some(p.ex_card(1)?),
                                    ..PokemonTraits::default()
                                }),
                            },
                        ),
                        n(3),
                    ),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、、名前に「ドガース」とつくポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の山札から、名前に「ドガース」とつくポケモンを2枚まで選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::search_deck(
                    CardFilter::AllOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::NameContains(name_part("ドガース")?),
                    ]),
                    Selection::UpTo(n(2)),
                    Destination::Bench,
                    Var(0),
                ),
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分はコインを{n}回投げ、オモテの数×{n}個のダメカンを、ワザを使ったポケモンにのせる。（値 3、3）
    Entry {
        key: "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分はコインを3回投げ、オモテの数×3個のダメカンを、\
              ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(3)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::PlaceDamageCounters {
                            target: Target::AttackUser,
                            count: mul(Expr::Heads(Var(0)), n(3)),
                        },
                    ),
                ]),
            }))
        },
    },
    // 全体 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、このポケモンについている「基本{type}エネルギー」を{n}枚まで選び、ベンチポケモン1匹につけ替える。（値 雷、2）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              このポケモンについている「基本雷エネルギー」を2枚まで選び、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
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
                ),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 このポケモンについている{energy}を{n}枚まで選び、ベンチポケモン{n}匹につけ替える。（値 2、1、水エネルギー）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              このポケモンについている水エネルギーを2枚まで選び、\
              ベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::when(
                    Cond::Or(vec![
                        Cond::And(vec![
                            Cond::IsActive(Target::This),
                            Cond::has_pokemon(
                                PokemonGroup::Bench(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
                        ]),
                        Cond::Compare(
                            Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                            Cmp::Ge,
                            n(2),
                        ),
                    ]),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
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
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 4）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ダメカン4個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::distribute_damage_counters(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    n(4),
                    Var(0),
                ),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 10）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを10個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(10),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 6）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを6個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(6),
                },
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 ワザを使ったポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンをどくとこんらんにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::seq([
                    Effect::apply_condition(Target::AttackUser, SpecialCondition::Poisoned),
                    Effect::apply_condition(Target::AttackUser, SpecialCondition::Confused),
                ]),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のポケモン1匹）
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手のポケモン1匹に、ダメカン3個をのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::seq([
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
                ]),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを3枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ),
            }))
        },
    },
    // 規則 このポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分はコインを{n}回投げる。（値 1）
    // 規則 （同じコインの）オモテなら、 ＋ 句 ワザを使ったポケモンをきぜつさせる。
    Entry {
        key: "このポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分はコインを1回投げる。\
              オモテなら、ワザを使ったポケモンをきぜつさせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::KnockOut {
                            target: Target::AttackUser,
                        },
                    ),
                ]),
            }))
        },
    },
    // 全体 このポケモンが、ワザのダメージを受けてきぜつするとき、自分はコインを1回投げる。オモテなら、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "このポケモンが、ワザのダメージを受けてきぜつするとき、\
              コインを1回投げる。\
              オモテなら、このポケモンはきぜつせず、\
              残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SurviveAttackOnHeads,
            )]))
        },
    },
    // 全体 このポケモンが、ワザのダメージを受けてきぜつするとき、自分はコインを1回投げる。オモテなら、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "このポケモンが、ワザのダメージを受けてきぜつするとき、\
              自分はコインを1回投げる。\
              オモテなら、このポケモンはきぜつせず、\
              残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SurviveAttackOnHeads,
            )]))
        },
    },
    // 句 このポケモンが、相手の{kind}からワザのダメージを受けてきぜつしても、相手はサイドをとれない。（値 「ポケモンV」）
    Entry {
        key: "このポケモンが、\
              相手の「ポケモンV」からワザのダメージを受けてきぜつしても、\
              相手はサイドをとれない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoPrizesTaken(
                    KnockOutCondition::AttackDamageFromOpponentsWithTag(CardTag::V),
                ),
            )]))
        },
    },
    // 句 このポケモンが、相手の{kind}からワザのダメージを受けてきぜつしても、相手はサイドをとれない。（値 「ポケモンex」）
    Entry {
        key: "このポケモンが、\
              相手の「ポケモンex」からワザのダメージを受けてきぜつしても、\
              相手はサイドをとれない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoPrizesTaken(
                    KnockOutCondition::AttackDamageFromOpponentsWithTag(CardTag::Ex),
                ),
            )]))
        },
    },
    // 全体 このポケモンが、相手のポケモンからワザのダメージを受けたとき、このポケモンについている{type}エネルギーの数×{n}個ぶんのダメカンを、ワザを使ったポケモンにのせる。（値 鋼、2）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けたとき、\
              このポケモンについている鋼エネルギーの数×2個ぶんのダメカンを、\
              ワザを使ったポケモンにのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: mul(Expr::EnergiesOf(Target::This, EnergyType::Metal), n(2)),
                },
            }))
        },
    },
    // 全体 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせず、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              トラッシュせず、手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::KnockedOutToHand(KnockOutCondition::AttackDamage(
                    DamageCondition::OpponentsPokemon,
                )),
            )]))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 相手の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                    store: Var(0),
                },
            }))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 相手の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(0),
                },
            }))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 2）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手の手札からオモテを見ないで2枚選び、トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            }))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 2）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手の手札からオモテを見ないで、2枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            }))
        },
    },
    // 句 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の場に「{card_name}」がいるなら、とられるサイドは{n}枚少なくなる。（値 1）
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の場に「{card_name}」がいるなら、\
              とられるサイドは1枚少なくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            }))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            }))
        },
    },
    // 規則 このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分はコインを{n}回投げる。（値 1）
    // 規則 （同じコインの）オモテなら、 ＋ 句 ワザを使ったポケモンをきぜつさせる。
    Entry {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分はコインを1回投げる。\
              オモテなら、ワザを使ったポケモンをきぜつさせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::KnockOut {
                            target: Target::AttackUser,
                        },
                    ),
                ]),
            }))
        },
    },
    // 句 このポケモンが、相手の{type}または{type}ポケモンから受けるワザのダメージは、「-{n}」される。（値 炎、水、30）
    Entry {
        key: "このポケモンが、相手の炎または水ポケモンから受けるワザのダメージは、\
              「-30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -30,
                    from: AttackerKind::OfAnyType([
                        Some(EnergyType::Fire),
                        Some(EnergyType::Water),
                        None,
                        None,
                    ]),
                },
            )]))
        },
    },
    // 全体 このポケモンが、相手の{type}または{type}ポケモンから受けるワザのダメージは「-{n}」される。（値 炎、水、30）
    Entry {
        key: "このポケモンが、\
              相手の炎または水ポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -30,
                    from: AttackerKind::OfAnyType([
                        Some(EnergyType::Fire),
                        Some(EnergyType::Water),
                        None,
                        None,
                    ]),
                },
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、「ポケモンのどうぐ」がついている相手のバトルポケモンが使うワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "このポケモンがいるかぎり、\
              「ポケモンのどうぐ」がついている相手のバトルポケモンが使うワザのダメージ\
              は「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active).with_tool()),
                ContinuousEffect::DamageDealt {
                    amount: -20,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 おたがいのプレイヤーは、手札から「ACE SPEC」のカードを出して使えない。
    Entry {
        key: "このポケモンがいるかぎり、おたがいのプレイヤーは、\
              手札から「ACESPEC」のカードを出して使えない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、おたがいのプレイヤーは、手札からエネルギーを「ポケモンV」につけるたび、そのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンがいるかぎり、おたがいのプレイヤーは、\
              手札からエネルギーを「ポケモンV」につけるたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::WithTag(
                    Whose::Both,
                    CardTag::V,
                )),
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 おたがいのプレイヤーは、手札からポケモンを出して、進化させられない。
    Entry {
        key: "このポケモンがいるかぎり、おたがいのプレイヤーは、\
              手札からポケモンを出して、進化させられない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::CannotEvolveFromHand,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、おたがいのポケモン全員にのっているダメカンは、別のポケモンにのせ替えられない。
    Entry {
        key: "このポケモンがいるかぎり、おたがいのポケモン全員にのっているダメカンは、\
              別のポケモンにのせ替えられない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::CountersCannotMove,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のHPは、回復しない。（値 おたがいのポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、おたがいのポケモン全員のHPは、回復しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NoHeal,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 おたがいのポケモン全員の弱点は、すべて「×{n}」としてダメージ計算をする。（値 4）
    Entry {
        key: "このポケモンがいるかぎり、おたがいのポケモン全員の弱点は、\
              すべて「×4」としてダメージ計算をする。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::WeaknessTimes(4),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、そのポケモン自身をきぜつさせる効果の特性が、すべてなくなる。（値 おたがいのポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、おたがいのポケモン全員は、\
              そのポケモン自身をきぜつさせる効果の特性が、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateSelfKnockOutAbilities,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の特性は、すべてなくなる。（値 おたがいの場のたねポケモンの「ポケモンV」）
    Entry {
        key: "このポケモンがいるかぎり、\
              おたがいの場のたねポケモンの「ポケモンV」の特性は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .of_stage(Stage::Basic)
                        .tagged(TagFilter::With(CardTag::V)),
                ),
                ContinuousEffect::NegateAbilities,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 おたがいの場のダメカンがのっている「ポケモンGX」の特性は、すべてなくなる。
    Entry {
        key: "このポケモンがいるかぎり、\
              おたがいの場のダメカンがのっている「ポケモンGX」の特性は、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(CardTag::Gx))
                        .in_state(FieldState::CountersAtLeast(1)),
                ),
                ContinuousEffect::NegateAbilities,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このポケモンがいるかぎり、\
              おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、\
              無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateSpecialEnergy(1),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の弱点は、すべてなくなる。（値 おたがいの場の無色ポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、おたがいの場の無色ポケモン全員の弱点は、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Colorless),
                ),
                ContinuousEffect::NoWeakness,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、このカードの持ち主とその手札は、相手が手札からサポートを出して使ったとき、その効果を受けない。
    Entry {
        key: "このポケモンがいるかぎり、このカードの持ち主とその手札は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Own),
                ContinuousEffect::NoSupporterEffectsOnPlayer,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の弱点は、すべてなくなる。（値 エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              エネルギーがついている自分のポケモン全員の弱点は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(EnergyFilter::Attached),
                ),
                ContinuousEffect::NoWeakness,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のポケモンが使うワザの効果を受けない。（値 エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、エネルギーがついている自分のポケモン全員は、\
              相手のポケモンが使うワザの効果を受けない。[ダメージは受ける。]",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(EnergyFilter::Attached),
                ),
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のポケモンが使うワザの効果を受けない。（値 エネルギーがついている自分のポケモン全員）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    Entry {
        key: "このポケモンがいるかぎり、エネルギーがついている自分のポケモン全員は、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(EnergyFilter::Attached),
                ),
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 フェアリーエネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              フェアリーエネルギーがついている自分のポケモン全員は、特殊状態にならず、\
              受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Fairy,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Fairy,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、ポケモンチェックのたび、
    // 句 おたがいの特性を持つポケモン（「{card_name}」をのぞく）全員に、それぞれダメカンを{n}個のせる。（値 1）
    Entry {
        key: "このポケモンがいるかぎり、ポケモンチェックのたび、\
              おたがいの特性を持つポケモン（「{card_name}」をのぞく）全員に\
              、それぞれダメカンを1個のせる。",
        build: |p| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::BothFields,
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            except_name: Some(p.card(0)?),
                            with_ability: true,
                            ..PokemonTraits::default()
                        }),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(1),
                    },
                ]),
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、ポケモンチェックのたび、相手のこんらんのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンがいるかぎり、ポケモンチェックのたび、\
              相手のこんらんのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(
                    Cond::InCondition(
                        Target::Active(PlayerSpec::Opponent),
                        Some(SpecialCondition::Confused),
                    ),
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: n(2),
                    },
                ),
            }))
        },
    },
    // 規則 このポケモンがいるかぎり、ポケモンチェックのたび、
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 10、自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、ポケモンチェックのたび、\
              自分のポケモン全員のHPを、それぞれ「10」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(10),
                },
            }))
        },
    },
    // 規則 このポケモンがいるかぎり、ポケモンチェックのたび、
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 20、自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、ポケモンチェックのたび、\
              自分のポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(20),
                },
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、名前に「ロトム」とつく自分のポケモン全員は、それぞれ「ポケモンのどうぐ」を{n}枚までつけられる。（この特性がなくなったとき、多くついている「ポケモンのどうぐ」をトラッシュする。）（値 2）
    Entry {
        key: "このポケモンがいるかぎり、名前に「ロトム」とつく自分のポケモン全員は、\
              それぞれ「ポケモンのどうぐ」を2枚までつけられる。\
              （この特性がなくなったとき、\
              多くついている「ポケモンのどうぐ」をトラッシュする。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).name_contains(name_part("ロトム")?),
                ),
                ContinuousEffect::ToolCapacity(2),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 悪エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              悪エネルギーがついている自分のポケモン全員のにげるために必要なエネルギー\
              は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Darkness,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、残りHPが「{n}」以下の相手のポケモンは、ワザが使えない。（値 40）
    Entry {
        key: "このポケモンがいるかぎり、残りHPが「40」以下の相手のポケモンは、\
              ワザが使えない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .in_state(FieldState::RemainingHpAtMost(Hp(40))),
                ),
                ContinuousEffect::Cannot(PokemonAction::Attack),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 50、水エネルギーがついている自分のポケモン全員）
    // 規則 注記 この特性の効果は重ならない。
    Entry {
        key: "このポケモンがいるかぎり、水エネルギーがついている自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-50」される。\
              この特性の効果は重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Water,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::DamageTaken {
                        amount: -50,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、{n}個ぶん少なくなる。（値 2、炎エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              炎エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、\
              2個ぶん少なくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Fire,
                        count: 1,
                    },
                )),
                ContinuousEffect::RetreatCost(-2),
            )]))
        },
    },
    // 句 このポケモンがいるかぎり、相手がとるサイドは、手札には加えず、ロストゾーンに置く。
    Entry {
        key: "このポケモンがいるかぎり、相手がとるサイドは、手札には加えず、\
              ロストゾーンに置く。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::PrizesToLostZone,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手がベンチに出せるポケモンの数は、{n}匹になる。相手のベンチに{n}匹以上いる場合は、相手はベンチが{n}匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］（値 4、5、4）
    Entry {
        key: "このポケモンがいるかぎり、相手がベンチに出せるポケモンの数は、\
              4匹になる。\
              相手のベンチに5匹以上いる場合は、\
              相手はベンチが4匹になるまでポケモンをトラッシュする。\
              ［ベンチの数を変更する効果は、少ない数が優先される。］",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::BenchCapacity(4),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手が手札からポケモンを出して進化させるたび、そのポケモンにダメカンを{n}個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。（値 4）
    Entry {
        key: "このポケモンがいるかぎり、相手が手札からポケモンを出して進化させるたび、\
              そのポケモンにダメカンを4個のせる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(triggered_once(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Opponent)),
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(4),
                },
            }))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。（値 1、相手の「いちげき」のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、相手の「いちげき」のポケモンは、\
              ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .tagged(TagFilter::With(CardTag::SingleStrike)),
                ),
                ContinuousEffect::AttackCost(1),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。（値 1、相手の「ポケモンVSTAR」）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、相手の「ポケモンVSTAR」は、\
              ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::VStar)),
                    ),
                    ContinuousEffect::AttackCost(1),
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、{n}個ぶん多くなる。（値 1、相手のどくのポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手のどくのポケモンのにげるためのエネルギーは、1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
                ),
                ContinuousEffect::RetreatCost(1),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手の{condition}のポケモンは、進化・退化しても{condition}が回復しない。（値 どく、どく）
    Entry {
        key: "このポケモンがいるかぎり、相手のどくのポケモンは、\
              進化・退化してもどくが回復しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
                ),
                ContinuousEffect::KeepsCondition(SpecialCondition::Poisoned),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のやけどのポケモンは、やけどでのせるダメカンの数が{n}個多くなる。（値 3）
    Entry {
        key: "このポケモンがいるかぎり、相手のやけどのポケモンは、\
              やけどでのせるダメカンの数が3個多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Burned,
                    change: CounterChange::More(3),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のやけどのポケモンは、ポケモンチェックのときにのせるやけどのダメカンの数が{n}個になる。（値 4）
    Entry {
        key: "このポケモンがいるかぎり、相手のやけどのポケモンは、\
              ポケモンチェックのときにのせるやけどのダメカンの数が4個になる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Burned,
                    change: CounterChange::Become(4),
                },
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手の{condition}のポケモンは、ポケモンチェックのときに投げるコインがオモテでも、{condition}は回復しない。（値 やけど、やけど）
    Entry {
        key: "このポケモンがいるかぎり、相手のやけどのポケモンは、\
              ポケモンチェックのときに投げるコインがオモテでも、やけどは回復しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                ContinuousEffect::KeepsConditionOnHeads(SpecialCondition::Burned),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手のトラッシュにあるカードは、相手の特性またはトレーナーズの効果で、手札に加えられない。
    Entry {
        key: "このポケモンがいるかぎり、相手のトラッシュにあるカードは、\
              相手の特性またはトレーナーズの効果で、手札に加えられない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::CannotTakeFromDiscard,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手のトラッシュにあるトレーナーズは、相手のグッズまたはサポートの効果で、山札にもどせない。
    Entry {
        key: "このポケモンがいるかぎり、相手のトラッシュにあるトレーナーズは、\
              相手のグッズまたはサポートの効果で、山札にもどせない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::KeepsTrainersInDiscard,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手のバトルポケモンがきぜつするたび、自分はコインを1回投げる。オモテなら、サイドを1枚多くとる。この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンがきぜつするたび、\
              自分はコインを1回投げる。オモテなら、サイドを1枚多くとる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(triggered_once(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Opponent),
                    when: KnockOutCondition::Any,
                },
                effect: Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::ChangePrizes {
                            target: Target::EventPokemon,
                            change: PrizeChange::More(1),
                        },
                    ),
                ]),
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、相手のバトルポケモンがにげるとき、相手はコインを1回投げる。ウラなら、にげるためのエネルギーはトラッシュせず、入れ替えをしない。この特性の効果は重ならない。
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンがにげるとき、\
              相手はコインを1回投げる。\
              ウラなら、にげるためのエネルギーはトラッシュせず、入れ替えをしない。\
              この特性の効果は重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::RetreatNeedsHeads,
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のHPは、回復しない。（値 相手のバトルポケモン）
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンのHPは、回復しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::NoHeal,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、{n}個ぶん多くなる。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手のバトルポケモンのにげるためのエネルギーは、1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::RetreatCost(1),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のバトルポケモンの弱点は「×{n}」としてダメージ計算をする。（値 4）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手のバトルポケモンの弱点は「×4」としてダメージ計算をする。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::WeaknessTimes(4),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のバトルポケモンは、どくでのせるダメカンの数が{n}個多くなる。（値 1）
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンは、\
              どくでのせるダメカンの数が1個多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Poisoned,
                    change: CounterChange::More(1),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のバトルポケモンは、どくでのせるダメカンの数が{n}個多くなる。（値 2）
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンは、\
              どくでのせるダメカンの数が2個多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Poisoned,
                    change: CounterChange::More(2),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、にげるためのエネルギーが{n}個ぶん多くなる。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンは、\
              にげるためのエネルギーが1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::RetreatCost(1),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のバトルポケモンは、やけどでのせるダメカンの数が{n}個になる。（値 4）
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンは、\
              やけどでのせるダメカンの数が4個になる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Burned,
                    change: CounterChange::Become(4),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のバトルポケモンは、やけどでのせるダメカンの数が{n}個になる。（値 6）
    Entry {
        key: "このポケモンがいるかぎり、相手のバトルポケモンは、\
              やけどでのせるダメカンの数が6個になる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Burned,
                    change: CounterChange::Become(6),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手のバトル場のたねポケモンのにげるためのエネルギーは、{n}個ぶん多くなる。（値 1）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手のバトル場のたねポケモンのにげるためのエネルギーは、\
              1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Active).of_stage(Stage::Basic),
                ),
                ContinuousEffect::RetreatCost(1),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手のバトル場の進化ポケモンのにげるためのエネルギーは、{n}個ぶん多くなる。（値 1）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手のバトル場の進化ポケモンのにげるためのエネルギーは、\
              1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Active).of_stage(Stage::Stage1),
                    ),
                    ContinuousEffect::RetreatCost(1),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Active).of_stage(Stage::Stage2),
                    ),
                    ContinuousEffect::RetreatCost(1),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Active).of_stage(Stage::VMax),
                    ),
                    ContinuousEffect::RetreatCost(1),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Active).of_stage(Stage::VStar),
                    ),
                    ContinuousEffect::RetreatCost(1),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のHPは、回復しない。（値 相手のベンチポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、相手のベンチポケモン全員のHPは、回復しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Bench)),
                ContinuousEffect::NoHeal,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。（値 1、相手のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手のポケモン全員のにげるために必要なエネルギーは、\
              それぞれ1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                ContinuousEffect::RetreatCost(1),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手の場にある「ポケモンのどうぐ」の効果は、すべてなくなる。
    Entry {
        key: "このポケモンがいるかぎり、相手の場にある「ポケモンのどうぐ」の効果は、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                ContinuousEffect::NegateTools,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の特性は、すべてなくなる。（値 相手の場の「れんげき」のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、相手の場の「れんげき」のポケモンの特性は、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .tagged(TagFilter::With(CardTag::RapidStrike)),
                ),
                ContinuousEffect::NegateAbilities,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手の場の{type}ポケモン全員の弱点は、すべて{type}タイプになる。（値 ドラゴン、超）
    // 規則 注記 弱点は「×2」で計算する。
    Entry {
        key: "このポケモンがいるかぎり、相手の場のドラゴンポケモン全員の弱点は、\
              すべて超タイプになる。［弱点は「×2」で計算する。］",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any).of_type(EnergyType::Dragon),
                ),
                ContinuousEffect::WeaknessType(EnergyType::Psychic),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手の場のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。
    Entry {
        key: "このポケモンがいるかぎり、相手の場のポケモンと、\
              そのポケモンについているすべてのカードは、手札にもどせない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                ContinuousEffect::CannotReturnToHand,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 相手の特殊状態のポケモンは、にげられない。
    Entry {
        key: "このポケモンがいるかぎり、相手の特殊状態のポケモンは、にげられない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
                    ),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .in_state(FieldState::InCondition(SpecialCondition::Burned)),
                    ),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .in_state(FieldState::InCondition(SpecialCondition::Asleep)),
                    ),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .in_state(FieldState::InCondition(SpecialCondition::Paralyzed)),
                    ),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .in_state(FieldState::InCondition(SpecialCondition::Confused)),
                    ),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
            ]))
        },
    },
    // 全体 このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、そのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンがいるかぎり、相手の番に、\
              相手のバトルポケモンがベンチにもどるたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentsActiveBenched(Position::Any),
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンを{condition}にする。（値 やけど）
    Entry {
        key: "このポケモンがいるかぎり、相手の番に、\
              相手のバトルポケモンがベンチにもどるたび、\
              新しく出てきたポケモンをやけどにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentsActiveBenched(Position::Any),
                effect: Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンがいるかぎり、\
              相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Opponent)),
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、自分のTAGTEAMのポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のTAGTEAMのポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::TagTeam)),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の「{card_name}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10）
    Entry {
        key: "このポケモンがいるかぎり、自分の「{card_name}」が使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?)),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の「{card_name}」全員のにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の「{card_name}」全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?)),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の「{card_name}」全員は、最大HPが「{n}」大きくなり、使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、20）
    Entry {
        key: "このポケモンがいるかぎり、自分の「{card_name}」全員は、\
              最大HPが「20」大きくなり、使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                    ContinuousEffect::MaxHp(20),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(20),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の「いちげき」のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分の「いちげき」のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::SingleStrike)),
                ),
                ContinuousEffect::DamageToOpponentsActive(30),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザのダメージは、相手のバトルポケモンの抵抗力を計算しない。（値 自分の「いちげき」のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の「いちげき」のポケモンが使うワザのダメージは、\
              相手のバトルポケモンの抵抗力を計算しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::SingleStrike)),
                ),
                ContinuousEffect::IgnoresResistance,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の「れんげき」のポケモンが使うワザの、相手のベンチの「ポケモンV・GX」へのダメージは「+{n}」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。（値 30）
    Entry {
        key: "このポケモンがいるかぎり、自分の「れんげき」のポケモンが使うワザの、\
              相手のベンチの「ポケモンV・GX」へのダメージは「+30」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::RapidStrike)),
                    ),
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Bench,
                        receiver: DamageReceiver::WithTag(CardTag::VOrGx),
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 10、自分の「ウルトラビースト」全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の「ウルトラビースト」全員が、\
              相手のポケモンから受けるワザのダメージは「-10」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::UltraBeast)),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -10,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の「シロナのポケモン」）
    Entry {
        key: "このポケモンがいるかぎり、自分の「シロナのポケモン」が使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("シロナ")?)),
                ),
                ContinuousEffect::DamageToOpponentsActive(30),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、自分の「フュージョン」のポケモン全員）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分の「フュージョン」のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-20」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::FusionStrike)),
                    ),
                    ContinuousEffect::DamageTaken {
                        amount: -20,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。（値 2、自分の「プラズマ団」のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の「プラズマ団」のポケモン全員のにげるために必要なエネルギーは、\
              それぞれ2個ぶん少なくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::TeamPlasma)),
                ),
                ContinuousEffect::RetreatCost(-2),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の最大HPは、それぞれ「＋{n}」される。（値 20、自分の「プラズマ団」のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の「プラズマ団」のポケモン全員の最大HPは、\
              それぞれ「20」大きくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::TeamPlasma)),
                ),
                ContinuousEffect::MaxHp(20),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の「ホップのポケモン」）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分の「ホップのポケモン」が使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(owned_by("ホップ")?)),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の{kind}（「{card_name}」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、「未来」のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の「未来」のポケモン（「{card_name}」をのぞく）が使うワザ\
              の、相手のバトルポケモンへのダメージは「+20」される。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Future))
                        .except_named(p.card(0)?),
                ),
                ContinuousEffect::DamageToOpponentsActive(20),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分のたねポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分のたねポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::DamageToOpponentsActive(30),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のたねポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 悪、30）
    Entry {
        key: "このポケモンがいるかぎり、自分のたねポケモンが使うワザの、\
              相手のバトル場の悪ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::DamageToOpponents {
                    amount: 30,
                    to: Position::Active,
                    receiver: DamageReceiver::OfType(EnergyType::Darkness),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、自分のたねポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のたねポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 自分のたねポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分のたねポケモン全員のにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、にげるためのエネルギーが、すべてなくなる。（値 自分のたねポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のたねポケモン全員は、\
              にげるためのエネルギーが、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、自分のドラゴンポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分のドラゴンポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Dragon),
                ),
                ContinuousEffect::DamageToOpponentsActive(20),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のポケモンが使うワザの効果を受けない。（値 自分のドラゴンポケモン全員）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    Entry {
        key: "このポケモンがいるかぎり、自分のドラゴンポケモン全員は、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Dragon),
                ),
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のバトル場の「{card_name}」が、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "このポケモンがいるかぎり、自分のバトル場の「{card_name}」が、\
              相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを3個のせる。",
        build: |p| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OwnNamedDamagedInActiveByOpponent([p.card(0)?, p.card(0)?]),
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(3),
                },
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のバトル場の「{card_name}（『ポケモンex』をふくむ）」が、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分のバトル場の「{card_name}（『ポケモンex』をふくむ）」が\
              、相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを3個のせる。",
        build: |p| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OwnNamedDamagedInActiveByOpponent([p.card(0)?, p.ex_card(0)?]),
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(3),
                },
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のバトル場の{type}ポケモンが、相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 悪、1）
    Entry {
        key: "このポケモンがいるかぎり、自分のバトル場の悪ポケモンが、\
              相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを1個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OwnDamagedInActiveByOpponent(EnergyType::Darkness),
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(1),
                },
            }))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のベンチポケモンについている基本エネルギーは、相手のグッズまたはサポートによる、トラッシュする効果を受けない。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分のベンチポケモンについている基本エネルギーは、\
              相手のグッズまたはサポートによる、トラッシュする効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                ContinuousEffect::KeepsEnergies {
                    basic_only: true,
                    returning: false,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分のベンチポケモン全員は、ワザのダメージを受けない。
    Entry {
        key: "このポケモンがいるかぎり、自分のベンチポケモン全員は、\
              ワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                ContinuousEffect::NoAttackDamage(DamageCondition::Always),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のベンチポケモン全員は、相手のたねポケモンが使うワザの効果で、ダメカンがのらない。
    Entry {
        key: "このポケモンがいるかぎり、自分のベンチポケモン全員は、\
              相手のたねポケモンが使うワザの効果で、ダメカンがのらない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                ContinuousEffect::NoCountersFromOpponentsAttacks(AttackerKind::Basic),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のポケモンからワザのダメージや効果を受けない。（値 自分のベンチポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のベンチポケモン全員は、\
              相手のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                    ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のワザのダメージを受けず、相手のワザや特性の効果によるダメカンものらない。（値 自分のベンチポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のベンチポケモン全員は、\
              相手のワザのダメージを受けず、\
              相手のワザや特性の効果によるダメカンものらない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                    ContinuousEffect::NoCountersFromOpponents,
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のワザのダメージを受けない。（値 自分のベンチポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のベンチポケモン全員は、\
              相手のワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のワザのダメージを受けない。（値 自分のベンチポケモン（「ルールを持つポケモン」をのぞく）全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分のベンチポケモン（「ルールを持つポケモン」をのぞく）全員は、\
              相手のワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Bench)
                        .tagged(TagFilter::Without(CardTag::RuleBox)),
                ),
                ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、自分のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::DamageToOpponentsActive(20),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分のポケモン）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分のポケモンが使うワザの、相手のバトル場の進化ポケモンへのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモンが使うワザの、\
              相手のバトル場の進化ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::DamageToOpponentsActiveEvolved(30),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のポケモンについているエネルギーは、相手のグッズまたはサポートによる、トラッシュする効果と手札や山札にもどす効果を受けない。
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモンについているエネルギーは、\
              相手のグッズまたはサポートによる、\
              トラッシュする効果と手札や山札にもどす効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::KeepsEnergies {
                    basic_only: false,
                    returning: true,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、ワザ「{card_name}」を使うためのエネルギーが、無色エネルギー{n}個ぶん少なくなる。（値 1、自分のポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモンは、\
              ワザ「{card_name}」を使うためのエネルギーが、\
              無色エネルギー1個ぶん少なくなる。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::AttackCostNamed {
                    attack: attack_name(p.card_name(0)?)?,
                    amount: -1,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 30、自分のポケモン全員、「ポケモンVSTAR」）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員が、\
              相手の「ポケモンVSTAR」から受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -30,
                    from: AttackerKind::WithTag(CardTag::VStar),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 20、自分のポケモン全員、「ポケモンV」）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員が、\
              相手の「ポケモンV」から受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -20,
                    from: AttackerKind::WithTag(CardTag::V),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 30、自分のポケモン全員、「ポケモンV」）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員が、\
              相手の「ポケモンV」から受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -30,
                    from: AttackerKind::WithTag(CardTag::V),
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 30、自分のポケモン全員、ドラゴンポケモン）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員が、\
              相手のドラゴンポケモンから受けるワザのダメージは「-30」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::DamageTakenFromOpponents {
                        amount: -30,
                        from: AttackerKind::OfType(EnergyType::Dragon),
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 10、自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-10」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::DamageTaken {
                    amount: -10,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、自分のポケモン全員）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-30」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .once(),
            ]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分のポケモン全員についている「基本{type}エネルギー」は、それぞれ{type}エネルギー2個ぶんとしてはたらく。この特性の効果は重ならない。（値 草、草）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分のポケモン全員についている「基本草エネルギー」は、\
              それぞれ草エネルギー2個ぶんとしてはたらく。この特性の効果は重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::BasicEnergyUnits {
                        energy_type: EnergyType::Grass,
                        units: 2,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の弱点は、すべてなくなる。（値 自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員の弱点は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::NoWeakness,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分のポケモン全員は、特殊状態にならず、\
              受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 自分のポケモン（「ポケモンGX・EX」をのぞく）全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分のポケモン全員（「ポケモンGX・EX」をのぞく）のにげるためのエネル\
              ギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::GxOrOldEx)),
                ),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の場にいるワザ「{card_name}」を持つポケモンがワザを使うためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場にいるワザ「{card_name}」を持つポケモンが使うワザに必\
              要なエネルギーは、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .with_skill(attack_named(p.card_name(0)?)?),
                ),
                ContinuousEffect::NoAttackCost,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の場にいるワザ「みんなでころがる」を持つポケモン全員は、相手の「ポケモンVMAX」からワザのダメージを受けない。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場にいるワザ「みんなでころがる」を持つポケモン全員は、\
              相手の「ポケモンVMAX」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .with_skill(attack_named("みんなでころがる")?),
                ),
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(CardTag::VMax)),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、自分の場の、名前に「タイレーツ」とつくポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の場の、\
              名前に「タイレーツ」とつくポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .name_contains(name_part("タイレーツ")?),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の場の、名前に「マタドガス」とつくポケモンについている基本{type}エネルギーは、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。この効果は、この特性を持つポケモンが何匹いても、重ならない。（値 悪、悪、2）
    Entry {
        key: "このポケモンがいるかぎり、自分の場の、\
              名前に「マタドガス」とつくポケモンについている基本悪エネルギーは、\
              それぞれ悪エネルギー2個ぶんとしてはたらく。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("マタドガス")?),
                    ),
                    ContinuousEffect::BasicEnergyUnits {
                        energy_type: EnergyType::Darkness,
                        units: 2,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の場の{kind}（「{card_name}」をのぞく）全員の最大HPは、それぞれ「＋{n}」される。（値 50、「いちげき」のポケモン）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場の「いちげき」のポケモン（「{card_name}」をのぞく）全\
              員の最大HPは、それぞれ「50」大きくなる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::SingleStrike))
                            .except_named(p.card(0)?),
                    ),
                    ContinuousEffect::MaxHp(50),
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手のポケモンが使うワザの効果を受けない。（値 自分の場のたねポケモンの「ロケット団のポケモン」全員）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場のたねポケモンの「ロケット団のポケモン」全員は、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_stage(Stage::Basic)
                        .tagged(TagFilter::With(owned_by("ロケット団")?)),
                ),
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の場のポケモンについているすべての基本{type}エネルギーは、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。（値 草、草、2）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場のポケモンについているすべての基本草エネルギーは、\
              それぞれ草エネルギー2個ぶんとしてはたらく。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::BasicEnergyUnits {
                        energy_type: EnergyType::Grass,
                        units: 2,
                    },
                )
                .once(),
            ]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の場のポケモンについている基本{type}エネルギーは、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。この効果は、この特性を持つポケモンが何匹いても、重ならない。（値 炎、炎、2）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場のポケモンについている基本炎エネルギーは、\
              それぞれ炎エネルギー2個ぶんとしてはたらく。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::BasicEnergyUnits {
                        energy_type: EnergyType::Fire,
                        units: 2,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の最大HPは、それぞれ「＋{n}」される。（値 40、自分の場のポケモン全員）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分の場のポケモン全員の最大HPは、\
              それぞれ「＋40」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::MaxHp(40),
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の場の{kind}（「{card_name}」をのぞく）全員の最大HPは、それぞれ「＋{n}」される。（値 40、草ポケモン）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の場の草ポケモン（「{card_name}」をのぞく）全員の最大HP\
              は、それぞれ「40」大きくなる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Grass)
                            .except_named(p.card(0)?),
                    ),
                    ContinuousEffect::MaxHp(40),
                )
                .once(),
            ]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の{type}ポケモンが、相手の「ポケモンex」からワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。この特性の効果は重ならない。（値 悪、1）
    Entry {
        key: "このポケモンがいるかぎり、自分の悪ポケモンが、\
              相手の「ポケモンex」からワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚少なくなる。この特性の効果は重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Darkness),
                    ),
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::AttackDamageFromOpponentsWithTag(CardTag::Ex),
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の{kind}（「{card_name}」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10、水タイプのたねポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の水タイプのたねポケモン（「{card_name}」をのぞく）が使う\
              ワザの、相手のバトルポケモンへのダメージは「+10」される。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_type(EnergyType::Water)
                        .of_stage(Stage::Basic)
                        .except_named(p.card(0)?),
                ),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のベンチポケモンへのダメージは「+{n}」される。（値 30、自分の水ポケモン）
    // 規則 注記 この特性の効果は重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分の水ポケモンが使うワザの、\
              相手のベンチポケモンへのダメージは「+30」される。\
              この特性の効果は重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Water),
                    ),
                    ContinuousEffect::DamageToOpponentsBench(30),
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、{condition}にならず、受けている{condition}は、すべて回復する。（値 こんらん、こんらん、自分の水ポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の水ポケモン全員はこんらんにならず、\
              受けているこんらんは、すべて回復する。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Water),
                    ),
                    ContinuousEffect::NoCondition(ConditionImmunity::Only(
                        SpecialCondition::Confused,
                    )),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Water),
                    ),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                        SpecialCondition::Confused,
                    )),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の{kind}（「{card_name}」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10、炎タイプのたねポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の炎タイプのたねポケモン（「{card_name}」をのぞく）が使う\
              ワザの、相手のバトルポケモンへのダメージは「+10」される。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_type(EnergyType::Fire)
                        .of_stage(Stage::Basic)
                        .except_named(p.card(0)?),
                ),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の{type}タイプの進化ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 炎、10）
    Entry {
        key: "このポケモンがいるかぎり、自分の炎タイプの進化ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Fire)
                            .of_stage(Stage::Stage1),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(10),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Fire)
                            .of_stage(Stage::Stage2),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(10),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Fire)
                            .of_stage(Stage::VMax),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(10),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Fire)
                            .of_stage(Stage::VStar),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(10),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の番に、自分が使える「サポート」の枚数は{n}枚になる。（値 2）
    Entry {
        key: "このポケモンがいるかぎり、自分の番に、\
              自分が使える「サポート」の枚数は2枚になる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Players(Whose::Own),
                ContinuousEffect::SupporterLimit(2),
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の{type}または{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 草、炎、20）
    Entry {
        key: "このポケモンがいるかぎり、自分の草または炎ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_either_type(EnergyType::Grass, EnergyType::Fire),
                ),
                ContinuousEffect::DamageToOpponentsActive(20),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 40、自分の草ポケモン全員）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分の草ポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-40」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Grass),
                    ),
                    ContinuousEffect::DamageTaken {
                        amount: -40,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}の弱点は、すべてなくなる。（値 自分の草ポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の草ポケモン全員の弱点は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Grass),
                ),
                ContinuousEffect::NoWeakness,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の{type}ポケモンについている「基本{type}エネルギー」は、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。（値 超、超、超、2）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の超ポケモンについている「基本超エネルギー」は、\
              それぞれ超エネルギー2個ぶんとしてはたらく。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Psychic),
                    ),
                    ContinuousEffect::BasicEnergyUnits {
                        energy_type: EnergyType::Psychic,
                        units: 2,
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の進化しているポケモン全員は、進化前に持っていたワザを、すべて使える。
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このポケモンがいるかぎり、自分の進化しているポケモン全員は、\
              進化前に持っていたワザを、すべて使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10、自分の鋼ポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分の鋼ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                ),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、自分の鋼ポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分の鋼ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                ),
                ContinuousEffect::DamageToOpponentsActive(20),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 10、自分の鋼ポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の鋼ポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-10」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -10,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。（値 自分の鋼ポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の鋼ポケモン全員は、\
              特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                ),
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithSpecialEnergy),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手の{attacker}からワザのダメージを受けない。（値 自分の鋼ポケモン全員、「ポケモンEX」）
    Entry {
        key: "このポケモンがいるかぎり、自分の鋼ポケモン全員は、\
              相手の「ポケモンEX」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                ),
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::OldEx,
                )),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の闘ポケモン）
    Entry {
        key: "このポケモンがいるかぎり、自分の闘ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                ),
                ContinuousEffect::DamageToOpponentsActive(30),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 20、自分の闘ポケモン全員、「ポケモンVMAX」）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがいるかぎり、自分の闘ポケモン全員が、\
              相手の「ポケモンVMAX」から受けるワザのダメージは「-20」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    ),
                    ContinuousEffect::DamageTakenFromOpponents {
                        amount: -20,
                        from: AttackerKind::WithTag(CardTag::VMax),
                    },
                )
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が使うワザのダメージは、抵抗力を計算しない。（値 自分の闘ポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、自分の闘ポケモン全員が使うワザのダメージは、\
              抵抗力の計算をしない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                ),
                ContinuousEffect::IgnoresResistance,
            )]))
        },
    },
    // 全体 このポケモンがいるかぎり、自分の{type}タイプのたねポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 雷、30）
    Entry {
        key: "このポケモンがいるかぎり、自分の雷タイプのたねポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_type(EnergyType::Lightning)
                        .of_stage(Stage::Basic),
                ),
                ContinuousEffect::DamageToOpponentsActive(30),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の{kind}（「{card_name}」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10、雷タイプのたねポケモン）
    Entry {
        key: "このポケモンがいるかぎり、\
              自分の雷タイプのたねポケモン（「{card_name}」をのぞく）が使う\
              ワザの、相手のバトルポケモンへのダメージは「+10」される。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_type(EnergyType::Lightning)
                        .of_stage(Stage::Basic)
                        .except_named(p.card(0)?),
                ),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、{condition}にならず、受けている{condition}は、すべて回復する。（値 こんらん、こんらん、草エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、草エネルギーがついている自分のポケモン全員は、\
              こんらんにならず、受けているこんらんは、すべて回復する。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::NoCondition(ConditionImmunity::Only(
                        SpecialCondition::Confused,
                    )),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                        SpecialCondition::Confused,
                    )),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 草エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、草エネルギーがついている自分のポケモン全員は、\
              特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 草エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、草エネルギーがついている自分のポケモン全員は、\
              特殊状態にならない。（受けている特殊状態は、すべて回復する。）",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、相手の{attacker}からワザのダメージを受けない。（値 草エネルギーがついている自分のポケモン全員、「ウルトラビースト」）
    Entry {
        key: "このポケモンがいるかぎり、草エネルギーがついている自分のポケモン全員は、\
              相手の「ウルトラビースト」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Grass,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::UltraBeast,
                )),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 超エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              超エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Psychic,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {type}エネルギーがついている自分のポケモン（「{card_name}」をのぞく）全員は、相手のポケモンから特性の効果を受けない。（値 超）
    Entry {
        key: "このポケモンがいるかぎり、\
              超エネルギーがついている自分のポケモン（「{card_name}」をのぞ\
              く）全員は、相手のポケモンから特性の効果を受けない。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .with_energy(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Psychic,
                            count: 1,
                        })
                        .except_named(p.card(0)?),
                ),
                ContinuousEffect::NoOpponentsAbilityEffects,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 自分の進化しているポケモン全員は、進化前に持っていたワザを、すべて使える。
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このポケモンがいるかぎり、進化している自分のポケモン全員は、\
              進化前に持っていたワザをすべて使える。\
              [ワザを使うためのエネルギーは必要。]",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {type}エネルギーがついている自分のたねポケモン全員は、相手の{attacker}からワザのダメージを受けない。（値 鋼、「ポケモンV」）
    Entry {
        key: "このポケモンがいるかぎり、\
              鋼エネルギーがついている自分のたねポケモン全員は、\
              相手の「ポケモンV」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .of_stage(Stage::Basic)
                        .with_energy(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Metal,
                            count: 1,
                        }),
                ),
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(CardTag::V)),
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、鋼エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、鋼エネルギーがついている自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Metal,
                        count: 1,
                    },
                )),
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 鋼エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              鋼エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Metal,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 鋼エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、鋼エネルギーがついている自分のポケモン全員は、\
              特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Metal,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Metal,
                            count: 1,
                        },
                    )),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]))
        },
    },
    // 規則 このポケモンがいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 雷エネルギーがついている自分のポケモン全員）
    Entry {
        key: "このポケモンがいるかぎり、\
              雷エネルギーがついている自分のポケモン全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Lightning,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoRetreatCost,
            )]))
        },
    },
    // 全体 このポケモンがきぜつしたとき、自分の山札にある「{card_name}」を{n}枚まで、ベンチに出す。そして山札を切る。（値 2）
    Entry {
        key: "このポケモンがきぜつしたとき、\
              自分の山札にある「{card_name}」を2枚まで、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: Effect::search_deck(
                    CardFilter::SameName(p.card(0)?),
                    Selection::UpTo(n(2)),
                    Destination::Bench,
                    Var(0),
                ),
            }))
        },
    },
    // 全体 このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれない。
    Entry {
        key: "このポケモンがきぜつしたとき、自分はコインを1回投げる。\
              オモテなら、相手はサイドをとれない。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::Any,
                },
                effect: Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::ChangePrizes {
                            target: Target::EventPokemon,
                            change: PrizeChange::NoPrizes,
                        },
                    ),
                ]),
            }))
        },
    },
    // 句 このポケモンがきぜつしても、相手はサイドをとれない。
    Entry {
        key: "このポケモンがきぜつしても、相手はサイドをとれない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any),
            )]))
        },
    },
    // 全体 このポケモンが{condition}なら、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。（値 こんらん）
    Entry {
        key: "このポケモンがこんらんなら、このポケモンがワザのダメージを受けるとき、\
              自分はコインを1回投げる。\
              オモテなら、このポケモンはそのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AvoidAttackDamageOnHeads)
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .in_state(FieldState::InCondition(SpecialCondition::Confused)),
                    )),
            ]))
        },
    },
    // 全体 このポケモンが{condition}なら、相手のポケモンからワザのダメージを受けてきぜつしても、相手はサイドをとれない。（値 ねむり）
    Entry {
        key: "このポケモンがねむりなら、\
              相手のポケモンからワザのダメージを受けてきぜつしても、\
              相手はサイドをとれない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoPrizesTaken(KnockOutCondition::AttackDamage(
                        DamageCondition::OpponentsPokemon,
                    )),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .in_state(FieldState::InCondition(SpecialCondition::Asleep)),
                )),
            ]))
        },
    },
    // 全体 このポケモンがねむりのとき、ポケモンチェックで、このポケモンがねむりから回復しなかったなら、このポケモンのHPを、すべて回復する。
    Entry {
        key: "このポケモンがねむりのとき、ポケモンチェックで、\
              このポケモンがねむりから回復しなかったなら、このポケモンのHPを、\
              すべて回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::StayedAsleep,
                effect: Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                },
            }))
        },
    },
    // 規則 このポケモンがバトル場にいて、自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、「基本水エネルギー」）
    // 句 {who}に、ダメカンを{n}個のせる。（値 6、相手のポケモン1匹）
    Entry {
        key: "このポケモンがバトル場にいて、自分の番に、\
              自分の手札から「基本水エネルギー」を1枚トラッシュするなら、1回使える。\
              相手のポケモン1匹に、ダメカンを6個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(6),
                    },
                ]))
                .when(Cond::IsActive(Target::This))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}の特性は、すべてなくなる。（値 おたがいの場の「ルールを持つポケモン」（「未来」のポケモンをのぞく））
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              おたがいの場の「ルールを持つポケモン」（「未来」のポケモンをのぞく）の特\
              性は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).tagged(
                        TagFilter::WithExcept {
                            with: CardTag::RuleBox,
                            except: CardTag::Future,
                        },
                    )),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 おたがいの場のたねポケモンの特性（「{card_name}」をのぞく）は、すべてなくなる。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              おたがいの場のたねポケモンの特性（「{card_name}」をのぞく）は\
              、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .of_stage(Stage::Basic)
                            .except_skill(ability_named(p.card_name(0)?)?),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、おたがいの場・手札・トラッシュにあるポケモン（{type}ポケモンはのぞく）の特性は、すべてなくなる。（値 超）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              おたがいの場・手札・トラッシュにあるポケモン（超ポケモンはのぞく）の特性\
              は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .except_type(EnergyType::Psychic),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
                Passive::new(
                    Recipients::Players(Whose::Both),
                    ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::ExceptType(
                        EnergyType::Psychic,
                    )),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 このポケモンのにげるためのエネルギーは、自分のベンチの「{card_name}」の数ぶん少なくなる。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              このポケモンのにげるためのエネルギーは、\
              自分のベンチの「{card_name}」の数ぶん少なくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::RetreatCost(-1))
                    .only_while(PassiveCondition::Holder(FieldFilter::new(
                        Whose::Own,
                        Position::Active,
                    )))
                    .per(PassiveCount::Pokemon(
                        FieldFilter::new(Whose::Own, Position::Bench).named(p.card(0)?),
                    )),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、相手のたねポケモン全員に、それぞれダメカンを{n}個のせる。（値 1）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、\
              相手のたねポケモン全員に、それぞれダメカンを1個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::seq([
                        Effect::CollectPokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::OfStage(Stage::Basic),
                            store: Var(0),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(0)),
                            count: n(1),
                        },
                    ]),
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、相手のたねポケモン全員に、それぞれダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、\
              相手のたねポケモン全員に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::seq([
                        Effect::CollectPokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::OfStage(Stage::Basic),
                            store: Var(0),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(0)),
                            count: n(2),
                        },
                    ]),
                ),
            }))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、
    // 句 相手のバトルポケモンにダメカンを{n}個のせる。（値 1）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、\
              相手のバトルポケモンにダメカンを1個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: n(1),
                    },
                ),
            }))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、相手のポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、ポケモンチェックのたび、\
              相手のポケモン全員に、ダメカンをそれぞれ1個ずつのせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::PlaceDamageCounters {
                        target: Target::Field(PlayerSpec::Opponent),
                        count: n(1),
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、手札からこのポケモンにエネルギーをつけるたび、このポケモンをねむりにする。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              手札からこのポケモンにエネルギーをつけるたび、\
              このポケモンをねむりにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::apply_condition(Target::This, SpecialCondition::Asleep),
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、手札から自分のポケモンにエネルギーをつけるたび、そのポケモンのHPを「{n}」回復する。（値 90）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              手札から自分のポケモンにエネルギーをつけるたび、\
              そのポケモンのHPを「90」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Own)),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::Heal {
                        target: Target::EventPokemon,
                        amount: n(90),
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は{n}匹になる。相手のベンチに{n}匹以上いるなら、相手はベンチが{n}匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］（値 3、4、3）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手がベンチに出せるポケモンの数は3匹になる。\
              相手のベンチに4匹以上いるなら、\
              相手はベンチが3匹になるまでポケモンをトラッシュする。\
              ［ベンチの数を変更する効果は、少ない数が優先される。］",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::BenchCapacity(3),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手が手札から「グッズ」を出して使ったとき、自分のポケモン全員は、その効果を受けない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手が手札から「グッズ」を出して使ったとき、自分のポケモン全員は、\
              その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Item),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん多くなる。（値 1、相手のたねポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のたねポケモンが使うワザに必要なエネルギーは、\
              無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any).of_stage(Stage::Basic),
                    ),
                    ContinuousEffect::AttackCost(1),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}は、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。（値 1、相手のたねポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手のたねポケモンは、\
              ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any).of_stage(Stage::Basic),
                    ),
                    ContinuousEffect::AttackCost(1),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}はワザが使えない。（値 相手のたねポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手のたねポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any).of_stage(Stage::Basic),
                    ),
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手のどくのポケモンは、どくでのせるダメカンの数が{n}個多くなる。（値 5）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手のどくのポケモンは、\
              どくでのせるダメカンの数が5個多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    ContinuousEffect::ConditionCounters {
                        condition: CounterCondition::Poisoned,
                        change: CounterChange::More(5),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手のバトルポケモンが使うワザのダメージは、すべて「-{n}」される。（値 20）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンが使うワザのダメージは、すべて「-20」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::DamageDealt {
                        amount: -20,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手のバトルポケモンが使うワザのダメージは、すべて「-{n}」される。（値 30）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンが使うワザのダメージは、すべて「-30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::DamageDealt {
                        amount: -30,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}が使うワザのダメージは「-{n}」される。（値 20、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンが使うワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::DamageDealt {
                        amount: -20,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}が使うワザのダメージは「-{n}」される。（値 30、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンが使うワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::DamageDealt {
                        amount: -30,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、{n}個ぶん多くなる。（値 2、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンのにげるためのエネルギーは、2個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::RetreatCost(2),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手のバトルポケモンの特性（「{card_name}」をのぞく）は、すべてなくなる。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンの特性（「{card_name}」をのぞく）は、\
              すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Active)
                            .except_skill(ability_named(p.card_name(0)?)?),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手のバトルポケモンは、にげられない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手のバトルポケモンは、\
              にげられない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}は、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手のバトルポケモンは、\
              ワザを使うためのエネルギーが、無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::AttackCost(1),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん多くなる。（値 1、相手のポケモン）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手のポケモンが使うワザに必要なエネルギーは、\
              無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    ContinuousEffect::AttackCost(1),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}の特性は、すべてなくなる。（値 相手の場のたねポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手の場のたねポケモン（「ルールを持つポケモン」をのぞく）の特性は、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .of_stage(Stage::Basic)
                            .tagged(TagFilter::Without(CardTag::RuleBox)),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::Without(CardTag::Ex))
                            .in_state(FieldState::CountersAtLeast(1)),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手の場のポケモンの特性（「{card_name}」をのぞく）は、すべてなくなる。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手の場のポケモンの特性（「{card_name}」をのぞく）は、\
              すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .except_skill(ability_named(p.card_name(0)?)?),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手の手札にあるサポートの効果は、すべて「自分の山札を{n}枚引く。」になる。（値 3）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手の手札にあるサポートの効果は、\
              すべて「自分の山札を3枚引く。」になる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::SupportersOnlyDraw(3),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手の番に、相手のバトルポケモンがベンチにもどるたび、新しく出てきたポケモンを{condition}にする。（値 こんらん）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手の番に、\
              相手のバトルポケモンがベンチにもどるたび、\
              新しく出てきたポケモンをこんらんにする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::OpponentsActiveBenched(Position::Active),
                effect: Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            }))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられず「スタジアム」も出せない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手は手札から、\
              「ポケモンのどうぐ」「特殊エネルギー」を出してつけられず「スタジアム」も\
              出せない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Tool),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotAttachSpecialEnergy,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手は手札から「グッズ」を出して使えず、「ポケモンのどうぐ」も出してつけられない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札から「グッズ」を出して使えず、\
              「ポケモンのどうぐ」も出してつけられない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Item),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Tool),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札からグッズを出して使えない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札から「グッズ」を出して使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Item),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札からサポートを出して使えない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札から「サポート」を出して使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手は手札から「ポケモンのどうぐ」を出してつけられない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札から「ポケモンのどうぐ」を出してつけられない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Tool),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Opponent)),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::PlaceDamageCounters {
                        target: Target::EventPokemon,
                        count: n(2),
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを{n}個のせる。（値 3）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Opponent)),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::PlaceDamageCounters {
                        target: Target::EventPokemon,
                        count: n(3),
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手は手札からエネルギーをポケモンにつけるとき、つける前にコインを1回投げる。ウラなら、そのエネルギーはつけたことにならず、トラッシュする。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札からエネルギーをポケモンにつけるとき、\
              つける前にコインを1回投げる。\
              ウラなら、そのエネルギーはつけたことにならず、トラッシュする。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::EnergyFromHandNeedsHeads,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札からグッズを出して使えない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Item),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札からサポートを出して使えない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札からサポートを出して使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札からスタジアムを出せない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、相手は手札からスタジアムを出せない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlay(TrainerKind::Stadium),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札からポケモンを出して進化させられない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札からポケモンを出して進化させられない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotEvolveFromHand,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、相手は手札から特性を持つポケモン（{kind}をのぞく）を場に出せない。（値 「ロケット団のポケモン」）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札から特性を持つポケモン（「ロケット団のポケモン」をのぞく）を場\
              に出せない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlayPokemonWithAbility {
                        except: Some(owned_by("ロケット団")?),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 相手は手札から特殊エネルギーを出してつけられない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              相手は手札から特殊エネルギーをポケモンにつけられない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotAttachSpecialEnergy,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、自分の「{card_name}」を使っても、自分の番は終わらない。
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              自分の「{card_name}」を使っても、自分の番は終わらない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Own),
                    ContinuousEffect::TurnContinuesAfter(p.card(0)?),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}は、相手が手札からサポートを出して使ったとき、その効果を受けない。（値 自分のベンチのたねポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、自分のベンチのたねポケモン全員は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Bench).of_stage(Stage::Basic),
                    ),
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 自分のベンチの{type}ポケモン全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。（値 水）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、自分のベンチの水ポケモン全員は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Bench).of_type(EnergyType::Water),
                    ),
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}は、相手のワザのダメージを受けない。（値 自分のベンチポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、自分のベンチポケモン全員は、\
              相手のワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Bench)),
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 10、自分のポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-10」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::DamageTaken {
                        amount: -10,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、自分のポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがバトル場にいるかぎり、 ＋ 句 {field}は、相手が手札からサポートを出して使ったとき、その効果を受けない。（値 自分のポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがバトル場にいるかぎり、自分の手札からエネルギーをポケモンにつけるたび、そのポケモンのHPを「{n}」回復する。（値 90）
    Entry {
        key: "このポケモンがバトル場にいるかぎり、\
              自分の手札からエネルギーをポケモンにつけるたび、\
              そのポケモンのHPを「90」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Own)),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::Heal {
                        target: Target::EventPokemon,
                        amount: n(90),
                    },
                ),
            }))
        },
    },
    // 全体 このポケモンがバトル場にいるなら、最初の自分の番にだけ1回使える。自分の山札からたねポケモン（「{card_name}」をのぞく）を1枚選ぶ。その後、このポケモンと、ついているすべてのカードをトラッシュし、このポケモンがいた場所に、選んだポケモンを出す。そして山札を切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、最初の自分の番にだけ1回使える。\
              自分の山札からたねポケモン（「{card_name}」をのぞく）を1枚選\
              ぶ。\
              その後、このポケモンと、ついているすべてのカードをトラッシュし、\
              このポケモンがいた場所に、選んだポケモンを出す。そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::AllOf(vec![
                                CardFilter::BasicPokemon,
                                CardFilter::CanBeBenched,
                            ]),
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::CollectPokemon {
                                target: Target::This,
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::Discard,
                            },
                            Effect::PutInActive { card: Var(0) },
                        ]),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::IsActive(Target::This),
                    Cond::FirstTurnOf(PlayerSpec::You),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使えて、使ったなら、\
              自分の番は終わる。自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    Effect::EndTurn,
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 1）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              おたがいのプレイヤーは、それぞれ山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                    },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 おたがいの場のポケモンにのっているダメカンを{n}個、おたがいの場の別のポケモンにのせ替える。（値 1）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              おたがいの場のポケモンにのっているダメカンを1個、\
              おたがいの場の別のポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::BothFields,
                            filter: PokemonFilter::Any,
                        },
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::BothFields,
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
                            from: PokemonGroup::BothFields,
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(2)),
                            count: Expr::Count(Var(1)),
                        },
                    ]),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 {who}のHPを「{n}」回復する。（値 50、このポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              このポケモンのHPを「50」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Heal {
                    target: Target::This,
                    amount: n(50),
                })
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。（値 50）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              エネルギーがついている自分のポケモン1匹のHPを「50」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            damaged: true,
                            energy: Some(EnergyFilter::Attached),
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(50),
                    },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 名前に「タイレーツ」とつく自分のベンチポケモン全員に、山札から{cards}を1枚ずつつける。（値 「基本闘エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              名前に「タイレーツ」とつく自分のベンチポケモン全員に、\
              山札から「基本闘エネルギー」を1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::NameContains(name_part("タイレーツ")?),
                    ),
                    Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                                selection: Selection::Exactly(Expr::PokemonMatching {
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::NameContains(name_part("タイレーツ")?),
                                }),
                                store: Var(0),
                            },
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::NameContains(name_part("タイレーツ")?),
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
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のバトルポケモンをどくにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::switch_opponent_active(Var(0)))
                    .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::gust_opponent(Var(0))).when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 {who}に、それぞれダメカンを{n}個のせる。（値 1、相手のポケモン全員）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のポケモン全員に、それぞれダメカンを1個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::PlaceDamageCounters {
                    target: Target::Field(PlayerSpec::Opponent),
                    count: n(1),
                })
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 規則 〜なら、：相手のロストゾーンにある{cards}の枚数が{n}枚以上（値 12、サポート） ＋ 句 この対戦は自分の勝ちになる。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手のロストゾーンにあるサポートの枚数が12枚以上なら、\
              この対戦は自分の勝ちになる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::LostZone,
                            },
                            filter: CardFilter::Trainer(TrainerKind::Supporter),
                        },
                        Cmp::Ge,
                        n(12),
                    ),
                    Effect::WinGame {
                        player: PlayerSpec::You,
                    },
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手の手札を見る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手の手札を見る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手の進化しているポケモンを{n}匹選び、「進化カード」を{n}枚はがして退化させる。（値 1、1）
    // 規則 注記 はがしたカードは、相手の手札にもどす。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手の進化しているポケモンを1匹選び、\
              「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 3）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              相手は相手自身の手札をすべて山札にもどして切る。\
              その後、相手は山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::Opponent,
                    }
                    .and_then(Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                    }),
                )
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分のトラッシュから、HPが「{n}」以下のたねポケモンを{n}枚選び、ベンチに出す。（値 70、1）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分のトラッシュから、HPが「70」以下のたねポケモンを1枚選び、\
              ベンチに出す。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::AllOf(vec![CardFilter::BasicPokemon, CardFilter::HpAtMost(Hp(70))]),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分のベンチの「{card_name}」全員に、山札から{cards}を1枚ずつつける。（値 超エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分のベンチの「{card_name}」全員に、\
              山札から超エネルギーを1枚ずつつける。そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                                filter: CardFilter::EnergyOf(EnergyType::Psychic),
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
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 規則 〜なら、：自分のベンチポケモン全員にのっているダメカンの数が{n}個以上（値 66） ＋ 句 この対戦は自分の勝ちになる。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分のベンチポケモン全員にのっているダメカンの数が66個以上なら、\
              この対戦は自分の勝ちになる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::DamageCounters(Target::Bench(PlayerSpec::You)),
                        Cmp::Ge,
                        n(66),
                    ),
                    Effect::WinGame {
                        player: PlayerSpec::You,
                    },
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 {who}のHPを「{n}」回復する。（値 60、自分のポケモン1匹）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分のポケモン1匹のHPを「60」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札から「ポケモンのどうぐ」を2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Tool),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「基本水エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札から「基本水エネルギー」を2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergyOf(EnergyType::Water),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札から好きなカードを1枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを山札の上にもどす。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札から好きなカードを1枚選ぶ。\
              残りの山札を切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                })
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 全体 このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を1枚引く。相手は、のぞむなら、山札を1枚引く。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を1枚引く。相手は、のぞむなら、山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                    Effect::Optional {
                        chooser: PlayerSpec::Opponent,
                        effect: Box::new(Effect::Draw {
                            player: PlayerSpec::Opponent,
                            count: n(1),
                        }),
                    },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 この特性は別の「{card_name}」を使った番は使えない。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を2枚引く。\
              この特性は別の「{card_name}」を使った番は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 全体 このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から{n}枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の上にもどす。（値 2）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。\
              残りのカードは、山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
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
                        to: Destination::Hand,
                    },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を上から{n}枚見て、どちらか{n}枚を選び、手札に加える。（値 2、1）
    // 規則 注記 残りのカードはロストゾーンに置く。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。\
              残りのカードはロストゾーンに置く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 5、1、トレーナーズ）
    // 規則 注記 残りのカードは山札にもどして切る。
    // 規則 その後、 ＋ 句 {who}を{condition}にする。（値 ねむり、このポケモン）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から5枚見る。\
              その中にあるトレーナーズを1枚、相手に見せてから、手札に加える。\
              残りのカードは山札にもどして切る。その後、このポケモンをねむりにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::look_and_take_revealed(
                        DeckEnd::Top,
                        n(5),
                        CardFilter::AnyTrainer,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                        Var(1),
                    )
                    .and_then(Effect::apply_condition(
                        Target::This,
                        SpecialCondition::Asleep,
                    )),
                )
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 6、1、エネルギー）
    // 規則 注記 残りのカードはウラにして切り、山札の下にもどす。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から6枚見て、その中からエネルギーを1枚選び、\
              相手に見せて、手札に加える。\
              残りのカードはウラにして切り、山札の下にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(6),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::ShuffleToDeckBottom { cards: Var(2) },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 6、1、サポート）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から6枚見て、その中からサポートを1枚選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::look_and_take_revealed(
                    DeckEnd::Top,
                    n(6),
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                    Var(1),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 6、1、エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から6枚見る。\
              その中からエネルギーを1枚選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::look_and_take_revealed(
                    DeckEnd::Top,
                    n(6),
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                    Var(1),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 全体 このポケモンがバトル場にいるなら、自分の番に1回使える。自分の山札を上から{n}枚見る。その中からグッズを1枚選び、相手に見せて、手札に加える。残りのカードは山札にもどして切る。（値 6）
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から6枚見る。\
              その中からグッズを1枚選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::look_and_take_revealed(
                    DeckEnd::Top,
                    n(6),
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                    Var(1),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 6、1、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の山札を上から6枚見る。\
              その中からポケモンを1枚選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::look_and_take_revealed(
                    DeckEnd::Top,
                    n(6),
                    CardFilter::Pokemon,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                    Var(1),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 4）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の手札が4枚になるように、山札を引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(4),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 規則 〜なら、：自分の手札の枚数が{n}枚以上（値 35） ＋ 句 この対戦は自分の勝ちになる。
    Entry {
        key: "このポケモンがバトル場にいるなら、自分の番に1回使える。\
              自分の手札の枚数が35枚以上なら、この対戦は自分の勝ちになる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(35),
                    ),
                    Effect::WinGame {
                        player: PlayerSpec::You,
                    },
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 全体 このポケモンがベンチにいて、自分の場に「メガシンカex」がいるなら、自分の番に1回使える。このポケモンをバトルポケモンと入れ替える。
    Entry {
        key: "このポケモンがベンチにいて、自分の場に「メガシンカex」がいるなら、\
              自分の番に1回使える。このポケモンをバトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::Not(Box::new(Cond::IsActive(Target::This))),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::MegaEx),
                    ),
                ])),
            ))
        },
    },
    // 全体 このポケモンがベンチにいるかぎり、おたがいのベンチの2進化ポケモンの特性は、すべてなくなる。
    Entry {
        key: "このポケモンがベンチにいるかぎり、\
              おたがいのベンチの2進化ポケモンの特性は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Bench).of_stage(Stage::Stage2),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 自分の「{card_name}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このポケモンがベンチにいるかぎり、\
              自分の「{card_name}」が使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 自分の「{card_name}」が使うワザの、相手のバトル場の進化ポケモンへのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このポケモンがベンチにいるかぎり、\
              自分の「{card_name}」が使うワザの、\
              相手のバトル場の進化ポケモンへのダメージは「+30」される。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                    ContinuousEffect::DamageToOpponentsActiveEvolved(30),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、自分の「ダイゴのポケモン」全員）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンがベンチにいるかぎり、自分の「ダイゴのポケモン」全員が、\
              相手のポケモンから受けるワザのダメージは「-30」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(owned_by("ダイゴ")?)),
                    ),
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                )))
                .once(),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 {field}のにげるためのエネルギーは、{n}個ぶん少なくなる。（値 2、自分のバトルポケモン）
    Entry {
        key: "このポケモンがベンチにいるかぎり、\
              自分のバトルポケモンのにげるためのエネルギーは、2個ぶん少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Active)),
                    ContinuousEffect::RetreatCost(-2),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトル場の「ポケモンVMAX」へのダメージは「+{n}」される。（値 30、自分のポケモン）
    Entry {
        key: "このポケモンがベンチにいるかぎり、自分のポケモンが使うワザの、\
              相手のバトル場の「ポケモンVMAX」へのダメージは「+30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::DamageToOpponentsActiveWithTag {
                        amount: 30,
                        tag: CardTag::VMax,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 自分のポケモン全員は、ついているエネルギーが{n}個以下の相手のポケモンからワザのダメージを受けない。（値 2）
    Entry {
        key: "このポケモンがベンチにいるかぎり、自分のポケモン全員は、\
              ついているエネルギーが2個以下の相手のポケモンからワザのダメージを受けな\
              い。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::EnergiesAtMost(2)),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 {field}は、相手が手札からサポートを出して使ったとき、その効果を受けない。（値 自分の場のフェアリーポケモン全員）
    Entry {
        key: "このポケモンがベンチにいるかぎり、自分の場のフェアリーポケモン全員は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fairy),
                    ),
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 全体 このポケモンがベンチにいるかぎり、自分の山札は、相手のワザ・特性・グッズ・サポートによる、山札をトラッシュするカードの効果を受けない。
    Entry {
        key: "このポケモンがベンチにいるかぎり、自分の山札は、\
              相手のワザ・特性・グッズ・サポートによる、\
              山札をトラッシュするカードの効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::Players(Whose::Own), ContinuousEffect::KeepsDeck)
                    .only_while(PassiveCondition::Holder(FieldFilter::new(
                        Whose::Own,
                        Position::Bench,
                    ))),
            ]))
        },
    },
    // 規則 このポケモンがベンチにいるかぎり、 ＋ 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、自分の闘ポケモン）
    Entry {
        key: "このポケモンがベンチにいるかぎり、自分の闘ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(20),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 2、雷エネルギー、自分の雷ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使えて、使ったなら、\
              このポケモンをきぜつさせる。\
              自分の山札から雷エネルギーを2枚まで選び、\
              自分の雷ポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Lightning),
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
                                selection: Selection::UpTo(n(2)),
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
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This))))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 このポケモンをバトルポケモンと入れ替える。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              このポケモンをバトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 このポケモンがベンチにいるなら、自分の番に1回使える。このポケモンを自分のバトルポケモンと入れ替える。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              このポケモンを自分のバトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 場に出ているスタジアムをトラッシュする。
    // 規則 その後、 ＋ 句 このポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              場に出ているスタジアムをトラッシュする。\
              その後、このポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                    ])
                    .and_then(Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Discard,
                        },
                    ])),
                )
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。
    // 規則 その後、 ＋ 句 このポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモン\
              は相手が選ぶ）。\
              その後、このポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::switch_opponent_active(Var(0)).and_then(Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Discard,
                        },
                    ])),
                )
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 このポケモンがベンチにいるなら、自分の番に1回使える。自分のバトルポケモンについているエネルギーをすべて、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              自分のバトルポケモンについているエネルギーをすべて、\
              このポケモンにつけ替える。\
              つけ替えた場合、このポケモンをバトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::All,
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::This,
                            },
                            Effect::seq([
                                Effect::CollectPokemon {
                                    target: Target::This,
                                    store: Var(1),
                                },
                                Effect::Switch {
                                    player: PlayerSpec::You,
                                    with: Var(1),
                                    receiver: SwitchReceiver::Benched,
                                },
                            ]),
                        ]),
                    ),
                ]))
                .when(Cond::And(vec![
                    Cond::Not(Box::new(Cond::IsActive(Target::This))),
                    Cond::Compare(
                        Expr::Energies(Target::Active(PlayerSpec::You)),
                        Cmp::Ge,
                        n(1),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本鋼エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              自分の山札から「基本鋼エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 このポケモンがベンチにいるなら、自分の番に1回使える。自分の山札を下から{n}枚トラッシュする。その後、このポケモンについているカードをすべてトラッシュし、このポケモンを山札の上にもどす。（値 1）
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              自分の山札を下から1枚トラッシュする。\
              その後、このポケモンについているカードをすべてトラッシュし、\
              このポケモンを山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::seq([
                        Effect::LookAtDeckBottom {
                            player: PlayerSpec::You,
                            count: n(1),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])
                    .and_then(Effect::seq([
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Tools(Target::This),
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
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::Any,
                                store: Var(3),
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::Discard,
                            },
                        ]),
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        },
                    ])),
                )
                .when(Cond::And(vec![
                    Cond::Not(Box::new(Cond::IsActive(Target::This))),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがベンチにいる
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、エネルギー、バトル場の「アオキのポケモン」）
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に1回使える。\
              自分の手札からエネルギーを1枚選び、\
              バトル場の「アオキのポケモン」につける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::You),
                        PokemonFilter::WithTag(owned_by("アオキ")?),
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
                                    from: PokemonGroup::Active(PlayerSpec::You),
                                    filter: PokemonFilter::WithTag(owned_by("アオキ")?),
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
                ))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 このポケモンがベンチにいるなら、自分の番に使える。このポケモンを自分のバトルポケモンと入れ替える。その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "このポケモンがベンチにいるなら、自分の番に使える。\
              このポケモンを自分のバトルポケモンと入れ替える。\
              その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Active,
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::Switch {
                        player: PlayerSpec::Opponent,
                        with: Var(1),
                        receiver: SwitchReceiver::Benched,
                    },
                ]))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。
    Entry {
        key: "このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。\
              オモテなら、このポケモンはそのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::AvoidAttackDamageOnHeads,
            )]))
        },
    },
    // 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+{n}」される。（値 30）
    Entry {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、\
              相手がすでにとったサイド1枚につき「+30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .per(PassiveCount::PrizesTaken(Whose::Opponent)),
            ]))
        },
    },
    // 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは、相手の場の{kind}1匹につき「+{n}」される。（値 30、「ポケモンGX・EX」）
    Entry {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、\
              相手の場の「ポケモンGX・EX」1匹につき「+30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .per(PassiveCount::Pokemon(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .tagged(TagFilter::With(CardTag::GxOrOldEx)),
                )),
            ]))
        },
    },
    // 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは、自分がすでにとったサイド1枚につき「+{n}」される。（値 20）
    Entry {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、\
              自分がすでにとったサイド1枚につき「+20」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(20),
                )
                .per(PassiveCount::PrizesTaken(Whose::Own)),
            ]))
        },
    },
    // 全体 このポケモンが使うワザの、相手のバトル場の特性を持つポケモンへのダメージは「+{n}」される。（値 50）
    Entry {
        key: "このポケモンが使うワザの、\
              相手のバトル場の特性を持つポケモンへのダメージは「+50」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActiveWithAbility(50),
            )]))
        },
    },
    // 全体 このポケモンが使うワザの、相手の{type}ポケモンへのダメージは「+{n}」される。（値 草、60）
    Entry {
        key: "このポケモンが使うワザの、\
              相手の草ポケモンへのダメージは「+60」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponents {
                    amount: 60,
                    to: Position::Any,
                    receiver: DamageReceiver::OfType(EnergyType::Grass),
                },
            )]))
        },
    },
    // 全体 このポケモンが使うワザの、相手の{type}ポケモンへのダメージは「+{n}」される。（値 草、80）
    Entry {
        key: "このポケモンが使うワザの、\
              相手の草ポケモンへのダメージは「+80」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponents {
                    amount: 80,
                    to: Position::Any,
                    receiver: DamageReceiver::OfType(EnergyType::Grass),
                },
            )]))
        },
    },
    // 句 このポケモンが使うワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを{n}枚多くとる。（値 1）
    Entry {
        key: "このポケモンが使うワザのダメージで、相手のたねポケモンがきぜつしたなら、\
              サイドを1枚多くとる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::MorePrizes {
                    count: 1,
                    from: PrizeSource::OfStage(Stage::Basic),
                },
            )]))
        },
    },
    // 句 このポケモンが使うワザのダメージは、抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このポケモンが使うワザのダメージは、抵抗力と、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::IgnoresResistance),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::IgnoresOpponentsActiveEffects,
                ),
            ]))
        },
    },
    // 句 このポケモンが使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。
    Entry {
        key: "このポケモンが使うワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::IgnoresOpponentsActiveEffects,
            )]))
        },
    },
    // 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 10）
    Entry {
        key: "このポケモンが受けるワザのダメージは「-10」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTaken {
                    amount: -10,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "このポケモンが受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "このポケモンが受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 40）
    Entry {
        key: "このポケモンが受けるワザのダメージは「-40」される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTaken {
                    amount: -40,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 句 このポケモンが相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 100、「ポケモンV」）
    Entry {
        key: "このポケモンが相手の「ポケモンV」から受けるワザのダメージは「-100」\
              される。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -100,
                    from: AttackerKind::WithTag(CardTag::V),
                },
            )]))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "このポケモンと、ついているすべてのカードを、手札にもどす。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ])),
            ))
        },
    },
    // 句 このポケモンと、自分の別の「{card_name}」がいるかぎり、自分の{type}タイプのたねポケモン全員が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 無色、60）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "このポケモンと、自分の別の「{card_name}」がいるかぎり、\
              自分の無色タイプのたねポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-60」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Colorless)
                            .of_stage(Stage::Basic),
                    ),
                    ContinuousEffect::DamageTaken {
                        amount: -60,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::AtLeast {
                    filter: FieldFilter {
                        with_ability: false,
                        exclude_this: true,
                        ..FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?)
                    },
                    count: 1,
                })
                .once(),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」「{card_name}」がいる ＋ 句 {field}の弱点は、すべてなくなる。（値 自分のポケモン全員）
    Entry {
        key: "このポケモンと「{card_name}」「{card_name}」が自分\
              の場にいるかぎり、自分のポケモン全員の弱点は、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoWeakness,
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    Some(p.card(1)?),
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 全体 このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、このポケモンは、相手のポケモンからワザのダメージを受けない。
    Entry {
        key: "このポケモンと相手のバトルポケモンについているエネルギーの数が同じなら、\
              このポケモンは、相手のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::EnergiesMatchOpponentsActive),
            ]))
        },
    },
    // 句 このポケモンに「{card_name}」がついているかぎり、このポケモンは{type}と{type}の2つのタイプになる。（値 闘、鋼）
    Entry {
        key: "このポケモンに「{card_name}」がついているかぎり、\
              このポケモンは闘と鋼の2つのタイプになる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fighting),
                )
                .only_while(PassiveCondition::ToolAttached(p.card(0)?)),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Metal),
                )
                .only_while(PassiveCondition::ToolAttached(p.card(0)?)),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {field}の特性は、すべてなくなる。（値 おたがいの場の水ポケモン）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              おたがいの場の水ポケモンの特性は、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Water),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::ToolAttached(p.card(0)?)),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {field}の特性は、すべてなくなる。（値 おたがいの場の炎ポケモン）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              おたがいの場の炎ポケモンの特性は、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Fire),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::ToolAttached(p.card(0)?)),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 {field}の特性は、すべてなくなる。（値 おたがいの場の草ポケモン）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              おたがいの場の草ポケモンの特性は、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Grass),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::ToolAttached(p.card(0)?)),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに「{card_name}」がついている ＋ 句 このポケモンの最大HPは「＋{n}」される。（値 100）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              このポケモンの最大HPは「100」大きくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(100))
                    .only_while(PassiveCondition::ToolAttached(p.card(0)?)),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンに「{card_name}」がついている
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 どく）
    Entry {
        key: "このポケモンに「{card_name}」がついているなら、\
              自分の番に1回使える。おたがいのバトルポケモンを、それぞれどくにする。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::You),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                ]))
                .when(Cond::Or(vec![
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
                ])),
            ))
        },
    },
    // 全体 このポケモンに「ポケモンのどうぐ」がついているなら、おたがいの場・手札・トラッシュのカードに書かれている特性（「ダストオキシン」をのぞく）は、すべてなくなる。
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、\
              おたがいの場・手札・トラッシュのカードに書かれている特性（「ダストオキシ\
              ン」をのぞく）は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .except_skill(ability_named("ダストオキシン")?),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::AnyToolAttached),
                Passive::new(
                    Recipients::Players(Whose::Both),
                    ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::ExceptSkill(
                        ability_named("ダストオキシン")?,
                    )),
                )
                .only_while(PassiveCondition::AnyToolAttached),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに「ポケモンのどうぐ」がついている ＋ 句 相手は手札から「ACE SPEC」のカードを出して使えない。
    Entry {
        key: "このポケモンに「ポケモンのどうぐ」がついているなら、\
              相手は手札から「ACESPEC」のカードを出して使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Opponent),
                    ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
                )
                .only_while(PassiveCondition::AnyToolAttached),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンについているエネルギーが{n}個以下（値 2） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンについているエネルギーが2個以下なら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::AtMost(2)),
                    ),
                ),
            ]))
        },
    },
    // 句 このポケモンについている{type}エネルギー1個につき、このポケモンの最大HPは「＋{n}」される。（値 闘、40）
    Entry {
        key: "このポケモンについている闘エネルギー1個につき、\
              このポケモンの最大HPは「＋40」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(40))
                    .per(PassiveCount::EnergiesOnThis(EnergyType::Fighting)),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンにエネルギーがついていない ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンにエネルギーがついていないなら、\
              このポケモンのにげるために必要なエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::NotAttached),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンにエネルギーがついていない ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンにエネルギーがついていないなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::NotAttached),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンにエネルギーがついていない ＋ 句 このポケモンはにげるためのエネルギーが、すべてなくなる。
    Entry {
        key: "このポケモンにエネルギーがついていないなら、\
              このポケモンはにげるためのエネルギーが、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::NotAttached),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンにエネルギーがついている ＋ 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "このポケモンにエネルギーがついているなら、\
              このポケモンが受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(EnergyFilter::Attached),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンにエネルギーがついている ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンにエネルギーがついているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::Attached),
                    ),
                ),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンにエネルギーがついている
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このポケモンにエネルギーがついているなら、自分の番に1回使える。\
              自分の山札から進化ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfStage(Stage::Stage1),
                        CardFilter::PokemonOfStage(Stage::Stage2),
                        CardFilter::PokemonOfStage(Stage::VMax),
                        CardFilter::PokemonOfStage(Stage::VStar),
                    ]),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::Compare(Expr::Energies(Target::This), Cmp::Ge, n(1))),
            ))
        },
    },
    // 規則 〜なら、：このポケモンにダメカンが{n}個以上のっている（値 2） ＋ 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 120）
    Entry {
        key: "このポケモンにダメカンが2個以上のっているなら、\
              このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+120」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(120),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .in_state(FieldState::CountersAtLeast(2)),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンにダメカンがのっている ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンにダメカンがのっているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .in_state(FieldState::CountersAtLeast(1)),
                    ),
                ),
            ]))
        },
    },
    // 全体 このポケモンにダメカンがのっているなら、相手の番の終わりに、コインを1回投げる。ウラなら、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "このポケモンにダメカンがのっているなら、相手の番の終わりに、\
              コインを1回投げる。\
              ウラなら、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどして切る。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Opponent),
                effect: Effect::when(
                    Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Not(Box::new(Cond::heads(Var(0)))),
                            Effect::seq([
                                Effect::CollectPokemon {
                                    target: Target::This,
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
                    ]),
                ),
            }))
        },
    },
    // 全体 このポケモンに{type}エネルギーがついているなら、このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。オモテなら、このポケモンはそのダメージを受けない。（値 悪）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、\
              このポケモンがワザのダメージを受けるとき、自分はコインを1回投げる。\
              オモテなら、このポケモンはそのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AvoidAttackDamageOnHeads)
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Darkness,
                                count: 1,
                            },
                        ),
                    )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、\
              このポケモンが受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -20,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Darkness,
                            count: 1,
                        },
                    ),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪） ＋ 句 このポケモンの最大HPは「＋{n}」され、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 100、100）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、\
              このポケモンの最大HPは「＋100」され、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+100」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(100)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Darkness,
                                count: 1,
                            },
                        ),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(100),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Darkness,
                            count: 1,
                        },
                    ),
                )),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 悪）
    // 句 自分の場のポケモン1匹にのっているダメカンを{n}個まで選び、相手の場のポケモン1匹にのせ替える。（値 3）
    Entry {
        key: "このポケモンに悪エネルギーがついているなら、自分の番に1回使える。\
              自分の場のポケモン1匹にのっているダメカンを3個まで選び、\
              相手の場のポケモン1匹にのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::move_damage_counters(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    3,
                    [Var(0), Var(1), Var(2)],
                ))
                .when(Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Darkness),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーが{n}個以上ついている（値 水、3） ＋ 句 このポケモンの最大HPは「＋{n}」される。（値 150）
    Entry {
        key: "このポケモンに水エネルギーが3個以上ついているなら、\
              このポケモンの最大HPは「150」大きくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(150)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Water,
                                count: 3,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 水） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンに水エネルギーがついているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Water,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 炎） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンに炎エネルギーがついているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Fire,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 このポケモンの最大HPは「＋{n}」される。（値 100）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、\
              このポケモンの最大HPは「＋100」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(100)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::Special),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに特殊エネルギーがついている ＋ 句 このポケモンは最大HPが「＋{n}」される。（値 150）
    Entry {
        key: "このポケモンに特殊エネルギーがついているなら、\
              このポケモンは最大HPが「＋150」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(150)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .with_energy(EnergyFilter::Special),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーが{n}個以上ついている（値 草、6） ＋ 句 このポケモンは最大HPが「＋{n}」される。（値 250）
    Entry {
        key: "このポケモンに草エネルギーが6個以上ついているなら、\
              このポケモンは最大HPが「＋250」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(250)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Grass,
                                count: 6,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 草） ＋ 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "このポケモンに草エネルギーがついているなら、\
              このポケモンが受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Grass,
                            count: 1,
                        },
                    ),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 草） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンに草エネルギーがついているなら、\
              このポケモンのにげるために必要なエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Grass,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 草）
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のポケモン1匹）
    Entry {
        key: "このポケモンに草エネルギーがついているなら、自分の番に1回使える。\
              自分のポケモン1匹のHPを「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::Compare(
                    Expr::EnergiesOf(Target::This, EnergyType::Grass),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 超） ＋ 句 このポケモンが受けるワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "このポケモンに超エネルギーがついているなら、\
              このポケモンが受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -20,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Psychic,
                            count: 1,
                        },
                    ),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 超） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンに超エネルギーがついているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Psychic,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 超） ＋ 句 このポケモンの弱点は、すべてなくなる。
    Entry {
        key: "このポケモンに超エネルギーがついているなら、\
              このポケモンの弱点はなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Psychic,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーが{n}個以上ついている（値 鋼、3） ＋ 句 このポケモンの最大HPは「＋{n}」される。（値 100）
    Entry {
        key: "このポケモンに鋼エネルギーが3個以上ついているなら、\
              このポケモンの最大HPは「＋100」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(100)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Metal,
                                count: 3,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 鋼） ＋ 句 このポケモンのタイプは、{type}と{type}の2つになる。（値 闘、鋼）
    Entry {
        key: "このポケモンに鋼エネルギーがついているなら、このポケモンのタイプは、\
              闘と鋼の2つになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fighting),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Metal,
                            count: 1,
                        },
                    ),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Metal),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).with_energy(
                        EnergyFilter::AtLeast {
                            energy_type: EnergyType::Metal,
                            count: 1,
                        },
                    ),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 鋼） ＋ 句 このポケモンの弱点は、すべてなくなる。
    Entry {
        key: "このポケモンに鋼エネルギーがついているなら、\
              このポケモンの弱点はなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Metal,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 闘） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンに闘エネルギーがついているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Fighting,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンに{type}エネルギーがついている（値 雷） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "このポケモンに雷エネルギーがついているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).with_energy(
                            EnergyFilter::AtLeast {
                                energy_type: EnergyType::Lightning,
                                count: 1,
                            },
                        ),
                    ),
                ),
            ]))
        },
    },
    // 句 このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、きぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "このポケモンのHPがまんたんの状態で、\
              このポケモンがワザのダメージを受けてきぜつするとき、きぜつせず、\
              残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SurviveAttack {
                    full_hp: true,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 全体 このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "このポケモンのHPがまんたんの状態で、\
              このポケモンがワザのダメージを受けてきぜつするとき、\
              このポケモンはきぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SurviveAttack {
                    full_hp: true,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 句 このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、きぜつせず、残りHPが「10」の状態で場に残る。
    Entry {
        key: "このポケモンのHPがまんたんの状態で、\
              ワザのダメージを受けてきぜつする場合、このポケモンはきぜつせず、\
              残りHPが「10」の状態で場に残る。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SurviveAttack {
                    full_hp: true,
                    when: DamageCondition::Always,
                },
            )]))
        },
    },
    // 全体 このポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 8）
    Entry {
        key: "このポケモンのHPがまんたんの状態で、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを8個のせる。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageFromOpponentsAtFullHp,
                },
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(8),
                },
            }))
        },
    },
    // 規則 〜なら、：このポケモンのHPがまんたんの状態 ＋ 句 このポケモンが相手のポケモンから受けるワザのダメージは「-{n}」される。（値 60）
    Entry {
        key: "このポケモンのHPがまんたんの状態なら、\
              このポケモンが相手のポケモンから受けるワザのダメージは「-60」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -60,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).in_state(FieldState::Undamaged),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンのHPがまんたんの状態 ＋ 句 このポケモンが相手のポケモンから受けるワザのダメージは「-{n}」される。（値 80）
    Entry {
        key: "このポケモンのHPがまんたんの状態なら、\
              このポケモンが相手のポケモンから受けるワザのダメージは「-80」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -80,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).in_state(FieldState::Undamaged),
                )),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンのHPがまんたんの状態 ＋ 句 このポケモンが相手のポケモンから受けるワザのダメージは「-{n}」される。（値 90）
    Entry {
        key: "このポケモンのHPがまんたんの状態なら、\
              このポケモンが相手のポケモンから受けるワザのダメージは「-90」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -90,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).in_state(FieldState::Undamaged),
                )),
            ]))
        },
    },
    // 句 このポケモンについている{type}エネルギー1個につき、このポケモンの最大HPは「＋{n}」される。（値 鋼、20）
    Entry {
        key: "このポケモンの最大HPは、\
              このポケモンについている鋼エネルギー1個につき「20」大きくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(20))
                    .per(PassiveCount::EnergiesOnThis(EnergyType::Metal)),
            ]))
        },
    },
    // 句 このポケモンについている{type}エネルギー1個につき、このポケモンの最大HPは「＋{n}」される。（値 闘、20）
    Entry {
        key: "このポケモンの最大HPは、\
              このポケモンについている闘エネルギー1個につき「20」大きくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(20))
                    .per(PassiveCount::EnergiesOnThis(EnergyType::Fighting)),
            ]))
        },
    },
    // 規則 〜なら、：このポケモンの残りHPが「{n}」以下（値 100） ＋ 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 80）
    Entry {
        key: "このポケモンの残りHPが「100」以下なら、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+80」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(80),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .in_state(FieldState::RemainingHpAtMost(Hp(100))),
                )),
            ]))
        },
    },
    // 全体 このポケモンの残りHPが「{n}」以下なら、自分の番に1回使える。自分の山札から「{card_name}（『ポケモンex』をふくむ）」を1枚選び、この「{card_name}」にのせて進化させる。そして山札を切る。（値 30）
    Entry {
        key: "このポケモンの残りHPが「30」以下なら、自分の番に1回使える。\
              自分の山札から「{card_name}（『ポケモンex』をふくむ）」を1\
              枚選び、この「{card_name}」にのせて進化させる。\
              そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AnyOf(vec![
                            CardFilter::SameName(p.card(0)?),
                            CardFilter::SameName(p.card(0)?),
                        ]),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]))
                .when(Cond::Matches(
                    Target::This,
                    PokemonFilter::RemainingHpAtMost(Hp(30)),
                )),
            ))
        },
    },
    // 全体 このポケモンは、「{card_name}」から進化する「ポケモンex」を手札から出して、このポケモンにのせて進化できる。（最初の自分の番や、出したばかりの番には進化できない。）
    Entry {
        key: "このポケモンは、\
              「{card_name}」から進化する「ポケモンex」を手札から出して、\
              このポケモンにのせて進化できる。\
              （最初の自分の番や、出したばかりの番には進化できない。）",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::EvolvesFromHandAs {
                    name: p.card(0)?,
                    into: CardTag::Ex,
                },
            )]))
        },
    },
    // 全体 このポケモンは、「ポケモンのどうぐ」を{n}枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）（値 2）
    Entry {
        key: "このポケモンは、「ポケモンのどうぐ」を2枚までつけられる。\
              （この特性がなくなったとき、\
              自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::ToolCapacity(2),
            )]))
        },
    },
    // 全体 このポケモンは、「ポケモンのどうぐ」を{n}枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）（値 4）
    Entry {
        key: "このポケモンは、「ポケモンのどうぐ」を4枚までつけられる。\
              （この特性がなくなったとき、\
              自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::ToolCapacity(4),
            )]))
        },
    },
    // 全体 このポケモンは、このポケモンについている基本エネルギーと同じタイプになる。（2種類以上のタイプの基本エネルギーがついているなら、それぞれのタイプになる。）
    Entry {
        key: "このポケモンは、\
              このポケモンについている基本エネルギーと同じタイプになる。\
              （2種類以上のタイプの基本エネルギーがついているなら、\
              それぞれのタイプになる。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::TypesOfOwnBasicEnergy,
            )]))
        },
    },
    // 句 このポケモンは、ついているエネルギーが{n}個以下の相手のポケモンから、ワザのダメージを受けない。（値 2）
    Entry {
        key: "このポケモンは、ついているエネルギーが2個以下の相手のポケモンから、\
              ワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::EnergiesAtMost(2)),
            )]))
        },
    },
    // 句 このポケモンは、バトル場にいるかぎり、最初の自分の番や、出したばかりの番でも進化できる。
    Entry {
        key: "このポケモンは、バトル場にいるかぎり、最初の自分の番や、\
              出したばかりの番でも進化できる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::EvolveAnyTurn).only_while(
                    PassiveCondition::Holder(FieldFilter::new(Whose::Own, Position::Active)),
                ),
            ]))
        },
    },
    // 句 このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。
    Entry {
        key: "このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::Always),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 句 このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージや効果を受けない。
    Entry {
        key: "このポケモンは、ベンチにいるかぎり、\
              相手のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 句 このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージを受けない。
    Entry {
        key: "このポケモンは、ベンチにいるかぎり、\
              相手のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Bench,
                ))),
            ]))
        },
    },
    // 句 このポケモンは、ワザを2回連続で使える。
    // 規則 注記 （1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）
    Entry {
        key: "このポケモンは、ワザを2回連続で使える。\
              （1回目のワザで相手のバトルポケモンがきぜつしたなら、\
              次のバトルポケモンが出たあと、2回目のワザを使う。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::AttackTwice { own_only: false },
            )]))
        },
    },
    // 全体 このポケモンは、ワザを2回連続で使える。（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のポケモンがバトル場に出たあと、2回目のワザを使う。）
    Entry {
        key: "このポケモンは、ワザを2回連続で使える。\
              （1回目のワザで相手のバトルポケモンがきぜつしたなら、\
              次のポケモンがバトル場に出たあと、2回目のワザを使う。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::AttackTwice { own_only: false },
            )]))
        },
    },
    // 句 このポケモンは、先攻プレイヤーの最初の番でも、ワザが使える。
    Entry {
        key: "このポケモンは、先攻プレイヤーの最初の番でも、ワザが使える。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::AttackOnFirstTurn,
            )]))
        },
    },
    // 句 このポケモンは、場にいるかぎりもとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ。
    // 規則 注記 （2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）
    Entry {
        key: "このポケモンは、場にいるかぎりもとのタイプに加え、\
              自分のベンチポケモン全員と同じタイプも持つ。\
              （2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::AddTypesOfOwnBench,
            )]))
        },
    },
    // 句 このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。（値 炎、闘）
    Entry {
        key: "このポケモンは、場にいるかぎり炎と闘の2つのタイプになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fire),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fighting),
                ),
            ]))
        },
    },
    // 句 このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。（値 草、炎）
    Entry {
        key: "このポケモンは、場にいるかぎり草と炎の2つのタイプになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Grass),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fire),
                ),
            ]))
        },
    },
    // 句 このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。（値 超、悪）
    Entry {
        key: "このポケモンは、場にいるかぎり超と悪の2つのタイプになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Psychic),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Darkness),
                ),
            ]))
        },
    },
    // 句 このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。（値 超、闘）
    Entry {
        key: "このポケモンは、場にいるかぎり超と闘の2つのタイプになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Psychic),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fighting),
                ),
            ]))
        },
    },
    // 句 このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。（値 闘、超）
    Entry {
        key: "このポケモンは、場にいるかぎり闘と超の2つのタイプになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Fighting),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Psychic),
                ),
            ]))
        },
    },
    // 句 このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。（値 雷、鋼）
    Entry {
        key: "このポケモンは、場にいるかぎり雷と鋼の2つのタイプになる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Lightning),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AddType(EnergyType::Metal),
                ),
            ]))
        },
    },
    // 句 このポケモンは、後攻プレイヤーの最初の番なら、出したばかりでも進化できる。
    Entry {
        key: "このポケモンは、後攻プレイヤーの最初の番なら、\
              出したばかりでも進化できる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::EvolveAnyTurn)
                    .only_while(PassiveCondition::SecondPlayersFirstTurn),
            ]))
        },
    },
    // 句 このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。
    Entry {
        key: "このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::EvolveAnyTurn,
            )]))
        },
    },
    // 句 このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。
    Entry {
        key: "このポケモンは、最初の自分の番や出したばかりの番でも進化できる。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::EvolveAnyTurn,
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージや効果を受けない。（値 特性を持つポケモン）
    Entry {
        key: "このポケモンは、\
              特性を持つ相手のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithAbility),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithAbility),
                ),
            ]))
        },
    },
    // 句 このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。
    Entry {
        key: "このポケモンは、特殊エネルギーがついている相手のポケモンから、\
              ワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithSpecialEnergy),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithSpecialEnergy),
                ),
            ]))
        },
    },
    // 全体 このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。
    Entry {
        key: "このポケモンは、特殊エネルギーがついている相手のポケモンから、\
              ワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithSpecialEnergy),
            )]))
        },
    },
    // 句 このポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。
    Entry {
        key: "このポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、\
              その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Item),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                ),
            ]))
        },
    },
    // 句 このポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。
    Entry {
        key: "このポケモンは、相手が手札からサポートを出して使ったとき、\
              その効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
            )]))
        },
    },
    // 句 このポケモンは、相手の「TAGTEAM」「ウルトラビースト」と、特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。
    Entry {
        key: "このポケモンは、相手の「TAGTEAM」「ウルトラビースト」と、\
              特殊エネルギーがついている相手のポケモンから、\
              ワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::TagTeam,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::UltraBeast,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithSpecialEnergy),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::TagTeam,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::UltraBeast,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithSpecialEnergy),
                ),
            ]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージや効果を受けない。（値 「テラスタル」のポケモン）
    Entry {
        key: "このポケモンは、\
              相手の「テラスタル」のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::Terastal,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::Terastal,
                    )),
                ),
            ]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージや効果を受けない。（値 「ポケモンGX・EX」）
    Entry {
        key: "このポケモンは、\
              相手の「ポケモンGX・EX」からワザのダメージや効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::GxOrOldEx,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::GxOrOldEx,
                    )),
                ),
            ]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 「ポケモンVMAX」）
    Entry {
        key: "このポケモンは、相手の「ポケモンVMAX」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(CardTag::VMax)),
            )]))
        },
    },
    // 全体 このポケモンは、相手の「ポケモンVMAX」（「{card_name}」をのぞく）からワザのダメージを受けない。
    Entry {
        key: "このポケモンは、\
              相手の「ポケモンVMAX」（「{card_name}」をのぞく）からワザ\
              のダメージを受けない。",
        build: |p| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTagExcept(
                    CardTag::VMax,
                    p.card(0)?,
                )),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 「ポケモンV」）
    Entry {
        key: "このポケモンは、相手の「ポケモンV」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(CardTag::V)),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 「ポケモンV・GX」）
    Entry {
        key: "このポケモンは、相手の「ポケモンV・GX」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::VOrGx,
                )),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 「ポケモンex」）
    Entry {
        key: "このポケモンは、相手の「ポケモンex」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(CardTag::Ex)),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 「ポケモンex・V」）
    Entry {
        key: "このポケモンは、相手の「ポケモンex・V」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::ExOrV,
                )),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 「メガシンカex」）
    Entry {
        key: "このポケモンは、相手の「メガシンカex」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                    CardTag::MegaEx,
                )),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 たねポケモンの「ポケモンex」）
    Entry {
        key: "このポケモンは、\
              相手のたねポケモンの「ポケモンex」からワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::BasicWithTag(
                    CardTag::Ex,
                )),
            )]))
        },
    },
    // 全体 このポケモンは、相手のポケモンから「{n}」以上のワザのダメージを受けない。（値 200）
    Entry {
        key: "このポケモンは、\
              相手のポケモンから「200」以上のワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageOf {
                    size: DamageSize::AtLeast(200),
                    when: DamageCondition::OpponentsPokemon,
                },
            )]))
        },
    },
    // 句 このポケモンは、相手のポケモンから特性の効果を受けない。
    Entry {
        key: "このポケモンは、相手のポケモンから特性の効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoOpponentsAbilityEffects,
            )]))
        },
    },
    // 句 このポケモンは、相手のポケモンが使うワザの効果を受けない。
    Entry {
        key: "このポケモンは、相手のポケモンが使うワザの効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
            )]))
        },
    },
    // 全体 このポケモンは、相手のワザや特性の効果を受けない。
    Entry {
        key: "このポケモンは、相手のワザや特性の効果を受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoOpponentsEffects,
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けず、{condition}にならない。（値 やけど、炎ポケモン）
    Entry {
        key: "このポケモンは、相手の炎ポケモンからワザのダメージを受けず、\
              やけどにならない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::OfType(
                        EnergyType::Fire,
                    )),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoCondition(ConditionImmunity::Only(
                        SpecialCondition::Burned,
                    )),
                ),
            ]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 炎ポケモン）
    Entry {
        key: "このポケモンは、相手の炎ポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::OfType(
                    EnergyType::Fire,
                )),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 特性を持つポケモン）
    Entry {
        key: "このポケモンは、相手の特性を持つポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithAbility),
            )]))
        },
    },
    // 句 このポケモンは、相手の{attacker}からワザのダメージを受けない。（値 雷ポケモン）
    Entry {
        key: "このポケモンは、相手の雷ポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::OfType(
                    EnergyType::Lightning,
                )),
            )]))
        },
    },
    // 全体 このポケモンは、自分のトラッシュにあるたねポケモン（「ルールを持つポケモン」をのぞく）が持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］
    Entry {
        key: "このポケモンは、\
              自分のトラッシュにあるたねポケモン（「ルールを持つポケモン」をのぞく）が\
              持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::UseAttacksOf(AttackLender::OwnDiscardedBasics),
            )]))
        },
    },
    // 句 このポケモンは、自分のベンチポケモンが持つワザを、すべて使える。
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このポケモンは、自分のベンチポケモンが持つワザを、すべて使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::UseAttacksOf(AttackLender::OwnBench),
            )]))
        },
    },
    // 全体 このポケモンは、自分の場のたねポケモンが持つワザをすべて使える。［ワザを使うためのエネルギーは必要。］
    Entry {
        key: "このポケモンは、自分の場のたねポケモンが持つワザをすべて使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::UseAttacksOf(AttackLender::OwnBasics),
            )]))
        },
    },
    // 句 このポケモンは{condition}にならない。（値 こんらん）
    Entry {
        key: "このポケモンはこんらんにならない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoCondition(ConditionImmunity::Only(SpecialCondition::Confused)),
            )]))
        },
    },
    // 句 このポケモンは{condition}にならない。（値 ねむり）
    Entry {
        key: "このポケモンはねむりにならない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoCondition(ConditionImmunity::Only(SpecialCondition::Asleep)),
            )]))
        },
    },
    // 句 このポケモンは{condition}にならない。（値 マヒ）
    Entry {
        key: "このポケモンはマヒにならない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoCondition(ConditionImmunity::Only(SpecialCondition::Paralyzed)),
            )]))
        },
    },
    // 句 このポケモンは{type}ポケモンから、ワザのダメージを受けない。（値 無色）
    Entry {
        key: "このポケモンは無色ポケモンから、ワザのダメージを受けない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackDamageFrom(AttackerKind::OfType(EnergyType::Colorless)),
            )]))
        },
    },
    // 句 このポケモンは特殊状態にならない。
    Entry {
        key: "このポケモンは特殊状態にならない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoCondition(ConditionImmunity::All),
            )]))
        },
    },
    // 全体 このポケモンがベンチにいるなら、自分の番に1回使える。このポケモンを自分のバトルポケモンと入れ替える。
    Entry {
        key: "このポケモンを自分のバトルポケモンと入れ替える。\
              この特性は、このポケモンがベンチにいるなら、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]))
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の山札の下にもどす。
    Entry {
        key: "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードを、自分の山札の下にもどす。",
        build: |_| {
            Ok(activated_in_discard(UseEffect::new(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::ThisCard,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ]))))
        },
    },
    // 全体 この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の手札にもどす。
    Entry {
        key: "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードを、自分の手札にもどす。",
        build: |_| {
            Ok(activated_in_discard(UseEffect::new(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::ThisCard,
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 全体 この特性は、このカードが手札にあるなら、自分の番に1回使える。自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。その後、このカードをトラッシュする。（値 10）
    Entry {
        key: "この特性は、このカードが手札にあるなら、自分の番に1回使える。\
              自分のバトルポケモンのHPを「10」回復し、特殊状態も1つ回復する。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(activated_in_hand(
                UseEffect::new(Effect::seq([
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(10),
                    },
                    Effect::RecoverCondition {
                        target: Target::Active(PlayerSpec::You),
                        condition: None,
                    },
                ]))
                .when(Cond::Or(vec![
                    Cond::Compare(
                        Expr::DamageCounters(Target::Active(PlayerSpec::You)),
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::InCondition(Target::Active(PlayerSpec::You), None),
                ]))
                .cost(UseCost::DiscardThis),
            ))
        },
    },
    // 全体 この特性は、このカードを手札からベンチに出したとき、1回使える。自分のトラッシュからポケモン（「{card_name}」をのぞく）を{n}枚選び、相手に見せてから、手札に加える。（値 2）
    Entry {
        key: "この特性は、このカードを手札からベンチに出したとき、1回使える。\
              自分のトラッシュからポケモン（「{card_name}」をのぞく）を2枚\
              選び、相手に見せてから、手札に加える。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "この特性は、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から「サポート」を1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のポケモン{n}匹と、ついているすべてのカードを、相手の山札にもどして切る。（値 1）
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              コインを1回投げオモテなら、相手のポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、相手の山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(2),
                    },
                    Effect::when(
                        Cond::heads(Var(2)),
                        Effect::seq([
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
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをどくとこんらんにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::gust_opponent(Var(0)),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              相手のポケモン全員についている「ポケモンのどうぐ」をすべてトラッシュする\
              。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              相手の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(0),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「{card_name}」を1枚選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck(
                    CardFilter::SameName(p.card(0)?),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "この特性は、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を2枚引く。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
            )))
        },
    },
    // 全体 この特性は、自分の手札から「プラズマエネルギー」をこのポケモンにつけるたび、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。
    Entry {
        key: "この特性は、\
              自分の手札から「プラズマエネルギー」をこのポケモンにつけるたび、\
              1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::EnergyAttachedNamed(name_part("プラズマエネルギー")?),
                Effect::gust_opponent(Var(0)),
            )))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 3）
    Entry {
        key: "この特性は、自分の番に1回使えて、使ったなら、\
              このポケモンをきぜつさせる。\
              ダメカン3個を、相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::distribute_damage_counters(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    n(3),
                    Var(0),
                ))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：この番、手札から「{card_name}」を出して使っていた
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 8）
    Entry {
        key: "この番、手札から「{card_name}」を出して使っていたなら、\
              自分の番に1回使える。自分の手札が8枚になるように、山札を引く。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(8),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })
                .when(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                )),
            ))
        },
    },
    // 全体 この番、自分の手札から「{card_name}」を出して使っていたなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。
    Entry {
        key: "この番、自分の手札から「{card_name}」を出して使っていたなら、\
              このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoAttackCost)
                    .only_while(PassiveCondition::PlayedThisTurn(p.card(0)?)),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：この番に、手札から「{card_name}」を出して使っていた
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "この番に、手札から「{card_name}」を出して使っていたなら、\
              自分の番に1回使える。\
              自分の山札から「基本雷エネルギー」を2枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::SameName(p.card(0)?),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。\
              この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、自分のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のバトルポケモンをねむりにする。\
              ウラなら、自分のバトルポケモンをねむりにする。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                            Target::Active(PlayerSpec::You),
                            SpecialCondition::Asleep,
                        ),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを「{n}」回復する。（値 30、自分のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のバトルポケモンのHPを「30」回復する。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(
                        Cond::heads(Var(1)),
                        Effect::Heal {
                            target: Target::Active(PlayerSpec::You),
                            amount: n(30),
                        },
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の場のポケモン{n}匹から進化するカードを、自分の山札から{n}枚選び、そのポケモンにのせて進化させる（この番、出したばかりのポケモンでも進化できる）。（値 1、1）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の場のポケモン1匹から進化するカードを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させる（この番、\
              出したばかりのポケモンでも進化できる）。そして山札を切る。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 3）
    Entry {
        key: "ダメカン3個を、相手のポケモンに好きなようにのせる。\
              この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::distribute_damage_counters(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    n(3),
                    Var(0),
                ))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 全体 ポケモンチェックのたび、このポケモンのHPを「{n}」回復する。（値 10）
    Entry {
        key: "ポケモンチェックのたび、このポケモンのHPを「10」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::Heal {
                    target: Target::This,
                    amount: n(10),
                },
            }))
        },
    },
    // 全体 ポケモンチェックのたび、このポケモンのHPを「{n}」回復する。（値 20）
    Entry {
        key: "ポケモンチェックのたび、このポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::Checkup,
                effect: Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            }))
        },
    },
    // 全体 ポケモンチェックのとき、このポケモンのねむりで投げるコインは{n}回になり、すべてオモテが出ないと回復しない。（値 2）
    Entry {
        key: "ポケモンチェックのとき、このポケモンのねむりで投げるコインは2回になり、\
              すべてオモテが出ないと回復しない。",
        build: |_| {
            Ok(passives(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SleepCoins(2),
            )]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：前の相手の番に、自分の{kind}がきぜつしていた（値 「ポケモンGX・EX」）
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "前の相手の番に、自分の「ポケモンGX・EX」がきぜつしていたなら、\
              自分の番に1回使える。\
              自分の山札にある好きなカードを2枚まで、手札に加える。そして山札を切る。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::KnockedOutLastTurnWhere {
                    player: PlayerSpec::You,
                    pokemon: PokemonFilter::WithTag(CardTag::GxOrOldEx),
                    when: KnockOutCondition::Any,
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：前の相手の番に、自分のポケモンがきぜつしていた
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "前の相手の番に、自分のポケモンがきぜつしていたなら、\
              自分の番に1回使える。自分の山札を3枚引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                })
                .when(Cond::KnockedOutLastTurn(PlayerSpec::You)),
            ))
        },
    },
    // 規則 〜なら、：場に「{card_name}」が出ている ＋ 句 このポケモンは、持っているワザを2回連続で使える。
    // 規則 注記 （1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）
    Entry {
        key: "場に「{card_name}」が出ているなら、このポケモンは、\
              持っているワザを2回連続で使える。\
              （1回目のワザで相手のバトルポケモンがきぜつしたなら、\
              次のバトルポケモンが出たあと、2回目のワザを使う。）",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AttackTwice { own_only: true },
                )
                .only_while(PassiveCondition::StadiumInPlay(p.card(0)?)),
            ]))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "場にスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost)
                    .only_while(PassiveCondition::AnyStadiumInPlay(Whose::Both)),
            ]))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 このポケモンの弱点は、すべてなくなる。
    Entry {
        key: "場にスタジアムが出ているなら、このポケモンの弱点は、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness)
                    .only_while(PassiveCondition::AnyStadiumInPlay(Whose::Both)),
            ]))
        },
    },
    // 規則 〜なら、：場にスタジアムが出ている ＋ 句 このポケモンはワザが使えない。
    Entry {
        key: "場にスタジアムが出ているなら、このポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::AnyStadiumInPlay(Whose::Both)),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：場にスタジアムが出ている
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    Entry {
        key: "場にスタジアムが出ているなら、自分の番に1回使える。\
              相手のバトルポケモンをどくにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 場に自分のスタジアムが出ているなら、このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "場に自分のスタジアムが出ているなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost)
                    .only_while(PassiveCondition::AnyStadiumInPlay(Whose::Own)),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：場に自分のスタジアムが出ている
    // 句 {who}のHPを「{n}」回復する。（値 50、このポケモン）
    Entry {
        key: "場に自分のスタジアムが出ているなら、自分の番に1回使える。\
              このポケモンのHPを「50」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Heal {
                    target: Target::This,
                    amount: n(50),
                })
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::StadiumOf(PlayerSpec::You),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：場に自分のスタジアムが出ている
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、やけど）
    Entry {
        key: "場に自分のスタジアムが出ているなら、自分の番に1回使える。\
              相手のバトルポケモンをどくとやけどにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Poisoned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Burned,
                    ),
                ]))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::StadiumOf(PlayerSpec::You),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 対戦準備でポケモンをバトル場に出すとき、このカードが手札にあるなら、ウラにしてバトル場に出してよい。
    Entry {
        key: "対戦準備でポケモンをバトル場に出すとき、このカードが手札にあるなら、\
              ウラにしてバトル場に出してよい。",
        build: |_| Ok(active_in_setup()),
    },
    // 規則 後攻プレイヤーの最初の自分の番にだけ1回使える。
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "後攻プレイヤーの最初の自分の番にだけ1回使える。\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ))
                .when(Cond::SecondPlayersFirstTurn),
            ))
        },
    },
    // 全体 手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "手札からこのポケモンにエネルギーをつけるたび、\
              このポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::RecoverConditions {
                    target: Target::This,
                },
            }))
        },
    },
    // 全体 手札からこのポケモンに{type}エネルギーをつけるたび、このポケモンのHPを「{n}」回復する。（値 水、20）
    Entry {
        key: "手札からこのポケモンに水エネルギーをつけるたび、\
              このポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyOfAttachedFromHand(EnergyType::Water),
                effect: Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            }))
        },
    },
    // 規則 最初の自分の番にだけ1回使える。
    // 句 自分の山札から、HPが「{n}」以下の{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 100、3、無色ポケモン）
    // 規則 そして山札を切る。
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "最初の自分の番にだけ1回使える。\
              自分の山札から、HPが「100」以下の無色ポケモンを3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::AllOf(vec![
                        CardFilter::PokemonOfType(EnergyType::Colorless),
                        CardFilter::HpAtMost(Hp(100)),
                    ]),
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::FirstTurnOf(PlayerSpec::You)),
            ))
        },
    },
    // 規則 最初の自分の番にだけ1回使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 6）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "最初の自分の番にだけ1回使える。\
              自分の手札をすべてトラッシュし、山札を6枚引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::FirstTurnOf(PlayerSpec::You)),
            ))
        },
    },
    // 句 相手がすでにとったサイド1枚につき、このポケモンの最大HPは「＋{n}」される。（値 50）
    Entry {
        key: "相手がすでにとったサイド1枚につき、\
              このポケモンの最大HPは「＋50」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(50))
                    .per(PassiveCount::PrizesTaken(Whose::Opponent)),
            ]))
        },
    },
    // 句 相手がすでにとったサイドの枚数ぶん、このポケモンが「{card_name}」を使うための無色エネルギーは少なくなる。
    Entry {
        key: "相手がすでにとったサイドの枚数ぶん、\
              このポケモンが「{card_name}」を使うための無色エネルギーは少な\
              くなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AttackCostOf {
                        attack: p.attack(0)?,
                        amount: -1,
                    },
                )
                .per(PassiveCount::PrizesTaken(Whose::Opponent)),
            ]))
        },
    },
    // 句 相手がすでにとったサイドの枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。
    Entry {
        key: "相手がすでにとったサイドの枚数ぶん、\
              このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1))
                    .per(PassiveCount::PrizesTaken(Whose::Opponent)),
            ]))
        },
    },
    // 全体 相手のサイドの残り枚数が{n}枚なら、自分の番に使える。相手のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。（値 1）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "相手のサイドの残り枚数が1枚なら、自分の番に使える。\
              相手のベンチポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、トラッシュする。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::PrizesRemaining(PlayerSpec::Opponent),
                    Cmp::Eq,
                    n(1),
                )),
            ))
        },
    },
    // 全体 相手のサイドの残り枚数が{n}枚以下なら、はたらく。このポケモンがいるかぎり、自分のベンチの「ポケモンV」全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。（値 2）
    Entry {
        key: "相手のサイドの残り枚数が2枚以下なら、はたらく。\
              このポケモンがいるかぎり、自分のベンチの「ポケモンV」全員は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Bench)
                            .tagged(TagFilter::With(CardTag::V)),
                    ),
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Prizes(PrizeCondition::OpponentsAtMost(2))),
            ]))
        },
    },
    // 全体 相手のサイドの残り枚数が{n}枚以下なら、このポケモンの最大HPは「{n}」大きくなる。（値 3、150）
    Entry {
        key: "相手のサイドの残り枚数が3枚以下なら、\
              このポケモンの最大HPは「150」大きくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(150))
                    .only_while(PassiveCondition::Prizes(PrizeCondition::OpponentsAtMost(3))),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 4）
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本闘エネルギー」）
    Entry {
        key: "相手のサイドの残り枚数が4枚以下なら、自分の番に1回使える。\
              自分のトラッシュから「基本闘エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::Compare(
                    Expr::PrizesRemaining(PlayerSpec::Opponent),
                    Cmp::Le,
                    n(4),
                )),
            ))
        },
    },
    // 全体 相手のトラッシュに、名前に「アクロマ」とつくカードがあるなら、このポケモンが「{card_name}」を使うためのエネルギーは、無色エネルギー{n}個になる。（値 1）
    Entry {
        key: "相手のトラッシュに、名前に「アクロマ」とつくカードがあるなら、\
              このポケモンが「{card_name}」を使うためのエネルギーは、\
              無色エネルギー1個になる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AttackCostBecomes {
                        attack: p.attack(0)?,
                        energy_type: EnergyType::Colorless,
                        count: 1,
                    },
                )
                .only_while(PassiveCondition::Discarded(
                    Whose::Opponent,
                    name_part("アクロマ")?,
                )),
            ]))
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。
    Entry {
        key: "相手のバトルポケモンが「ポケモンex」なら、このポケモンは、\
              最初の自分の番や、出したばかりの番でも進化できる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::EvolveAnyTurn).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Opponent, Position::Active)
                            .tagged(TagFilter::With(CardTag::Ex)),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手のバトル場にたねポケモンがいる ＋ 句 このポケモンはワザが使えない。
    Entry {
        key: "相手のバトル場にたねポケモンがいるなら、このポケモンはワザを使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::AtLeast {
                    filter: FieldFilter::new(Whose::Opponent, Position::Active)
                        .of_stage(Stage::Basic),
                    count: 1,
                }),
            ]))
        },
    },
    // 句 相手のベンチポケモンの数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。
    Entry {
        key: "相手のベンチポケモンの数ぶん、\
              このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).per(
                    PassiveCount::Pokemon(FieldFilter::new(Whose::Opponent, Position::Bench)),
                ),
            ]))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 相手のポケモンにのっているダメカンを{n}個選び、相手の別のポケモンにのせ替える。（値 1）
    Entry {
        key: "相手のポケモンにのっているダメカンを1個選び、\
              相手の別のポケモンにのせ替える。この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::Any,
                        },
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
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
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(2)),
                            count: Expr::Count(Var(1)),
                        },
                    ]),
                )),
            ))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンGX・EX」） ＋ 句 このポケモンがワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。（値 3）
    Entry {
        key: "相手の場に「ポケモンGX・EX」がいるなら、\
              このポケモンが使うワザに必要なエネルギーは、\
              無色エネルギー3個ぶん少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-3)).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::GxOrOldEx)),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンGX・EX」） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "相手の場に「ポケモンGX・EX」がいるなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::GxOrOldEx)),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンVMAX」） ＋ 句 このポケモンがワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。（値 3）
    Entry {
        key: "相手の場に「ポケモンVMAX」がいるなら、\
              このポケモンがワザを使うためのエネルギーは、\
              無色エネルギー3個ぶん少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-3)).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::VMax)),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンV」） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "相手の場に「ポケモンV」がいるなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::V)),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいる（値 「ポケモンex」） ＋ 句 このポケモンはにげるためのエネルギーが、すべてなくなる。
    Entry {
        key: "相手の場に「ポケモンex」がいるなら、\
              このポケモンはにげるためのエネルギーが、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::Ex)),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手の場に{kind}がいない（値 「ポケモンex・V」） ＋ 句 このポケモンはワザが使えない。
    Entry {
        key: "相手の場に「ポケモンex・V」がいないなら、\
              このポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::FewerThan {
                    filter: FieldFilter::new(Whose::Opponent, Position::Any)
                        .tagged(TagFilter::With(CardTag::ExOrV)),
                    count: 1,
                }),
            ]))
        },
    },
    // 句 相手の場の「プラズマ団」のポケモンの数ぶん、このポケモンが使うワザに必要な無色エネルギーは少なくなる。
    Entry {
        key: "相手の場にいる「プラズマ団」のポケモンの数ぶん、\
              このポケモンが使うワザに必要な無色エネルギーは少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).per(
                    PassiveCount::Pokemon(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::TeamPlasma)),
                    ),
                ),
            ]))
        },
    },
    // 句 相手の場の「いちげき」「れんげき」「フュージョン」のポケモンの数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。
    Entry {
        key: "相手の場の「いちげき」「れんげき」「フュージョン」のポケモンの数ぶん、\
              このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).per(
                    PassiveCount::Pokemon(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::SingleStrike)),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).per(
                    PassiveCount::Pokemon(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::RapidStrike)),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).per(
                    PassiveCount::Pokemon(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::FusionStrike)),
                    ),
                ),
            ]))
        },
    },
    // 句 相手の場の{kind}の数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。（値 「ポケモンV」）
    Entry {
        key: "相手の場の「ポケモンV」の数ぶん、\
              このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).per(
                    PassiveCount::Pokemon(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::V)),
                    ),
                ),
            ]))
        },
    },
    // 規則 〜なら、：相手の手札が{n}枚（値 4） ＋ 句 このポケモンはワザを使うための無色エネルギーが、すべてなくなる。
    Entry {
        key: "相手の手札が4枚なら、このポケモンはワザを使うための無色エネルギーが、\
              すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoColorlessAttackCost)
                    .only_while(PassiveCondition::Hand(HandCondition::OpponentsExactly(4))),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手の手札を見る。
    Entry {
        key: "相手の手札を見る。\
              この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]))
                .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 全体 相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュされたとき、相手の山札を上から{n}枚トラッシュする。（値 8）
    Entry {
        key: "相手の番に、\
              このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュ\
              されたとき、相手の山札を上から8枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DiscardedFromDeckByOpponent,
                effect: Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(8),
                    store: Var(0),
                },
            }))
        },
    },
    // 全体 相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で手札からトラッシュされたとき、相手の手札をすべてトラッシュする。
    Entry {
        key: "相手の番に、\
              このカードが相手のワザ・特性・グッズ・サポートの効果で手札からトラッシュ\
              されたとき、相手の手札をすべてトラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::DiscardedFromHandByOpponent,
                effect: Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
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
            }))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：このポケモンがバトル場にいる
    // 句 相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。\
              この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::switch_opponent_active(Var(0)))
                    .when(Cond::IsActive(Target::This)),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手は相手自身の手札を、{n}枚になるようにトラッシュする。（値 4）
    Entry {
        key: "相手は相手自身の手札が4枚になるまで、手札をトラッシュする。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
            ))
        },
    },
    // 全体 自分のたねポケモンの「ポケモンV」が、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている基本エネルギーを{n}枚選び、自分の別のポケモンにつけ替える。（値 1）
    Entry {
        key: "自分のたねポケモンの「ポケモンV」が、\
              相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている基本エネルギーを1枚選び、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Field(Whose::Own),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::And(vec![
                        Cond::Matches(
                            Target::EventPokemon,
                            PokemonFilter::AllOf(PokemonTraits {
                                stage: Some(Stage::Basic),
                                tag: Some(CardTag::V),
                                ..PokemonTraits::default()
                            }),
                        ),
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::EventPokemon),
                                filter: CardFilter::BasicEnergy,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Cond::Compare(
                            Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                            Cmp::Ge,
                            n(2),
                        ),
                    ]),
                    optional(Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::EventPokemon,
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::EventPokemon),
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::Chosen(Var(2)),
                        },
                    ])),
                ),
            }))
        },
    },
    // 全体 自分のサイドの残り枚数が{n}枚・{n}枚・{n}枚なら、このポケモンはワザが使えない。（値 6、4、2）
    Entry {
        key: "自分のサイドの残り枚数が6枚・4枚・2枚なら、\
              このポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::Prizes(PrizeCondition::OwnExactly(6))),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::Prizes(PrizeCondition::OwnExactly(4))),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::Prizes(PrizeCondition::OwnExactly(2))),
            ]))
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 80）
    Entry {
        key: "自分のサイドの残り枚数が、相手より多いなら、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+80」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(80),
                )
                .only_while(PassiveCondition::MorePrizesRemaining),
            ]))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、雷エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから雷エネルギーを1枚選び、\
              自分のベンチポケモンにつける。この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 全体 自分のトラッシュに「スタジアム」が{n}枚以上あるなら、このポケモンがワザを使うためのエネルギーは、すべてなくなる。（値 8）
    Entry {
        key: "自分のトラッシュに「スタジアム」が8枚以上あるなら、\
              このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoAttackCost).only_while(
                    PassiveCondition::OwnDiscardedAtLeast(TrainerKind::Stadium, 8),
                ),
            ]))
        },
    },
    // 規則 〜なら、：自分のトラッシュに「ポケモンのどうぐ」が{n}枚以上ある（値 9） ＋ 句 このポケモンがワザを使うためのエネルギーは、すべてなくなる。
    Entry {
        key: "自分のトラッシュに「ポケモンのどうぐ」が9枚以上あるなら、\
              このポケモンが使うワザに必要なエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoAttackCost)
                    .only_while(PassiveCondition::OwnDiscardedAtLeast(TrainerKind::Tool, 9)),
            ]))
        },
    },
    // 句 自分のトラッシュにある「{card_name}」の枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。
    Entry {
        key: "自分のトラッシュにある「{card_name}」の枚数ぶん、\
              このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1))
                    .per(PassiveCount::Discarded(p.card(0)?)),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分のトラッシュに{cards}が1枚もない（値 サポート）
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、闘エネルギー、自分のポケモン）
    Entry {
        key: "自分のトラッシュにサポートが1枚もないなら、自分の番に1回使える。\
              自分のトラッシュから闘エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                ))
                .when(Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Supporter),
                    },
                    Cmp::Ge,
                    n(1),
                )))),
            ))
        },
    },
    // 全体 自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている{type}エネルギーを好きなだけ選び、このポケモンにつけ替える。（値 水）
    Entry {
        key: "自分のバトルポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている水エネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Own),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::Not(Box::new(Cond::IsActive(Target::This))),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::EventPokemon),
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                            selection: Selection::AnyNumber,
                            store: Var(0),
                        },
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ]),
                ),
            }))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分のバトルポケモンが特性「おまつりおんど」を持つポケモン
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分のバトルポケモンが特性「おまつりおんど」を持つポケモンなら、\
              自分の番に1回使える。\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::WithSkill(ability_named("おまつりおんど")?),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::switch_own_active(Var(0))
                        .and_then(Effect::switch_opponent_active(Var(1))),
                ),
            ))
        },
    },
    // 全体 自分のポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている{type}エネルギーを1枚選び、このポケモンにつけ替える。（値 雷）
    Entry {
        key: "自分のポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている雷エネルギーを1枚選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Field(Whose::Own),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::And(vec![
                            Cond::Matches(Target::EventPokemon, PokemonFilter::Other(Var(0))),
                            Cond::Compare(
                                Expr::CardsMatching {
                                    from: CardSource::Attached(Target::EventPokemon),
                                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
                        optional(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::EventPokemon),
                                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(1),
                                to: Target::This,
                            },
                        ])),
                    ),
                ]),
            }))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている「{card_name}」を{n}個選び、自分の別のポケモンにつけ替える。（値 1）
    Entry {
        key: "自分のポケモンについている「{card_name}」を1個選び、\
              自分の別のポケモンにつけ替える。この特性は、自分の番に何回でも使える。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::SameName(p.card(0)?),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、悪エネルギー）
    Entry {
        key: "自分のポケモンについている悪エネルギーを1個選び、\
              自分の別のポケモンにつけ替える。この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::EnergyOf(EnergyType::Darkness),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、鋼エネルギー）
    Entry {
        key: "自分のポケモンについている鋼エネルギーを1個選び、\
              自分の別のポケモンにつけ替える。この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::EnergyOf(EnergyType::Metal),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンにのっているダメカンを{n}個選び、自分の別のポケモンにのせ替える。（値 1）
    Entry {
        key: "自分のポケモンにのっているダメカンを1個選び、\
              自分の別のポケモンにのせ替える。この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                        },
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::seq([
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
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(2)),
                            count: Expr::Count(Var(1)),
                        },
                    ]),
                )),
            ))
        },
    },
    // 規則 〜なら、：自分のロストゾーンにカードが{n}枚以上ある（値 4） ＋ 句 このポケモンがワザを使うためのエネルギーは、すべてなくなる。
    Entry {
        key: "自分のロストゾーンにカードが4枚以上あるなら、\
              このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoAttackCost)
                    .only_while(PassiveCondition::OwnLostZoneAtLeast(4)),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の場に{kind}が{n}匹以上いる（値 2、、ワザ「ネコにこばん」を持つポケモン）
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の場に、ワザ「ネコにこばん」を持つポケモンが2匹以上いるなら、\
              自分の番に1回使える。自分の山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .when(Cond::Compare(
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::WithSkill(attack_named("ネコにこばん")?),
                    },
                    Cmp::Ge,
                    n(2),
                )),
            ))
        },
    },
    // 全体 自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」がいるなら、自分の番に1回使える。自分のトラッシュからエネルギーを{n}枚まで選び、自分のポケモン1匹につける。（値 3）
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」「{car\
              d_name}」「{card_name}」「{card_name}」がい\
              るなら、自分の番に1回使える。\
              自分のトラッシュからエネルギーを3枚まで選び、\
              自分のポケモン1匹につける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                        selection: Selection::UpTo(n(3)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChooseReceiver {
                                energy: Var(0),
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::Any,
                                store: Var(1),
                            },
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::Chosen(Var(1)),
                            },
                        ]),
                    ),
                ]))
                .when(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(2)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(3)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(4)?),
                    ),
                ])),
            ))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」がいる ＋ 句 このポケモンはワザを使うための無色エネルギーが、すべてなくなる。
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」「{car\
              d_name}」「{card_name}」がいるなら、\
              このポケモンはワザを使うための無色エネルギーが、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoColorlessAttackCost).only_while(
                    PassiveCondition::AllInPlay([
                        Some(p.card(0)?),
                        Some(p.card(1)?),
                        Some(p.card(2)?),
                        Some(p.card(3)?),
                    ]),
                ),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」「{card_name}」「{card_name}」がいる ＋ 句 このポケモンがワザを使うための無色エネルギーは、すべてなくなる。
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」「{car\
              d_name}」がいるなら、\
              このポケモンがワザを使うための無色エネルギーは、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoColorlessAttackCost).only_while(
                    PassiveCondition::AllInPlay([
                        Some(p.card(0)?),
                        Some(p.card(1)?),
                        Some(p.card(2)?),
                        None,
                    ]),
                ),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」「{card_name}」がいる ＋ 句 おたがいのポケモン全員の弱点は、すべて「×{n}」としてダメージ計算をする。（値 4）
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」がいるなら\
              、おたがいのポケモン全員の弱点は、\
              すべて「×4」としてダメージ計算をする。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::WeaknessTimes(4),
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    Some(p.card(1)?),
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」「{card_name}」がいる ＋ 句 {field}の弱点は、すべてなくなる。（値 自分のポケモン全員）
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」がいるなら\
              、自分のポケモン全員の弱点は、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoWeakness,
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    Some(p.card(1)?),
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の場に「{card_name}」「{card_name}」がいる
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本水エネルギー」）
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」がいるなら\
              、自分の番に1回使える。\
              自分の手札から「基本水エネルギー」を1枚選び、このポケモンにつける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の場に「{card_name}」「{card_name}」がいる
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本炎エネルギー」）
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」がいるなら\
              、自分の番に1回使える。\
              自分の手札から「基本炎エネルギー」を1枚選び、このポケモンにつける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の場に「{card_name}」「{card_name}」がいる
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本雷エネルギー」）
    Entry {
        key: "自分の場に「{card_name}」「{card_name}」がいるなら\
              、自分の番に1回使える。\
              自分の手札から「基本雷エネルギー」を1枚選び、このポケモンにつける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(1)?),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の場に「{card_name}」がいて、自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、「基本闘エネルギー」）
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 この特性は別の「{card_name}」を使った番は使えない。
    Entry {
        key: "自分の場に「{card_name}」がいて、自分の番に、\
              自分の手札から「基本闘エネルギー」を1枚トラッシュするなら、1回使える。\
              自分の山札を3枚引く。\
              この特性は別の「{card_name}」を使った番は使えない。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                })
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                ))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 {field}のHPは、回復しない。（値 おたがいのポケモン全員）
    Entry {
        key: "自分の場に「{card_name}」がいるなら、\
              おたがいのポケモン全員のHPは、回復しない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::NoHeal,
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 おたがいの場の{type}ポケモン（「ポケモンGX・EX」をのぞく）の特性は、すべてなくなる。（値 炎）
    Entry {
        key: "自分の場に「{card_name}」がいるなら、\
              おたがいの場の炎ポケモン（「ポケモンGX・EX」をのぞく）の特性は、\
              すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .of_type(EnergyType::Fire)
                            .tagged(TagFilter::Without(CardTag::GxOrOldEx)),
                    ),
                    ContinuousEffect::NegateAbilities,
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 このポケモンがワザを使うためのエネルギーは、すべてなくなる。
    Entry {
        key: "自分の場に「{card_name}」がいるなら、\
              このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoAttackCost).only_while(
                    PassiveCondition::AllInPlay([Some(p.card(0)?), None, None, None]),
                ),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。
    Entry {
        key: "自分の場に「{card_name}」がいるなら、このポケモンは、\
              最初の自分の番や、出したばかりの番でも進化できる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::EvolveAnyTurn).only_while(
                    PassiveCondition::AllInPlay([Some(p.card(0)?), None, None, None]),
                ),
            ]))
        },
    },
    // 全体 自分の場に「{card_name}」がいるなら、はたらく。このポケモンがいるかぎり、おたがいのバトルポケモンの弱点は「×{n}」で計算する。（値 3）
    Entry {
        key: "自分の場に「{card_name}」がいるなら、はたらく。\
              このポケモンがいるかぎり、\
              おたがいのバトルポケモンの弱点は「×3」で計算する。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Active)),
                    ContinuousEffect::WeaknessTimes(3),
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 全体 自分の場に「{card_name}」がいるなら、はたらく。このポケモンがいるかぎり、相手は手札からエネルギーをポケモンにつけるたび、そのポケモンにダメカンを{n}個のせる。この効果は、この特性を持つポケモンが何匹いても、重ならない。（値 2）
    Entry {
        key: "自分の場に「{card_name}」がいるなら、はたらく。\
              このポケモンがいるかぎり、\
              相手は手札からエネルギーをポケモンにつけるたび、\
              そのポケモンにダメカンを2個のせる。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p| {
            Ok(triggered_once(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Opponent)),
                effect: Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Effect::PlaceDamageCounters {
                        target: Target::EventPokemon,
                        count: n(2),
                    },
                ),
            }))
        },
    },
    // 全体 自分の場に「{card_name}」がいるなら、はたらく。このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。
    Entry {
        key: "自分の場に「{card_name}」がいるなら、はたらく。\
              このポケモンがいるかぎり、自分のポケモン全員は、\
              スタジアムの効果を受けない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoStadiumEffects,
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 {field}の抵抗力は、すべてなくなる。（値 相手のポケモン全員）
    Entry {
        key: "自分の場に「{card_name}」がいるなら、\
              相手のポケモン全員の抵抗力は、すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    ContinuousEffect::NoResistance,
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ])),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 自分の場の「{card_name}」と「{card_name}」が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 50）
    // 規則 注記 この効果は、この特性を持つポケモンが何匹いても、重ならない。
    Entry {
        key: "自分の場に「{card_name}」がいるなら、\
              自分の場の「{card_name}」と「{card_name}」が、\
              相手のポケモンから受けるワザのダメージは「-50」される。\
              この効果は、この特性を持つポケモンが何匹いても、重ならない。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(1)?),
                    ),
                    ContinuousEffect::DamageTaken {
                        amount: -50,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ]))
                .once(),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                    ContinuousEffect::DamageTaken {
                        amount: -50,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::AllInPlay([
                    Some(p.card(0)?),
                    None,
                    None,
                    None,
                ]))
                .once(),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の場に「{card_name}」がいる
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の場に「{card_name}」がいるなら、自分の番に1回使える。\
              自分の山札にある好きなカードを1枚、手札に加える。そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(0)?),
                )),
            ))
        },
    },
    // 全体 自分の場に「テラスタル」のポケモンがいるなら、このポケモンが「{card_name}」を使うためのエネルギーは、{type}エネルギー{n}個になる。（値 超、1）
    Entry {
        key: "自分の場に「テラスタル」のポケモンがいるなら、\
              このポケモンが「{card_name}」を使うためのエネルギーは、\
              超エネルギー1個になる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AttackCostBecomes {
                        attack: p.attack(0)?,
                        energy_type: EnergyType::Psychic,
                        count: 1,
                    },
                )
                .only_while(PassiveCondition::AtLeast {
                    filter: FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Terastal)),
                    count: 1,
                }),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に{type}ポケモンがいる（値 フェアリー） ＋ 句 このポケモンのにげるためのエネルギーは、すべてなくなる。
    Entry {
        key: "自分の場にフェアリーポケモンがいるなら、\
              このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::AtLeast {
                        filter: FieldFilter::new(Whose::Own, Position::Any)
                            .of_type(EnergyType::Fairy),
                        count: 1,
                    },
                ),
            ]))
        },
    },
    // 規則 〜なら、：自分の場に{type}タイプの「メガシンカex」がいる（値 悪） ＋ 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 120）
    Entry {
        key: "自分の場に悪タイプの「メガシンカex」がいるなら、\
              このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+120」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(120),
                )
                .only_while(PassiveCondition::AtLeast {
                    filter: FieldFilter::new(Whose::Own, Position::Any)
                        .of_type(EnergyType::Darkness)
                        .tagged(TagFilter::With(CardTag::MegaEx)),
                    count: 1,
                }),
            ]))
        },
    },
    // 規則 自分の番に何回でも使える。 ＋ 規則 〜なら、：自分の場に{kind}がいる（値 炎タイプの「メガシンカex」）
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、「基本炎エネルギー」、ベンチの炎ポケモン）
    Entry {
        key: "自分の場に炎タイプの「メガシンカex」がいるなら、\
              自分の番に何回でも使える。\
              自分の手札から「基本炎エネルギー」を1枚選び、\
              ベンチの炎ポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Fire),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfType(EnergyType::Fire),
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
                ))
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Fire),
                        tag: Some(CardTag::MegaEx),
                        ..PokemonTraits::default()
                    }),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の場に{kind}がいる（値 草タイプの「メガシンカex」）
    // 句 {who}のHPを「{n}」回復する。（値 60、自分のポケモン1匹）
    Entry {
        key: "自分の場に草タイプの「メガシンカex」がいるなら、自分の番に1回使える。\
              自分のポケモン1匹のHPを「60」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Grass),
                        tag: Some(CardTag::MegaEx),
                        ..PokemonTraits::default()
                    }),
                )),
            ))
        },
    },
    // 句 {field}が{n}匹以上のときにしか、このポケモンはワザが使えない。（値 4、自分の場の「ロケット団のポケモン」）
    Entry {
        key: "自分の場の「ロケット団のポケモン」が4匹以上のときにしか、\
              このポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::FewerThan {
                    filter: FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("ロケット団")?)),
                    count: 4,
                }),
            ]))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている「ポケモンのどうぐ」を{n}枚、手札にもどす。（値 1）
    Entry {
        key: "自分の場のポケモンについている「ポケモンのどうぐ」を1枚選び、\
              手札にもどす。この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ])),
            ))
        },
    },
    // 規則 〜なら、：自分の場のポケモンの数が{n}匹以下（値 4） ＋ 句 このポケモンはワザが使えない。
    Entry {
        key: "自分の場のポケモンの数が4匹以下なら、このポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::FewerThan {
                    filter: FieldFilter::new(Whose::Own, Position::Any),
                    count: 5,
                }),
            ]))
        },
    },
    // 全体 自分の場のポケモン全員が「フュージョン」のポケモンなら、はたらく。このポケモンがいるかぎり、相手の場の「ポケモンVMAX」全員の最大HPは、それぞれ「-{n}」される。（値 30）
    Entry {
        key: "自分の場のポケモン全員が「フュージョン」のポケモンなら、はたらく。\
              このポケモンがいるかぎり、\
              相手の場の「ポケモンVMAX」全員の最大HPは、\
              それぞれ「30」小さくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::With(CardTag::VMax)),
                    ),
                    ContinuousEffect::MaxHp(-30),
                )
                .only_while(PassiveCondition::FewerThan {
                    filter: FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::FusionStrike)),
                    count: 1,
                }),
            ]))
        },
    },
    // 全体 自分の場のポケモン全員が{type}タイプならはたらく。自分のベンチに出せる{type}ポケモンの数は{n}匹になり、別のタイプは場に出せない。（この特性がはたらかなくなったとき、ベンチが5匹になるまでトラッシュする。）（値 悪、悪、8）
    Entry {
        key: "自分の場のポケモン全員が悪タイプならはたらく。\
              自分のベンチに出せる悪ポケモンの数は8匹になり、\
              別のタイプは場に出せない。\
              （この特性がはたらかなくなったとき、\
              ベンチが5匹になるまでトラッシュする。）",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::Players(Whose::Own),
                    ContinuousEffect::BenchCapacity(8),
                )
                .only_while(PassiveCondition::FewerThan {
                    filter: FieldFilter::new(Whose::Own, Position::Any)
                        .except_type(EnergyType::Darkness),
                    count: 1,
                }),
                Passive::new(
                    Recipients::Players(Whose::Own),
                    ContinuousEffect::OnlyTypeInPlay(EnergyType::Darkness),
                )
                .only_while(PassiveCondition::FewerThan {
                    filter: FieldFilter::new(Whose::Own, Position::Any)
                        .except_type(EnergyType::Darkness),
                    count: 1,
                }),
            ]))
        },
    },
    // 全体 自分の山札から「プラズマ団」のカードを1枚選び、相手に見せて、手札に加える。そして山札を切る。この特性は、自分の番に1回使える。使ったなら、この番に同じ名前の特性は使えない。
    Entry {
        key: "自分の山札から「プラズマ団」のカードを1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。この特性は、自分の番に1回使える。\
              使ったなら、この番に同じ名前の特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::WithTag(CardTag::TeamPlasma),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ドラゴンポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からドラゴンポケモンを1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Dragon),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Pokemon,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の山札から{type}エネルギーを1枚選び、自分のポケモンにつける。その後、つけたポケモンにダメカンを{n}個のせる。そして山札を切る。（値 炎、1）
    Entry {
        key: "自分の山札から炎エネルギーを1枚選び、自分のポケモンにつける。\
              その後、つけたポケモンにダメカンを1個のせる。そして山札を切る。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                            Effect::PlaceDamageCounters {
                                target: Target::Chosen(Var(1)),
                                count: n(1),
                            },
                        ]),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の山札を1枚引く。この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 2、1）
    // 規則 注記 残りのカードは好きな順番に入れ替えて、山札の上にもどす。
    Entry {
        key: "自分の山札を上から2枚見て、その中から1枚選び、手札に加える。\
              残りのカードは、山札の上にもどす。この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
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
                        to: Destination::Hand,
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 2）
    Entry {
        key: "自分の山札を上から2枚見て、好きな順番に入れ替えて、山札の上にもどす。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(2),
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
                ])),
            ))
        },
    },
    // 全体 自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンの特殊状態をすべて回復する。
    Entry {
        key: "自分の手札からこのポケモンにエネルギーをつけるたび、\
              このポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::RecoverConditions {
                    target: Target::This,
                },
            }))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、水エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札から水エネルギーを1枚選び、自分のポケモンにつける。\
              この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、炎エネルギー、自分のポケモン）
    Entry {
        key: "自分の手札から炎エネルギーを1枚選び、自分のポケモンにつける。\
              この特性は、自分の番に何回でも使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                )),
            ))
        },
    },
    // 句 自分の手札が{n}枚以上のときにしか、このポケモンはワザが使えない。（値 10）
    Entry {
        key: "自分の手札が10枚以上のときにしか、このポケモンはワザが使えない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Attack),
                )
                .only_while(PassiveCondition::Hand(HandCondition::OwnFewerThan(10))),
            ]))
        },
    },
    // 規則 自分の番に1回使える。 ＋ 規則 〜なら、：自分の手札が1枚もない
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の手札が1枚もないなら、自分の番に1回使える。\
              自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .when(Cond::Not(Box::new(Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                )))),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 4）
    Entry {
        key: "自分の手札が4枚になるように、山札を引く。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(4),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            ))
        },
    },
    // 規則 〜なら、：自分の手札が{n}枚（値 5） ＋ 句 このポケモンがきぜつしても、相手はサイドをとれない。
    Entry {
        key: "自分の手札が5枚なら、このポケモンがきぜつしても、\
              相手はサイドをとれない。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any),
                )
                .only_while(PassiveCondition::Hand(HandCondition::OwnExactly(5))),
            ]))
        },
    },
    // 全体 自分の手札と相手の手札が同じ枚数なら、このポケモンが「{card_name}」を使うためのエネルギーは、すべてなくなる。
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、\
              このポケモンが「{card_name}」を使うためのエネルギーは、\
              すべてなくなる。",
        build: |p| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::AttackCostBecomes {
                        attack: p.attack(0)?,
                        energy_type: EnergyType::Colorless,
                        count: 0,
                    },
                )
                .only_while(PassiveCondition::Hand(HandCondition::Same)),
            ]))
        },
    },
    // 規則 〜なら、：自分の手札と相手の手札が同じ枚数 ＋ 句 このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 80）
    Entry {
        key: "自分の手札と相手の手札が同じ枚数なら、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+80」される。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(80),
                )
                .only_while(PassiveCondition::Hand(HandCondition::Same)),
            ]))
        },
    },
    // 全体 自分の手札の枚数が{n}枚なら、このポケモンがワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。（値 4、3）
    Entry {
        key: "自分の手札の枚数が4枚なら、このポケモンがワザを使うためのエネルギーは、\
              無色エネルギー3個ぶん少なくなる。",
        build: |_| {
            Ok(passives(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-3))
                    .only_while(PassiveCondition::Hand(HandCondition::OwnExactly(4))),
            ]))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。その後、自分の山札を2枚引く。\
              この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                ),
            ))
        },
    },
    // 全体 自分の{type}ポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについている「基本{type}エネルギー」はトラッシュせず、すべて手札にもどす。（値 水、水）
    Entry {
        key: "自分の水ポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつするたび、1回使える。\
              きぜつしたポケモンについている「基本水エネルギー」はトラッシュせず、\
              すべて手札にもどす。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::OfType(Whose::Own, EnergyType::Water),
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::EventPokemon),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    optional(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Attached(Target::EventPokemon),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ])),
                ),
            }))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 {who}に、ダメカンを{n}個のせる。（値 13、相手のポケモン1匹）
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              相手のポケモン1匹に、ダメカンを13個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 {who}に、ダメカンを{n}個のせる。（値 5、相手のポケモン1匹）
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              相手のポケモン1匹に、ダメカンを5個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 {pile}から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 3、自分のトラッシュ、基本エネルギー、自分の雷ポケモン）
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              自分のトラッシュから基本エネルギーを3枚まで選び、\
              自分の雷ポケモンに好きなようにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(n(3)),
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
                ))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 自分のトラッシュから{cards}を{n}枚選び、{to}に好きなようにつける。（値 5、エネルギー、自分のポケモン（「ポケモンGX・EX」をのぞく））
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              自分のトラッシュにあるエネルギーを5枚、\
              自分のポケモン（「ポケモンGX・EX」をのぞく）に好きなようにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::AllOf(PokemonTraits {
                            except_tag: Some(CardTag::GxOrOldEx),
                            ..PokemonTraits::default()
                        }),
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
                            selection: Selection::Exactly(n(5)),
                            store: Var(0),
                        },
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                except_tag: Some(CardTag::GxOrOldEx),
                                ..PokemonTraits::default()
                            }),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                ))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 5、「基本草エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              自分の山札から「基本草エネルギー」を5枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              自分の山札にあるサポートを3枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ))
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "自分の番に1回使えて、使ったなら、このポケモンをきぜつさせる。\
              自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(7),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })
                .cost(UseCost::KnockOutThis),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 {pile}から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 2、自分のトラッシュ、「基本闘エネルギー」、自分の闘タイプのたねポケモン）
    Entry {
        key: "自分の番に1回使えて、使ったなら、番は終わる。\
              自分のトラッシュから「基本闘エネルギー」を2枚まで選び、\
              自分の闘タイプのたねポケモンに好きなようにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                energy_type: Some(EnergyType::Fighting),
                                stage: Some(Stage::Basic),
                                ..PokemonTraits::default()
                            }),
                        ),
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
                            Effect::attach_freely_among(
                                Var(0),
                                PokemonGroup::Field(PlayerSpec::You),
                                PokemonFilter::AllOf(PokemonTraits {
                                    energy_type: Some(EnergyType::Fighting),
                                    stage: Some(Stage::Basic),
                                    ..PokemonTraits::default()
                                }),
                                Var(1),
                                Var(2),
                            ),
                        ]),
                    ),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のポケモン1匹）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、相手のポケモン1匹に、ダメカンを3個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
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
                                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                                    filter: PokemonFilter::Any,
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(0),
                                },
                                Effect::PlaceDamageCounters {
                                    target: Target::Chosen(Var(0)),
                                    count: n(3),
                                },
                            ]),
                        ),
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 1）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、相手の手札からオモテを見ないで1枚選び、\
              そのカードのオモテを見てから、相手の山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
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
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、バトルポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、自分のトラッシュにある基本エネルギーを1枚、\
              バトルポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(2),
                        },
                        Effect::when(
                            Cond::heads(Var(2)),
                            Effect::when(
                                Cond::has_pokemon(
                                    PokemonGroup::Active(PlayerSpec::You),
                                    PokemonFilter::Any,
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
                                                from: PokemonGroup::Active(PlayerSpec::You),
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
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。（値 1、好きなカード）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、自分のトラッシュにある好きなカードを1枚、\
              相手に見せてから、山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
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
                                Destination::DeckTop,
                                Var(0),
                            ),
                        ),
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}のHPを「{n}」回復する。（値 60、自分のポケモン1匹）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、自分のポケモン1匹のHPを「60」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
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
                                    amount: n(60),
                                },
                            ]),
                        ),
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使えて、使ったなら、自分の番は終わる。コインを1回投げオモテなら、自分の手札をすべて山札にもどして切る。その後、山札を{n}枚引く。（値 6）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              コインを1回投げオモテなら、自分の手札をすべて山札にもどして切る。\
              その後、山札を6枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(1),
                        },
                        Effect::when(
                            Cond::heads(Var(1)),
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
                                    to: Destination::DeckTop,
                                }
                                .and_then(Effect::ShuffleDeck {
                                    player: PlayerSpec::You,
                                }),
                                Effect::Draw {
                                    player: PlayerSpec::You,
                                    count: n(6),
                                },
                            ]),
                        ),
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 6、エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の山札からエネルギーを6枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    selection: Selection::UpTo(n(6)),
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
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の山札からグッズを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Item),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、草エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の山札から草エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    ),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、超エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の山札から超エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    ),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、このポケモンにつける。（値 3、鋼エネルギー）
    // 規則 注記 残りのカードは手札に加える。
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の山札を上から3枚見て、その中から鋼エネルギーを好きなだけ選び、\
              このポケモンにつける。残りのカードは手札に加える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(3),
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Looked(Var(0)),
                            filter: CardFilter::EnergyOf(EnergyType::Metal),
                            selection: Selection::AnyNumber,
                            store: Var(1),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::This,
                        },
                        Effect::CollectCards {
                            from: CardSource::Looked(Var(0)),
                            filter: CardFilter::Any,
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::Hand,
                        },
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使えて、使ったなら、番は終わる。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 5）
    Entry {
        key: "自分の番に1回使えて、使ったなら、自分の番は終わる。\
              自分の手札をすべてトラッシュし、山札を5枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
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
                    ]),
                    Effect::EndTurn,
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に1回使える。おたがいのプレイヤーは、それぞれ山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 おたがいのプレイヤーは、それぞれ自分の手札を{n}枚選び、トラッシュする。（値 1）
    // 規則 注記 （トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）
    Entry {
        key: "自分の番に1回使える。\
              おたがいのプレイヤーは、それぞれ自分の手札を1枚選び、トラッシュする。\
              （トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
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
    // 規則 自分の番に1回使える。
    // 句 おたがいの場のポケモンにのっているダメカンを{n}個、おたがいの場の別のポケモンにのせ替える。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              おたがいの場のポケモンにのっているダメカンを1個、\
              おたがいの場の別のポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::BothFields,
                            filter: PokemonFilter::Any,
                        },
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::BothFields,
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
                            from: PokemonGroup::BothFields,
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(2)),
                            count: Expr::Count(Var(1)),
                        },
                    ]),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンから進化するカードを、自分の手札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 その後、 ＋ 句 進化させたポケモンに、ダメカンを{n}個のせる。（値 2）
    // 規則 （最初の自分の番には使えない。）
    Entry {
        key: "自分の番に1回使える。\
              このポケモンから進化するカードを、自分の手札から1枚選び、\
              このポケモンにのせて進化させる。\
              その後、進化させたポケモンに、ダメカンを2個のせる。\
              （最初の自分の番には使えない。）",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                    ])
                    .and_then(Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(2),
                    }),
                )
                .when(Cond::Not(Box::new(Cond::FirstTurnOf(PlayerSpec::You)))),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "自分の番に1回使える。\
              このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、このポケモン、特殊エネルギー）
    // 規則 その後、 ＋ 句 {who}のHPを「{n}」回復する。（値 80、このポケモン）
    Entry {
        key: "自分の番に1回使える。\
              このポケモンについている特殊エネルギーを、1個トラッシュする。\
              その後、このポケモンのHPを「80」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                    ])
                    .and_then(Effect::Heal {
                        target: Target::This,
                        amount: n(80),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンにダメカンを{n}個のせる。（値 1）
    Entry {
        key: "自分の番に1回使える。このポケモンにダメカンを1個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::PlaceDamageCounters {
                    target: Target::This,
                    count: n(1),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンにダメカンを{n}個のせる。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に1回使える。このポケモンにダメカンを1個のせる。\
              その後、自分の山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(1),
                    }
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンにダメカンを{n}個のせる。（値 2）
    // 規則 その後、 ＋ 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、闘エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。このポケモンにダメカンを2個のせる。\
              その後、自分の山札から闘エネルギーを1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(2),
                    }
                    .and_then(Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Fighting),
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
                    ])),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンにダメカンを{n}個のせる。（値 2）
    // 規則 その後、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。このポケモンにダメカンを2個のせる。\
              その後、自分の山札にある炎エネルギーを2枚まで、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(2),
                    }
                    .and_then(Effect::seq([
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
                    ])),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 このポケモンにダメカンを{n}個のせる。（値 3）
    // 規則 その後、 ＋ 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 3、悪エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。このポケモンにダメカンを3個のせる。\
              その後、自分の山札にある悪エネルギーを3枚まで、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(3),
                    }
                    .and_then(Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Darkness),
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
                    ])),
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。このポケモンにダメカンを{n}個のせる。その場合、この番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 5、120）
    Entry {
        key: "自分の番に1回使える。このポケモンにダメカンを5個のせる。\
              その場合、この番、このポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+120」される。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(5),
                    }
                    .and_then(continuous(
                        Target::This,
                        ContinuousEffect::DamageToOpponentsActive(120),
                        Duration::ThisTurn,
                    )),
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。ウラになっている相手のサイドを1枚選び、相手の山札の一番上のカードと、ウラのまま入れ替える。
    Entry {
        key: "自分の番に1回使える。\
              ウラになっている相手のサイドを1枚選び、相手の山札の一番上のカードと、\
              ウラのまま入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseFaceDownPrize {
                        player: PlayerSpec::Opponent,
                        store: Var(0),
                    },
                    Effect::SwapPrizeWithDeckTop { prize: Var(0) },
                ]))
                .when(Cond::And(vec![
                    Cond::Compare(Expr::FaceDownPrizes(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、このポケモンから進化するカードを、\
              自分の山札から1枚選び、このポケモンにのせて進化させる。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                                        Target::This,
                                        EvolveTiming::AnyTime,
                                    ),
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
                    ),
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。コインを1回投げオモテなら、{condition}・{condition}・{condition}の中から1つ選び、相手のバトルポケモンをその状態にする。（値 どく、やけど、こんらん）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、どく・やけど・こんらんの中から1つ選び、\
              相手のバトルポケモンをその状態にする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                                    SpecialCondition::Confused,
                                ),
                            ],
                        },
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 どく・やけど・ねむり・こんらんの中から{n}つを選び、相手のバトルポケモンをその特殊状態にする。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、\
              どく・やけど・ねむり・こんらんの中から1つを選び、\
              相手のバトルポケモンをその特殊状態にする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                                    SpecialCondition::Confused,
                                ),
                            ],
                        },
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個選び、\
              相手の手札にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                                from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                                selection: Selection::Units(n(1)),
                                store: Var(0),
                            },
                            Effect::MoveCards {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                        ]),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。（値 1、たねポケモン）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、相手のベンチのたねポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                                filter: PokemonFilter::OfStage(Stage::Basic),
                                selection: Selection::Exactly(n(1)),
                                store: Var(0),
                            },
                            Effect::Switch {
                                player: PlayerSpec::Opponent,
                                with: Var(0),
                                receiver: SwitchReceiver::Benched,
                            },
                        ]),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(Cond::heads(Var(1)), Effect::gust_opponent(Var(0))),
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンを{condition}にする。（値 こんらん）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをこんらんにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::gust_opponent(Var(1)).and_then(Effect::apply_condition(
                            Target::Active(PlayerSpec::Opponent),
                            SpecialCondition::Confused,
                        )),
                    ),
                ]))
                .when(Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::Opponent),
                    PokemonFilter::Any,
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンを{condition}と{condition}にする。（値 どく、ねむり）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをどくとねむりにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::gust_opponent(Var(1)).and_then(Effect::seq([
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Poisoned,
                            ),
                            Effect::apply_condition(
                                Target::Active(PlayerSpec::Opponent),
                                SpecialCondition::Asleep,
                            ),
                        ])),
                    ),
                ]))
                .when(Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::Opponent),
                    PokemonFilter::Any,
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、相手の手札からオモテを見ないで1枚選び、\
              トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手のベンチに出す。（値 1、たねポケモン）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、相手の手札を見て、\
              その中にあるたねポケモンを1枚、相手のベンチに出す。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(
                        Cond::heads(Var(1)),
                        Effect::when(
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
                        ),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 4、基本エネルギー）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、このポケモン）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、\
              自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。\
              ウラなら、このポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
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
                                    selection: Selection::UpTo(n(4)),
                                    store: Var(0),
                                },
                                Effect::AttachEnergy {
                                    cards: Var(0),
                                    to: Target::This,
                                },
                            ]),
                        ),
                    ]),
                    Effect::when(
                        Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                        Effect::discard_energy(Target::This, Selection::Units(n(1)), Var(2)),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。（値 1、グッズ）
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、自分のトラッシュにあるグッズを1枚、\
              相手に見せてから、山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                            Destination::DeckTop,
                            Var(0),
                        ),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。ベンチにいるこのポケモンを、バトルポケモンと入れ替える。または、バトル場にいるこのポケモンを、ベンチポケモンと入れ替える。
    Entry {
        key: "自分の番に1回使える。\
              ベンチにいるこのポケモンを、バトルポケモンと入れ替える。\
              または、バトル場にいるこのポケモンを、ベンチポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::If {
                    cond: Cond::IsActive(Target::This),
                    then: Box::new(Effect::switch_own_active(Var(1))),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(0),
                        },
                        Effect::Switch {
                            player: PlayerSpec::You,
                            with: Var(0),
                            receiver: SwitchReceiver::Benched,
                        },
                    ]))),
                })
                .when(Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::Any,
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 場に出ているスタジアムをトラッシュする。
    // 規則 その後、 ＋ 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 3、炎または鋼エネルギー）
    Entry {
        key: "自分の番に1回使える。場に出ているスタジアムをトラッシュする。\
              その後、自分の手札にある炎または鋼エネルギーを3枚まで、\
              このポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                    ])
                    .and_then(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::AnyOf(vec![
                                CardFilter::EnergyOf(EnergyType::Fire),
                                CardFilter::EnergyOf(EnergyType::Metal),
                            ]),
                            selection: Selection::UpTo(n(3)),
                            store: Var(1),
                        },
                        Effect::AttachEnergy {
                            cards: Var(1),
                            to: Target::This,
                        },
                    ])),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {type}エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。（値 水、20）
    Entry {
        key: "自分の番に1回使える。\
              水エネルギーがついている自分のポケモン1匹のHPを「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            damaged: true,
                            energy: Some(EnergyFilter::AtLeast {
                                energy_type: EnergyType::Water,
                                count: 1,
                            }),
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(20),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "自分の番に1回使える。相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "自分の番に1回使える。相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::switch_opponent_active(Var(0))),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    Entry {
        key: "自分の番に1回使える。相手のポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    // 規則 その後、 ＋ 句 このポケモンと、ついているすべてのカードを、トラッシュする。
    Entry {
        key: "自分の番に1回使える。相手のポケモン1匹に、ダメカンを2個のせる。\
              その後、このポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                            count: n(2),
                        },
                    ])
                    .and_then(Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Discard,
                        },
                    ])),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    // 規則 その後、 ＋ 句 このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。
    Entry {
        key: "自分の番に1回使える。相手のポケモン1匹に、ダメカンを2個のせる。\
              その後、このポケモンと、ついているすべてのカードを、\
              自分の山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                            count: n(2),
                        },
                    ])
                    .and_then(Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ])),
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。相手の場のポケモン1匹にのっているダメカンを2個まで選び、相手の別のポケモン1匹にのせ替える。
    Entry {
        key: "自分の番に1回使える。\
              相手の場のポケモン1匹にのっているダメカンを2個まで選び、\
              相手の別のポケモン1匹にのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::If {
                        cond: Cond::Compare(
                            Expr::DamageCounters(Target::Chosen(Var(0))),
                            Cmp::Ge,
                            n(2),
                        ),
                        then: Box::new(Effect::ChooseOne {
                            chooser: PlayerSpec::You,
                            options: vec![
                                Effect::RemoveDamageCounters {
                                    target: Target::Chosen(Var(0)),
                                    count: n(1),
                                    store: Var(1),
                                },
                                Effect::RemoveDamageCounters {
                                    target: Target::Chosen(Var(0)),
                                    count: n(2),
                                    store: Var(1),
                                },
                            ],
                        }),
                        otherwise: Some(Box::new(Effect::RemoveDamageCounters {
                            target: Target::Chosen(Var(0)),
                            count: n(1),
                            store: Var(1),
                        })),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Other(Var(0)),
                        selection: Selection::Exactly(n(1)),
                        store: Var(2),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(2)),
                        count: Expr::Count(Var(1)),
                    },
                ]))
                .when(Cond::Compare(
                    Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
                    Cmp::Ge,
                    n(2),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手の山札を上から{n}枚見て、もとにもどす。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を上から{n}枚見て、もとにもどす。（値 1）
    Entry {
        key: "自分の番に1回使える。相手の山札を上から1枚見て、もとにもどす。\
              その後、自分の山札を上から1枚見て、もとにもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Deck,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(1),
                            store: Var(1),
                        },
                    ),
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。相手の山札を上から{n}枚見て、どちらか1枚を選び、山札の上にもどす。残りのカードは、山札の下にもどす。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              相手の山札を上から2枚見て、どちらか1枚を選び、山札の上にもどす。\
              残りのカードは、山札の下にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                        to: Destination::DeckTop,
                    },
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::NotChosen(Var(1)),
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::DeckBottom,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 3）
    Entry {
        key: "自分の番に1回使える。\
              相手の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手の手札を見て、その中から、HPが「{n}」以下のたねポケモンを{n}枚選び、相手のベンチに出す。（値 70、1）
    Entry {
        key: "自分の番に1回使える。\
              相手の手札を見て、その中から、\
              HPが「70」以下のたねポケモンを1枚選び、相手のベンチに出す。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::AllOf(vec![
                                    CardFilter::BasicPokemon,
                                    CardFilter::HpAtMost(Hp(70)),
                                ]),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手の手札を見る。
    Entry {
        key: "自分の番に1回使える。相手の手札を見る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手は相手自身の手札を、{n}枚になるようにトラッシュする。（値 4）
    Entry {
        key: "自分の番に1回使える。\
              相手は相手自身の手札を、4枚になるようにトラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の番に1回使える。\
              相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。\
              その後、相手は山札を4枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                        count: n(4),
                    }),
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分のトラッシュから1進化ポケモン（「{card_name}」をのぞく）を1枚選ぶ。その後、このポケモンと、ついているすべてのカードを、トラッシュし、このポケモンがいた場所に、選んだポケモンを出す。
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから1進化ポケモン（「{card_name}」をのぞく）\
              を1枚選ぶ。\
              その後、このポケモンと、ついているすべてのカードを、トラッシュし、\
              このポケモンがいた場所に、選んだポケモンを出す。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::PutInPlaceOf {
                        card: Var(0),
                        pokemon: Target::This,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから「{card_name}」を2枚まで選び、\
              相手に見せて、手札に加える。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::SameName(p.card(0)?),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本闘エネルギー」、自分のポケモン）
    // 規則 その後、 ＋ 句 つけたポケモンのHPを「{n}」回復する。（値 30）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから「基本闘エネルギー」を1枚選び、\
              自分のポケモンにつける。その後、つけたポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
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
                    )
                    .and_then(Effect::Heal {
                        target: Target::Chosen(Var(1)),
                        amount: n(30),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本雷エネルギー」、ベンチポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから「基本雷エネルギー」を1枚選び、\
              ベンチポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本雷エネルギー」、自分のポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから「基本雷エネルギー」を1枚選び、\
              自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分のトラッシュからたねポケモンの「ポケモンV」を1枚選び、このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このポケモンは、トラッシュする。
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュからたねポケモンの「ポケモンV」を1枚選び、\
              このポケモンと入れ替える（ついているカード・ダメカン・特殊状態・効果など\
              は、すべて引きつぐ）。このポケモンは、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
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
                    Effect::ReplaceCard {
                        card: Var(0),
                        pokemon: Target::This,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 その後、 ＋ 句 このポケモンをロストゾーンに置く。
    // 規則 注記 （ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュからサポートを1枚選び、相手に見せて、手札に加える。\
              その後、このポケモンをロストゾーンに置く。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Trainer(TrainerKind::Supporter),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    )
                    .and_then(Effect::LosePokemon {
                        target: Target::This,
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから基本エネルギーを1枚選び、このポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから基本エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、悪エネルギー）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから悪エネルギーを1枚選び、このポケモンにつける。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{each}をそれぞれ{n}枚まで選び、自分のポケモンに好きなようにつける。（値 1、炎エネルギーと闘エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから炎エネルギーと闘エネルギーをそれぞれ1枚まで選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Between(
                            Expr::Holds(Box::new(Cond::And(vec![Cond::Not(Box::new(
                                Cond::Compare(
                                    Expr::SelectableCards {
                                        from: CardSource::Zone {
                                            player: PlayerSpec::You,
                                            zone: CardZone::Discard,
                                        },
                                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                                    },
                                    Cmp::Ge,
                                    n(1),
                                ),
                            ))]))),
                            n(1),
                        ),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::Between(
                            Expr::Holds(Box::new(Cond::And(vec![Cond::Not(Box::new(
                                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            ))]))),
                            n(1),
                        ),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、自分の「{card_name}」につける。（値 1、自分のトラッシュ、超エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから超エネルギーを1枚選び、\
              自分の「{card_name}」につける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Effect::seq([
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
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::SameName(p.card(0)?),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、雷エネルギー、ベンチポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュから雷エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュにある「{card_name}」を1枚、\
              相手に見せてから、手札に加える。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::SameName(p.card(0)?),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュにある基本エネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、炎エネルギー、ベンチポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュにある炎エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、バトルポケモンにつける。（値 1、草エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュにある草エネルギーを1枚、バトルポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Active(PlayerSpec::You), PokemonFilter::Any),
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
                                    from: PokemonGroup::Active(PlayerSpec::You),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、バトルポケモンにつける。（値 1、超または鋼エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュにある超または鋼エネルギーを1枚、\
              バトルポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Active(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::AnyOf(vec![
                                CardFilter::EnergyOf(EnergyType::Psychic),
                                CardFilter::EnergyOf(EnergyType::Metal),
                            ]),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Active(PlayerSpec::You),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、超エネルギー、ベンチポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のトラッシュにある超エネルギーを1枚、ベンチポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 20、自分のバトルポケモン）
    Entry {
        key: "自分の番に1回使える。自分のバトルポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(20),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトルポケモンの特殊状態を{n}つ回復する。（値 1）
    Entry {
        key: "自分の番に1回使える。自分のバトルポケモンの特殊状態を1つ回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::RecoverCondition {
                    target: Target::Active(PlayerSpec::You),
                    condition: None,
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "自分の番に1回使える。自分のバトルポケモンの特殊状態を、すべて回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::RecoverConditions {
                    target: Target::Active(PlayerSpec::You),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分の番に1回使える。自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::switch_own_active(Var(0))),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分の番に1回使える。自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、相手は相手自身のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::switch_own_active(Var(0))
                        .and_then(Effect::switch_opponent_active(Var(1))),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトル場の{kind}をベンチポケモンと入れ替える。（値 TAGTEAMのポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のバトル場のTAGTEAMのポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Matches(
                        Target::Active(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::TagTeam),
                    ),
                    Effect::switch_own_active(Var(0)),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトル場の{kind}のHPを「{n}」回復する。（値 30、水ポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のバトル場の水ポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Water),
                    ),
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(30),
                    },
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトル場の{kind}のHPを「{n}」回復する。（値 20、草ポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のバトル場の草ポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Grass),
                    ),
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(20),
                    },
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のバトル場の{kind}のHPを「{n}」回復する。（値 20、進化ポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のバトル場の進化ポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Or(vec![
                        Cond::has_pokemon(
                            PokemonGroup::Active(PlayerSpec::You),
                            PokemonFilter::OfStage(Stage::Stage1),
                        ),
                        Cond::has_pokemon(
                            PokemonGroup::Active(PlayerSpec::You),
                            PokemonFilter::OfStage(Stage::Stage2),
                        ),
                        Cond::has_pokemon(
                            PokemonGroup::Active(PlayerSpec::You),
                            PokemonFilter::OfStage(Stage::VMax),
                        ),
                        Cond::has_pokemon(
                            PokemonGroup::Active(PlayerSpec::You),
                            PokemonFilter::OfStage(Stage::VStar),
                        ),
                    ]),
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(20),
                    },
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 30、フェアリーポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分のフェアリーポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Fairy),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(30),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分のベンチの{type}ポケモン（「{card_name}」をのぞく）を{n}匹選び、バトルポケモンと入れ替える。（値 悪、1）
    // 規則 その後、 ＋ 句 新しいバトルポケモンを{condition}にする。（値 どく）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に1回使える。\
              自分のベンチの悪ポケモン（「{card_name}」をのぞく）を1匹選び\
              、バトルポケモンと入れ替える。その後、新しいバトルポケモンをどくにする。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::AllOf(PokemonTraits {
                                energy_type: Some(EnergyType::Darkness),
                                except_name: Some(p.card(0)?),
                                ..PokemonTraits::default()
                            }),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::Switch {
                            player: PlayerSpec::You,
                            with: Var(0),
                            receiver: SwitchReceiver::Benched,
                        },
                    ])
                    .and_then(Effect::apply_condition(
                        Target::Active(PlayerSpec::You),
                        SpecialCondition::Poisoned,
                    )),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 20、自分のベンチポケモン1匹）
    Entry {
        key: "自分の番に1回使える。自分のベンチポケモン1匹のHPを「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分のベンチポケモンを{n}匹選ぶ。その後、選んでいない自分のベンチポケモン全員と、ついているすべてのカードを、トラッシュする。（値 3）
    Entry {
        key: "自分の番に1回使える。自分のベンチポケモンを3匹選ぶ。\
              その後、選んでいない自分のベンチポケモン全員と、\
              ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(3)),
                        store: Var(0),
                    },
                    Effect::CollectPokemon {
                        target: Target::Bench(PlayerSpec::You),
                        store: Var(1),
                    },
                    Effect::Exclude {
                        cards: Var(0),
                        from: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Gt,
                    n(3),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 20、自分のポケモン1匹）
    Entry {
        key: "自分の番に1回使える。自分のポケモン1匹のHPを「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のポケモン1匹）
    Entry {
        key: "自分の番に1回使える。自分のポケモン1匹のHPを「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分のポケモンを1匹選び、コインを1回投げる。オモテなら、そのポケモンのHPを「{n}」回復する。ウラなら、そのポケモンにダメカンを{n}個のせる。（値 90、3）
    Entry {
        key: "自分の番に1回使える。自分のポケモンを1匹選び、コインを1回投げる。\
              オモテなら、そのポケモンのHPを「90」回復する。\
              ウラなら、そのポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::If {
                        cond: Cond::heads(Var(1)),
                        then: Box::new(Effect::Heal {
                            target: Target::Chosen(Var(0)),
                            amount: n(90),
                        }),
                        otherwise: Some(Box::new(Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(0)),
                            count: n(3),
                        })),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 20、自分のポケモン全員）
    Entry {
        key: "自分の番に1回使える。\
              自分のポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(20),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、自分のポケモン全員）
    Entry {
        key: "自分の番に1回使える。\
              自分のポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(30),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の場のポケモンについている「ポケモンのどうぐ」を{n}枚、手札にもどす。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分の場のポケモンについている「ポケモンのどうぐ」を1枚、手札にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、基本エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分の場のポケモンについている基本エネルギーを1個選び、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::move_energy(CardFilter::BasicEnergy, Var(0), Var(1))),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の場のポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。（値 1、草エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分の場のポケモンについている草エネルギーを1個、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Grass),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の場のポケモンにのっているダメカンを{n}個選び、自分の別のポケモンにのせ替える。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分の場のポケモンにのっているダメカンを1個、\
              自分の別のポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Any,
                        },
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::seq([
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
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(2)),
                            count: Expr::Count(Var(1)),
                        },
                    ]),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の場のポケモンにのっているダメカンを{n}個選び、相手の場のポケモンにのせ替える。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分の場のポケモンにのっているダメカンを1個選び、\
              相手の場のポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の場のポケモンにのっているダメカンを{n}個まで選び、相手のバトルポケモンにのせ替える。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の場のポケモンにのっているダメカンを2個まで選び、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Between(n(1), n(1)),
                        store: Var(0),
                    },
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(1),
                        store: Var(1),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Between(n(0), n(1)),
                        store: Var(2),
                    },
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(Var(2)),
                        count: n(1),
                        store: Var(3),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::Opponent),
                        count: add(add(n(0), Expr::Count(Var(1))), Expr::Count(Var(3))),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「{card_name}」を1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::SameName(p.card(0)?),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から「{card_name}」を{n}枚選び、{to}につける。（値 1、自分の「いちげき」のポケモン）
    // 規則 そして山札を切る。
    // 規則 その後、 ＋ 句 つけたポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「{card_name}」を1枚選び、\
              自分の「いちげき」のポケモンにつける。そして山札を切る。\
              その後、つけたポケモンにダメカンを2個のせる。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::SingleStrike),
                        ),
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
                                    store: Var(0),
                                },
                                Effect::when(
                                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                    Effect::seq([
                                        Effect::ChoosePokemon {
                                            chooser: PlayerSpec::You,
                                            from: PokemonGroup::Field(PlayerSpec::You),
                                            filter: PokemonFilter::WithTag(CardTag::SingleStrike),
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
                    )
                    .and_then(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: n(2),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「れんげき」のカード）
    // 規則 そして山札を切る。
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「れんげき」のカードを1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::WithTag(CardTag::RapidStrike),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「エリカのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「エリカのポケモン」を1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::PokemonWithTag(owned_by("エリカ")?),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「シロナのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「シロナのポケモン」を1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::PokemonWithTag(owned_by("シロナ")?),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「ポケモンのどうぐ」を1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Tool),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、{to}につける。（値 1、「基本悪エネルギー」、ベンチの悪ポケモン）
    // 規則 そして山札を切る。
    // 規則 その後、 ＋ 句 つけたポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「基本悪エネルギー」を1枚選び、\
              ベンチの悪ポケモンにつける。そして山札を切る。\
              その後、つけたポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::when(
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
                                    filter: CardFilter::BasicEnergyOf(EnergyType::Darkness),
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(0),
                                },
                                Effect::when(
                                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                    Effect::seq([
                                        Effect::ChoosePokemon {
                                            chooser: PlayerSpec::You,
                                            from: PokemonGroup::Bench(PlayerSpec::You),
                                            filter: PokemonFilter::OfType(EnergyType::Darkness),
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
                    )
                    .and_then(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: n(2),
                    }),
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の山札から「基本{type}エネルギー」と「基本{type}エネルギー」をそれぞれ{n}枚まで選び、自分の{type}または{type}ポケモンに好きなようにつける。そして山札を切る。（値 超、鋼、1、超、鋼）
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「基本超エネルギー」と「基本鋼エネルギー」をそれぞれ1枚ま\
              で選び、自分の超または鋼ポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                        selection: Selection::UpTo(n(1)),
                        store: Var(2),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                        selection: Selection::UpTo(n(1)),
                        store: Var(3),
                    },
                    Effect::attach_freely_among(
                        Var(2),
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::AllOf(PokemonTraits {
                            energy_type: Some(EnergyType::Psychic),
                            or_type: Some(EnergyType::Metal),
                            ..PokemonTraits::default()
                        }),
                        Var(0),
                        Var(1),
                    ),
                    Effect::attach_freely_among(
                        Var(3),
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::AllOf(PokemonTraits {
                            energy_type: Some(EnergyType::Psychic),
                            or_type: Some(EnergyType::Metal),
                            ..PokemonTraits::default()
                        }),
                        Var(0),
                        Var(1),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]))
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Psychic),
                        or_type: Some(EnergyType::Metal),
                        ..PokemonTraits::default()
                    }),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「基本超エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「基本超エネルギー」を2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergyOf(EnergyType::Psychic),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から「基本雷エネルギー」を1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を1枚選び、相手に見せる。（値 サポート）
    // 規則 注記 残りの山札を切り、選んだカードを山札の上にもどす。
    Entry {
        key: "自分の番に1回使える。自分の山札からサポートを1枚選び、相手に見せる。\
              残りの山札を切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Supporter),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、スタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札からスタジアムを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Stadium),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Pokemon,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergy,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から好きなカードを1枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを山札の上にもどす。
    Entry {
        key: "自分の番に1回使える。自分の山札から好きなカードを1枚選ぶ。\
              残りの山札を切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、特殊エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から特殊エネルギーを2枚まで選び、自分のポケモン1匹につける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、草エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から草エネルギーを2枚まで選び、自分のポケモン1匹につける。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から草ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Grass),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、鋼タイプの進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から鋼タイプの進化ポケモンを2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::AllOf(vec![
                        CardFilter::AnyOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::PokemonOfStage(Stage::Stage2),
                            CardFilter::PokemonOfStage(Stage::VMax),
                            CardFilter::PokemonOfStage(Stage::VStar),
                        ]),
                        CardFilter::PokemonOfType(EnergyType::Metal),
                    ]),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、雷タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札から雷タイプのたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck(
                    CardFilter::AllOf(vec![
                        CardFilter::BasicPokemon,
                        CardFilter::PokemonOfType(EnergyType::Lightning),
                    ]),
                    Selection::UpTo(n(2)),
                    Destination::Bench,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札にあるサポートを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、フェアリーポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札にあるフェアリーポケモンを1枚、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Fairy),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン（「ポケモンGX・EX」をのぞく））
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札にあるポケモン（「ポケモンGX・EX」をのぞく）を1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::AllOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::GxOrOldEx))),
                    ]),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札にある基本エネルギーを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergy,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の山札にある{type}エネルギーと{type}エネルギーを1枚ずつ、自分のポケモンに好きなようにつける。そして山札を切る。（値 草、雷）
    Entry {
        key: "自分の番に1回使える。\
              自分の山札にある草エネルギーと雷エネルギーを1枚ずつ、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
                        Effect::when(
                            Cond::has_pokemon(
                                PokemonGroup::Field(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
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
                                Effect::attach_freely(
                                    Var(0),
                                    PokemonGroup::Field(PlayerSpec::You),
                                    Var(1),
                                    Var(2),
                                ),
                            ]),
                        ),
                        Effect::when(
                            Cond::has_pokemon(
                                PokemonGroup::Field(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Deck,
                                    },
                                    filter: CardFilter::EnergyOf(EnergyType::Lightning),
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(3),
                                },
                                Effect::attach_freely(
                                    Var(3),
                                    PokemonGroup::Field(PlayerSpec::You),
                                    Var(4),
                                    Var(5),
                                ),
                            ]),
                        ),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札にある草ポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Grass),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に1回使える。自分の山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を{n}枚引く。（値 1）
    // 規則 〜なら、：このポケモンがバトル場にいる ＋ 句 さらに{n}枚引く。（値 1）
    Entry {
        key: "自分の番に1回使える。自分の山札を1枚引く。\
              このポケモンがバトル場にいるなら、さらに1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                    Effect::when(
                        Cond::IsActive(Target::This),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(1),
                        },
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を{n}枚引く。（値 1）
    // 規則 その後、 ＋ 規則 のぞむなら、 ＋ 句 自分の手札を{n}枚選び、山札の下にもどす。（値 1）
    Entry {
        key: "自分の番に1回使える。自分の山札を1枚引く。\
              その後、のぞむなら、自分の手札を1枚選び、山札の下にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    }
                    .and_then(optional(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::DeckBottom,
                        Var(0),
                    ))),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 その後、 ＋ 句 このポケモンと、ついているすべてのカードを、山札にもどして切る。
    Entry {
        key: "自分の番に1回使える。自分の山札を3枚引く。\
              その後、このポケモンと、ついているすべてのカードを、山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    }
                    .and_then(Effect::seq([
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
                    ])),
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、\
              自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の山札を上から1枚トラッシュし、そのカードが{type}エネルギーなら、自分のポケモンにつける。（値 水）
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から1枚トラッシュし、そのカードが水エネルギーなら、\
              自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、もとにもどす。（値 1）
    // 規則 のぞむなら、 ＋ 句 そのカードをトラッシュする。
    Entry {
        key: "自分の番に1回使える。自分の山札を上から1枚見て、もとにもどす。\
              のぞむなら、そのカードをトラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(1),
                        store: Var(0),
                    },
                    optional(Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    }),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 2、基本エネルギー）
    // 規則 注記 残りのカードは手札に加える。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から2枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは手札に加える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(2),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(4),
                    },
                    Effect::MoveCards {
                        cards: Var(4),
                        to: Destination::Hand,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 2、1）
    // 規則 注記 残りのカードは、山札の下にもどす。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から2枚見て、どちらか1枚を手札に加える。\
              残りのカードは、山札の下にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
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
                        to: Destination::Hand,
                    },
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Looked(Var(0)),
                            filter: CardFilter::Any,
                            selection: Selection::All,
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::DeckBottom,
                        },
                    ]),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、どちらか{n}枚を選び、手札に加える。（値 2、1）
    // 規則 注記 残りのカードは、山札の下にもどす。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。\
              残りのカードは、山札の下にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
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
                        to: Destination::Hand,
                    },
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Looked(Var(0)),
                            filter: CardFilter::Any,
                            selection: Selection::All,
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::DeckBottom,
                        },
                    ]),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から2枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(2),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 3、エネルギー）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から3枚見て、その中からエネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードはトラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Looked(Var(0)),
                            filter: CardFilter::Any,
                            store: Var(4),
                        },
                        Effect::MoveCards {
                            cards: Var(4),
                            to: Destination::Discard,
                        },
                    ]),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 3、1）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から3枚見て、その中からカードを1枚選び、手札に加える。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 4、「基本鋼エネルギー」）
    // 規則 注記 残りのカードはすべてウラにして切り、山札の下にもどす。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から4枚見て、\
              その中から「基本鋼エネルギー」を好きなだけ選び、\
              自分のポケモンに好きなようにつける。\
              残りのカードはすべてウラにして切り、山札の下にもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(4),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(4),
                    },
                    Effect::ShuffleToDeckBottom { cards: Var(4) },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、{to}に好きなようにつける。（値 6、基本エネルギー、自分のドラゴンポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から6枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のドラゴンポケモンに好きなようにつける。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Dragon),
                    ),
                    Effect::seq([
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
                        Effect::attach_freely_among(
                            Var(1),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::OfType(EnergyType::Dragon),
                            Var(2),
                            Var(3),
                        ),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 6、鋼エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から6枚見て、その中から鋼エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(6),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 6、水エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の山札を上から6枚見て、その中にある水エネルギーを好きなだけ、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(6),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の手札から「{card_name}」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。このカードは、手札にもどす。
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「{card_name}」を1枚選び、\
              このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは\
              、すべて引きつぐ）。このカードは、手札にもどす。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ReplaceCard {
                        card: Var(0),
                        pokemon: Target::This,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の手札から「{card_name}」を1枚選び、自分のポケモンにつける。
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「{card_name}」を1枚選び、\
              自分のポケモンにつける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::SameName(p.card(0)?),
                                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{each}をそれぞれ{n}枚まで選び、自分のポケモンに好きなようにつける。（値 1、「基本炎エネルギー」と「基本闘エネルギー」）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本炎エネルギー」と「基本闘エネルギー」をそれぞれ1枚ま\
              で選び、自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                        selection: Selection::UpTo(n(1)),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(1)),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{each}をそれぞれ{n}枚まで選び、自分の「{card_name}」または「{card_name}」に好きなようにつける。（値 1、「基本炎エネルギー」と「基本雷エネルギー」）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本炎エネルギー」と「基本雷エネルギー」をそれぞれ1枚ま\
              で選び、\
              自分の「{card_name}」または「{card_name}」に好きな\
              ようにつける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::AllOf(PokemonTraits {
                            name: Some(p.card(0)?),
                            or_name: Some(p.card(1)?),
                            ..PokemonTraits::default()
                        }),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                            selection: Selection::UpTo(n(1)),
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                            selection: Selection::UpTo(n(1)),
                            store: Var(1),
                        },
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                name: Some(p.card(0)?),
                                or_name: Some(p.card(1)?),
                                ..PokemonTraits::default()
                            }),
                            Var(2),
                            Var(3),
                        ),
                        Effect::attach_freely_among(
                            Var(1),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                name: Some(p.card(0)?),
                                or_name: Some(p.card(1)?),
                                ..PokemonTraits::default()
                            }),
                            Var(2),
                            Var(3),
                        ),
                    ]),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚まで選び、{to}{n}匹につける。（値 2、1、自分の手札、「基本炎エネルギー」、ベンチの「ヒビキのポケモン」）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本炎エネルギー」を2枚まで選び、\
              ベンチの「ヒビキのポケモン」1匹につける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::WithTag(owned_by("ヒビキ")?),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::WithTag(owned_by("ヒビキ")?),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本草エネルギー」）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本草エネルギー」を1枚選び、このポケモンにつける。\
              その後、自分の山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ])
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本草エネルギー」、自分のポケモン）
    // 規則 その後、 ＋ 句 つけたポケモンのHPを「{n}」回復する。（値 30）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本草エネルギー」を1枚選び、自分のポケモンにつける。\
              その後、つけたポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                    )
                    .and_then(Effect::Heal {
                        target: Target::Chosen(Var(1)),
                        amount: n(30),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本超エネルギー」、ベンチポケモン）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本超エネルギー」を1枚選び、ベンチポケモンにつける。\
              その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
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
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、「基本闘エネルギー」、自分の闘ポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から「基本闘エネルギー」を1枚選び、自分の闘ポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Fighting),
                    ),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、基本エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から基本エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、水または闘エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から水または闘エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::AnyOf(vec![
                                CardFilter::EnergyOf(EnergyType::Water),
                                CardFilter::EnergyOf(EnergyType::Fighting),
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
                )),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の手札から{type}エネルギーと{type}エネルギーをそれぞれ1枚まで選び、自分のポケモンに好きなようにつける。（値 水、雷）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から水エネルギーと雷エネルギーをそれぞれ1枚まで選び、\
              自分のポケモンに好きなようにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Water),
                                selection: Selection::UpTo(n(1)),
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
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::EnergyOf(EnergyType::Lightning),
                                selection: Selection::UpTo(n(1)),
                                store: Var(3),
                            },
                            Effect::attach_freely(
                                Var(3),
                                PokemonGroup::Field(PlayerSpec::You),
                                Var(4),
                                Var(5),
                            ),
                        ]),
                    ),
                ]))
                .when(Cond::Or(vec![
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、自分の「{card_name}」につける。（値 1、自分の手札、超エネルギー）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から超エネルギーを1枚選び、\
              自分の「{card_name}」につける。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                                    filter: PokemonFilter::SameName(p.card(0)?),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、超エネルギー、自分のベンチの超ポケモン）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札から超エネルギーを1枚選び、自分のベンチの超ポケモンにつける。\
              その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::OfType(EnergyType::Psychic),
                        ),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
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
                                        from: PokemonGroup::Bench(PlayerSpec::You),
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
                    )
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 3）
    Entry {
        key: "自分の番に1回使える。自分の手札が3枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(3),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 3）
    // 規則 〜なら、：このポケモンがバトル場にいる ＋ 句 {n}枚になるように引く。（値 4）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に1回使える。自分の手札が3枚になるように、山札を引く。\
              このポケモンがバトル場にいるなら、4枚になるように引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurnByName,
                UseEffect::new(Effect::If {
                    cond: Cond::IsActive(Target::This),
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(4),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(3),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    })),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 5）
    Entry {
        key: "自分の番に1回使える。自分の手札が5枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(5),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "自分の番に1回使える。自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(6),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から「{card_name}」を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある「{card_name}」を、1枚トラッシュする。\
              その後、このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::SameName(p.card(0)?),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::This,
                                    EvolveTiming::AnyTime,
                                ),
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
                    ])),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から「{card_name}」を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある「{card_name}」を、1枚トラッシュする。\
              その後、山札を2枚引く。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::SameName(p.card(0)?),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、「ウルトラビースト」）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある「ウルトラビースト」を1枚トラッシュする。\
              その後、山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::PokemonWithTag(CardTag::UltraBeast),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、フェアリーエネルギー、自分のポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にあるフェアリーエネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Fairy),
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
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、ポケモン）
    // 規則 その後、 ＋ 句 {who}のHPを「{n}」回復する。（値 60、このポケモン）
    Entry {
        key: "自分の番に1回使える。自分の手札にあるポケモンを1枚トラッシュする。\
              その後、このポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Pokemon,
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::Heal {
                        target: Target::This,
                        amount: n(60),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、水エネルギー）
    // 規則 その後、 ＋ 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある水エネルギーを、1枚トラッシュする。\
              その後、相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::EnergyOf(EnergyType::Water),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::switch_opponent_active(Var(1))),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、炎エネルギー）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に1回使える。自分の手札にある炎エネルギーを1枚トラッシュする。\
              その後、山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、炎エネルギー）
    // 規則 その後、 ＋ 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある炎エネルギーを、1枚トラッシュする。\
              その後、相手のポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::EnergyOf(EnergyType::Fire),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::Opponent),
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(1)),
                            count: n(2),
                        },
                    ])),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 2、炎エネルギー）
    // 規則 その後、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある炎エネルギーを、2枚トラッシュする。\
              その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::EnergyOf(EnergyType::Fire),
                        Selection::Between(n(2), n(2)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::gust_opponent(Var(1))),
                )
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                    },
                    Cmp::Ge,
                    n(2),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、鋼ポケモン）
    // 規則 その後、 ＋ 句 {who}のHPを「{n}」回復する。（値 100、このポケモン）
    Entry {
        key: "自分の番に1回使える。自分の手札にある鋼ポケモンを1枚トラッシュする。\
              その後、このポケモンのHPを「100」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::PokemonOfType(EnergyType::Metal),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::Heal {
                        target: Target::This,
                        amount: n(100),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札から{cards}を{n}枚選び、ロストゾーンに置く。（値 2、雷エネルギー）
    // 規則 その後、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札にある雷エネルギーを2枚、ロストゾーンに置く。\
              その後、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::EnergyOf(EnergyType::Lightning),
                        Selection::Between(n(2), n(2)),
                        Destination::LostZone,
                        Var(0),
                    )
                    .and_then(Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    )),
                )
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                    },
                    Cmp::Ge,
                    n(2),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札の枚数が、{count}と同じ枚数になるように、山札を引く。（値 自分の場の「フュージョン」のポケモンの数）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札の枚数が、\
              自分の場の「フュージョン」のポケモンの数と同じ枚数になるように、\
              山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::WithTag(CardTag::FusionStrike),
                        },
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に1回使える。自分の手札を1枚トラッシュする。\
              その後、山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に1回使える。自分の手札を1枚トラッシュする。\
              その後、山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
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
                ),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分の手札を1枚選び、山札の上のカードと入れ替える。
    Entry {
        key: "自分の番に1回使える。\
              自分の手札を1枚選び、山札の上のカードと入れ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(1),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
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
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札を{n}枚トラッシュする。（値 3）
    // 規則 その後、 ＋ 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に1回使える。自分の手札を3枚トラッシュする。\
              その後、このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Between(n(3), n(3)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::This,
                                    EvolveTiming::AnyTime,
                                ),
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
                    ])),
                )
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(3),
                )),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に1回使える。\
              自分の手札をすべてウラにして切り、山札の下にもどす。\
              その後、山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::ShuffleToDeckBottom { cards: Var(0) },
                    ])
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に1回使える。自分の手札をすべてトラッシュし、山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                        count: n(3),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の番に1回使える。自分の手札をすべてトラッシュし、山札を4枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                        count: n(4),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 20、草ポケモン）
    Entry {
        key: "自分の番に1回使える。\
              自分の草ポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Grass),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(20),
                    },
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべてウラにして切り、山札の下にもどす。その後、選ばれたプレイヤーは山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の番に1回使える。\
              自分または相手のどちらかを選び、選ばれたプレイヤーは、\
              手札をすべてウラにして切り、山札の下にもどす。\
              その後、選ばれたプレイヤーは山札を4枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::If {
                    cond: Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                    ]),
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::seq([
                                Effect::CollectCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    filter: CardFilter::Any,
                                    store: Var(0),
                                },
                                Effect::ShuffleToDeckBottom { cards: Var(0) },
                            ])
                            .and_then(Effect::Draw {
                                player: PlayerSpec::You,
                                count: n(4),
                            }),
                            Effect::seq([
                                Effect::CollectCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    filter: CardFilter::Any,
                                    store: Var(1),
                                },
                                Effect::ShuffleToDeckBottom { cards: Var(1) },
                            ])
                            .and_then(Effect::Draw {
                                player: PlayerSpec::Opponent,
                                count: n(4),
                            }),
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::If {
                        cond: Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        then: Box::new(
                            Effect::seq([
                                Effect::CollectCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    filter: CardFilter::Any,
                                    store: Var(0),
                                },
                                Effect::ShuffleToDeckBottom { cards: Var(0) },
                            ])
                            .and_then(Effect::Draw {
                                player: PlayerSpec::You,
                                count: n(4),
                            }),
                        ),
                        otherwise: Some(Box::new(Effect::when(
                            Cond::Compare(
                                Expr::CardsIn {
                                    player: PlayerSpec::Opponent,
                                    zone: CardZone::Hand,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                            Effect::seq([
                                Effect::CollectCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::Opponent,
                                        zone: CardZone::Hand,
                                    },
                                    filter: CardFilter::Any,
                                    store: Var(1),
                                },
                                Effect::ShuffleToDeckBottom { cards: Var(1) },
                            ])
                            .and_then(Effect::Draw {
                                player: PlayerSpec::Opponent,
                                count: n(4),
                            }),
                        ))),
                    })),
                })
                .when(Cond::Or(vec![
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ])),
            ))
        },
    },
    // 全体 自分の番に1回使える。{type}エネルギーがついている自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。（値 超、20）
    Entry {
        key: "自分の番に1回使える。\
              超エネルギーがついている自分のバトルポケモンのHPを「20」回復し、\
              特殊状態も1つ回復する。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(20),
                    },
                    Effect::RecoverCondition {
                        target: Target::Active(PlayerSpec::You),
                        condition: None,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::EnergiesOf(Target::Active(PlayerSpec::You), EnergyType::Psychic),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、1回使える。このカードをベンチに出す。その後、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、\
              1回使える。このカードをベンチに出す。その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(activated_in_discard(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ]))
                .when(Cond::And(vec![
                    Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Eq,
                        n(0),
                    ),
                ])),
            ))
        },
    },
    // 全体 自分の番に、このカードが手札にあり、相手の場に2進化ポケモンがいるなら、1回使える。このカードをベンチに出す。
    Entry {
        key: "自分の番に、このカードが手札にあり、相手の場に2進化ポケモンがいるなら、\
              1回使える。このカードをベンチに出す。",
        build: |_| {
            Ok(benched_from_hand(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::Opponent),
                PokemonFilter::OfStage(Stage::Stage2),
            )))
        },
    },
    // 全体 自分の番に、このカードが手札にあり、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、1回使える。このカードをベンチに出す。
    Entry {
        key: "自分の番に、このカードが手札にあり、自分のサイドの残り枚数が、\
              相手のサイドの残り枚数より多いなら、1回使える。\
              このカードをベンチに出す。",
        build: |_| {
            Ok(benched_from_hand(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            )))
        },
    },
    // 全体 自分の番に、このカードが手札にあり、自分の場に{type}タイプの「メガシンカex」がいるなら、1回使える。このカードをベンチに出す。（値 無色）
    Entry {
        key: "自分の番に、このカードが手札にあり、\
              自分の場に無色タイプの「メガシンカex」がいるなら、1回使える。\
              このカードをベンチに出す。",
        build: |_| {
            Ok(benched_from_hand(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::AllOf(PokemonTraits {
                    energy_type: Some(EnergyType::Colorless),
                    tag: Some(CardTag::MegaEx),
                    ..PokemonTraits::default()
                }),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札からベンチに出したとき、1回使えて、使ったなら、自分の番は終わる。自分の山札から「ポケモンVMAX」を{n}枚まで選び、ベンチに出す。そして山札を切る。（値 2）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使えて、\
              使ったなら、自分の番は終わる。\
              自分の山札から「ポケモンVMAX」を2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::search_deck(
                        CardFilter::PokemonWithTag(CardTag::VMax),
                        Selection::UpTo(n(2)),
                        Destination::Bench,
                        Var(0),
                    ),
                    Effect::EndTurn,
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 おたがいのバトルポケモンを、それぞれ{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              おたがいのバトルポケモンを、それぞれどくとこんらんにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 それぞれ山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、それぞれ山札を4枚引く。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 おたがいの場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              おたがいの場のポケモンについている「ポケモンのどうぐ」を1枚選び、\
              トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Tools(Target::BothFields),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 このポケモンをバトルポケモンと入れ替える。
    // 規則 入れ替えた場合、 ＋ 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              このポケモンをバトルポケモンと入れ替える。\
              入れ替えた場合、\
              自分の場のポケモンについているエネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ])),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 このポケモンをバトルポケモンと入れ替える。
    // 規則 入れ替えた場合、 ＋ 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 水エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              このポケモンをバトルポケモンと入れ替える。\
              入れ替えた場合、自分の場のポケモンについている水エネルギーを好きなだけ、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::This,
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ])),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              コインを1回投げオモテなら、自分のトラッシュからサポートを1枚選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(
                        Cond::heads(Var(1)),
                        Effect::take_cards(
                            CardZone::Discard,
                            CardFilter::Trainer(TrainerKind::Supporter),
                            Selection::Exactly(n(1)),
                            Destination::Hand,
                            Var(0),
                        ),
                    ),
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 場に出ているスタジアムをトラッシュする。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              場に出ているスタジアムをトラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージを受けない。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              次の相手の番の終わりまで、この「ミミッキュV」は、\
              相手のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                    Duration::UntilEndOfOpponentsNextTurn,
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、特殊エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手のバトルポケモンについている特殊エネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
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
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 {who}についている{energy_kind}を{n}個選び、トラッシュする。（値 1、相手のバトルポケモン、特殊エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手のバトルポケモンについている特殊エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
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
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::switch_opponent_active(Var(0)),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 相手のベンチポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、1）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手のベンチポケモン2匹に、それぞれダメカンを1個のせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(1),
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 1、相手のポケモン1匹）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手のポケモン1匹に、ダメカンを1個のせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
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
                        count: n(1),
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、特殊エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手の場のポケモンについている特殊エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 相手の山札を上から{n}枚トラッシュする。（値 1）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手の山札を上から1枚トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 相手の手札を見て、その中から{cards}を好きなだけ選び、相手のベンチに出す。（値 たねポケモン）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              相手の手札を見て、その中にあるたねポケモンを、\
              好きなだけ相手のベンチに出す。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::when(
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
                            selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::Opponent)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Bench,
                        },
                    ]),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分のトラッシュから「{card_name}」と「{card_name}」をそれぞれ{n}枚まで選び、相手に見せて、手札に加える。（値 1）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分のトラッシュから「{card_name}」と「{card_name}\
              」をそれぞれ1枚まで選び、相手に見せて、手札に加える。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::Between(
                            Expr::Holds(Box::new(Cond::And(vec![Cond::Not(Box::new(
                                Cond::Compare(
                                    Expr::SelectableCards {
                                        from: CardSource::Zone {
                                            player: PlayerSpec::You,
                                            zone: CardZone::Discard,
                                        },
                                        filter: CardFilter::SameName(p.card(1)?),
                                    },
                                    Cmp::Ge,
                                    n(1),
                                ),
                            ))]))),
                            n(1),
                        ),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(1)?),
                        selection: Selection::Between(
                            Expr::Holds(Box::new(Cond::And(vec![Cond::Not(Box::new(
                                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            ))]))),
                            n(1),
                        ),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分のトラッシュからサポートを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。（値 1、サポート）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分のトラッシュにあるサポートを1枚、相手に見せてから、\
              山札の上にもどす。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::DeckTop,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 10、自分のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分のバトルポケモンのHPを「10」回復する。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(10),
                },
            )))
        },
    },
    // 全体 自分の番に、このカードを手札からベンチに出したとき、1回使える。自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。（値 30）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分のバトルポケモンのHPを「30」回復し、特殊状態も1つ回復する。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(30),
                    },
                    Effect::RecoverCondition {
                        target: Target::Active(PlayerSpec::You),
                        condition: None,
                    },
                ]),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の場のポケモンについている{type}エネルギーを好きなだけ、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。（値 雷）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の場のポケモンについている雷エネルギーを好きなだけ、\
              このポケモンにつけ替える。\
              つけ替えた場合、このポケモンをバトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Lightning),
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::AttachEnergy {
                                cards: Var(0),
                                to: Target::This,
                            },
                            Effect::seq([
                                Effect::CollectPokemon {
                                    target: Target::This,
                                    store: Var(1),
                                },
                                Effect::Switch {
                                    player: PlayerSpec::You,
                                    with: Var(1),
                                    receiver: SwitchReceiver::Benched,
                                },
                            ]),
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、、名前に「ロトム」とつくグッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から、名前に「ロトム」とつくグッズを2枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Item),
                        CardFilter::NameContains(name_part("ロトム")?),
                    ]),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 3）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から「{card_name}」を3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::SameName(p.card(0)?),
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札から「ポケモンのどうぐ」を1枚選び、このポケモンにつける。そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から「ポケモンのどうぐ」を1枚選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::Trainer(TrainerKind::Tool),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachTool {
                        cards: Var(0),
                        to: Target::This,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 3、「基本闘エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札から「基本闘エネルギー」を3枚まで選び、トラッシュする。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck(
                    CardFilter::BasicEnergyOf(EnergyType::Fighting),
                    Selection::UpTo(n(3)),
                    Destination::Discard,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    // 規則 この番、名前に「{card_name}」とつく特性を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。\
              この番、名前に「{card_name}」とつく特性を使っていたなら、\
              この特性は使えない。",
        build: |p| {
            Ok(declared(
                Declared::new(
                    DeclaredWhen::PlayedToBench,
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Supporter),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                )
                .when(Cond::Not(Box::new(Cond::UsedAbilityNamed(
                    PlayerSpec::You,
                    p.card_name(0)?.to_owned(),
                )))),
            ))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札にあるサポートを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札にある基本エネルギーを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck_revealed(
                    CardFilter::BasicEnergy,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札にある基本エネルギーを3枚まで、トラッシュする。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::search_deck(
                    CardFilter::BasicEnergy,
                    Selection::UpTo(n(3)),
                    Destination::Discard,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札を上から{n}枚トラッシュする。（値 3）
    // 規則 その後、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、基本エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札を上から3枚トラッシュする。\
              その後、トラッシュにある基本エネルギーを1枚、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                }
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ])),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、このポケモンにつける。（値 4、1、基本エネルギー）
    // 規則 注記 残りのカードはウラにして切り、山札の下にもどす。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の山札を上から4枚見て、その中から基本エネルギーを1枚選び、\
              このポケモンにつける。残りのカードはウラにして切り、山札の下にもどす。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(4),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::ShuffleToDeckBottom { cards: Var(2) },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本闘エネルギー」）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札から「基本闘エネルギー」を2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Fighting),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、悪エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札から悪エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、超エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札から超エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Psychic),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、闘エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札から闘エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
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
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札が6枚になるように、山札を引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |p| {
            Ok(declared(
                Declared::new(
                    DeclaredWhen::PlayedToBench,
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
                )
                .when(Cond::Not(Box::new(Cond::UsedAbilityNamed(
                    PlayerSpec::You,
                    p.card_name(0)?.to_owned(),
                )))),
            ))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 2、悪エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札にある悪エネルギーを2枚、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚選び、このポケモンにつける。（値 2、超エネルギー）
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札にある超エネルギーを2枚、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Psychic),
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札からベンチに出したとき、1回使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 6）
    // 規則 この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。
    Entry {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              自分の手札をすべてトラッシュし、山札を6枚引く。\
              この番、すでに別の「{card_name}」を使っていたなら、\
              この特性は使えない。",
        build: |p| {
            Ok(declared(
                Declared::new(
                    DeclaredWhen::PlayedToBench,
                    Effect::seq([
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
                    ]),
                )
                .when(Cond::Not(Box::new(Cond::UsedAbilityNamed(
                    PlayerSpec::You,
                    p.card_name(0)?.to_owned(),
                )))),
            ))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 おたがいのバトルポケモンを、それぞれ{condition}と{condition}にする。（値 どく、ねむり）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              おたがいのバトルポケモンを、それぞれどくとねむりにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::seq([
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::You),
                            SpecialCondition::Poisoned,
                        ),
                        Effect::apply_condition(
                            Target::Active(PlayerSpec::You),
                            SpecialCondition::Asleep,
                        ),
                    ]),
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 おたがいのプレイヤーは、それぞれ山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              おたがいのプレイヤーは、それぞれ山札を1枚引く。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                    },
                ]),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。おたがいのプレイヤーは、それぞれ自分のトラッシュからたねポケモンを1枚選び、自分のベンチに出す。（ベンチに出すのは相手から行う。）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              おたがいのプレイヤーは、\
              それぞれ自分のトラッシュからたねポケモンを1枚選び、自分のベンチに出す。\
              （ベンチに出すのは相手から行う。）",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::when(
                        Cond::Compare(Expr::BenchRoom(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::Opponent,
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
                        ]),
                    ),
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
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::Bench,
                            },
                        ]),
                    ),
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 それぞれ山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、\
              山札の下にもどす。その後、それぞれ山札を4枚引く。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::ShuffleToDeckBottom { cards: Var(0) },
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::ShuffleToDeckBottom { cards: Var(1) },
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 100、自分のたねポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              この番、自分のたねポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+100」される。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                    ),
                    effect: ContinuousEffect::DamageToOpponentsActive(100),
                    duration: Duration::ThisTurn,
                    per: None,
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              コインを1回投げオモテなら、\
              相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {coins}オモテの数ぶん、相手の手札からオモテを見ないで選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 2、コインを{n}回投げ、）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              コインを2回投げ、オモテの数ぶん、相手の手札からオモテを見ないで選び、\
              そのカードのオモテを見て、相手の山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(2)),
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 ダメカン{n}個を、相手の「ポケモンGX・EX」に好きなようにのせる。（値 6）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              ダメカン6個を、相手の「ポケモンGX・EX」に好きなようにのせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        PokemonFilter::WithTag(CardTag::GxOrOldEx),
                    ),
                    Effect::Repeat {
                        times: n(6),
                        body: Box::new(Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::WithTag(CardTag::GxOrOldEx),
                                selection: Selection::Exactly(n(1)),
                                store: Var(0),
                            },
                            Effect::PlaceDamageCounters {
                                target: Target::Chosen(Var(0)),
                                count: n(1),
                            },
                        ])),
                    },
                ),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージや効果を受けない。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              次の相手の番の終わりまで、このポケモンは、\
              相手のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                        Duration::UntilEndOfOpponentsNextTurn,
                    ),
                    continuous(
                        Target::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                        Duration::UntilEndOfOpponentsNextTurn,
                    ),
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージを受けない。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              次の相手の番の終わりまで、このポケモンは、\
              相手のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                continuous(
                    Target::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                    Duration::UntilEndOfOpponentsNextTurn,
                ),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからエネルギーを{n}枚まで選び、相手のポケモンに好きなようにつける。（値 3）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のトラッシュからエネルギーを3枚まで選び、\
              相手のポケモンに好きなようにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        PokemonFilter::Any,
                    ),
                    Effect::seq([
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
                    ]),
                ),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のトラッシュからサポートを1枚選び、相手の手札にもどす。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のトラッシュからサポートを1枚選び、相手の手札にもどす。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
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
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のトラッシュからたねポケモンを{n}枚選び、相手のベンチに出す。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のトラッシュにあるたねポケモンを1枚、相手のベンチに出す。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手のベンチポケモンにつけ替える。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンについているエネルギーを1個選び、\
              相手のベンチポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の山札の上にもどす。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンについているエネルギーを1個選び、\
              相手の山札の上にもどす。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::discard_energy(
                    Target::Active(PlayerSpec::Opponent),
                    Selection::Units(n(1)),
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のバトルポケモンを{condition}と{condition}と{condition}にする。（値 どく、やけど、こんらん）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをどくとやけどとこんらんにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、やけど）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをどくとやけどにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをねむりにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Asleep,
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}を{condition}にする。（値 マヒ、相手のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のバトルポケモンをマヒにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Paralyzed,
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のベンチの残りHPが「{n}」以下のポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 90、1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のベンチの残りHPが「90」以下のポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::RemainingHpAtMost(Hp(90)),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::Opponent,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。（値 1、進化ポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のベンチの進化ポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            evolved: true,
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::Opponent,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::gust_opponent(Var(0)),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
                        count: n(2),
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のポケモン1匹）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のポケモン1匹に、ダメカンを3個のせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
                        count: n(3),
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手のポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手のポケモン2匹に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の山札を上から{n}枚トラッシュする。（値 3）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の山札を上から3枚トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(0),
                },
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の山札を上から{n}枚見て、その中にあるグッズを、好きなだけトラッシュする。残りのカードは山札にもどして切る。（値 6）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の山札を上から6枚見て、その中にあるグッズを、\
              好きなだけトラッシュする。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(6),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Trainer(TrainerKind::Item),
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札からオモテを見ないで1枚選び、そのカードのオモテを見てから、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札からオモテを見ないで2枚選び、そのカードのオモテを見てから、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の手札を見て、その中から{cards}を好きなだけ選び、相手のベンチに出す。（値 たねポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札を見て、その中からたねポケモンを好きなだけ選び、\
              相手のベンチに出す。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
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
                            selection: Selection::UpTo(Expr::BenchRoom(PlayerSpec::Opponent)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Bench,
                        },
                    ]),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手のポケモンにつける。（値 1、エネルギー）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札を見て、その中からエネルギーを1枚選び、\
              相手のポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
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
                            Effect::ChooseReceiver {
                                energy: Var(0),
                                from: PokemonGroup::Field(PlayerSpec::Opponent),
                                filter: PokemonFilter::Any,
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
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを{n}枚選び、相手の山札にもどして切る。（値 2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札を見て、その中からエネルギーを2枚選び、\
              相手の山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(2)),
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の手札を見て、その中からカードを{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の手札を見て、その中にあるカードを、1枚トラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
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
                ]),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の進化しているベンチポケモンを1匹選び、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の進化しているベンチポケモンを1匹選び、\
              「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Evolved,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Devolve {
                        target: Target::Chosen(Var(0)),
                        to: Destination::Hand,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 相手の進化しているポケモン全員の上から、それぞれ「進化カード」を{n}枚ずつはがして退化させる。（値 1）
    // 規則 注記 はがしたカードは、相手の手札にもどす。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              相手の進化しているポケモン全員の上から、\
              それぞれ「進化カード」を1枚はがして退化させる。\
              はがしたカードは、相手の手札にもどす。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Evolved,
                        store: Var(0),
                    },
                    Effect::Devolve {
                        target: Target::Chosen(Var(0)),
                        to: Destination::Hand,
                    },
                ]),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のトラッシュから「{card_name}」を{n}枚まで選び、このポケモンにつける。（値 2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから「{card_name}」を2枚まで選び、\
              このポケモンにつける。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分のトラッシュから「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから「{card_name}」を2枚まで選び、\
              相手に見せて、手札に加える。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::SameName(p.card(0)?),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「ポケモンのどうぐ」）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから「ポケモンのどうぐ」を2枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Tool),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {pile}から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 2、自分のトラッシュ、「基本鋼エネルギー」、自分の鋼ポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから「基本鋼エネルギー」を2枚まで選び、\
              自分の鋼ポケモンに好きなようにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Metal),
                    ),
                    Effect::seq([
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
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::OfType(EnergyType::Metal),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、水エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュから水エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分のトラッシュから「{card_name}」を{n}枚選び、ベンチに出す。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュにある「{card_name}」を1枚、ベンチに出す。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::SameName(p.card(0)?),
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュにあるグッズを1枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、サポート）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュにあるサポートを2枚、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::Exactly(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、水エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュにある水エネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::EnergyOf(EnergyType::Water),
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、草エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のトラッシュにある草エネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のバトルポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(30),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 80、自分のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のバトルポケモンのHPを「80」回復する。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(80),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}のHPを「{n}」回復する。（値 90、自分のバトルポケモン）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のバトルポケモンのHPを「90」回復する。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(90),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分のバトル場の{kind}のHPを、すべて回復する。（値 草ポケモン）
    // 規則 その後、 ＋ 句 回復したポケモンについているエネルギーを、すべてトラッシュする。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のバトル場の草ポケモンのHPを、すべて回復する。\
              その後、回復したポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Active(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            energy_type: Some(EnergyType::Grass),
                            damaged: true,
                            ..PokemonTraits::default()
                        }),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                    },
                ])
                .and_then(Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::when(
                        Cond::Not(Box::new(Cond::Compare(
                            Expr::DamageCounters(Target::Chosen(Var(1))),
                            Cmp::Ge,
                            n(1),
                        ))),
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Attached(Target::Chosen(Var(1))),
                                filter: CardFilter::Any,
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::Discard,
                            },
                        ]),
                    )),
                }),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 {who}のHPを、すべて回復する。（値 自分のポケモン1匹）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のポケモン1匹のHPを、すべて回復する。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。自分のポケモン（「{card_name}」をのぞく）を1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分のポケモン（「{card_name}」をのぞく）を1匹選び、\
              そのポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            except_name: Some(p.card(0)?),
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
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
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から「{card_name}」または「{card_name}」を{n}枚選び、ベンチに出す。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「{card_name}」または「{card_name}」\
              を1枚選び、ベンチに出す。そして山札を切る。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck(
                    CardFilter::AnyOf(vec![
                        CardFilter::SameName(p.card(0)?),
                        CardFilter::SameName(p.card(1)?),
                    ]),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「{card_name}」を1枚選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck(
                    CardFilter::SameName(p.card(0)?),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「ポケモンのどうぐ」を3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Tool),
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 5、「基本悪エネルギー」、自分の「マリィのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「基本悪エネルギー」を5枚まで選び、\
              自分の「マリィのポケモン」に好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::WithTag(owned_by("マリィ")?),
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
                                selection: Selection::UpTo(n(5)),
                                store: Var(0),
                            },
                            Effect::attach_freely_among(
                                Var(0),
                                PokemonGroup::Field(PlayerSpec::You),
                                PokemonFilter::WithTag(owned_by("マリィ")?),
                                Var(1),
                                Var(2),
                            ),
                        ]),
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から「基本炎エネルギー」を3枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
                                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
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
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札からサポートを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Supporter),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札からトレーナーズを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck_revealed(
                    CardFilter::AnyTrainer,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札からトレーナーズを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck_revealed(
                    CardFilter::AnyTrainer,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札から基本エネルギーを3枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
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
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札にあるグッズを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札にある好きなカードを1枚、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の山札またはトラッシュのどちらかを選ぶ。その中からサポートを1枚選び、相手に見せて、手札に加える。山札を見たなら、山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札またはトラッシュのどちらかを選ぶ。\
              その中からサポートを1枚選び、相手に見せて、手札に加える。\
              山札を見たなら、山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::Trainer(TrainerKind::Supporter),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::If {
                        cond: Cond::Compare(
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
                        then: Box::new(Effect::ChooseOne {
                            chooser: PlayerSpec::You,
                            options: vec![
                                Effect::search_deck_revealed(
                                    CardFilter::Trainer(TrainerKind::Supporter),
                                    Selection::Exactly(n(1)),
                                    Destination::Hand,
                                    Var(0),
                                ),
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Zone {
                                            player: PlayerSpec::You,
                                            zone: CardZone::Discard,
                                        },
                                        filter: CardFilter::Trainer(TrainerKind::Supporter),
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(1),
                                    },
                                    Effect::MoveCardsRevealed {
                                        cards: Var(1),
                                        to: Destination::Hand,
                                    },
                                ]),
                            ],
                        }),
                        otherwise: Some(Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::Trainer(TrainerKind::Supporter),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(1),
                                to: Destination::Hand,
                            },
                        ]))),
                    }),
                    otherwise: Some(Box::new(Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Supporter),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ))),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を2枚引く。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を3枚引く。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 3、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を上から3枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(3),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 4、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を上から4枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(4),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{energy_kind}をすべて、このポケモンにつける。（値 5、炎エネルギー）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を上から5枚トラッシュし、その中にある炎エネルギーをすべて、\
              このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::seq([
                        Effect::DiscardDeckTop {
                            player: PlayerSpec::You,
                            count: n(5),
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、このポケモンにつける。（値 6、悪エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を上から6枚見て、その中にある悪エネルギーを好きなだけ、\
              このポケモンにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(6),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::EnergyOf(EnergyType::Darkness),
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
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 8、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を上から8枚見て、その中から基本エネルギーを好きなだけ選び、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(8),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、自分のポケモンに好きなようにつける。（値 8、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の山札を上から8枚見て、その中にある基本エネルギーを好きなだけ、\
              自分のポケモンに好きなようにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(8),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergy,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::attach_freely(
                        Var(1),
                        PokemonGroup::Field(PlayerSpec::You),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。
    // 句 自分の{kind}全員のHPを、すべて回復する。（値 進化ポケモン）
    // 規則 その後、 ＋ 句 回復したポケモンについているエネルギーを、すべてトラッシュする。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、1回使える。\
              自分の進化ポケモン全員のHPを、すべて回復する。\
              その後、回復したポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::Evolved,
                Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            evolved: true,
                            damaged: true,
                            ..PokemonTraits::default()
                        }),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                    },
                ])
                .and_then(Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::when(
                        Cond::Not(Box::new(Cond::Compare(
                            Expr::DamageCounters(Target::Chosen(Var(1))),
                            Cmp::Ge,
                            n(1),
                        ))),
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Attached(Target::Chosen(Var(1))),
                                filter: CardFilter::Any,
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::Discard,
                            },
                        ]),
                    )),
                }),
            )))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。コインを1回投げオモテなら、相手の山札を上から{n}枚トラッシュする。ウラなら、自分の山札を上から{n}枚トラッシュする。（値 5、5）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。\
              コインを1回投げオモテなら、相手の山札を上から5枚トラッシュする。\
              ウラなら、自分の山札を上から5枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::This),
                effect: Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::If {
                        cond: Cond::heads(Var(0)),
                        then: Box::new(Effect::DiscardDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(5),
                            store: Var(1),
                        }),
                        otherwise: Some(Box::new(Effect::DiscardDeckTop {
                            player: PlayerSpec::You,
                            count: n(5),
                            store: Var(2),
                        })),
                    },
                ]),
            }))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。自分の山札を上から{n}枚トラッシュする。（値 5）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、必ず1回使う。\
              自分の山札を上から5枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::This),
                effect: Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
            }))
        },
    },
    // 規則 自分の番に、このカードを手札から出して進化させたとき、1回使える。 ＋ 規則 〜なら、：自分の場に{kind}がいる（値 「テラスタル」のポケモン）
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたとき、\
              自分の場に「テラスタル」のポケモンがいるなら、1回使える。\
              自分の山札からトレーナーズを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(
                Declared::new(
                    DeclaredWhen::Evolved,
                    Effect::search_deck_revealed(
                        CardFilter::AnyTrainer,
                        Selection::UpTo(n(2)),
                        Destination::Hand,
                        Var(0),
                    ),
                )
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::Terastal),
                )),
            ))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手のバトルポケモンについているエネルギーを{n}個選び、トラッシュする。（値 1）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたときと、\
              このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、\
              それぞれ1回使える。\
              相手のバトルポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(declared_and_triggered(
                Declared::new(
                    DeclaredWhen::Evolved,
                    Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(0),
                    ),
                ),
                Trigger {
                    when: TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::AttackDamageInActive(
                            DamageCondition::OpponentsPokemon,
                        ),
                    },
                    effect: optional(Effect::discard_energy(
                        Target::Active(PlayerSpec::Opponent),
                        Selection::Units(n(1)),
                        Var(1),
                    )),
                },
            ))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたときと、\
              このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、\
              それぞれ1回使える。相手の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(declared_and_triggered(
                Declared::new(
                    DeclaredWhen::Evolved,
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                        store: Var(0),
                    },
                ),
                Trigger {
                    when: TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::AttackDamageInActive(
                            DamageCondition::OpponentsPokemon,
                        ),
                    },
                    effect: optional(Effect::DiscardDeckTop {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                        store: Var(1),
                    }),
                },
            ))
        },
    },
    // 全体 自分の番に、このカードを手札から出して進化させたときと、このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、それぞれ1回使える。相手の手札からオモテを見ないで1枚選び、トラッシュする。
    Entry {
        key: "自分の番に、このカードを手札から出して進化させたときと、\
              このポケモンがバトル場で相手のワザのダメージを受けてきぜつしたとき、\
              それぞれ1回使える。\
              相手の手札からオモテを見ないで1枚選び、トラッシュする。",
        build: |_| {
            Ok(declared_and_triggered(
                Declared::new(
                    DeclaredWhen::Evolved,
                    Effect::seq([
                        Effect::PickUnseen {
                            player: PlayerSpec::Opponent,
                            count: n(1),
                            store: Var(0),
                        },
                        Effect::MoveCardsRevealed {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
                ),
                Trigger {
                    when: TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::AttackDamageInActive(
                            DamageCondition::OpponentsPokemon,
                        ),
                    },
                    effect: optional(Effect::seq([
                        Effect::PickUnseen {
                            player: PlayerSpec::Opponent,
                            count: n(1),
                            store: Var(1),
                        },
                        Effect::MoveCardsRevealed {
                            cards: Var(1),
                            to: Destination::Discard,
                        },
                    ])),
                },
            ))
        },
    },
    // 全体 自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。自分の山札から「{card_name}」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。そして山札を切る。
    Entry {
        key: "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。\
              自分の山札から「{card_name}」を1枚選び、\
              このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは\
              、すべて引きつぐ）。入れ替えたなら、このカードは山札にもどす。\
              そして山札を切る。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToBench,
                Effect::seq([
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
                    Effect::ReplaceCard {
                        card: Var(0),
                        pokemon: Target::This,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。
    // 句 自分の手札から{cards}を{n}枚まで選び、このポケモンにつける。（値 2、「基本水エネルギー」）
    Entry {
        key: "自分の番に、このポケモンがバトル場からベンチにもどったとき、1回使える。\
              自分の手札から「基本水エネルギー」を2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToBench,
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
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
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。（値 1、たねポケモン）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              相手のベンチのたねポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::OfStage(Stage::Basic),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::Opponent,
                        with: Var(0),
                        receiver: SwitchReceiver::Benched,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              相手のポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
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
                        count: n(2),
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、このポケモンにつける。（値 2、炎エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分のトラッシュから炎エネルギーを2枚まで選び、このポケモンにつける。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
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
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の場のポケモンについているエネルギーを好きなだけ、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の場のポケモンについているエネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 炎エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の場のポケモンについている炎エネルギーを好きなだけ、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 炎エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の場のポケモンについている炎エネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 鋼エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の場のポケモンについている鋼エネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の場のポケモンについている{energy}を好きなだけ選び、このポケモンにつけ替える。（値 闘エネルギー）
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の場のポケモンについている闘エネルギーを好きなだけ選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、このポケモンにつける。（値 3、「基本草エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、このポケモンがベンチからバトル場に出たとき、1回使える。\
              自分の山札から「基本草エネルギー」を3枚まで選び、このポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::This),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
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
            )))
        },
    },
    // 規則 自分の番に、このポケモンがベンチにいるなら、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。
    // 句 このポケモンをバトルポケモンと入れ替える。
    Entry {
        key: "自分の番に、このポケモンがベンチにいるなら、\
              自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。\
              このポケモンをバトルポケモンと入れ替える。",
        build: |_| {
            Ok(declared(
                Declared::new(
                    DeclaredWhen::EnergyAttached,
                    Effect::seq([
                        Effect::CollectPokemon {
                            target: Target::This,
                            store: Var(0),
                        },
                        Effect::Switch {
                            player: PlayerSpec::You,
                            with: Var(0),
                            receiver: SwitchReceiver::Benched,
                        },
                    ]),
                )
                .when(Cond::Not(Box::new(Cond::IsActive(Target::This)))),
            ))
        },
    },
    // 全体 自分の番に、このポケモンについている「基本{type}エネルギー」を{n}個トラッシュするなら、1回使える。自分の手札が{n}枚になるように、山札を引く。（値 雷、1、6）
    Entry {
        key: "自分の番に、\
              このポケモンについている「基本雷エネルギー」を1個トラッシュするなら、\
              1回使える。自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                            selection: Selection::Units(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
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
                ]))
                .when(Cond::And(vec![
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Lt,
                        n(6),
                    ),
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ])),
            ))
        },
    },
    // 全体 自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出し、さらにサイドを1枚とる。
    Entry {
        key: "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、\
              自分のベンチに空きがあるなら、手札に加える前に使える。\
              このポケモンを自分のベンチに出し、さらにサイドを1枚とる。",
        build: |_| {
            Ok(activated_as_prize(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(1),
                        },
                        Effect::when(
                            Cond::heads(Var(1)),
                            Effect::TakePrizes {
                                player: PlayerSpec::You,
                                count: 1,
                            },
                        ),
                    ]),
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番に、ウラになっている自分のサイドからこのカードをとったとき、自分のベンチに空きがあるなら、手札に加える前に使える。このポケモンを自分のベンチに出す。その後、コインを1回投げオモテなら、さらにサイドを1枚とる。
    Entry {
        key: "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、\
              自分のベンチに空きがあるなら、手札に加える前に使える。\
              このポケモンを自分のベンチに出す。\
              その後、コインを1回投げオモテなら、さらにサイドを1枚とる。",
        build: |_| {
            Ok(activated_as_prize(
                UseEffect::new(
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Bench,
                        },
                    ])
                    .and_then(Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(1),
                        },
                        Effect::when(
                            Cond::heads(Var(1)),
                            Effect::TakePrizes {
                                player: PlayerSpec::You,
                                count: 1,
                            },
                        ),
                    ])),
                )
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 自分の番に、自分の「{card_name}」がベンチからバトル場に出たとき、1回使える。
    // 句 自分のベンチポケモンについている{energy}を好きなだけ選び、バトルポケモンにつけ替える。（値 エネルギー）
    Entry {
        key: "自分の番に、\
              自分の「{card_name}」がベンチからバトル場に出たとき、\
              1回使える。\
              自分のベンチポケモンについているエネルギーを好きなだけ選び、\
              バトルポケモンにつけ替える。",
        build: |p| {
            Ok(declared(Declared::new(
                DeclaredWhen::MovedToActive(MovedPokemon::OwnNamed(p.card(0)?)),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::Active(PlayerSpec::You),
                    },
                ]),
            )))
        },
    },
    // 全体 自分の番に、自分の別の「{card_name}」が手札から出したポケモンに進化したなら、1回使える。このポケモンから進化するカードを、自分の山札から1枚選び、このポケモンにのせて進化させる。そして山札を切る。
    Entry {
        key: "自分の番に、\
              自分の別の「{card_name}」が手札から出したポケモンに進化したな\
              ら、1回使える。\
              このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |p| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Own)),
                effect: Effect::when(
                    Cond::And(vec![
                        Cond::EvolvedFrom(Target::EventPokemon, p.card(0)?),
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
                    ]),
                    optional(Effect::seq([
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::EvolvesFrom(
                                    Target::This,
                                    EvolveTiming::AnyTime,
                                ),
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
                    ])),
                ),
            }))
        },
    },
    // 全体 自分の番に、自分の手札から「{card_name}」を{n}枚トラッシュするなら、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "自分の番に、\
              自分の手札から「{card_name}」を1枚トラッシュするなら、\
              1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::gust_opponent(Var(0))).cost(UseCost::DiscardFromHand {
                    filter: CardFilter::SameName(p.card(0)?),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、「基本炎エネルギー」）
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 60、自分のポケモン）
    Entry {
        key: "自分の番に、自分の手札から「基本炎エネルギー」を1枚トラッシュするなら、\
              1回使える。\
              この番、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+60」される。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::DamageToOpponentsActive(60),
                    duration: Duration::ThisTurn,
                    per: None,
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、「基本炎エネルギー」）
    // 句 {who}を{condition}にする。（値 やけど、相手のバトルポケモン）
    Entry {
        key: "自分の番に、自分の手札から「基本炎エネルギー」を1枚トラッシュするなら、\
              1回使える。相手のバトルポケモンをやけどにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、「基本炎エネルギー」）
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "自分の番に、自分の手札から「基本炎エネルギー」を1枚トラッシュするなら、\
              1回使える。自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(7),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、「基本草エネルギー」）
    // 句 {who}に、ダメカンを{n}個のせる。（値 3、相手のベンチポケモン1匹）
    Entry {
        key: "自分の番に、自分の手札から「基本草エネルギー」を1枚トラッシュするなら、\
              1回使える。相手のベンチポケモン1匹に、ダメカンを3個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(3),
                    },
                ]))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Grass),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、エネルギー）
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に、自分の手札からエネルギーを1枚トラッシュするなら、\
              1回使える。自分の山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、エネルギー）
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "自分の番に、自分の手札からエネルギーを1枚トラッシュするなら、\
              1回使える。自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(6),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AnyTrainer,
                    ]))),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。
    // 句 このポケモンから進化するカードを、自分の山札から{n}枚選び、このポケモンにのせて進化させる。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、\
              1回使える。\
              このポケモンから進化するカードを、自分の山札から1枚選び、\
              このポケモンにのせて進化させる。そして山札を切る。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::EnergyAttached,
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
    // 規則 自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、1回使える。
    // 句 {who}を{condition}にする。（値 こんらん、相手のバトルポケモン）
    Entry {
        key: "自分の番に、自分の手札からエネルギーをこのポケモンにつけるたび、\
              1回使える。相手のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(declared(Declared::new(
                DeclaredWhen::EnergyAttached,
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            )))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、、ワザ「マッドパーティ」を持つポケモン）
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に、\
              自分の手札からワザ「マッドパーティ」を持つポケモンを1枚トラッシュするな\
              ら、1回使える。自分の山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::WithSkill(attack_named("マッドパーティ")?),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、水エネルギー）
    // 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のベンチポケモン1匹）
    Entry {
        key: "自分の番に、自分の手札から水エネルギーを1枚トラッシュするなら、\
              1回使える。相手のベンチポケモン1匹に、ダメカンを2個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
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
                ]))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、水エネルギー）
    // 句 相手のベンチポケモン{n}匹に、それぞれダメカンを{n}個のせる。（値 2、2）
    Entry {
        key: "自分の番に、自分の手札から水エネルギーを1枚トラッシュするなら、\
              1回使える。相手のベンチポケモン2匹に、それぞれダメカンを2個のせる。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(n(2)),
                        store: Var(0),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(2),
                    },
                ]))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::EnergyOf(EnergyType::Water),
                    count: 1,
                }),
            ))
        },
    },
    // 全体 自分の番に、自分の手札から{type}エネルギーをこのポケモンにつけるたび、このポケモンのHPを「{n}」回復する。（値 水、30）
    Entry {
        key: "自分の番に、自分の手札から水エネルギーをこのポケモンにつけるたび、\
              このポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyOfAttachedFromHand(EnergyType::Water),
                effect: Effect::Heal {
                    target: Target::This,
                    amount: n(30),
                },
            }))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、炎エネルギー）
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の炎ポケモン）
    Entry {
        key: "自分の番に、自分の手札から炎エネルギーを1枚トラッシュするなら、\
              1回使える。\
              この番、自分の炎ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fire),
                    ),
                    effect: ContinuousEffect::DamageToOpponentsActive(30),
                    duration: Duration::ThisTurn,
                    per: None,
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::EnergyOf(EnergyType::Fire),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札から{cards}を{n}枚トラッシュするなら、1回使える。（値 1、超エネルギー）
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 やけど、こんらん）
    Entry {
        key: "自分の番に、自分の手札から超エネルギーを1枚トラッシュするなら、\
              1回使える。相手のバトルポケモンをやけどとこんらんにする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Burned,
                    ),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ]))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::EnergyOf(EnergyType::Psychic),
                    count: 1,
                }),
            ))
        },
    },
    // 全体 自分の番に、自分の手札がこのカード1枚だけなら、1回使える。このカードをベンチに出す。その後、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に、自分の手札がこのカード1枚だけなら、1回使える。\
              このカードをベンチに出す。その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(activated_in_hand(
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                })
                .when(Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Eq,
                    n(0),
                ))
                .cost(UseCost::BenchThis),
            ))
        },
    },
    // 規則 自分の番に、自分の手札を{n}枚トラッシュするなら、1回使える。（値 1）
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の番に、自分の手札を1枚トラッシュするなら、1回使える。\
              自分の山札を2枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 1,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札を{n}枚トラッシュするなら、1回使える。（値 1）
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番に、自分の手札を1枚トラッシュするなら、1回使える。\
              自分の山札を3枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 1,
                }),
            ))
        },
    },
    // 全体 自分の番に、自分の手札を1枚山札の下にもどすなら、1回使える。自分の手札が{n}枚になるように、山札を引く。（値 5）
    Entry {
        key: "自分の番に、自分の手札を1枚山札の下にもどすなら、1回使える。\
              自分の手札が5枚になるように、山札を引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::DeckBottom,
                        Var(0),
                    ),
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
                ]))
                .when(Cond::And(vec![
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Le,
                        n(5),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に、自分の手札を{n}枚トラッシュするなら、1回使える。（値 2）
    // 句 自分の山札から「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の番に、自分の手札を2枚トラッシュするなら、1回使える。\
              自分の山札から「{card_name}」を1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::SameName(p.card(0)?),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 2,
                }),
            ))
        },
    },
    // 規則 自分の番に、自分の手札を{n}枚トラッシュするなら、1回使える。（値 2）
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "自分の番に、自分の手札を2枚トラッシュするなら、1回使える。\
              自分の山札を1枚引く。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 2,
                }),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 相手の山札を上から{n}枚見て、もとにもどす。（値 1）
    Entry {
        key: "自分の番に何回でも使える。相手の山札を上から1枚見て、もとにもどす。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(0),
                }),
            ))
        },
    },
    // 全体 自分の番に何回でも使える。自分のトラッシュから「基本{type}エネルギー」を1枚選び、自分の{type}ポケモンにつける。その後、つけたポケモンにダメカンを{n}個のせる。（きぜつするポケモンに、この特性は使えない。）（値 超、超、2）
    Entry {
        key: "自分の番に何回でも使える。\
              自分のトラッシュから「基本超エネルギー」を1枚選び、\
              自分の超ポケモンにつける。その後、つけたポケモンにダメカンを2個のせる。\
              （きぜつするポケモンに、この特性は使えない。）",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                energy_type: Some(EnergyType::Psychic),
                                remaining_hp: Some((Cmp::Gt, Hp(20))),
                                ..PokemonTraits::default()
                            }),
                        ),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                                selection: Selection::Exactly(n(1)),
                                store: Var(0),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                                Effect::seq([
                                    Effect::ChoosePokemon {
                                        chooser: PlayerSpec::You,
                                        from: PokemonGroup::Field(PlayerSpec::You),
                                        filter: PokemonFilter::AllOf(PokemonTraits {
                                            energy_type: Some(EnergyType::Psychic),
                                            remaining_hp: Some((Cmp::Gt, Hp(20))),
                                            ..PokemonTraits::default()
                                        }),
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
                    .and_then(Effect::PlaceDamageCounters {
                        target: Target::Chosen(Var(1)),
                        count: n(2),
                    }),
                ),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分のベンチポケモンについている{energy}を{n}個選び、バトルポケモンにつけ替える。（値 1、水エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分のベンチポケモンについている水エネルギーを1個、\
              バトルポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分のベンチポケモンについている{energy}を{n}個選び、バトルポケモンにつけ替える。（値 1、水エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分のベンチポケモンについている水エネルギーを1個選び、\
              バトルポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Water),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分のベンチポケモンについている{energy}を{n}個選び、バトルポケモンにつけ替える。（値 1、炎エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分のベンチポケモンについている炎エネルギーを1個選び、\
              バトルポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Fire),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場の{kind}にのっているダメカンを{n}個選び、自分の別のポケモンにのせ替える。（値 1、「ロケット団のポケモン」）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場の「ロケット団のポケモン」にのっているダメカンを1個選び、\
              自分の別のポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::Compare(
                        Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                        Cmp::Ge,
                        n(2),
                    ),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::DamagedWithTag(owned_by("ロケット団")?),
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
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(2)),
                            count: Expr::Count(Var(1)),
                        },
                    ]),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、「基本草エネルギー」）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについている「基本草エネルギー」を1個選び、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::BasicEnergyOf(EnergyType::Grass),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。（値 1、エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについているエネルギーを1個選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ])),
            ))
        },
    },
    // 全体 自分の番に何回でも使える。自分の場のポケモンについているエネルギーを1個選び、自分の別の「れんげき」のポケモンにつけ替える。
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについているエネルギーを1個選び、\
              自分の別の「れんげき」のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::If {
                        cond: Cond::Compare(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(CardTag::RapidStrike),
                            },
                            Cmp::Ge,
                            n(2),
                        ),
                        then: Box::new(Effect::CollectPokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::AllOf(PokemonTraits {
                                energy: Some(EnergyFilter::Attached),
                                ..PokemonTraits::default()
                            }),
                            store: Var(0),
                        }),
                        otherwise: Some(Box::new(Effect::CollectPokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::AllOf(PokemonTraits {
                                except_tag: Some(CardTag::RapidStrike),
                                energy: Some(EnergyFilter::Attached),
                                ..PokemonTraits::default()
                            }),
                            store: Var(0),
                        })),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(1),
                    },
                    Effect::ChooseReceiver {
                        energy: Var(1),
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OtherWithTag(Var(1), CardTag::RapidStrike),
                        store: Var(2),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::Chosen(Var(2)),
                    },
                ]))
                .when(Cond::Or(vec![
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::PokemonMatching {
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(CardTag::RapidStrike),
                            },
                            Cmp::Ge,
                            n(2),
                        ),
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                energy: Some(EnergyFilter::Attached),
                                ..PokemonTraits::default()
                            }),
                        ),
                    ]),
                    Cond::And(vec![
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::WithTag(CardTag::RapidStrike),
                        ),
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                except_tag: Some(CardTag::RapidStrike),
                                energy: Some(EnergyFilter::Attached),
                                ..PokemonTraits::default()
                            }),
                        ),
                    ]),
                ])),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、「基本悪エネルギー」）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについている基本悪エネルギーを1個、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::BasicEnergyOf(EnergyType::Darkness),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、特殊エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについている特殊エネルギーを1個選び、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、超エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについている超エネルギーを1個、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::EnergyOf(EnergyType::Psychic),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、鋼エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについている鋼エネルギーを1個選び、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::move_energy(
                    CardFilter::EnergyOf(EnergyType::Metal),
                    Var(0),
                    Var(1),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンについている{energy}を{n}個選び、このポケモンにつけ替える。（値 1、闘エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンについている闘エネルギーを1個選び、\
              このポケモンにつけ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::FieldExceptThis(PlayerSpec::You)),
                        filter: CardFilter::EnergyOf(EnergyType::Fighting),
                        selection: Selection::Units(n(1)),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の場のポケモンにのっているダメカンを{n}個選び、このポケモンにのせ替える。（値 1）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場のポケモンにのっているダメカンを1個選び、\
              このポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            except_this: true,
                            damaged: true,
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::RemoveDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(1),
                        store: Var(1),
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: Expr::Count(Var(1)),
                    },
                ])),
            ))
        },
    },
    // 全体 自分の番に何回でも使える。自分の場の{type}ポケモンにのっているダメカンを{n}個選び、自分の別の{type}ポケモンにのせ替える。（値 超、1、超）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の場の超ポケモンにのっているダメカンを1個選び、\
              自分の別の超ポケモンにのせ替える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            energy_type: Some(EnergyType::Psychic),
                            damaged: true,
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OtherOfType(Var(0), EnergyType::Psychic),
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
                ]))
                .when(Cond::And(vec![
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::AllOf(PokemonTraits {
                            energy_type: Some(EnergyType::Psychic),
                            damaged: true,
                            ..PokemonTraits::default()
                        }),
                    ),
                    Cond::Compare(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::OfType(EnergyType::Psychic),
                        },
                        Cmp::Ge,
                        n(2),
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本水エネルギー」、自分のポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から「基本水エネルギー」を1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、「基本炎エネルギー」、自分のポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から「基本炎エネルギー」を1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、「基本雷エネルギー」、自分の「ナンジャモのポケモン」）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から「基本雷エネルギー」を1枚選び、\
              自分の「ナンジャモのポケモン」につける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::WithTag(owned_by("ナンジャモ")?),
                    ),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::WithTag(owned_by("ナンジャモ")?),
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、悪エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から悪エネルギーを1枚選び、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、水エネルギー、ベンチの水ポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から水エネルギーを1枚選び、ベンチの水ポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Water),
                    ),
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
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::OfType(EnergyType::Water),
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
                )),
            ))
        },
    },
    // 全体 自分の番に何回でも使える。自分の手札から{type}エネルギーを1枚選び、自分の場にいるワザ「きままにおよぐ」を持つポケモンにつける。（値 水）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から水エネルギーを1枚選び、\
              自分の場にいるワザ「きままにおよぐ」を持つポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::EnergyOf(EnergyType::Water),
                            CardFilter::AttachableFromHand,
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ChooseReceiver {
                        energy: Var(0),
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::WithSkill(attack_named("きままにおよぐ")?),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::Chosen(Var(1)),
                    },
                ]))
                .when(Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithSkill(attack_named("きままにおよぐ")?),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分の手札、草エネルギー、自分のポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札から草エネルギーを1枚選び、\
              自分のポケモン（「ルールを持つポケモン」をのぞく）につける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::AllOf(PokemonTraits {
                            except_tag: Some(CardTag::RuleBox),
                            ..PokemonTraits::default()
                        }),
                    ),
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
                                    filter: PokemonFilter::AllOf(PokemonTraits {
                                        except_tag: Some(CardTag::RuleBox),
                                        ..PokemonTraits::default()
                                    }),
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、水エネルギー）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札にある水エネルギーを、1枚トラッシュする。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::EnergyOf(EnergyType::Water),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、特殊エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札にある特殊エネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::AllOf(vec![
                                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                    CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                                ]),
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、鋼エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札にある鋼エネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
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
                )),
            ))
        },
    },
    // 規則 自分の番に何回でも使える。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、雷エネルギー、自分のポケモン）
    Entry {
        key: "自分の番に何回でも使える。\
              自分の手札にある雷エネルギーを1枚、自分のポケモンにつける。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::Unlimited,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                )),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 {who}のHPを、すべて回復する。（値 このポケモン）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。このポケモンのHPを、すべて回復する。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::Heal {
                    target: Target::This,
                    amount: mul(Expr::DamageCounters(Target::This), n(10)),
                }),
            ))
        },
    },
    // 全体 自分の番に使える。この番、自分のたねポケモンの「ポケモンV」が使うワザのダメージで、相手のバトル場の「ポケモンVSTAR・VMAX」がきぜつしたなら、サイドを{n}枚多くとる。（値 1）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              この番、自分のたねポケモンの「ポケモンV」が使うワザのダメージで、\
              相手のバトル場の「ポケモンVSTAR・VMAX」がきぜつしたなら、\
              サイドを1枚多くとる。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_stage(Stage::Basic)
                            .tagged(TagFilter::With(CardTag::V)),
                    ),
                    effect: ContinuousEffect::MorePrizes {
                        count: 1,
                        from: PrizeSource::ActiveWithEitherTag(CardTag::VStar, CardTag::VMax),
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                }),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 次の相手の番、{field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 100、自分のポケモン全員）
    // 規則 注記 （新しく場に出したポケモンもふくむ。）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              次の相手の番、自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-100」される。\
              （新しく場に出したポケモンもふくむ。\
              ）［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::DamageTaken {
                        amount: -100,
                        when: DamageCondition::OpponentsPokemon,
                    },
                    duration: Duration::OpponentsNextTurn,
                    per: None,
                }),
            ))
        },
    },
    // 全体 自分の番に使える。相手のバトルポケモンを{condition}と{condition}にする。このどくでのせるダメカンの数は{n}個になる。（値 どく、マヒ、3）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。相手のバトルポケモンをどくとマヒにする。\
              このどくでのせるダメカンの数は3個になる。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
                    Effect::ApplyCondition {
                        target: Target::Active(PlayerSpec::Opponent),
                        condition: SpecialCondition::Poisoned,
                        counters: Some(3),
                    },
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Paralyzed,
                    ),
                ])),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::gust_opponent(Var(0))),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 {who}に、ダメカンを{n}個のせる。（値 4、相手のポケモン1匹）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。相手のポケモン1匹に、ダメカンを4個のせる。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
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
                ])),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分のトラッシュからグッズを2枚まで選び、相手に見せて、手札に加える。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 {pile}から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 3、自分のトラッシュ、水エネルギー、自分の水ポケモン）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分のトラッシュから水エネルギーを3枚まで選び、\
              自分の水ポケモンに好きなようにつける。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Water),
                    ),
                    Effect::seq([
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
                        Effect::attach_freely_among(
                            Var(0),
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::OfType(EnergyType::Water),
                            Var(1),
                            Var(2),
                        ),
                    ]),
                )),
            ))
        },
    },
    // 全体 自分の番に使える。自分のトラッシュから{type}ポケモン（「ルールを持つポケモン」をのぞく）を{n}枚まで選び、ベンチに出す。（値 無色、2）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分のトラッシュから無色ポケモン（「ルールを持つポケモン」をのぞく）を2\
              枚まで選び、ベンチに出す。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::AllOf(vec![
                        CardFilter::PokemonOfType(EnergyType::Colorless),
                        CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                    ]),
                    Selection::UpTo(n(2)),
                    Destination::Bench,
                    Var(0),
                )),
            ))
        },
    },
    // 全体 自分の番に使える。自分のベンチの{type}ポケモン全員のHPを、それぞれ「{n}」回復する。（値 草、120）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分のベンチの草ポケモン全員のHPを、それぞれ「120」回復する。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Grass),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(120),
                    },
                ])),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。自分の山札から好きなカードを1枚選び、手札に加える。\
              そして山札を切る。［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分の山札から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 5、草ポケモンと草エネルギー）
    // 規則 そして山札を切る。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分の山札から草ポケモンと草エネルギーを合計5枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfType(EnergyType::Grass),
                        CardFilter::EnergyOf(EnergyType::Grass),
                    ]),
                    Selection::UpTo(n(5)),
                    Destination::Hand,
                    Var(0),
                )),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分の山札を上から{n}枚トラッシュする。（値 7）
    // 規則 その後、 ＋ 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、好きなカード）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。自分の山札を上から7枚トラッシュする。\
              その後、自分のトラッシュから好きなカードを2枚まで選び、相手に見せて、\
              手札に加える。［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(7),
                        store: Var(0),
                    }
                    .and_then(Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Any,
                        Selection::UpTo(n(2)),
                        Destination::Hand,
                        Var(1),
                    )),
                ),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 8）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。自分の手札が8枚になるように、山札を引く。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(8),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            ))
        },
    },
    // 規則 自分の番に使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 7）
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。自分の手札をすべてトラッシュし、山札を7枚引く。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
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
                        count: n(7),
                    },
                ])),
            ))
        },
    },
    // 全体 自分の番に使える。自分の手札を好きなだけトラッシュし、その枚数ぶん、山札を引く。
    // 規則 注記 ［対戦中、自分はVSTARパワーを1回しか使えない。］
    Entry {
        key: "自分の番に使える。\
              自分の手札を好きなだけトラッシュし、その枚数ぶん、山札を引く。\
              ［対戦中、自分はVSTARパワーを1回しか使えない。］",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::VstarPower,
                UseEffect::new(Effect::seq([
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
                ]))
                .when(Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。
    Entry {
        key: "自分の番のはじめに、山札からこのカードを引いたとき、\
              自分のベンチに空きがあるなら、手札に加える前に1回使える。\
              このカードを自分のベンチに出す。",
        build: |_| {
            Ok(activated_when_drawn(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、手札に加える前に1回使える。このカードを自分のベンチに出す。その後、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の番のはじめに、山札からこのカードを引いたとき、\
              自分のベンチに空きがあるなら、手札に加える前に1回使える。\
              このカードを自分のベンチに出す。その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(activated_when_drawn(
                UseEffect::new(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Bench,
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 自分の番の終わりに1回使える。自分の手札が{n}枚になるように、山札を引く。（値 4）
    Entry {
        key: "自分の番の終わりに1回使える。自分の手札が4枚になるように、山札を引く。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Lt,
                            n(4),
                        ),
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
                    ]),
                    optional(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(4),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    }),
                ),
            }))
        },
    },
    // 全体 自分の番の終わりに1回使える。自分の手札が{n}枚になるように、山札を引く。（値 8）
    Entry {
        key: "自分の番の終わりに1回使える。自分の手札が8枚になるように、山札を引く。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Lt,
                            n(8),
                        ),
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
                    ]),
                    optional(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(8),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    }),
                ),
            }))
        },
    },
    // 全体 自分の番の終わりに、このポケモンがバトル場にいるなら、必ず1回使う。自分の山札を上から{n}枚トラッシュする。（値 5）
    Entry {
        key: "自分の番の終わりに、このポケモンがバトル場にいるなら、必ず1回使う。\
              自分の山札を上から5枚トラッシュする。",
        build: |_| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(0),
                    },
                ),
            }))
        },
    },
    // 規則 自分の番に1回使える。
    // 句 {type}エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。（値 草、20）
    Entry {
        key: "草エネルギーがついている自分の場のポケモンを1匹選び、\
              HPを「20」回復する。この特性は、自分の番に1回使える。",
        build: |_| {
            Ok(activated_when(
                AbilityLimit::OncePerTurn,
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::AllOf(PokemonTraits {
                            damaged: true,
                            energy: Some(EnergyFilter::AtLeast {
                                energy_type: EnergyType::Grass,
                                count: 1,
                            }),
                            ..PokemonTraits::default()
                        }),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(20),
                    },
                ])),
            ))
        },
    },
];
