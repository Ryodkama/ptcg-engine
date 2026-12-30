//! 自動で組み立てた特殊エネルギーの登録。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AttachTo, AttachedTo, AttackLender, AttackerKind, CardFilter, CardSource, CardTag, CardZone,
    Cond, ConditionImmunity, ContinuousEffect, DamageCondition, Destination, DiscardTurn, Effect,
    EnergyType, Expr, FieldFilter, KnockOutCondition, Passive, PassiveCondition, PlayerSpec,
    PokemonFilter, Position, Provides, ProvidesWhen, Provision, Recipients, Selection,
    SpecialCondition, SpecialEnergyDef, SwitchReceiver, TagFilter, Target, Trigger, TriggerPokemon,
    TriggerWhen, Var, Whose,
};

use super::{n, owned_by, sub};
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
    // 句 このカードをつけている{holder}のにげるためのエネルギーは、すべてなくなる。（値 悪ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              悪エネルギー1個ぶんとしてはたらく。\
              このカードをつけている悪ポケモンのにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Darkness), 1)],
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any)
                                .of_type(EnergyType::Darkness),
                        ),
                    ),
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
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 水、1）
    // 句 このカードをつけている{holder}は、相手のポケモンが使うワザの効果を受けない。（値 水ポケモン）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              水エネルギー1個ぶんとしてはたらく。\
              このカードをつけている水ポケモンは、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Water), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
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
                            from: CardSource::ThisCard,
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
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 炎、1）
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 20、炎ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              炎エネルギー1個ぶんとしてはたらく。\
              このカードをつけている炎ポケモンの最大HPは「20」大きくなる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fire), 1)],
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::MaxHp(20)).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fire),
                        ),
                    ),
                ],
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
    // 規則 注記 このカードをつけている「ポケモンV」を、手札から出したポケモンに進化させるたび、
    // 句 そのポケモンのHPを「{n}」回復する。（値 100）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけている「ポケモンV」を、\
              手札から出したポケモンに進化させるたび、\
              そのポケモンのHPを「100」回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::EvolvedFromHand(TriggerPokemon::This),
                    effect: Effect::when(
                        Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::V)),
                        Effect::Heal {
                            target: Target::This,
                            amount: n(100),
                        },
                    ),
                }],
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
    // 規則 注記 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の山札を1枚引く。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードをつけている{holder}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 30、ポケモン、「ポケモンV」）
    // 規則 注記 この効果は、「Vガードエネルギー」が何枚ついていても、重ならない。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンが、\
              相手の「ポケモンV」から受けるワザのダメージは「-30」される。\
              この効果は、「Vガードエネルギー」が何枚ついていても、重ならない。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageTakenFromOpponents {
                            amount: -30,
                            from: AttackerKind::WithTag(CardTag::V),
                        },
                    )
                    .once(),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                    effect: Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(7),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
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
                            from: CardSource::ThisCard,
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
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、無色ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけている無色ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageToOpponentsActive(20),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Colorless),
                    )),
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
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              このカードを手札からポケモンにつけたとき、\
              自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
                    effect: Effect::search_deck(
                        CardFilter::BasicPokemon,
                        Selection::Exactly(n(1)),
                        Destination::Bench,
                        Var(0),
                    ),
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
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に、このカードを自分のポケモンにつけてよい。
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー1個ぶんとしてはたらく。\
              自分の番に、ウラになっている自分のサイドからこのカードをとったとき、\
              手札に加える前に、このカードを自分のポケモンにつけてよい。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                attachable_as_prize: true,
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、2）
    // 句 {holder}についているなら、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1、「ポケモンV・GX」）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー2個ぶんとしてはたらく。\
              「ポケモンV・GX」についているなら、\
              無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 2),
                    Provision::new(Provides::Type(EnergyType::Colorless), 1)
                        .only_when([ProvidesWhen::OnPokemonWith(CardTag::VOrGx)]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、2）
    // 句 {holder}についているなら、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1、「ポケモンV・GX」）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              無色エネルギー2個ぶんとしてはたらく。\
              「ポケモン【V】・【GX】」についているなら、\
              無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 2),
                    Provision::new(Provides::Type(EnergyType::Colorless), 1)
                        .only_when([ProvidesWhen::OnPokemonWith(CardTag::VOrGx)]),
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
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 草、1）
    // 句 このカードをつけている{holder}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 草ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              草エネルギー1個ぶんとしてはたらく。\
              このカードをつけている草ポケモンは、特殊状態にならず、\
              受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Grass), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::All),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Grass),
                    )),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Grass),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、草炎水の3つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              草炎水の3つのタイプのエネルギー1個ぶんとしてはたらく。\
              ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::OfAnyType([
                        Some(EnergyType::Grass),
                        Some(EnergyType::Fire),
                        Some(EnergyType::Water),
                        None,
                    ]),
                    1,
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 超、1）
    // 規則 注記 このカードをつけている超ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              超エネルギー1個ぶんとしてはたらく。\
              このカードをつけている超ポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Psychic), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: Effect::when(
                        Cond::Matches(Target::This, PokemonFilter::OfType(EnergyType::Psychic)),
                        Effect::PlaceDamageCounters {
                            target: Target::AttackUser,
                            count: n(2),
                        },
                    ),
                }],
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
    // 句 このカードをつけている{holder}の弱点は、すべてなくなる。（値 鋼ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              鋼エネルギー1個ぶんとしてはたらく。\
              このカードをつけている鋼ポケモンの弱点は、すべてなくなる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Metal), 1)],
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                        ),
                    ),
                ],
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
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、闘ポケモン）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              闘エネルギー1個ぶんとしてはたらく。\
              このカードをつけている闘ポケモンが、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fighting), 1)],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageTaken {
                            amount: -20,
                            when: DamageCondition::OpponentsPokemon,
                        },
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    )),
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
    // 句 このカードは、ポケモンについているかぎり、闘悪フェアリーの3つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              闘悪フェアリーの3つのタイプのエネルギー1個ぶんとしてはたらく。\
              ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::OfAnyType([
                        Some(EnergyType::Fighting),
                        Some(EnergyType::Darkness),
                        Some(EnergyType::Fairy),
                        None,
                    ]),
                    1,
                )],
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
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 雷、1）
    // 規則 注記 このカードを手札から雷ポケモンにつけたとき、
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              雷エネルギー1個ぶんとしてはたらく。\
              このカードを手札から雷ポケモンにつけたとき、自分の山札を2枚引く。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Lightning), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::OfType(EnergyType::Lightning)),
                    effect: Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、雷超鋼の3つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このカードは、ポケモンについているかぎり、\
              雷超鋼の3つのタイプのエネルギー1個ぶんとしてはたらく。\
              ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::OfAnyType([
                        Some(EnergyType::Lightning),
                        Some(EnergyType::Psychic),
                        Some(EnergyType::Metal),
                        None,
                    ]),
                    1,
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、手札からポケモンにつけるとき、自分の手札を{n}枚トラッシュしなければつけられない。（値 1）
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このカードは、手札からポケモンにつけるとき、\
              自分の手札を1枚トラッシュしなければつけられない。\
              このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 1)],
                hand_cost: 1,
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    Entry {
        key: "このカードは、無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードをつけているポケモンは、進化前に持っていたワザを、すべて使える。
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このカードは、無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンは、進化前に持っていたワザを、\
              すべて使える。［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードを手札からバトルポケモンにつけたとき、
    // 句 このカードをつけたポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このカードは、無色エネルギー1個ぶんとしてはたらく。\
              このカードを手札からバトルポケモンにつけたとき、\
              このカードをつけたポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Active),
                    effect: Effect::switch_own_active(Var(0)),
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 {holder}についているなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1、たねポケモン）
    Entry {
        key: "このカードは、無色エネルギー1個ぶんとしてはたらく。\
              たねポケモンについているかぎり、\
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
    // 句 このカードは、ポケモンについているかぎり、水雷闘鋼の4つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このカードは、無色エネルギー1個ぶんとしてはたらく。\
              ポケモンについているかぎり、\
              水雷闘鋼の4つのタイプのエネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::OfAnyType([
                        Some(EnergyType::Water),
                        Some(EnergyType::Lightning),
                        Some(EnergyType::Fighting),
                        Some(EnergyType::Metal),
                    ]),
                    1,
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、草炎超悪の4つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "このカードは、無色エネルギー1個ぶんとしてはたらく。\
              ポケモンについているかぎり、\
              草炎超悪の4つのタイプのエネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::OfAnyType([
                        Some(EnergyType::Grass),
                        Some(EnergyType::Fire),
                        Some(EnergyType::Psychic),
                        Some(EnergyType::Darkness),
                    ]),
                    1,
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、2）
    Entry {
        key: "このカードは、無色エネルギー2個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 2)],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、進化ポケモンにしかつけられず、つけた番の終わりにトラッシュする。
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、3）
    // 句 （このカードが進化ポケモン以外についているなら、トラッシュする。）
    Entry {
        key: "このカードは、進化ポケモンにしかつけられず、\
              つけた番の終わりにトラッシュする。\
              このカードはポケモンについているかぎり無色エネルギー3個ぶんとしてはたら\
              く。（このカードが進化ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 3)],
                attach_to: Some(AttachTo::Evolved),
                discarded_at_end_of_turn: Some(DiscardTurn::Attached),
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。（値 「いちげき」のポケモン、「いちげき」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 句 このカードをつけている{holder}は{condition}にならず、受けている{condition}は、すべて回復する。（値 どく、どく、ポケモン）
    Entry {
        key: "このカードは「いちげき」のポケモンにしかつけられず、\
              「いちげき」のポケモン以外についているなら、トラッシュする。\
              このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらき、\
              このカードをつけているポケモンはどくにならず、受けているどくは、\
              すべて回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 1)],
                attach_to: Some(AttachTo::Tagged(CardTag::SingleStrike)),
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::Only(
                            SpecialCondition::Poisoned,
                        )),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                            SpecialCondition::Poisoned,
                        )),
                    ),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。（値 「いちげき」のポケモン、「いちげき」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、闘悪の2つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、ポケモン）
    Entry {
        key: "このカードは「いちげき」のポケモンにしかつけられず、\
              「いちげき」のポケモン以外についているなら、トラッシュする。\
              このカードは、ポケモンについているかぎり、\
              闘悪の2つのタイプのエネルギー1個ぶんとしてはたらき、\
              このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::TwoTypes(EnergyType::Fighting, EnergyType::Darkness),
                    1,
                )],
                attach_to: Some(AttachTo::Tagged(CardTag::SingleStrike)),
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(20),
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。（値 「れんげき」のポケモン、「れんげき」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 句 このカードをつけている{holder}は{condition}にならず、受けている{condition}は、すべて回復する。（値 マヒ、マヒ、ポケモン）
    Entry {
        key: "このカードは「れんげき」のポケモンにしかつけられず、\
              「れんげき」のポケモン以外についているなら、トラッシュする。\
              このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらき、\
              このカードをつけているポケモンはマヒにならず、受けているマヒは、\
              すべて回復する。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 1)],
                attach_to: Some(AttachTo::Tagged(CardTag::RapidStrike)),
                passives: vec![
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
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。（値 「れんげき」のポケモン、「れんげき」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、水闘の2つのタイプのエネルギー{n}個ぶんとしてはたらく。（値 2）
    Entry {
        key: "このカードは「れんげき」のポケモンにしかつけられず、\
              「れんげき」のポケモン以外についているなら、トラッシュする。\
              このカードは、ポケモンについているかぎり、\
              水闘の2つのタイプのエネルギー2個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(
                    Provides::TwoTypes(EnergyType::Water, EnergyType::Fighting),
                    2,
                )],
                attach_to: Some(AttachTo::Tagged(CardTag::RapidStrike)),
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、つけた番の終わりにトラッシュする。（値 「アクア団」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 水、2）
    // 句 （このカードが「{card_name}」のポケモン以外についているなら、トラッシュする。）
    Entry {
        key: "このカードは「アクア団」のポケモンにしかつけられず、\
              つけた番の終わりにトラッシュする。\
              このカードはポケモンについているかぎり、\
              水エネルギー2個ぶんとしてはたらく。\
              （このカードが「{card_name}」のポケモン以外についているなら、\
              トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Water), 2)],
                attach_to: Some(AttachTo::Tagged(owned_by("アクア団")?)),
                discarded_at_end_of_turn: Some(DiscardTurn::Attached),
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。（値 「フュージョン」のポケモン、「フュージョン」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 句 このカードをつけている{holder}は、相手のポケモンから特性の効果を受けない。（値 ポケモン）
    Entry {
        key: "このカードは「フュージョン」のポケモンにしかつけられず、\
              「フュージョン」のポケモン以外についているなら、トラッシュする。\
              このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらき、\
              このカードをつけているポケモンは、\
              相手のポケモンから特性の効果を受けない。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 1)],
                attach_to: Some(AttachTo::Tagged(CardTag::FusionStrike)),
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoOpponentsAbilityEffects,
                )],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{kind}にしかつけられず、つけた番の終わりにトラッシュする。（値 「マグマ団」のポケモン）
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 闘、2）
    // 句 （このカードが「{card_name}」のポケモン以外についているなら、トラッシュする。）
    Entry {
        key: "このカードは「マグマ団」のポケモンにしかつけられず、\
              つけた番の終わりにトラッシュする。\
              このカードはポケモンについているかぎり、\
              闘エネルギー2個ぶんとしてはたらく。\
              （このカードが「{card_name}」のポケモン以外についているなら、\
              トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fighting), 2)],
                attach_to: Some(AttachTo::Tagged(owned_by("マグマ団")?)),
                discarded_at_end_of_turn: Some(DiscardTurn::Attached),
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
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 フェアリー、フェアリー、1）
    // 句 このカードをつけている{holder}は、相手のポケモンが使うワザの効果を受けない。（値 フェアリーポケモン）
    // 規則 注記 （すでに受けている効果は、なくならない。）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 フェアリー）
    Entry {
        key: "このカードはフェアリーポケモンにしかつけられず、\
              ついているかぎりフェアリーエネルギー1個ぶんとしてはたらく。\
              このカードをつけているフェアリーポケモンは、\
              相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果はなくならない。\
              ）（このカードがフェアリーポケモン以外についているなら、トラッシュする。\
              ）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fairy), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Fairy)),
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fairy),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 悪、悪、1）
    // 規則 注記 このカードをつけている悪ポケモンが、バトル場で相手の「ポケモンEX」からワザのダメージを受けるたび、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 2）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 悪）
    Entry {
        key: "このカードは悪ポケモンにしかつけられず、\
              ついているかぎり悪エネルギー1個ぶんとしてはたらく。\
              このカードをつけている悪ポケモンが、\
              バトル場で相手の「ポケモンEX」からワザのダメージを受けるたび、\
              ワザを使った「ポケモンEX」にダメカンを2個のせる。\
              （このカードが悪ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Darkness), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Darkness)),
                triggers: vec![Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: Effect::when(
                        Cond::And(vec![
                            Cond::Matches(
                                Target::This,
                                PokemonFilter::OfType(EnergyType::Darkness),
                            ),
                            Cond::Matches(
                                Target::AttackUser,
                                PokemonFilter::WithTag(CardTag::OldEx),
                            ),
                        ]),
                        Effect::PlaceDamageCounters {
                            target: Target::AttackUser,
                            count: n(2),
                        },
                    ),
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 水、水、1）
    // 句 このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。（値 水ポケモン）
    // 規則 注記 （ポケモン以外のカードは、すべてトラッシュする。）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 水）
    Entry {
        key: "このカードは水ポケモンにしかつけられず、\
              ついているかぎり水エネルギー1個ぶんとしてはたらく。\
              このカードをつけている水ポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              トラッシュせずに手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。\
              ）（このカードが水ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Water), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Water)),
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::KnockedOutToHand(KnockOutCondition::AttackDamage(
                            DamageCondition::OpponentsPokemon,
                        )),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Water),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 炎、炎、1）
    // 規則 注記 このカードをつけている炎ポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、
    // 句 もとのポケモンにつけなおす。
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 炎）
    Entry {
        key: "このカードは炎ポケモンにしかつけられず、\
              ついているかぎり炎エネルギー1個ぶんとしてはたらく。\
              このカードをつけている炎ポケモンのワザで、\
              このカードがトラッシュされたなら、ダメージや効果のあと、\
              もとのポケモンにつけなおす。\
              （このカードが炎ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fire), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Fire)),
                triggers: vec![Trigger {
                    when: TriggerWhen::DiscardedByHoldersAttack(Some(EnergyType::Fire)),
                    effect: Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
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
    // 句 このカードは、2進化ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらき、自分の場に2進化ポケモンが{n}匹以上いるなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1、3、4）
    Entry {
        key: "このカードは無色エネルギー1個ぶんとしてはたらく。\
              このカードは、2進化ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらき、\
              自分の場に2進化ポケモンが3匹以上いるなら、\
              すべてのタイプのエネルギー4個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::AllTypes, 1).only_when([ProvidesWhen::OnStage2]),
                    Provision::new(Provides::AllTypes, 4)
                        .only_when([ProvidesWhen::OnStage2, ProvidesWhen::Stage2InPlay(3)]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。
    Entry {
        key: "このカードは無色エネルギー1個ぶんとしてはたらく。\
              このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                returned_when_discarded: true,
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 {holder}についているなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1、「ウルトラビースト」）
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、「ウルトラビースト」）
    Entry {
        key: "このカードは無色エネルギー1個ぶんとしてはたらく。\
              このカードは、自分の「ウルトラビースト」についているとき、\
              すべてのタイプのエネルギー1個ぶんとしてはたらき、\
              このカードをつけている「ウルトラビースト」が使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::AllTypes, 1)
                        .only_when([ProvidesWhen::OnPokemonWith(CardTag::UltraBeast)]),
                ],
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageToOpponentsActive(30),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::UltraBeast)),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードは、自分のポケモン（「ポケモンGX・EX」をのぞく）についているとき、自分のサイドの残り枚数が相手のサイドの残り枚数より多いなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 2）
    Entry {
        key: "このカードは無色エネルギー1個ぶんとしてはたらく。\
              このカードは、\
              自分のポケモン（「ポケモンGX・EX」をのぞく）についているとき、\
              自分のサイドの残り枚数が相手のサイドの残り枚数より多いなら、\
              すべてのタイプのエネルギー2個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![
                    Provision::new(Provides::Type(EnergyType::Colorless), 1),
                    Provision::new(Provides::AllTypes, 2).only_when([
                        ProvidesWhen::MorePrizesRemaining,
                        ProvidesWhen::OnPokemonWithout(CardTag::GxOrOldEx),
                    ]),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 句 このカードをつけている{holder}の弱点は、すべてなくなる。（値 ポケモン）
    Entry {
        key: "このカードは無色エネルギー1個ぶんとしてはたらく。\
              このカードをつけているポケモンの弱点は、すべてなくなる。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                passives: vec![Passive::new(Recipients::This, ContinuousEffect::NoWeakness)],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。（値 無色、1）
    // 規則 注記 このカードを手札からポケモンにつけたとき、
    // 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "このカードは無色エネルギー1個ぶんとしてはたらく。\
              このカードを手札からポケモンにつけたとき、自分の山札を1枚引く。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Colorless), 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
                    effect: Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 草、草、1）
    // 規則 注記 このカードを手札から草ポケモンにつけたとき、
    // 句 そのポケモンのHPを「{n}」回復する。（値 30）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 草）
    Entry {
        key: "このカードは草ポケモンにしかつけられず、\
              ついているかぎり草エネルギー1個ぶんとしてはたらく。\
              このカードを手札から草ポケモンにつけたとき、\
              そのポケモンのHPを「30」回復する。\
              （このカードが草ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Grass), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Grass)),
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::OfType(EnergyType::Grass)),
                    effect: Effect::Heal {
                        target: Target::This,
                        amount: n(30),
                    },
                }],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 超、超、1）
    // 句 このカードをつけている{holder}は、にげるためのエネルギーが{n}個ぶん少なくなる。（値 2、超ポケモン）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 超）
    Entry {
        key: "このカードは超ポケモンにしかつけられず、\
              ついているかぎり超エネルギー1個ぶんとしてはたらく。\
              このカードをつけている超ポケモンのにげるために必要なエネルギーは、\
              2個ぶん少なくなる。\
              （このカードが超ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Psychic), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Psychic)),
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::RetreatCost(-2)).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any)
                                .of_type(EnergyType::Psychic),
                        ),
                    ),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 鋼、鋼、1）
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 10、鋼ポケモン）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 鋼）
    Entry {
        key: "このカードは鋼ポケモンにしかつけられず、\
              ついているかぎり鋼エネルギー1個ぶんとしてはたらく。\
              このカードをつけている鋼ポケモンが、\
              相手のポケモンから受けるワザのダメージは「-10」される。\
              （このカードが鋼ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Metal), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Metal)),
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageTaken {
                            amount: -10,
                            when: DamageCondition::OpponentsPokemon,
                        },
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 闘、闘、1）
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、闘ポケモン）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 闘）
    Entry {
        key: "このカードは闘ポケモンにしかつけられず、\
              ついているかぎり闘エネルギー1個ぶんとしてはたらく。\
              このカードをつけている闘ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは、「+20」される。\
              （このカードが闘ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Fighting), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Fighting)),
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::DamageToOpponentsActive(20),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    )),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。（値 雷、雷、1）
    // 句 このカードをつけている{holder}の弱点は、すべてなくなる。（値 雷ポケモン）
    // 句 （このカードが{type}ポケモン以外についているなら、トラッシュする。）（値 雷）
    Entry {
        key: "このカードは雷ポケモンにしかつけられず、\
              ついているかぎり雷エネルギー1個ぶんとしてはたらく。\
              このカードをつけている雷ポケモンの弱点は、すべてなくなる。\
              （このカードが雷ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::Type(EnergyType::Lightning), 1)],
                attach_to: Some(AttachTo::OfType(EnergyType::Lightning)),
                passives: vec![
                    Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                        PassiveCondition::Holder(
                            FieldFilter::new(Whose::Own, Position::Any)
                                .of_type(EnergyType::Lightning),
                        ),
                    ),
                ],
                ..SpecialEnergyDef::default()
            })
        },
    },
    // 句 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。（値 1）
    // 規則 注記 このカードを手札からポケモンにつけたとき、
    // 句 そのポケモンにダメカンを{n}個のせる。（値 1）
    Entry {
        key: "このカードを手札からポケモンにつけたとき、\
              そのポケモンにダメカンを1個のせる。\
              このカードは、ポケモンについているかぎり、\
              すべてのタイプのエネルギー1個ぶんとしてはたらく。\
              ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(SpecialEnergyDef {
                provisions: vec![Provision::new(Provides::AllTypes, 1)],
                triggers: vec![Trigger {
                    when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
                    effect: Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(1),
                    },
                }],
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
                discarded_at_end_of_turn: Some(DiscardTurn::Own),
                ..SpecialEnergyDef::default()
            })
        },
    },
];
