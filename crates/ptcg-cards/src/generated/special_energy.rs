//! 自動で組み立てた特殊エネルギーの登録。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AttachTo, AttachedTo, CardFilter, CardSource, CardTag, ConditionImmunity, ContinuousEffect,
    DamageCondition, Destination, Effect, EnergyType, FieldFilter, KnockOutCondition, Passive,
    PassiveCondition, PlayerSpec, Position, Provides, ProvidesWhen, Provision, Recipients,
    Selection, SpecialCondition, SpecialEnergyDef, SwitchReceiver, Target, Trigger, TriggerWhen,
    Var, Whose,
};

use super::{n, owned_by};
use crate::registry::Entry;

pub(super) const ENERGIES: &[Entry<SpecialEnergyDef>] = &[
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 句 このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。（値 1、ポケモン）
    // 規則 注記 対戦中、自分の「レガシーエネルギー」のこの効果は、1回しかはたらかない。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚少なくなる。\
              対戦中、自分の「レガシーエネルギー」のこの効果は、1回しかはたらかない。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 1)],
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTakenOncePerGame {
                        amount: -1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 句 このカードをつけているポケモンに、このカード以外の特殊エネルギーがついているなら、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンに、\
              このカード以外の特殊エネルギーがついているなら、\
              無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::AllTypes, 1),
                    Provision::new(Provides::Type(EnergyType::Colorless), 1)
                        .only_when([ProvidesWhen::WithOtherSpecialEnergy]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 悪、1）
    // 句 このカードをつけている{holder}は、ベンチにいるかぎり、相手のワザのダメージを受けない。（値 悪ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              悪エネルギー1個ぶんとしてはたらく。\
              このカードをつけている悪ポケモンは、ベンチにいるかぎり、\
              相手のワザのダメージを受けない。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Darkness), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Bench).of_type(EnergyType::Darkness),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 水、1）
    // 句 このカードをつけている{holder}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 水ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              水エネルギー1個ぶんとしてはたらく。\
              このカードをつけている水ポケモンは、特殊状態にならず、\
              受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Water), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::All),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Water),
                    )),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Water),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 炎、1）
    // 規則 注記 このカードをつけている炎ポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、
    // 句 手札にもどす。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              炎エネルギー1個ぶんとしてはたらく。\
              このカードをつけている炎ポケモンが使うワザの効果で、\
              このカードがトラッシュされたなら、ワザのダメージや効果のあとに、\
              手札にもどす。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fire), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::DiscardedByHoldersAttack(Some(EnergyType::Fire)),
                    effect: Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisEnergy,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 {holder}についているなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 2、2進化ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              2進化ポケモンについているなら、\
              すべてのタイプのエネルギー2個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::AllTypes, 2).only_when([ProvidesWhen::OnStage2]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(2),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードをつけているポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、
    // 句 もとのポケモンにつけなおす。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンが使うワザの効果で、\
              このカードがトラッシュされたなら、ワザのダメージや効果のあとに、\
              もとのポケモンにつけなおす。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::DiscardedByHoldersAttack(None),
                    effect: Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisEnergy,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ]),
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードをつけている{holder}は、相手のポケモンが使うワザの効果を受けない。（値 ポケモン）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンは、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードをつけている{holder}はねむり・マヒ・こんらんにならず、受けているねむり・マヒ・こんらんは、すべて回復する。（値 ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンはねむり・マヒ・こんらんにならず、\
              受けているねむり・マヒ・こんらんは、すべて回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::Only(
                            SpecialCondition::Asleep,
                        )),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                            SpecialCondition::Asleep,
                        )),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::Only(
                            SpecialCondition::Paralyzed,
                        )),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                            SpecialCondition::Paralyzed,
                        )),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::Only(
                            SpecialCondition::Confused,
                        )),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                            SpecialCondition::Confused,
                        )),
                    ),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードを手札からベンチポケモンにつけたとき、
    // 句 このカードをつけたポケモンを、バトルポケモンと入れ替える。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードを手札からベンチポケモンにつけたとき、\
              このカードをつけたポケモンを、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Bench),
                    effect: Effect::seq([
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
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードを手札からポケモンにつけたとき、
    // 句 そのポケモンのHPを「{n}」回復する。（値 30）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードを手札からポケモンにつけたとき、\
              そのポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
                    effect: Effect::Heal {
                        target: Target::This,
                        amount: n(30),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードを手札からポケモンにつけたとき、
    // 句 自分の山札を{n}枚引く。（値 4）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードを手札からポケモンにつけたとき、自分の山札を4枚引く。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
                    effect: Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 {holder}についているなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1、たねポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              たねポケモンについているなら、\
              すべてのタイプのエネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::AllTypes, 1).only_when([ProvidesWhen::OnBasic]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードは、進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 3）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              このカードは、\
              進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、\
              すべてのタイプのエネルギー3個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::AllTypes, 3).only_when([
                        ProvidesWhen::MorePrizesRemaining,
                        ProvidesWhen::OnEvolved,
                        ProvidesWhen::OnPokemonWithout(CardTag::RuleBox),
                    ]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、2）
    // 句 このカードをつけている{holder}が使うワザの、相手のポケモンへのダメージは「-{n}」される。（値 20、ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー2個ぶんとしてはたらく。\
              このカードをつけているポケモンが使うワザの、\
              相手のポケモンへのダメージは「-20」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 2)],
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageDealt {
                        amount: -20,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 草、1）
    // 句 このカードをつけている{holder}は、最大HPが「＋{n}」される。（値 20、草ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              草エネルギー1個ぶんとしてはたらく。\
              このカードをつけている草ポケモンは、最大HPが「＋20」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Grass), 1)],
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::MaxHp(20)).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Grass),
                        ),
                    ),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 超、1）
    // 規則 注記 このカードを手札から超ポケモンにつけたとき、
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、超タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              超エネルギー1個ぶんとしてはたらく。\
              このカードを手札から超ポケモンにつけたとき、\
              自分の山札から超タイプのたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Psychic), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::OfType(EnergyType::Psychic)),
                    effect: Effect::search_deck(
                        CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::PokemonOfType(EnergyType::Psychic),
                        ]),
                        Selection::UpTo(n(2)),
                        Destination::Bench,
                        Var(0),
                    ),
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 鋼、1）
    // 句 このカードをつけている{holder}は、にげるためのエネルギーが、すべてなくなる。（値 鋼ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              鋼エネルギー1個ぶんとしてはたらく。\
              このカードをつけている鋼ポケモンは、にげるためのエネルギーが、\
              すべてなくなる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Metal), 1)],
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                        ),
                    ),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 闘、1）
    // 句 このカードをつけている{holder}は、相手のポケモンが使うワザの効果を受けない。（値 闘ポケモン）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              闘エネルギー1個ぶんとしてはたらく。\
              このカードをつけている闘ポケモンは、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fighting), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 雷、1）
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、雷ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              雷エネルギー1個ぶんとしてはたらく。\
              このカードをつけている雷ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Lightning), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageToOpponentsActive(20),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Lightning),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。（値 「ロケット団のポケモン」、「ロケット団のポケモン」）
    // 句 このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 2）
    Entry {
        key: "このカードは「ロケット団のポケモン」にしかつけられず、\
              「ロケット団のポケモン」以外についているなら、トラッシュする。\
              このカードは、ポケモンについているかぎり、\
              超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::TwoTypes(EnergyType::Psychic, EnergyType::Darkness),
                    2,
                )],
                attach_to: Some(AttachTo::Tagged(owned_by("ロケット団")?)),
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎりすべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 ドラゴン、2）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 ドラゴン）
    Entry {
        key: "このカードはドラゴンポケモンにしかつけられず、\
              ついているかぎりすべてのタイプのエネルギー2個ぶんとしてはたらく。\
              （このカードがドラゴンポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 2)],
                attach_to: Some(AttachTo::OfType(EnergyType::Dragon)),
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 ポケモンについているこのカードは、自分の番の終わりにトラッシュする。
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 進化ポケモンについているなら、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、3）
    Entry {
        key: "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。\
              このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              進化ポケモンについているなら、無色エネルギー3個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::Type(EnergyType::Colorless), 3)
                        .only_when([ProvidesWhen::OnEvolved]),
                ],
                discarded_at_end_of_turn: true,
                ..SpecialEnergyDef::default()
            })
        },
    },
];
