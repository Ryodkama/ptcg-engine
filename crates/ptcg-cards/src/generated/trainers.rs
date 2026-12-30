//! 自動で組み立てたトレーナーズの登録。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    AbilityHolder, AttackLender, AttackerKind, CardFilter, CardSource, CardTag, CardZone, Cmp,
    Cond, ConditionImmunity, ContinuousEffect, CounterChange, CounterCondition, DamageCondition,
    DamageReceiver, DeckEnd, Destination, Duration, Effect, EnergyFilter, EnergyType, EvolveTiming,
    Expr, FieldFilter, FieldState, Flips, Hp, KnockOutCondition, Passive, PassiveCondition,
    PassiveCount, PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, PokemonTraits, Position,
    PrizeCondition, PrizeSource, Recipients, RetreatCost, Selection, SpecialCondition, Stage,
    SwitchReceiver, TagFilter, Target, TrainerKind, Trigger, TriggerPokemon, TriggerWhen, UseCost,
    UseEffect, Var, Whose,
};

use super::{add, continuous, min, mul, n, name_part, optional, owned_by, sub};
use crate::registry::{Entry, TrainerText, stadium_use};

pub(super) const TRAINERS: &[Entry<TrainerText>] = &[
    // 全体 「{card_name}」は、{n}枚または{n}枚同時に使え、使った枚数によって効果が変わる。◆{n}枚使ったなら、自分のバトルポケモンのHPを「{n}」回復する。◆{n}枚同時に使ったなら、自分のポケモン全員のHPを、すべて回復する。（この効果は、{n}枚で1回はたらく。）（値 1、4、1、10、4、4）
    Entry {
        key: "「{card_name}」は、1枚または4枚同時に使え、\
              使った枚数によって効果が変わる。\
              ◆1枚使ったなら、自分のバトルポケモンのHPを「10」回復する。\
              ◆4枚同時に使ったなら、自分のポケモン全員のHPを、すべて回復する。\
              （この効果は、4枚で1回はたらく。）",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::Active(PlayerSpec::You),
                amount: n(10),
            })
            .or_together(
                UseEffect::new(Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: mul(Expr::DamageCounters(Target::Field(PlayerSpec::You)), n(10)),
                })
                .played_together(4),
            )
            .into())
        },
    },
    // 全体 「{card_name}」は同時に{n}枚まで使え、使った枚数によって効果が変わる。◆{n}枚使ったなら、自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。◆{n}枚使ったなら、自分のトラッシュから好きなカードを{n}枚選び、相手に見せてから、手札に加える。（この効果は、{n}枚で1回はたらく。）（値 2、1、3、2、2、2）
    Entry {
        key: "「{card_name}」は同時に2枚まで使え、\
              使った枚数によって効果が変わる。\
              ◆1枚使ったなら、自分の山札を上から3枚見て、好きな順番に入れ替えて、\
              山札の上にもどす。\
              ◆2枚使ったなら、自分のトラッシュから好きなカードを2枚選び、\
              相手に見せてから、手札に加える。（この効果は、2枚で1回はたらく。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ))
            .or_together(
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::Exactly(n(2)),
                    Destination::Hand,
                    Var(2),
                ))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ))
                .played_together(2),
            )
            .into())
        },
    },
    // 全体 「{card_name}」は同時に{n}枚まで使え、使った枚数によって効果が変わる。・{n}枚使ったなら、自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。・{n}枚使ったなら、自分のトラッシュから好きなカードを{n}枚選び、相手に見せてから、手札に加える。（この効果は、{n}枚で1回はたらく。）（値 2、1、3、2、2、2）
    Entry {
        key: "「{card_name}」は同時に2枚まで使え、\
              使った枚数によって効果が変わる。\
              ・1枚使ったなら、自分の山札を上から3枚見て、好きな順番に入れ替えて、\
              山札の上にもどす。\
              ・2枚使ったなら、自分のトラッシュから好きなカードを2枚選び、\
              相手に見せてから、手札に加える。（この効果は、2枚で1回はたらく。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ))
            .or_together(
                UseEffect::new(Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::Exactly(n(2)),
                    Destination::Hand,
                    Var(2),
                ))
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ))
                .played_together(2),
            )
            .into())
        },
    },
    // 全体 「おたがいのプレイヤーは、それぞれサイドを{n}枚とる。」をのぞむか、相手にたずねる。相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを{n}枚とる。のぞまないなら、自分は山札を{n}枚引く。（値 1、1、4）
    Entry {
        key: "「おたがいのプレイヤーは、それぞれサイドを1枚とる。\
              」をのぞむか、相手にたずねる。\
              相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを1枚とる。\
              のぞまないなら、自分は山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::ChooseOne {
                chooser: PlayerSpec::Opponent,
                options: vec![
                    Effect::seq([
                        Effect::TakePrizes {
                            player: PlayerSpec::You,
                            count: 1,
                        },
                        Effect::TakePrizes {
                            player: PlayerSpec::Opponent,
                            count: 1,
                        },
                    ]),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    },
                ],
            })
            .into())
        },
    },
    // 全体 「クロスシーバー」は、{n}枚同時にしか使えない。（効果は、{n}枚で1回はたらく。）自分のトラッシュからポケモンまたはサポートを{n}枚選び、相手に見せて、手札に加える。（値 2、2、1）
    Entry {
        key: "「クロスシーバー」は、2枚同時にしか使えない。\
              （効果は、2枚で1回はたらく。\
              ）自分のトラッシュからポケモンまたはサポートを1枚選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::Trainer(TrainerKind::Supporter),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .played_together(2)
            .into())
        },
    },
    // 全体 「クロススイッチャー」は、{n}枚同時にしか使えない。（効果は、{n}枚で1回はたらく。）相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、自分のバトルポケモンをベンチポケモンと入れ替える。（値 2、2）
    Entry {
        key: "「クロススイッチャー」は、2枚同時にしか使えない。\
              （効果は、2枚で1回はたらく。\
              ）相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::gust_opponent(Var(0)).and_then(Effect::switch_own_active(Var(1))),
            )
            .played_together(2)
            .into())
        },
    },
    // 全体 「変化の書」は、{n}枚同時にしか使えない。（効果は、{n}枚で{n}回はたらく。）自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。（値 2、2、1）
    Entry {
        key: "「変化の書」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。\
              ）自分のトラッシュからたねポケモンを1枚選び、\
              自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊\
              状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicPokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        stage: Some(Stage::Basic),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ReplaceCard {
                    card: Var(0),
                    pokemon: Target::Chosen(Var(1)),
                },
            ]))
            .when(Cond::And(vec![
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        stage: Some(Stage::Basic),
                        ..PokemonTraits::default()
                    }),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicPokemon,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .played_together(2)
            .into())
        },
    },
    // 全体 おたがいの1進化と2進化ポケモン全員の最大HPは、それぞれ「{n}」大きくなる。（値 30）
    Entry {
        key: "おたがいの1進化と2進化ポケモン全員の最大HPは、\
              それぞれ「30」大きくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage1),
                    ),
                    ContinuousEffect::MaxHp(30),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage2),
                    ),
                    ContinuousEffect::MaxHp(30),
                ),
            ]
            .into())
        },
    },
    // 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10、おたがいの1進化ポケモン）
    Entry {
        key: "おたがいの1進化ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage1),
                ),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]
            .into())
        },
    },
    // 句 おたがいの「{card_name}」が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 40）
    Entry {
        key: "おたがいの「{card_name}」が、\
              相手のポケモンから受けるワザのダメージは「-40」される。",
        build: |p| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).named(p.card(0)?)),
                ContinuousEffect::DamageTaken {
                    amount: -40,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 句 おたがいの「{card_name}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 40）
    Entry {
        key: "おたがいの「{card_name}」が使うワザの、\
              相手のバトルポケモンへのダメージは「+40」される。",
        build: |p| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).named(p.card(0)?)),
                ContinuousEffect::DamageToOpponentsActive(40),
            )]
            .into())
        },
    },
    // 句 おたがいの「{card_name}」全員のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。（値 1）
    Entry {
        key: "おたがいの「{card_name}」全員のにげるためのエネルギーは、\
              それぞれ1個ぶん少なくなる。",
        build: |p| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).named(p.card(0)?)),
                ContinuousEffect::RetreatCost(-1),
            )]
            .into())
        },
    },
    // 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。（値 2、おたがいの「れんげき」のポケモン全員）
    Entry {
        key: "おたがいの「れんげき」のポケモン全員のにげるためのエネルギーは、\
              それぞれ2個ぶん少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(CardTag::RapidStrike)),
                ),
                ContinuousEffect::RetreatCost(-2),
            )]
            .into())
        },
    },
    // 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、おたがいの「ダイゴのポケモン」全員）
    Entry {
        key: "おたがいの「ダイゴのポケモン」全員が、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(owned_by("ダイゴ")?)),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 句 {field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、おたがいの「ホップのポケモン」）
    Entry {
        key: "おたがいの「ホップのポケモン」が使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(owned_by("ホップ")?)),
                ),
                ContinuousEffect::DamageToOpponentsActive(30),
            )]
            .into())
        },
    },
    // 全体 おたがいの{condition}のポケモンは、進化・退化しても{condition}が回復しない。（値 こんらん、こんらん）
    Entry {
        key: "おたがいのこんらんのポケモンは、進化・退化してもこんらんが回復しない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .in_state(FieldState::InCondition(SpecialCondition::Confused)),
                ),
                ContinuousEffect::KeepsCondition(SpecialCondition::Confused),
            )]
            .into())
        },
    },
    // 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、おたがいのたねポケモン）
    Entry {
        key: "おたがいのたねポケモンが、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。（値 1、おたがいのたねポケモン全員）
    Entry {
        key: "おたがいのたねポケモン全員のにげるために必要なエネルギーは、\
              それぞれ1個ぶん少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::RetreatCost(-1),
            )]
            .into())
        },
    },
    // 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。（値 1、おたがいのたねポケモン全員）
    Entry {
        key: "おたがいのたねポケモン全員のにげるためのエネルギーは、\
              それぞれ1個ぶん多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::RetreatCost(1),
            )]
            .into())
        },
    },
    // 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。（値 1、おたがいのたねポケモン全員）
    Entry {
        key: "おたがいのたねポケモン全員のにげるためのエネルギーは、\
              それぞれ1個ぶん少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::RetreatCost(-1),
            )]
            .into())
        },
    },
    // 全体 おたがいのたねポケモン（{type}ポケモンをのぞく）全員のにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。（値 闘、1）
    Entry {
        key: "おたがいのたねポケモン（闘ポケモンをのぞく）全員のにげるためのエネルギー\
              は、それぞれ1個ぶん多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .except_type(EnergyType::Fighting)
                        .of_stage(Stage::Basic),
                ),
                ContinuousEffect::RetreatCost(1),
            )]
            .into())
        },
    },
    // 句 おたがいのどくのポケモン全員は、ポケモンチェックのときにのせるどくのダメカンの数が、それぞれ{n}個ずつ多くなる。（値 2）
    Entry {
        key: "おたがいのどくのポケモン全員は、\
              ポケモンチェックのときにのせるどくのダメカンの数が、\
              それぞれ2個ずつ多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Poisoned,
                    change: CounterChange::More(2),
                },
            )]
            .into())
        },
    },
    // 全体 おたがいのどくのポケモン（{type}ポケモンをのぞく）全員は、どくでのせるダメカンの数がそれぞれ{n}個多くなる。（値 悪、2）
    Entry {
        key: "おたがいのどくのポケモン（悪ポケモンをのぞく）全員は、\
              どくでのせるダメカンの数がそれぞれ2個多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .except_type(EnergyType::Darkness)
                        .in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
                ),
                ContinuousEffect::ConditionCounters {
                    condition: CounterCondition::Poisoned,
                    change: CounterChange::More(2),
                },
            )]
            .into())
        },
    },
    // 句 おたがいのやけどのポケモンは、ポケモンチェックのときに投げるコインがオモテでも、やけどは回復しない。
    Entry {
        key: "おたがいのやけどのポケモンは、\
              ポケモンチェックのときに投げるコインがオモテでも、やけどは回復しない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::KeepsConditionOnHeads(SpecialCondition::Burned),
            )]
            .into())
        },
    },
    // 全体 おたがいのバトルポケモンがにげるとき、トラッシュするエネルギーが基本エネルギーなら、そのエネルギーはトラッシュせず、自分の手札にもどす。
    Entry {
        key: "おたがいのバトルポケモンがにげるとき、\
              トラッシュするエネルギーが基本エネルギーなら、\
              そのエネルギーはトラッシュせず、自分の手札にもどす。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Active)),
                ContinuousEffect::BasicRetreatEnergyToHand,
            )]
            .into())
        },
    },
    // 句 おたがいのバトルポケモンのHPを、それぞれ「{n}」回復する。（値 50）
    Entry {
        key: "おたがいのバトルポケモンのHPを、それぞれ「50」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(50),
                },
                Effect::Heal {
                    target: Target::Active(PlayerSpec::Opponent),
                    amount: n(50),
                },
            ]))
            .into())
        },
    },
    // 句 {field}のにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。（値 2、おたがいのバトルポケモン）
    Entry {
        key: "おたがいのバトルポケモンのにげるためのエネルギーは、\
              それぞれ2個ぶん多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Active)),
                ContinuousEffect::RetreatCost(2),
            )]
            .into())
        },
    },
    // 句 おたがいのバトルポケモンを、それぞれ{condition}にする。（値 こんらん）
    Entry {
        key: "おたがいのバトルポケモンを、それぞれこんらんにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::You),
                    SpecialCondition::Confused,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ]))
            .into())
        },
    },
    // 全体 おたがいのバトルポケモン（{type}ポケモンをのぞく）を、それぞれ{condition}にする。（値 悪、こんらん）
    Entry {
        key: "おたがいのバトルポケモン（悪ポケモンをのぞく）を、\
              それぞれこんらんにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
                    Cond::Not(Box::new(Cond::Matches(
                        Target::Active(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Darkness),
                    ))),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::You),
                        SpecialCondition::Confused,
                    ),
                ),
                Effect::when(
                    Cond::Not(Box::new(Cond::Matches(
                        Target::Active(PlayerSpec::Opponent),
                        PokemonFilter::OfType(EnergyType::Darkness),
                    ))),
                    Effect::apply_condition(
                        Target::Active(PlayerSpec::Opponent),
                        SpecialCondition::Confused,
                    ),
                ),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーが、自分の番に、手札から「ポケモンVMAX」を出して「ポケモンV」を進化させるたび、そのポケモンのHPを「{n}」回復する。（値 100）
    Entry {
        key: "おたがいのプレイヤーが、自分の番に、\
              手札から「ポケモンVMAX」を出して「ポケモンV」を進化させるたび、\
              そのポケモンのHPを「100」回復する。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Both)),
                effect: Effect::when(
                    Cond::Matches(Target::EventPokemon, PokemonFilter::WithTag(CardTag::VMax)),
                    Effect::Heal {
                        target: Target::EventPokemon,
                        amount: n(100),
                    },
                ),
            }
            .into())
        },
    },
    // 句 おたがいのプレイヤーがねむりで投げるコインは{n}回になり、すべてオモテが出ないと回復しない。（値 2）
    Entry {
        key: "おたがいのプレイヤーがねむりで投げるコインは2回になり、\
              すべてオモテが出ないと回復しない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::SleepCoins(2),
            )]
            .into())
        },
    },
    // 全体 おたがいのプレイヤーがベンチに出せるポケモンの数は、{n}匹になる。［ベンチの数を変更する効果は、少ない数が優先される。］（このカードが場に出たとき、ベンチが{n}匹以上いるプレイヤーは、{n}匹になるまでトラッシュする。トラッシュするのは、このカードの持ち主から。）（値 4、5、4）
    Entry {
        key: "おたがいのプレイヤーがベンチに出せるポケモンの数は、4匹になる。\
              ［ベンチの数を変更する効果は、少ない数が優先される。\
              ］（このカードが場に出たとき、ベンチが5匹以上いるプレイヤーは、\
              4匹になるまでトラッシュする。\
              トラッシュするのは、このカードの持ち主から。）",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::BenchCapacity(4),
            )]
            .into())
        },
    },
    // 全体 おたがいのプレイヤーがベンチに出せるポケモンの数は、{n}匹になる。（このカードがトラッシュされたとき、ベンチに6匹以上いるプレイヤーは、ベンチが5匹になるまでポケモンをトラッシュする。トラッシュするのは、このカードの持ち主から。）（値 8）
    Entry {
        key: "おたがいのプレイヤーがベンチに出せるポケモンの数は、8匹になる。\
              （このカードがトラッシュされたとき、ベンチに6匹以上いるプレイヤーは、\
              ベンチが5匹になるまでポケモンをトラッシュする。\
              トラッシュするのは、このカードの持ち主から。）",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::BenchCapacity(8),
            )]
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              手札からたねポケモンをベンチに出すたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::BasicPlayedToBench,
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、手札からたねポケモン（「マグマ団」をのぞく）をベンチに出すたび、そのポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              手札からたねポケモン（「マグマ団」をのぞく）をベンチに出すたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::BasicPlayedToBench,
                effect: Effect::when(
                    Cond::Matches(
                        Target::EventPokemon,
                        PokemonFilter::AllOf(PokemonTraits {
                            except_tag: Some(owned_by("マグマ団")?),
                            ..PokemonTraits::default()
                        }),
                    ),
                    Effect::PlaceDamageCounters {
                        target: Target::EventPokemon,
                        count: n(2),
                    },
                ),
            }
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 それぞれ自分のサイドの残り枚数ぶん、山札を引く。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。\
              その後、それぞれ、自分のサイドの残り枚数ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: Expr::PrizesRemaining(PlayerSpec::You),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: Expr::PrizesRemaining(PlayerSpec::Opponent),
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。その後、それぞれの山札を{n}枚引く。（値 4）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。\
              その後、それぞれの山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                },
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(4),
                },
                Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                },
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分のサイドをすべてオモテにする。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Repeat {
                    times: Expr::FaceDownPrizes(PlayerSpec::You),
                    body: Box::new(Effect::seq([
                        Effect::ChooseFaceDownPrize {
                            player: PlayerSpec::You,
                            store: Var(0),
                        },
                        Effect::ShowPrize {
                            prize: Var(0),
                            face_up: true,
                        },
                    ])),
                },
                Effect::Repeat {
                    times: Expr::FaceDownPrizes(PlayerSpec::Opponent),
                    body: Box::new(Effect::seq([
                        Effect::ChooseFaceDownPrize {
                            player: PlayerSpec::Opponent,
                            store: Var(1),
                        },
                        Effect::ShowPrize {
                            prize: Var(1),
                            face_up: true,
                        },
                    ])),
                },
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(Expr::FaceDownPrizes(PlayerSpec::You), Cmp::Ge, n(1)),
                Cond::Compare(Expr::FaceDownPrizes(PlayerSpec::Opponent), Cmp::Ge, n(1)),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分のトラッシュからポケモンを1枚選び、相手に見せてから、手札に加える。（選ぶのは相手から行う。）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分のトラッシュからポケモンを1枚選び、相手に見せてから、手札に加える。\
              （選ぶのは相手から行う。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(0),
                    to: Destination::Hand,
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるすべてのカード（「{card_name}」をのぞく）を山札にもどす。そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分のトラッシュにあるすべてのカード（「{card_name}」をのぞく\
              ）を山札にもどす。そして山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Any,
                        CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                    ]),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Any,
                        CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                    ]),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Any,
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Any,
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるポケモンをすべて山札にもどす。そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分のトラッシュにあるポケモンをすべて山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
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
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手からおこない、ベンチがいないプレイヤーは、入れ替えをしない。）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分のバトルポケモンをベンチポケモンと入れ替える。\
              （入れ替えは相手からおこない、ベンチがいないプレイヤーは、\
              入れ替えをしない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::switch_opponent_active(Var(0)),
                Effect::switch_own_active(Var(1)),
            ]))
            .when(Cond::Or(vec![
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::Opponent),
                    PokemonFilter::Any,
                ),
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分のバトルポケモンをベンチポケモンと入れ替える。\
              （入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::switch_opponent_active(Var(0)),
                Effect::switch_own_active(Var(1)),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをたねポケモン（{type}ポケモンをのぞく）につけるたび、そのポケモンにダメカンを{n}個のせる。（値 水、2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分の手札からエネルギーをたねポケモン（水ポケモンをのぞく）につけるたび\
              、そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Both)),
                effect: Effect::when(
                    Cond::Matches(
                        Target::This,
                        PokemonFilter::AllOf(PokemonTraits {
                            except_type: Some(EnergyType::Water),
                            stage: Some(Stage::Basic),
                            ..PokemonTraits::default()
                        }),
                    ),
                    Effect::PlaceDamageCounters {
                        target: Target::This,
                        count: n(2),
                    },
                ),
            }
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分の手札からエネルギーをポケモン（{type}ポケモンをのぞく）につけるたび、そのポケモンにダメカンを{n}個のせる。（値 超、2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、\
              自分の手札からエネルギーをポケモン（超ポケモンをのぞく）につけるたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::ExceptType(
                    Whose::Both,
                    EnergyType::Psychic,
                )),
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分の手札を{n}枚にする。（多いなら手札をトラッシュし、少ないなら山札を引く。{n}枚にするのは相手から。）（値 5、5）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札を5枚にする。\
              （多いなら手札をトラッシュし、少ないなら山札を引く。\
              5枚にするのは相手から。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::If {
                    cond: Cond::Compare(
                        sub(
                            Expr::CardsIn {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            n(5),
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
                                n(5),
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
                            n(5),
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
                            n(5),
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
                            n(5),
                        )),
                        Destination::Discard,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(5),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    })),
                },
            ]))
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ、自分の手札をオモテにして、おたがいに見せ合う。
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の手札をオモテにして、\
              おたがいに見せ合う。自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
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
                ]),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
            ]))
            .into())
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 {who}のHPを「{n}」回復する。（値 20、自分のベンチポケモン1匹）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の番ごとに1回、\
              自分のベンチポケモンを1匹選び、HPを「20」回復させてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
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
            ]))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    // 規則 その場合、 ＋ 句 自分の番は終わる。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の番ごとに1回、\
              自分の手札が7枚になるように、山札を引いてよい。\
              その場合、自分の番は終わる。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(7),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }
                .and_then(Effect::EndTurn),
            )))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。オモテなら、自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の番ごとにコインを1回投げてよい。\
              オモテなら、自分の山札を1枚引く。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::seq([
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
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。オモテなら、自分の手札から復元ポケモンを1枚選び、ベンチに出す。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の番ごとにコインを1回投げてよい。\
              オモテなら、自分の手札から復元ポケモンを1枚選び、ベンチに出す。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::seq([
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
                                    zone: CardZone::Hand,
                                },
                                filter: CardFilter::PokemonOfStage(Stage::Restored),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::Bench,
                            },
                        ]),
                    ),
                ]))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（{type}ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを{n}個のせる。（値 悪、2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ、自分の番に、\
              たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、\
              そのポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::BasicPutOnBench {
                    except: Some(EnergyType::Darkness),
                },
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。（値 6、3）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、おたがいのプレイヤーは、それぞれコインを1回投げ、\
              オモテなら6枚、ウラなら3枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::You,
                    },
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::Opponent,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(0),
                        },
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: add(
                                mul(Expr::Heads(Var(0)), n(6)),
                                mul(Expr::Tails(Var(0)), n(3)),
                            ),
                        },
                    ]),
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::Opponent,
                            flips: Flips::Times(n(1)),
                            store: Var(1),
                        },
                        Effect::Draw {
                            player: PlayerSpec::Opponent,
                            count: add(
                                mul(Expr::Heads(Var(1)), n(6)),
                                mul(Expr::Tails(Var(1)), n(3)),
                            ),
                        },
                    ]),
                ])),
            )
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 それぞれ山札を{n}枚引く。（値 4）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、それぞれ山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(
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
            )
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 それぞれ山札を{n}枚引く。（値 5）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、それぞれ山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: n(5),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(5),
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。その後、自分はコインを1回投げ、オモテなら自分は{n}枚、相手は{n}枚、山札を引く。ウラなら自分は{n}枚、相手は{n}枚、山札を引く。（値 5、3、3、5）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、自分はコインを1回投げ、オモテなら自分は5枚、相手は3枚、\
              山札を引く。ウラなら自分は3枚、相手は5枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::You,
                    },
                    Effect::ShuffleHandIntoDeck {
                        player: PlayerSpec::Opponent,
                    },
                ])
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::If {
                        cond: Cond::heads(Var(0)),
                        then: Box::new(Effect::seq([
                            Effect::Draw {
                                player: PlayerSpec::You,
                                count: n(5),
                            },
                            Effect::Draw {
                                player: PlayerSpec::Opponent,
                                count: n(3),
                            },
                        ])),
                        otherwise: Some(Box::new(Effect::seq([
                            Effect::Draw {
                                player: PlayerSpec::You,
                                count: n(3),
                            },
                            Effect::Draw {
                                player: PlayerSpec::Opponent,
                                count: n(5),
                            },
                        ]))),
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ自分の山札を上から{n}枚オモテにして、その中にあるポケモンをすべて、相手に見せて、手札に加える。残りのカードは山札にもどして切る。（値 3）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の山札を上から3枚オモテにして、\
              その中にあるポケモンをすべて、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(3),
                            store: Var(0),
                        },
                        Effect::Reveal { cards: Var(0) },
                    ]),
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Pokemon,
                        store: Var(1),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
                Effect::seq([
                    Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(3),
                            store: Var(2),
                        },
                        Effect::Reveal { cards: Var(2) },
                    ]),
                    Effect::CollectCards {
                        from: CardSource::Looked(Var(2)),
                        filter: CardFilter::Pokemon,
                        store: Var(3),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(3),
                        to: Destination::Hand,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::Opponent,
                    },
                ]),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ自分の手札が{n}枚になるようにトラッシュする。（トラッシュは相手から行う。手札が{n}枚以下のプレイヤーはトラッシュしない。）（値 5、5）
    Entry {
        key: "おたがいのプレイヤーは、\
              それぞれ自分の手札が5枚になるようにトラッシュする。\
              （トラッシュは相手から行う。\
              手札が5枚以下のプレイヤーはトラッシュしない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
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
                            n(5),
                        )),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(sub(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        n(5),
                    )),
                    Destination::Discard,
                    Var(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ自分の手札を、{n}枚トラッシュする。（トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）（値 2）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の手札を、2枚トラッシュする。\
              （トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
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
                ]),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(2)),
                    Destination::Discard,
                    Var(1),
                ),
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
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
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 おたがいのプレイヤーは、それぞれコインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。（値 6、3）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、\
              山札の下にもどす。\
              その後、おたがいのプレイヤーは、それぞれコインを1回投げ、\
              オモテなら6枚、ウラなら3枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(n(1)),
                            store: Var(2),
                        },
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: add(
                                mul(Expr::Heads(Var(2)), n(6)),
                                mul(Expr::Tails(Var(2)), n(3)),
                            ),
                        },
                    ]),
                    Effect::seq([
                        Effect::FlipCoins {
                            player: PlayerSpec::Opponent,
                            flips: Flips::Times(n(1)),
                            store: Var(3),
                        },
                        Effect::Draw {
                            player: PlayerSpec::Opponent,
                            count: add(
                                mul(Expr::Heads(Var(3)), n(6)),
                                mul(Expr::Tails(Var(3)), n(3)),
                            ),
                        },
                    ]),
                ])),
            )
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 それぞれ自分のサイドの残り枚数ぶん、山札を引く。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、\
              山札の下にもどす。\
              その後、それぞれ自分のサイドの残り枚数ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: Expr::PrizesRemaining(PlayerSpec::You),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: Expr::PrizesRemaining(PlayerSpec::Opponent),
                    },
                ])),
            )
            .into())
        },
    },
    // 句 おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 自分は{n}枚、相手は{n}枚、山札を引く。（値 5、4）
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、\
              山札の下にもどす。その後、自分は5枚、相手は4枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: n(5),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(4),
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、それぞれ自分の手札を数えたあと、すべて山札にもどして切る。その後、おたがいのプレイヤーは、それぞれもどした枚数ぶん山札を引く。
    Entry {
        key: "おたがいのプレイヤーは、それぞれ自分の手札を数えたあと、\
              すべて山札にもどして切る。\
              その後、おたがいのプレイヤーは、それぞれもどした枚数ぶん山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::SetNumber {
                        value: Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        store: Var(0),
                    },
                    Effect::SetNumber {
                        value: Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        store: Var(1),
                    },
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
                        count: Expr::Count(Var(0)),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: Expr::Count(Var(1)),
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。オモテなら、自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、コインを1回投げてよい。\
              オモテなら、自分の山札からポケモンを1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::search_deck_revealed(
                            CardFilter::Pokemon,
                            Selection::Exactly(n(1)),
                            Destination::Hand,
                            Var(1),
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
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 手札から{cards}を{n}枚トラッシュするなら、（値 1、エネルギー）
    // 規則 〜してよい。 ＋ 句 自分の手札の枚数が、{count}と同じ枚数になるように、山札を引く。（値 自分の場の超ポケモンの数）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              手札からエネルギーを1枚トラッシュするなら、自分の手札の枚数が、\
              自分の場の超ポケモンの数と同じ枚数になるように、山札を引いてよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        Expr::PokemonMatching {
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::OfType(EnergyType::Psychic),
                        },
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
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「基本雷エネルギー」）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のトラッシュから「基本雷エネルギー」を2枚まで選び、相手に見せて、\
              手札に加えてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergyOf(EnergyType::Lightning),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のトラッシュから基本エネルギーを1枚選び、相手に見せて、\
              手札に加えてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、炎エネルギー、自分のベンチの炎ポケモン）
    // 規則 その場合、 ＋ 句 つけたポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のトラッシュから炎エネルギーを1枚選び、\
              自分のベンチの炎ポケモンにつけてよい。\
              その場合、つけたポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Fire),
                    ),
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
                )
                .and_then(Effect::PlaceDamageCounters {
                    target: Target::Chosen(Var(1)),
                    count: n(2),
                }),
            )))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分のバトルポケモンのねむりを回復してよい。その場合、回復したポケモンのHPを「{n}」回復する。（値 30）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のバトルポケモンのねむりを回復してよい。\
              その場合、回復したポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::seq([
                    Effect::RecoverCondition {
                        target: Target::Active(PlayerSpec::You),
                        condition: Some(SpecialCondition::Asleep),
                    },
                    Effect::Heal {
                        target: Target::Active(PlayerSpec::You),
                        amount: n(30),
                    },
                ]))
                .when(Cond::InCondition(
                    Target::Active(PlayerSpec::You),
                    Some(SpecialCondition::Asleep),
                )),
            ))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の{type}ポケモンを、ベンチの{type}ポケモンと入れ替えてよい。（値 水、水）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のバトル場の水ポケモンを、ベンチの水ポケモンと入れ替えてよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Water),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Switch {
                        player: PlayerSpec::You,
                        with: Var(0),
                        receiver: SwitchReceiver::Active,
                    },
                ]))
                .when(Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Water),
                )),
            ))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のポケモンのワザでコインを投げたとき、\
              そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::ReflipAttackCoins,
            )]
            .into())
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 {who}のHPを、それぞれ「{n}」回復する。（値 10、自分のポケモン全員）
    // 規則 その場合、 ＋ 句 自分の番は終わる。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、\
              それぞれ「10」回復してよい。その場合、自分の番は終わる。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(
                Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(10),
                }
                .and_then(Effect::EndTurn),
            )))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 20、ポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分のポケモン（「ルールを持つポケモン」をのぞく）全員のHPを、\
              それぞれ「20」回復してよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        except_tag: Some(CardTag::RuleBox),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(20),
                },
            ]))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の場のたねポケモン1匹から進化する1進化ポケモンを、自分の山札から1枚選び、そのポケモンにのせて進化させてよい。進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。そして山札を切る。（最初の自分の番や、出したばかりのたねポケモンは進化させられない。）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の場のたねポケモン1匹から進化する1進化ポケモンを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させてよい。\
              進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。\
              そして山札を切る。\
              （最初の自分の番や、出したばかりのたねポケモンは進化させられない。）",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::EvolvableOfStage(Stage::Basic),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::EvolvesFrom(
                                Target::Field(PlayerSpec::You),
                                EvolveTiming::ByRule,
                            ),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::EvolvesInto(Var(0), EvolveTiming::ByRule),
                        selection: Selection::Exactly(n(1)),
                        store: Var(2),
                    },
                    Effect::Evolve {
                        card: Var(0),
                        pokemon: Var(2),
                    }
                    .and_then(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::PokemonOfStage(Stage::Stage2),
                                CardFilter::EvolvesFrom(
                                    Target::Chosen(Var(2)),
                                    EvolveTiming::AnyTime,
                                ),
                            ]),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::Evolve {
                            card: Var(1),
                            pokemon: Var(2),
                        },
                    ])),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の場のポケモンについている「ポケモンのどうぐ」を{n}枚選び、手札にもどしてよい。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の場のポケモンについている「ポケモンのどうぐ」を1枚選び、\
              手札にもどしてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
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
            ]))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の山札から、名前に「古びた」とつくグッズを{n}枚まで選び、ベンチに出してよい。そして山札を切る。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札から、\
              名前に「古びた」とつくグッズを2枚まで選び、ベンチに出してよい。\
              そして山札を切る。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::search_deck(
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Item),
                        CardFilter::NameContains(name_part("古びた")?),
                    ]),
                    Selection::UpTo(n(2)),
                    Destination::Bench,
                    Var(0),
                ))
                .when(Cond::Compare(
                    Expr::BenchRoom(PlayerSpec::You),
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札から「ポケモンのどうぐ」を1枚選び、相手に見せて、\
              手札に加えてよい。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「マリィのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札から「マリィのポケモン」を1枚選び、相手に見せて、\
              手札に加えてよい。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(owned_by("マリィ")?),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の山札からたねポケモンを1枚選び、ベンチに出してよい。そして山札を切る。この効果を使ったなら、自分の番は終わる。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札からたねポケモンを1枚選び、ベンチに出してよい。\
              そして山札を切る。この効果を使ったなら、自分の番は終わる。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::seq([
                    Effect::search_deck(
                        CardFilter::BasicPokemon,
                        Selection::Exactly(n(1)),
                        Destination::Bench,
                        Var(0),
                    ),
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
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン（「ルールを持つポケモン」をのぞく））
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札からたねポケモン（「ルールを持つポケモン」をのぞく）を1枚選び\
              、ベンチに出してよい。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                ]),
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草タイプの進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札から草タイプの進化ポケモンを1枚選び、相手に見せて、\
              手札に加えてよい。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfStage(Stage::Stage1),
                        CardFilter::PokemonOfStage(Stage::Stage2),
                        CardFilter::PokemonOfStage(Stage::Mega),
                        CardFilter::PokemonOfStage(Stage::VMax),
                        CardFilter::PokemonOfStage(Stage::VStar),
                    ]),
                    CardFilter::PokemonOfType(EnergyType::Grass),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、雷またはドラゴンタイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札から雷またはドラゴンタイプのたねポケモンを1枚選び、\
              ベンチに出してよい。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfType(EnergyType::Lightning),
                        CardFilter::PokemonOfType(EnergyType::Dragon),
                    ]),
                ]),
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「ウルトラビースト」）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札にある「ウルトラビースト」を1枚、相手に見せてから、\
              手札に加えてよい。その場合、山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::UltraBeast),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、水または闘タイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札にある水または闘タイプのたねポケモンを1枚、\
              ベンチに出してよい。その場合、山札を切る。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfType(EnergyType::Water),
                        CardFilter::PokemonOfType(EnergyType::Fighting),
                    ]),
                ]),
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その場合、 ＋ 句 自分の番は終わる。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を2枚引いてよい。\
              その場合、自分の番は終わる。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::EndTurn),
            )))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札を上から{n}枚見て、もとにもどす。（値 1）
    // 規則 のぞむなら、 ＋ 句 そのカードをトラッシュする。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を上から1枚見て、\
              もとにもどしてよい。のぞむなら、そのカードをトラッシュする。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                optional(Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                }),
            ]))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の山札を上から{n}枚トラッシュしてよい。その場合、その中にあるグッズをすべて、相手に見せて、手札に加える。（値 3）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の山札を上から3枚トラッシュしてよい。\
              その場合、その中にあるグッズをすべて、相手に見せて、手札に加える。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 自分の手札から{cards}を{n}枚トラッシュするなら、（値 1、「いちげき」のカード）
    // 規則 〜してよい。 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札から「いちげき」のカードを1枚トラッシュするなら、\
              自分の山札を2枚引いてよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::WithTag(CardTag::SingleStrike),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 自分の手札から{cards}を{n}枚トラッシュするなら、（値 1、「基本超エネルギー」）
    // 規則 〜してよい。 ＋ 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、自分のポケモン全員）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札から「基本超エネルギー」を1枚トラッシュするなら、\
              自分のポケモン全員のHPを、それぞれ「30」回復してよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(30),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergyOf(EnergyType::Psychic),
                    count: 1,
                }),
            ))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 自分の手札から{cards}を{n}枚トラッシュするなら、（値 1、基本エネルギー）
    // 規則 〜してよい。 ＋ 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札から基本エネルギーを1枚トラッシュするなら、\
              自分の山札を1枚引いてよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                })
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::BasicEnergy,
                    count: 1,
                }),
            ))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の手札から{type}エネルギーまたは{type}エネルギーを1枚選び、トラッシュしてよい。トラッシュした場合、自分の山札を{n}枚引く。（値 炎、闘、2）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札から炎エネルギーまたは闘エネルギーを1枚選び、\
              トラッシュしてよい。トラッシュした場合、自分の山札を2枚引く。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(
                    Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::AnyOf(vec![
                            CardFilter::EnergyOf(EnergyType::Fire),
                            CardFilter::EnergyOf(EnergyType::Fighting),
                        ]),
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    )
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    }),
                )
                .when(Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::AnyOf(vec![
                            CardFilter::EnergyOf(EnergyType::Fire),
                            CardFilter::EnergyOf(EnergyType::Fighting),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                )),
            ))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 3）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札が3枚になるように、山札を引いてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(3),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 自分の手札を{n}枚トラッシュするなら、（値 1）
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札を1枚トラッシュしてよい。\
              その場合、自分の山札にある基本エネルギーを1枚、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergy,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 1,
                }),
            ))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 自分の手札を{n}枚トラッシュするなら、（値 1）
    // 規則 〜してよい。 ＋ 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札を1枚トラッシュしてよい。\
              その場合、自分の山札にある炎エネルギーを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::search_deck_revealed(
                    CardFilter::EnergyOf(EnergyType::Fire),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 1,
                }),
            ))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を1枚選び、山札の上にもどしてよい。
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札を1枚選び、\
              山札の上にもどしてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::take_cards(
                CardZone::Hand,
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::DeckTop,
                Var(0),
            ))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 自分の手札を{n}枚トラッシュするなら、（値 2）
    // 規則 〜してよい。 ＋ 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札を2枚トラッシュするなら、自分の山札を1枚引いてよい。",
        build: |_| {
            Ok(stadium_use(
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
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の手札をすべて山札にもどして切ってよい。その場合、自分の山札を{n}枚引く。この効果を使ったなら、自分の番は終わる。（値 5）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の手札をすべて山札にもどして切ってよい。\
              その場合、自分の山札を5枚引く。この効果を使ったなら、自分の番は終わる。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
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
                    count: n(5),
                },
                Effect::EndTurn,
            ]))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の{type}ポケモンと{type}ポケモン全員のHPを、それぞれ「{n}」回復してよい。（値 水、雷、30）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の水ポケモンと雷ポケモン全員のHPを、それぞれ「30」回復してよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Water),
                        or_type: Some(EnergyType::Lightning),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ]))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番ごとに1回、自分の{type}ポケモンと{type}ポケモン全員のHPを、それぞれ「{n}」回復してよい。（値 鋼、ドラゴン、30）
    Entry {
        key: "おたがいのプレイヤーは、自分の番ごとに1回、\
              自分の鋼ポケモンとドラゴンポケモン全員のHPを、\
              それぞれ「30」回復してよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Metal),
                        or_type: Some(EnergyType::Dragon),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ]))))
        },
    },
    // 規則 おたがいのプレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、鋼エネルギー）
    Entry {
        key: "おたがいのプレイヤーは、自分の番に1回、\
              自分のトラッシュにある鋼エネルギーを2枚、相手に見せてから、\
              手札に加えてよい。",
        build: |_| {
            Ok(stadium_use(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Metal),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            ))))
        },
    },
    // 全体 おたがいのプレイヤーは、自分の番に、自分のバトルポケモンがベンチにもどるたび、ベンチにもどったポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "おたがいのプレイヤーは、自分の番に、\
              自分のバトルポケモンがベンチにもどるたび、\
              ベンチにもどったポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::OwnActiveBenched,
                effect: Effect::PlaceDamageCounters {
                    target: Target::EventPokemon,
                    count: n(2),
                },
            }
            .into())
        },
    },
    // 句 おたがいのベンチポケモン全員は、ワザのダメージを受けない。
    Entry {
        key: "おたがいのベンチポケモン全員は、ワザのダメージを受けない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Bench)),
                ContinuousEffect::NoAttackDamage(DamageCondition::Always),
            )]
            .into())
        },
    },
    // 句 {field}は、相手のワザのダメージや効果を受けない。（値 おたがいのベンチポケモン全員）
    Entry {
        key: "おたがいのベンチポケモン全員は、相手のワザのダメージや効果を受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Bench)),
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Bench)),
                    ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                ),
            ]
            .into())
        },
    },
    // 全体 おたがいのベンチポケモン全員は、相手のワザや特性の効果で、ダメカンがのらない。［ワザのダメージは受ける。］
    Entry {
        key: "おたがいのベンチポケモン全員は、相手のワザや特性の効果で、\
              ダメカンがのらない。［ワザのダメージは受ける。］",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Bench)),
                ContinuousEffect::NoCountersFromOpponents,
            )]
            .into())
        },
    },
    // 全体 おたがいのポケモンがきぜつするたび、そのポケモンはトラッシュせずに、ロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "おたがいのポケモンがきぜつするたび、そのポケモンはトラッシュせずに、\
              ロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::KnockedOutToLostZone,
            )]
            .into())
        },
    },
    // 句 {field}についている「ポケモンのどうぐ」の効果は、すべてなくなる。（値 おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員についている「ポケモンのどうぐ」の効果は、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateTools,
            )]
            .into())
        },
    },
    // 句 {field}のHPは、回復しない。（値 おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員のHPは、回復しない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NoHeal,
            )]
            .into())
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 30、おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員のHPを、それぞれ「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::BothFields,
                amount: n(30),
            })
            .into())
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 50、おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員のHPを、それぞれ「50」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::BothFields,
                amount: n(50),
            })
            .into())
        },
    },
    // 句 {field}の抵抗力は、すべてなくなる。（値 おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員の抵抗力は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NoResistance,
            )]
            .into())
        },
    },
    // 句 {field}は、HPを回復するとき、回復するHPが2倍になる。（値 おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員は、HPを回復するとき、回復するHPが2倍になる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::HealsDouble,
            )]
            .into())
        },
    },
    // 句 {field}は、{condition}にならず、受けている{condition}は、すべて回復する。（値 こんらん、こんらん、おたがいのポケモン全員）
    Entry {
        key: "おたがいのポケモン全員は、こんらんにならず、受けているこんらんは、\
              すべて回復する。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::NoCondition(ConditionImmunity::Only(
                        SpecialCondition::Confused,
                    )),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::Only(
                        SpecialCondition::Confused,
                    )),
                ),
            ]
            .into())
        },
    },
    // 句 おたがいのポケモン全員（「アクア団」をのぞく）のにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。（値 1）
    Entry {
        key: "おたがいのポケモン全員（「アクア団」をのぞく）のにげるために必要なエネル\
              ギーは、それぞれ1個ぶん多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::Without(owned_by("アクア団")?)),
                ),
                ContinuousEffect::RetreatCost(1),
            )]
            .into())
        },
    },
    // 全体 おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、相手の「ポケモンex・V」からワザのダメージを受けない。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。
    Entry {
        key: "おたがいのポケモン（「ルールを持つポケモン」をのぞく）全員は、\
              相手の「ポケモンex・V」からワザのダメージを受けない。\
              このカードは、トラッシュにあるかぎり、手札に加えられず、\
              山札にもどせない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .tagged(TagFilter::Without(CardTag::RuleBox)),
                    ),
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::ExOrV,
                    )),
                ),
                Passive::new(Recipients::This, ContinuousEffect::StaysInDiscard),
            ]
            .into())
        },
    },
    // 全体 おたがいの基本{type}エネルギーがついているポケモン（「ウルトラビースト」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+{n}」され、自分のサイドの残り枚数が、相手より多いなら「+{n}」になる。（値 闘、10、40）
    Entry {
        key: "おたがいの基本闘エネルギーがついているポケモン（「ウルトラビースト」をの\
              ぞく）が使うワザの、相手のバトルポケモンへのダメージは「+10」され、\
              自分のサイドの残り枚数が、相手より多いなら「+40」になる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .tagged(TagFilter::Without(CardTag::UltraBeast))
                            .with_energy(EnergyFilter::BasicOf(EnergyType::Fighting)),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(10),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::Without(CardTag::UltraBeast))
                            .with_energy(EnergyFilter::BasicOf(EnergyType::Fighting)),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .only_while(PassiveCondition::MorePrizesRemaining),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Opponent, Position::Any)
                            .tagged(TagFilter::Without(CardTag::UltraBeast))
                            .with_energy(EnergyFilter::BasicOf(EnergyType::Fighting)),
                    ),
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .only_while(PassiveCondition::Prizes(PrizeCondition::OpponentsMore)),
            ]
            .into())
        },
    },
    // 句 おたがいの場にある「ポケモンのどうぐ」の効果は、すべてなくなる。
    Entry {
        key: "おたがいの場にある「ポケモンのどうぐ」の効果は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateTools,
            )]
            .into())
        },
    },
    // 句 {field}の最大HPは、それぞれ「-{n}」される。（値 30、おたがいの場の2進化ポケモン全員）
    Entry {
        key: "おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage2),
                ),
                ContinuousEffect::MaxHp(-30),
            )]
            .into())
        },
    },
    // 句 {field}のにげるためのエネルギーは、すべてなくなる。（値 おたがいの場の「Nのポケモン」全員）
    Entry {
        key: "おたがいの場の「Nのポケモン」全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(owned_by("N")?)),
                ),
                ContinuousEffect::NoRetreatCost,
            )]
            .into())
        },
    },
    // 全体 おたがいの場の「テラスタル」のポケモン全員は、ワザを使うためのエネルギーが、それぞれ無色エネルギー{n}個ぶん多くなる。（値 1）
    Entry {
        key: "おたがいの場の「テラスタル」のポケモン全員は、\
              ワザを使うためのエネルギーが、それぞれ無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(CardTag::Terastal)),
                ),
                ContinuousEffect::AttackCost(1),
            )]
            .into())
        },
    },
    // 句 {field}の特性は、すべてなくなる。（値 おたがいの場の「ポケモンGX・EX」）
    Entry {
        key: "おたがいの場の「ポケモンGX・EX」の特性は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(CardTag::GxOrOldEx)),
                ),
                ContinuousEffect::NegateAbilities,
            )]
            .into())
        },
    },
    // 句 {field}の特性は、すべてなくなる。（値 おたがいの場の「ルールを持つポケモン」）
    Entry {
        key: "おたがいの場の「ルールを持つポケモン」の特性は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .tagged(TagFilter::With(CardTag::RuleBox)),
                ),
                ContinuousEffect::NegateAbilities,
            )]
            .into())
        },
    },
    // 句 {field}がワザを使うためのエネルギーは、それぞれ無色エネルギー{n}個ぶん多くなる。（値 1、おたがいの場のたねポケモン）
    Entry {
        key: "おたがいの場のたねポケモンがワザを使うためのエネルギーは、\
              それぞれ無色エネルギー1個ぶん多くなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::AttackCost(1),
            )]
            .into())
        },
    },
    // 句 {field}の最大HPは、それぞれ「＋{n}」される。（値 30、おたがいの場のたねポケモン全員）
    Entry {
        key: "おたがいの場のたねポケモン全員の最大HPは、それぞれ「＋30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                ),
                ContinuousEffect::MaxHp(30),
            )]
            .into())
        },
    },
    // 全体 おたがいの場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」のうち1枚を選び、トラッシュする。
    Entry {
        key: "おたがいの場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」\
              のうち1枚を選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::BothFields),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::BothFields),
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
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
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
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Attached(Target::BothFields),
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
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::seq([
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
                    ]))),
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::BothFields),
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
                    then: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::BothFields),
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
                    ])),
                    otherwise: Some(Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![],
                    })),
                })),
            })
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::BothFields),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::BothFields),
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
            ]))
            .into())
        },
    },
    // 句 おたがいの場のポケモンについている「ポケモンのどうぐ」を{n}枚まで選び、トラッシュする。（値 2）
    Entry {
        key: "おたがいの場のポケモンについている「ポケモンのどうぐ」を2枚まで選び、\
              トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::BothFields),
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 句 おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー{n}個ぶんとしてはたらく。（値 1）
    Entry {
        key: "おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、\
              無色エネルギー1個ぶんとしてはたらく。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateSpecialEnergy(1),
            )]
            .into())
        },
    },
    // 句 おたがいの場の残りHPが「{n}」以下のポケモンは、ワザが使えない。（値 40）
    Entry {
        key: "おたがいの場の残りHPが「40」以下のポケモンは、ワザが使えない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .in_state(FieldState::RemainingHpAtMost(Hp(40))),
                ),
                ContinuousEffect::Cannot(PokemonAction::Attack),
            )]
            .into())
        },
    },
    // 句 おたがいの場の{type}ポケモンと{type}ポケモン全員の弱点は、すべてなくなる。（値 炎、鋼）
    Entry {
        key: "おたがいの場の炎ポケモンと鋼ポケモン全員の弱点は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .of_either_type(EnergyType::Fire, EnergyType::Metal),
                ),
                ContinuousEffect::NoWeakness,
            )]
            .into())
        },
    },
    // 句 {field}の特性は、すべてなくなる。（値 おたがいの場の無色ポケモン全員）
    Entry {
        key: "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Colorless),
                ),
                ContinuousEffect::NegateAbilities,
            )]
            .into())
        },
    },
    // 句 {field}がワザを使うためのエネルギーは、それぞれ無色エネルギー{n}個ぶん少なくなる。（値 1、おたがいの場の超ポケモン）
    Entry {
        key: "おたがいの場の超ポケモンが使うワザに必要なエネルギーは、\
              それぞれ無色エネルギー1個ぶん少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Psychic),
                ),
                ContinuousEffect::AttackCost(-1),
            )]
            .into())
        },
    },
    // 全体 おたがいの場の進化しているポケモンは、進化前に持っていたすべてのワザを使える。（ワザを使うためのエネルギーは必要。）
    Entry {
        key: "おたがいの場の進化しているポケモンは、\
              進化前に持っていたすべてのワザを使える。\
              （ワザを使うためのエネルギーは必要。）",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
            )]
            .into())
        },
    },
    // 句 おたがいの場の進化ポケモン全員は、特性がすべてなくなる。
    Entry {
        key: "おたがいの場の進化ポケモン全員は、特性がすべてなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage1),
                    ),
                    ContinuousEffect::NegateAbilities,
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Stage2),
                    ),
                    ContinuousEffect::NegateAbilities,
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Mega),
                    ),
                    ContinuousEffect::NegateAbilities,
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::VMax),
                    ),
                    ContinuousEffect::NegateAbilities,
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::VStar),
                    ),
                    ContinuousEffect::NegateAbilities,
                ),
            ]
            .into())
        },
    },
    // 全体 おたがいの場・手札・トラッシュにあるたねポケモンの特性は、すべてなくなる。
    Entry {
        key: "おたがいの場・手札・トラッシュにあるたねポケモンの特性は、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_stage(Stage::Basic),
                    ),
                    ContinuousEffect::NegateAbilities,
                ),
                Passive::new(
                    Recipients::Players(Whose::Both),
                    ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::OfStage(
                        Stage::Basic,
                    )),
                ),
            ]
            .into())
        },
    },
    // 全体 おたがいの山札を上から{n}枚ずつトラッシュする。追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。その場合、おたがいのプレイヤーは、それぞれ自分のベンチポケモンが{n}匹になるまでポケモンをトラッシュする。（トラッシュは相手から行う。）（値 3、3、3）
    Entry {
        key: "おたがいの山札を上から3枚ずつトラッシュする。\
              追加で、このカードを使うときに、自分の手札を3枚トラッシュしてよい。\
              その場合、おたがいのプレイヤーは、\
              それぞれ自分のベンチポケモンが3匹になるまでポケモンをトラッシュする。\
              （トラッシュは相手から行う。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(3),
                        ),
                        Cond::Or(vec![
                            Cond::Compare(
                                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                                Cmp::Gt,
                                n(3),
                            ),
                            Cond::Compare(
                                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                                Cmp::Gt,
                                n(3),
                            ),
                        ]),
                    ]),
                    optional(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(3)),
                        Destination::Discard,
                        Var(0),
                    )),
                ),
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(3),
                },
                Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(3),
                    store: Var(4),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::when(
                            Cond::Compare(
                                Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                                Cmp::Gt,
                                n(3),
                            ),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::Opponent,
                                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                    filter: PokemonFilter::Any,
                                    selection: Selection::Exactly(sub(
                                        Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                                        n(3),
                                    )),
                                    store: Var(1),
                                },
                                Effect::MoveCards {
                                    cards: Var(1),
                                    to: Destination::Discard,
                                },
                            ]),
                        ),
                        Effect::when(
                            Cond::Compare(
                                Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                                Cmp::Gt,
                                n(3),
                            ),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::Any,
                                    selection: Selection::Exactly(sub(
                                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                                        n(3),
                                    )),
                                    store: Var(2),
                                },
                                Effect::MoveCards {
                                    cards: Var(2),
                                    to: Destination::Discard,
                                },
                            ]),
                        ),
                    ]),
                ),
            ]))
            .into())
        },
    },
    // 句 おたがいの{type}または{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 悪、ドラゴン、10）
    Entry {
        key: "おたがいの悪またはドラゴンポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .of_either_type(EnergyType::Darkness, EnergyType::Dragon),
                ),
                ContinuousEffect::DamageToOpponentsActive(10),
            )]
            .into())
        },
    },
    // 句 おたがいの{type}タイプのたねポケモン全員のにげるためのエネルギーは、すべてなくなる。（値 悪）
    Entry {
        key: "おたがいの悪タイプのたねポケモン全員のにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .of_type(EnergyType::Darkness)
                        .of_stage(Stage::Basic),
                ),
                ContinuousEffect::NoRetreatCost,
            )]
            .into())
        },
    },
    // 全体 おたがいの{type}または{type}エネルギーがついているポケモンが、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 水、闘、20）
    Entry {
        key: "おたがいの水または闘エネルギーがついているポケモンが、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).with_energy(
                    EnergyFilter::OfEither(EnergyType::Water, EnergyType::Fighting),
                )),
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 句 {field}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。（値 1、おたがいの無色ポケモン）
    Entry {
        key: "おたがいの無色ポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Colorless),
                ),
                ContinuousEffect::PrizesTaken {
                    amount: -1,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
            )]
            .into())
        },
    },
    // 句 {field}の最大HPは、それぞれ「＋{n}」される。（値 20、おたがいの無色ポケモン全員）
    Entry {
        key: "おたがいの無色ポケモン全員の最大HPは、それぞれ「20」大きくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Colorless),
                ),
                ContinuousEffect::MaxHp(20),
            )]
            .into())
        },
    },
    // 句 おたがいの特殊状態のポケモンは、進化・退化しても特殊状態が回復しない。
    Entry {
        key: "おたがいの特殊状態のポケモンは、進化・退化しても特殊状態が回復しない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::KeepsCondition(SpecialCondition::Poisoned),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::KeepsCondition(SpecialCondition::Burned),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::KeepsCondition(SpecialCondition::Asleep),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::KeepsCondition(SpecialCondition::Paralyzed),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                    ContinuousEffect::KeepsCondition(SpecialCondition::Confused),
                ),
            ]
            .into())
        },
    },
    // 全体 おたがいの番の終わりに、このカードをつけているポケモンが特殊状態なら、そのポケモンの特殊状態をすべて回復する。その後、このカードをトラッシュする。
    Entry {
        key: "おたがいの番の終わりに、このカードをつけているポケモンが特殊状態なら、\
              そのポケモンの特殊状態をすべて回復する。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Both),
                effect: Effect::when(
                    Cond::InCondition(Target::This, None),
                    Effect::RecoverConditions {
                        target: Target::This,
                    }
                    .and_then(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])),
                ),
            }
            .into())
        },
    },
    // 全体 おたがいの番の終わりに、このカードをつけているポケモンにダメカンが{n}個以上のっているなら、そのポケモンのHPを「{n}」回復する。その後、このカードをトラッシュする。（値 3、30）
    Entry {
        key: "おたがいの番の終わりに、\
              このカードをつけているポケモンにダメカンが3個以上のっているなら、\
              そのポケモンのHPを「30」回復する。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Both),
                effect: Effect::when(
                    Cond::Compare(Expr::DamageCounters(Target::This), Cmp::Ge, n(3)),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(30),
                    }
                    .and_then(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])),
                ),
            }
            .into())
        },
    },
    // 全体 おたがいの番の終わりに、このカードをつけているポケモンの残りHPが「{n}」以下でダメカンがのっているなら、そのポケモンのHPを「{n}」回復する。その後、このカードをトラッシュする。（値 30、120）
    Entry {
        key: "おたがいの番の終わりに、\
              このカードをつけているポケモンの残りHPが「30」以下でダメカンがのって\
              いるなら、そのポケモンのHPを「120」回復する。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Both),
                effect: Effect::when(
                    Cond::Matches(
                        Target::This,
                        PokemonFilter::AllOf(PokemonTraits {
                            damaged: true,
                            remaining_hp: Some((Cmp::Le, Hp(30))),
                            ..PokemonTraits::default()
                        }),
                    ),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(120),
                    }
                    .and_then(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])),
                ),
            }
            .into())
        },
    },
    // 句 おたがいの{type}または{type}タイプのたねポケモンが、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 草、雷、30）
    Entry {
        key: "おたがいの草または雷タイプのたねポケモンが、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any)
                        .of_either_type(EnergyType::Grass, EnergyType::Lightning)
                        .of_stage(Stage::Basic),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 句 おたがいの{type}ポケモンは、最初の自分の番や、出したばかりの番でも進化できる。（値 草）
    Entry {
        key: "おたがいの草ポケモンは、最初の自分の番や出したばかりの番でも進化できる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Grass),
                ),
                ContinuousEffect::EvolveAnyTurn,
            )]
            .into())
        },
    },
    // 句 {field}は、出したばかりの番（最初の自分の番をのぞく）でも{type}ポケモンに進化できる。（値 草、おたがいの草ポケモン全員）
    Entry {
        key: "おたがいの草ポケモン全員は、\
              出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Grass),
                ),
                ContinuousEffect::EvolveOnEnteredTurn(EnergyType::Grass),
            )]
            .into())
        },
    },
    // 句 {field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、おたがいの鋼ポケモン）
    Entry {
        key: "おたがいの鋼ポケモンが、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Metal),
                ),
                ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 句 {field}は、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 おたがいの鋼ポケモン全員）
    Entry {
        key: "おたがいの鋼ポケモン全員は、特殊状態にならない。\
              （受けている特殊状態は、すべて回復する。）",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Metal),
                    ),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Metal),
                    ),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]
            .into())
        },
    },
    // 句 おたがいの{type}ポケモンが使うワザの、相手のバトル場の「ポケモンEX」へのダメージは「+{n}」される。（値 闘、20）
    Entry {
        key: "おたがいの闘ポケモンが使うワザの、\
              相手のバトル場の「ポケモンEX」へのダメージは、「+20」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Both, Position::Any).of_type(EnergyType::Fighting),
                ),
                ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 20,
                    tag: CardTag::OldEx,
                },
            )]
            .into())
        },
    },
    // 全体 このカードは、2つの効果から1つを選んで使う。◆自分のバトルポケモンをベンチポケモンと入れ替える。◆この番、自分のポケモンが使うワザの、相手のバトル場の「ポケモンex・V」へのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分のバトルポケモンをベンチポケモンと入れ替える。\
              ◆この番、自分のポケモンが使うワザの、\
              相手のバトル場の「ポケモンex・V」へのダメージは「+30」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::switch_own_active(Var(0)),
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::You,
                            recipients: Recipients::Field(FieldFilter::new(
                                Whose::Own,
                                Position::Any,
                            )),
                            effect: ContinuousEffect::DamageToOpponentsActiveWithTag {
                                amount: 30,
                                tag: CardTag::ExOrV,
                            },
                            duration: Duration::ThisTurn,
                            per: None,
                        },
                    ],
                }),
                otherwise: Some(Box::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::DamageToOpponentsActiveWithTag {
                        amount: 30,
                        tag: CardTag::ExOrV,
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                })),
            })
            .into())
        },
    },
    // 全体 このカードは、2つの効果から1つを選んで使う。◆自分の山札を{n}枚引く。◆自分のトラッシュから「{card_name}」を{n}枚選び、相手に見せて、手札に加える。（値 1、1）
    Entry {
        key: "このカードは、2つの効果から1つを選んで使う。◆自分の山札を1枚引く。\
              ◆自分のトラッシュにある「{card_name}」を1枚、\
              相手に見せてから、手札に加える。",
        build: |p| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::And(vec![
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
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(1),
                        },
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
                            Effect::MoveCardsRevealed {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                        ]),
                    ],
                }),
                otherwise: Some(Box::new(Effect::If {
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
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(1),
                    }),
                    otherwise: Some(Box::new(Effect::when(
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::SameName(p.card(0)?),
                            },
                            Cmp::Ge,
                            n(1),
                        ),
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
                            Effect::MoveCardsRevealed {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                        ]),
                    ))),
                })),
            })
            .when(Cond::Or(vec![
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
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 このカードは、2つの効果から1つを選んで使う。◆自分の手札が{n}枚になるように、山札を引く。◆この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 5、20）
    Entry {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分の手札が5枚になるように、山札を引く。\
              ◆この番、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::And(vec![
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Lt,
                        n(5),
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
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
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
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::You,
                            recipients: Recipients::Field(FieldFilter::new(
                                Whose::Own,
                                Position::Any,
                            )),
                            effect: ContinuousEffect::DamageToOpponentsActive(20),
                            duration: Duration::ThisTurn,
                            per: None,
                        },
                    ],
                }),
                otherwise: Some(Box::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::DamageToOpponentsActive(20),
                    duration: Duration::ThisTurn,
                    per: None,
                })),
            })
            .into())
        },
    },
    // 全体 このカードは、2つの効果から1つを選んで使う。◆自分の手札を3枚まで選び、トラッシュする。（必ず1枚は選ぶ。）その後、自分の手札が{n}枚になるように、山札を引く。◆相手のベンチの「ポケモンV」を1匹選び、バトルポケモンと入れ替える。（値 5）
    Entry {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分の手札を3枚まで選び、トラッシュする。（必ず1枚は選ぶ。\
              ）その後、自分の手札が5枚になるように、山札を引く。\
              ◆相手のベンチの「ポケモンV」を1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::Opponent),
                    PokemonFilter::WithTag(CardTag::V),
                ),
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::seq([
                                Effect::take_cards(
                                    CardZone::Hand,
                                    CardFilter::Any,
                                    Selection::Exactly(n(1)),
                                    Destination::Discard,
                                    Var(0),
                                ),
                                Effect::take_cards(
                                    CardZone::Hand,
                                    CardFilter::Any,
                                    Selection::UpTo(n(2)),
                                    Destination::Discard,
                                    Var(1),
                                ),
                            ])
                            .and_then(Effect::Draw {
                                player: PlayerSpec::You,
                                count: sub(
                                    n(5),
                                    Expr::CardsIn {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                ),
                            }),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                    filter: PokemonFilter::WithTag(CardTag::V),
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(2),
                                },
                                Effect::Switch {
                                    player: PlayerSpec::Opponent,
                                    with: Var(2),
                                    receiver: SwitchReceiver::Benched,
                                },
                            ]),
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::Opponent),
                            filter: PokemonFilter::WithTag(CardTag::V),
                            selection: Selection::Exactly(n(1)),
                            store: Var(2),
                        },
                        Effect::Switch {
                            player: PlayerSpec::Opponent,
                            with: Var(2),
                            receiver: SwitchReceiver::Benched,
                        },
                    ]))),
                }),
                otherwise: Some(Box::new(
                    Effect::seq([
                        Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Exactly(n(1)),
                            Destination::Discard,
                            Var(0),
                        ),
                        Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::UpTo(n(2)),
                            Destination::Discard,
                            Var(1),
                        ),
                    ])
                    .and_then(Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(5),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    }),
                )),
            })
            .into())
        },
    },
    // 全体 このカードは、2つの効果から1つを選んで使う。◆自分の手札をすべて山札にもどして切る。その後、山札を{n}枚引く。◆自分のバトルポケモンをベンチポケモンと入れ替える。（値 5）
    Entry {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ◆自分の手札をすべて山札にもどして切る。その後、山札を5枚引く。\
              ◆自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::And(vec![
                    Cond::Or(vec![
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
                    Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                ]),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::ShuffleHandIntoDeck {
                            player: PlayerSpec::You,
                        }
                        .and_then(Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(5),
                        }),
                        Effect::switch_own_active(Var(0)),
                    ],
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::Or(vec![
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
                    then: Box::new(
                        Effect::ShuffleHandIntoDeck {
                            player: PlayerSpec::You,
                        }
                        .and_then(Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(5),
                        }),
                    ),
                    otherwise: Some(Box::new(Effect::when(
                        Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                        Effect::switch_own_active(Var(0)),
                    ))),
                })),
            })
            .when(Cond::Or(vec![
                Cond::Or(vec![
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
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
            ]))
            .into())
        },
    },
    // 全体 このカードは、2つの効果から1つを選んで使う。・自分の手札が{n}枚になるように、山札を引く。・この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 5、20）
    Entry {
        key: "このカードは、2つの効果から1つを選んで使う。\
              ・自分の手札が5枚になるように、山札を引く。\
              ・この番、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::And(vec![
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Lt,
                        n(5),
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
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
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
                        Effect::ApplyContinuousToPlayer {
                            player: PlayerSpec::You,
                            recipients: Recipients::Field(FieldFilter::new(
                                Whose::Own,
                                Position::Any,
                            )),
                            effect: ContinuousEffect::DamageToOpponentsActive(20),
                            duration: Duration::ThisTurn,
                            per: None,
                        },
                    ],
                }),
                otherwise: Some(Box::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::DamageToOpponentsActive(20),
                    duration: Duration::ThisTurn,
                    per: None,
                })),
            })
            .into())
        },
    },
    // 全体 このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。（値 30、無色）
    Entry {
        key: "このカードは、HP30の無色タイプのたねポケモンとして、\
              場に出すことができる。\
              自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。\
              このカードは、にげられない。\
              このカードがきぜつしても、相手はサイドをとれない。",
        build: |_| {
            Ok(TrainerText::Fossil(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any),
                ),
            ]))
        },
    },
    // 全体 このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出せる。自分の番の中でなら、場に出ているこのカードをトラッシュできる。このカードは、にげられない。（値 60、無色）
    Entry {
        key: "このカードは、HP60の無色タイプのたねポケモンとして、\
              場に出すことができる。\
              自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。\
              このカードは、にげられない。",
        build: |_| {
            Ok(TrainerText::Fossil(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::Cannot(PokemonAction::Retreat),
            )]))
        },
    },
    // 全体 このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出せる。このカードは、特殊状態にならず、にげられない。自分の番の中でなら、場に出ているこのカードをトラッシュできる。（値 60、無色）
    Entry {
        key: "このカードは、HP60の無色タイプのたねポケモンとして、場に出せる。\
              このカードは、特殊状態にならず、にげられない。\
              自分の番の中でなら、場に出ているこのカードをトラッシュできる。",
        build: |_| {
            Ok(TrainerText::Fossil(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
            ]))
        },
    },
    // 全体 このカードは、HP{n}の{type}タイプのたねポケモンとして、場に出せる。自分の番の中でなら、場に出ているこのカードをトラッシュできる。このカードは、特殊状態にならず、にげられない。（値 70、無色）
    Entry {
        key: "このカードは、HP70の無色タイプのたねポケモンとして、\
              場に出すことができる。\
              自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。\
              このカードは、特殊状態にならず、にげられない。",
        build: |_| {
            Ok(TrainerText::Fossil(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
            ]))
        },
    },
    // 全体 このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。コインを1回投げオモテなら、さらにサイドを1枚とる。
    Entry {
        key: "このカードは、ウラになっている自分のサイドからこのカードをとったとき、\
              手札に加える前に使う。\
              コインを1回投げオモテなら、さらにサイドを1枚とる。",
        build: |_| {
            Ok(TrainerText::WhenTakenAsPrize(Box::new(UseEffect::new(
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::TakePrizes {
                            player: PlayerSpec::You,
                            count: 1,
                        },
                    ),
                ]),
            ))))
        },
    },
    // 全体 このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。自分の山札からポケモンを{n}枚選び、ベンチに出す。そして山札を切る。（値 1）
    Entry {
        key: "このカードは、ウラになっている自分のサイドからこのカードをとったとき、\
              手札に加える前に使う。自分の山札からポケモンを1枚選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(TrainerText::WhenTakenAsPrize(Box::new(UseEffect::new(
                Effect::search_deck(
                    CardFilter::Pokemon,
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
            ))))
        },
    },
    // 規則 このカードは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、たねポケモンの「ロケット団のポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、先攻プレイヤーの最初の番でも使える。\
              自分の山札からたねポケモンの「ロケット団のポケモン」を3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(owned_by("ロケット団")?),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .usable_on_first_turn()
            .into())
        },
    },
    // 規則 このカードは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "このカードは、先攻プレイヤーの最初の番でも使える。自分の山札を2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(2),
            })
            .usable_on_first_turn()
            .into())
        },
    },
    // 規則 このカードは、先攻プレイヤーの最初の番でも使える。
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 5）
    Entry {
        key: "このカードは、先攻プレイヤーの最初の番でも使える。\
              自分の手札をすべてトラッシュし、山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .usable_on_first_turn()
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分の{kind}がきぜつしていなければ使えない。（値 「メガシンカex」）
    // 句 自分の山札から{cards}を{n}枚まで選び、{to}{n}匹につける。（値 2、1、基本エネルギー、自分の「メガシンカex」）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分の「メガシンカex」がきぜつしていなければ使えない。\
              自分の山札から基本エネルギーを2枚まで選び、\
              自分の「メガシンカex」1匹につける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::MegaEx),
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
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                            Effect::seq([
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Field(PlayerSpec::You),
                                    filter: PokemonFilter::WithTag(CardTag::MegaEx),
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
            ))
            .when(Cond::KnockedOutLastTurnWhere {
                player: PlayerSpec::You,
                pokemon: PokemonFilter::WithTag(CardTag::MegaEx),
                when: KnockOutCondition::Any,
            })
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分の{kind}がきぜつしていなければ使えない。（値 「ロケット団のポケモン」）
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 自分は{n}枚、相手は{n}枚、山札を引く。（値 5、3）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分の「ロケット団のポケモン」がきぜつしていなければ使えない。\
              おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、自分は5枚、相手は3枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: n(5),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                    },
                ])),
            )
            .when(Cond::KnockedOutLastTurnWhere {
                player: PlayerSpec::You,
                pokemon: PokemonFilter::WithTag(owned_by("ロケット団")?),
                when: KnockOutCondition::Any,
            })
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分の{kind}がきぜつしていなければ使えない。（値 フェアリーポケモン）
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、好きなカード）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のフェアリーポケモンがきぜつしていなければ使えない。\
              自分のトラッシュにある好きなカードを2枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Any,
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::KnockedOutLastTurnWhere {
                player: PlayerSpec::You,
                pokemon: PokemonFilter::OfType(EnergyType::Fairy),
                when: KnockOutCondition::Any,
            })
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 自分は{n}枚、相手は{n}枚、山札を引く。（値 5、2）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、自分は5枚、相手は2枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: n(5),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                    },
                ])),
            )
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              相手の場のポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::discard_energy(
                Target::Field(PlayerSpec::Opponent),
                Selection::Units(n(1)),
                Var(0),
            ))
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、「基本炎エネルギー」、自分のポケモン）
    // 規則 その後、 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分のトラッシュから「基本炎エネルギー」を1枚選び、\
              自分のポケモンにつける。\
              その後、自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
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
                    count: sub(
                        n(6),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            )
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、自分のポケモン）
    // 規則 その後、 ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分のトラッシュから基本エネルギーを1枚選び、自分のポケモンにつける。\
              その後、自分の山札から好きなカードを1枚選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(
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
                .and_then(Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(2),
                )),
            )
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分の山札から基本エネルギーを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、ドラゴンポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分の山札にあるドラゴンポケモンを2枚まで、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::PokemonOfType(EnergyType::Dragon),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            ))
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 全体 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。自分の山札にあるポケモン・トレーナーズ・基本エネルギーを1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分の山札にあるポケモン・トレーナーズ・基本エネルギーを1枚ずつ、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Pokemon, Var(0)),
                    (CardFilter::AnyTrainer, Var(1)),
                    (CardFilter::BasicEnergy, Var(2)),
                ]))
                .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
                .into(),
            )
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚まで選び、手札に加える。（値 8、3）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分の山札を上から8枚見て、その中からカードを3枚まで選び、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(8),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(n(3)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。
    // 句 {pile}から{cards}を{n}枚まで選び、{to}{n}匹につける。（値 2、1、自分の手札、基本エネルギー、自分のドラゴンポケモン）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分のポケモンがきぜつしていなければ使えない。\
              自分の手札にある基本エネルギーを2枚まで、\
              自分のドラゴンポケモン1匹につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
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
            ))
            .when(Cond::KnockedOutLastTurn(PlayerSpec::You))
            .into())
        },
    },
    // 規則 このカードは、前の相手の番に、自分の{kind}がきぜつしていなければ使えない。（値 超ポケモン）
    // 句 相手の手札を見て、その中にあるカードを{n}枚、相手の山札にもどして切る。（値 2）
    Entry {
        key: "このカードは、前の相手の番に、\
              自分の超ポケモンがきぜつしていなければ使えない。\
              相手の手札を見て、その中にあるカードを2枚、相手の山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .when(Cond::KnockedOutLastTurnWhere {
                player: PlayerSpec::You,
                pokemon: PokemonFilter::OfType(EnergyType::Psychic),
                when: KnockOutCondition::Any,
            })
            .into())
        },
    },
    // 全体 このカードは、場に出ている「{card_name}」をトラッシュしなければ場に出せず、「{card_name}」を出した番でも場に出せる。おたがいの場の「{card_name}」全員は、それぞれ最大HPが「+{n}」される。（値 150）
    Entry {
        key: "このカードは、\
              場に出ている「{card_name}」をトラッシュしなければ場に出せず、\
              「{card_name}」を出した番でも場に出せる。\
              おたがいの場の「{card_name}」全員は、\
              それぞれ最大HPが「+150」される。",
        build: |p| {
            Ok(TrainerText::ReplacingStadium {
                replaces: p.card(0)?,
                passives: vec![Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any).named(p.card(2)?),
                    ),
                    ContinuousEffect::MaxHp(150),
                )],
            })
        },
    },
    // 規則 このカードは、後攻プレイヤーの最初の番しか使えず、使ったら、自分の番は終わる。
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、基本エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、後攻プレイヤーの最初の番しか使えず、使ったら、\
              自分の番は終わる。\
              自分の山札から基本エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .when(Cond::SecondPlayersFirstTurn)
            .into())
        },
    },
    // 規則 このカードは、後攻プレイヤーの最初の番しか使えない。
    // 句 相手の場のポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    Entry {
        key: "このカードは、後攻プレイヤーの最初の番しか使えない。\
              相手の場のポケモンについているエネルギーを1個選び、相手の手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .when(Cond::SecondPlayersFirstTurn)
            .into())
        },
    },
    // 規則 このカードは、後攻プレイヤーの最初の番しか使えない。
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "このカードは、後攻プレイヤーの最初の番しか使えない。\
              相手の場のポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::discard_energy(
                Target::Field(PlayerSpec::Opponent),
                Selection::Units(n(1)),
                Var(0),
            ))
            .when(Cond::SecondPlayersFirstTurn)
            .into())
        },
    },
    // 規則 このカードは、後攻プレイヤーの最初の番しか使えない。
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、後攻プレイヤーの最初の番しか使えない。\
              自分の山札からサポートを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::SecondPlayersFirstTurn)
            .into())
        },
    },
    // 規則 このカードは、最初の自分の番にしか使えない。
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、最初の自分の番にしか使えない。\
              自分の山札からたねポケモンを2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            ))
            .when(Cond::FirstTurnOf(PlayerSpec::You))
            .into())
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 2）
    // 句 この番、{field}が使うワザのダメージで、相手のバトルポケモンがきぜつしたなら、サイドを{n}枚多くとる。（値 1、自分の「テラスタル」のポケモン）
    Entry {
        key: "このカードは、相手のサイドの残り枚数が2枚のときにしか使えない。\
              この番、自分の「テラスタル」のポケモンが使うワザのダメージで、\
              相手のバトルポケモンがきぜつしたなら、サイドを1枚多くとる。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Terastal)),
                ),
                effect: ContinuousEffect::MorePrizes {
                    count: 1,
                    from: PrizeSource::Active,
                },
                duration: Duration::ThisTurn,
                per: None,
            })
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Eq,
                n(2),
            ))
            .into())
        },
    },
    // 全体 このカードは、相手のサイドの残り枚数が{n}枚以下のときにしか使えない。自分の場のポケモンを1匹選ぶ。次の相手の番、そのポケモンは相手の「ポケモンex」からワザのダメージや効果を受けない。（値 2）
    Entry {
        key: "このカードは、相手のサイドの残り枚数が2枚以下のときにしか使えない。\
              自分の場のポケモンを1匹選ぶ。\
              次の相手の番、\
              そのポケモンは相手の「ポケモンex」からワザのダメージや効果を受けない。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                continuous(
                    Target::Chosen(Var(0)),
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::Ex,
                    )),
                    Duration::OpponentsNextTurn,
                ),
                continuous(
                    Target::Chosen(Var(0)),
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::Ex,
                    )),
                    Duration::OpponentsNextTurn,
                ),
            ]))
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Le,
                n(2),
            ))
            .into())
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚（値 3）
    // 句 次の相手の番、{field}は、相手のポケモンからワザのダメージを受けない。（値 自分の「ウルトラビースト」全員）
    Entry {
        key: "このカードは、相手のサイドの残り枚数が3枚でなければ使えない。\
              次の相手の番、自分の「ウルトラビースト」全員は、\
              相手のポケモンからワザのダメージを受けない。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::UltraBeast)),
                ),
                effect: ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Eq,
                n(3),
            ))
            .into())
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 3）
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 自分は{n}枚、相手は{n}枚、山札を引く。（値 6、2）
    Entry {
        key: "このカードは、相手のサイドの残り枚数が3枚以下のときにしか使えない。\
              おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。\
              その後、自分は6枚、相手は2枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: n(6),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(2),
                    },
                ])),
            )
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Le,
                n(3),
            ))
            .into())
        },
    },
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 3）
    // 句 相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 3）
    Entry {
        key: "このカードは、相手のサイドの残り枚数が3枚以下のときにしか使えない。\
              相手は相手自身の手札をすべてウラにして切り、山札の下にもどす。\
              その後、相手は山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(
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
            )
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::Opponent),
                Cmp::Le,
                n(3),
            ))
            .into())
        },
    },
    // 全体 このカードは、相手のサイドの残り枚数が、{n}枚または{n}枚でなければ使えない。自分の山札にある基本エネルギーを{n}枚まで、自分の{kind}{n}匹につける。そして山札を切る。（値 4、3、2、1、「ウルトラビースト」）
    Entry {
        key: "このカードは、相手のサイドの残り枚数が、\
              4枚または3枚でなければ使えない。\
              自分の山札にある基本エネルギーを2枚まで、\
              自分の「ウルトラビースト」1匹につける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                                filter: PokemonFilter::WithTag(CardTag::UltraBeast),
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
            ]))
            .when(Cond::And(vec![
                Cond::Or(vec![
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(4)),
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(3)),
                ]),
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::UltraBeast),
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
            ]))
            .into())
        },
    },
    // 規則 〜なら、：{who}が{condition}（値 どく、相手のバトルポケモン）
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 7）
    Entry {
        key: "このカードは、相手のバトルポケモンがどくのときにしか使えない。\
              自分の手札をすべて山札にもどして切る。その後、山札を7枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(7),
                }),
            )
            .when(Cond::InCondition(
                Target::Active(PlayerSpec::Opponent),
                Some(SpecialCondition::Poisoned),
            ))
            .into())
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 1進化ポケモン）
    // 句 自分の山札を{n}枚引く。（値 4）
    Entry {
        key: "このカードは、相手のバトル場に1進化ポケモンがいなければ使えない。\
              自分の山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(4),
            })
            .when(Cond::has_pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::OfStage(Stage::Stage1),
            ))
            .into())
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 2進化ポケモン）
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、相手のバトル場に2進化ポケモンがいなければ使えない。\
              自分の山札にある好きなカードを2枚まで、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::has_pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::OfStage(Stage::Stage2),
            ))
            .into())
        },
    },
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 たねポケモン）
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の山札の上にもどす。（値 1）
    Entry {
        key: "このカードは、相手のバトル場にたねポケモンがいなければ使えない。\
              相手のバトルポケモンについているエネルギーを1個、\
              相手の山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::OfStage(Stage::Basic),
            ))
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い
    // 句 おたがいのプレイヤーは、それぞれ手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 自分は{n}枚、相手は{n}枚、山札を引く。（値 6、3）
    Entry {
        key: "このカードは、自分のサイドの残り枚数が、\
              相手のサイドの残り枚数より多いときにしか使えない。\
              おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。\
              その後、自分は6枚、相手は3枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        count: n(6),
                    },
                    Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(3),
                    },
                ])),
            )
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            ))
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "このカードは、自分のサイドの残り枚数が、\
              相手のサイドの残り枚数より多いときにしか使えない。\
              相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::gust_opponent(Var(0)))
                .when(Cond::Compare(
                    Expr::PrizesRemaining(PlayerSpec::You),
                    Cmp::Gt,
                    Expr::PrizesRemaining(PlayerSpec::Opponent),
                ))
                .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い
    // 句 {pile}から{cards}を{n}枚まで選び、{to}{n}匹につける。（値 2、1、自分のトラッシュ、基本エネルギー、自分の2進化ポケモン）
    Entry {
        key: "このカードは、自分のサイドの残り枚数が、\
              相手のサイドの残り枚数より多いときにしか使えない。\
              自分のトラッシュから基本エネルギーを2枚まで選び、\
              自分の2進化ポケモン1匹につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfStage(Stage::Stage2),
                ),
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
                                filter: PokemonFilter::OfStage(Stage::Stage2),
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
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            ))
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い
    // 句 {who}のHPを「{n}」回復する。（値 60、自分のポケモン1匹）
    Entry {
        key: "このカードは、自分のサイドの残り枚数が、\
              相手のサイドの残り枚数より多いときにしか使えない。\
              自分のポケモン1匹のHPを「60」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            ))
            .into())
        },
    },
    // 全体 このカードは、自分のサイドの残り枚数が、相手より多いときにしか使えない。この番、自分が使えるサポートの枚数は{n}枚になる。（このカードをふくむ。）（値 3）
    Entry {
        key: "このカードは、自分のサイドの残り枚数が、相手より多いときにしか使えない。\
              この番、自分が使えるサポートの枚数は3枚になる。（このカードをふくむ。）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Players(Whose::Own),
                effect: ContinuousEffect::SupporterLimit(3),
                duration: Duration::ThisTurn,
                per: None,
            })
            .when(Cond::Compare(
                Expr::PrizesRemaining(PlayerSpec::You),
                Cmp::Gt,
                Expr::PrizesRemaining(PlayerSpec::Opponent),
            ))
            .into())
        },
    },
    // 全体 このカードは、自分のバトル場に{type}または{type}ポケモンがいなければ使えない。相手は相手自身のベンチポケモンが{n}匹になるまで、ポケモンとついているすべてのカードを、山札にもどして切る。（値 水、鋼、2）
    Entry {
        key: "このカードは、自分のバトル場に水または鋼ポケモンがいなければ使えない。\
              相手は相手自身のベンチポケモンが2匹になるまで、\
              ポケモンとついているすべてのカードを、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::Opponent,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(sub(
                        Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                        n(2),
                    )),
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
            .when(Cond::And(vec![
                Cond::Matches(
                    Target::Active(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Water),
                        or_type: Some(EnergyType::Metal),
                        ..PokemonTraits::default()
                    }),
                ),
                Cond::Compare(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                    Cmp::Gt,
                    n(2),
                ),
            ]))
            .into())
        },
    },
    // 規則 〜なら、：自分のロストゾーンにカードが{n}枚以上ある（値 10）
    // 句 次の相手の番、{field}が、相手の{kind}から受けるワザのダメージは「-{n}」される。（値 120、自分のポケモン全員、「ポケモンV」）
    // 規則 注記 （新しく場に出したポケモンもふくむ。）
    Entry {
        key: "このカードは、\
              自分のロストゾーンにカードが10枚以上あるときにしか使えない。\
              次の相手の番、自分のポケモン全員が、\
              相手の「ポケモンV」から受けるワザのダメージは「-120」される。\
              （新しく場に出したポケモンもふくむ。）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::DamageTakenFromOpponents {
                    amount: -120,
                    from: AttackerKind::WithTag(CardTag::V),
                },
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::LostZone,
                },
                Cmp::Ge,
                n(10),
            ))
            .into())
        },
    },
    // 規則 〜なら、：自分のロストゾーンにカードが{n}枚以上ある（値 7）
    // 句 自分の山札から{cards}を{n}枚まで選び、自分のポケモンに好きなようにつける。（値 2、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、\
              自分のロストゾーンにカードが7枚以上あるときにしか使えない。\
              自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、\
              自分のポケモンに好きなようにつける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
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
            ))
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::LostZone,
                },
                Cmp::Ge,
                n(7),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」「{card_name}」がいなければ使えない。
    // 句 この番、{field}が使うワザのダメージで、相手のバトルポケモンがきぜつしたなら、サイドを{n}枚多くとる。（値 3、自分の「Nのポケモン」）
    Entry {
        key: "このカードは、\
              自分の場に「{card_name}」「{card_name}」「{car\
              d_name}」「{card_name}」「{card_name}」「{\
              card_name}」がいなければ使えない。\
              この番、自分の「Nのポケモン」が使うワザのダメージで、\
              相手のバトルポケモンがきぜつしたなら、サイドを3枚多くとる。",
        build: |p| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("N")?)),
                ),
                effect: ContinuousEffect::MorePrizes {
                    count: 3,
                    from: PrizeSource::Active,
                },
                duration: Duration::ThisTurn,
                per: None,
            })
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
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::SameName(p.card(5)?),
                ),
            ]))
            .into())
        },
    },
    // 規則 〜なら、：自分の場に{kind}がいる（値 「テラスタル」のポケモン）
    // 句 自分のベンチの{type}ポケモンを{n}匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。（値 無色、2）
    Entry {
        key: "このカードは、\
              自分の場に「テラスタル」のポケモンがいるときにしか使えない。\
              自分のベンチの無色ポケモンを2匹まで選び、\
              トラッシュから基本エネルギーを1枚ずつつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Colorless),
                ),
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Bench(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Colorless),
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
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
            ))
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::WithTag(CardTag::Terastal),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の場に特性を持つポケモンがいるなら、使えない。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の場に特性を持つポケモンがいるなら、使えない。\
              自分の山札にあるトレーナーズを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::Not(Box::new(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::AllOf(PokemonTraits {
                    with_ability: true,
                    ..PokemonTraits::default()
                }),
            ))))
            .into())
        },
    },
    // 全体 このカードは、自分の手札から「基本{type}エネルギー」を{n}枚トラッシュしなければ使えない。相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から1枚選び、トラッシュする。（値 炎、1）
    Entry {
        key: "このカードは、\
              自分の手札から「基本炎エネルギー」を1枚トラッシュしなければ使えない。\
              相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場\
              に出ている「スタジアム」の中から1枚選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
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
                                        from: CardSource::Attached(Target::Field(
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
                                        store: Var(1),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(1),
                                        to: Destination::Discard,
                                    },
                                ]),
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Stadium,
                                        filter: CardFilter::Any,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(2),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(2),
                                        to: Destination::Discard,
                                    },
                                ]),
                            ],
                        }),
                        otherwise: Some(Box::new(Effect::ChooseOne {
                            chooser: PlayerSpec::You,
                            options: vec![
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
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
                                        from: CardSource::Attached(Target::Field(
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
                                        store: Var(1),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(1),
                                        to: Destination::Discard,
                                    },
                                ]),
                            ],
                        })),
                    }),
                    otherwise: Some(Box::new(Effect::If {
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
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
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
                                        from: CardSource::Stadium,
                                        filter: CardFilter::Any,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(2),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(2),
                                        to: Destination::Discard,
                                    },
                                ]),
                            ],
                        }),
                        otherwise: Some(Box::new(Effect::seq([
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
                        ]))),
                    })),
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                                        from: CardSource::Attached(Target::Field(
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
                                        store: Var(1),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(1),
                                        to: Destination::Discard,
                                    },
                                ]),
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Stadium,
                                        filter: CardFilter::Any,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(2),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(2),
                                        to: Destination::Discard,
                                    },
                                ]),
                            ],
                        }),
                        otherwise: Some(Box::new(Effect::seq([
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
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::Discard,
                            },
                        ]))),
                    }),
                    otherwise: Some(Box::new(Effect::If {
                        cond: Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        then: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::Discard,
                            },
                        ])),
                        otherwise: Some(Box::new(Effect::ChooseOne {
                            chooser: PlayerSpec::You,
                            options: vec![],
                        })),
                    })),
                })),
            })
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::BasicEnergyOf(EnergyType::Fire),
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札から{cards}を{n}枚トラッシュしなければ使えない。（値 1、グッズ）
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札からグッズを1枚トラッシュしなければ使えない。\
              コインを1回投げオモテなら、自分の山札から好きなカードを1枚選び、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Trainer(TrainerKind::Item),
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札から{cards}を{n}枚トラッシュしなければ使えない。（値 1、炎エネルギー）
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚まで選び、手札に加える。（値 7、2）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "このカードは、\
              自分の手札から炎エネルギーを1枚トラッシュしなければ使えない。\
              自分の山札を上から7枚見て、その中からカードを2枚まで選び、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(7),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(n(2)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::EnergyOf(EnergyType::Fire),
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札から{cards}を{n}枚トラッシュしなければ使えない。（値 2、鋼エネルギー）
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、\
              自分の手札から鋼エネルギーを2枚トラッシュしなければ使えない。\
              自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::EnergyOf(EnergyType::Metal),
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 {count}ぶん、自分の山札を引く。（値 おたがいのベンチポケモンの数）
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              おたがいのベンチポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: add(
                    Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                    Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                ),
            })
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 80、自分のポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              この番、自分のポケモン（「ルールを持つポケモン」をのぞく）が使うワザの、\
              相手のバトルポケモンへのダメージは「+80」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::RuleBox)),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(80),
                duration: Duration::ThisTurn,
                per: None,
            })
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、「れんげき」のポケモン）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 5）
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              自分のトラッシュから「れんげき」のポケモンを1枚選び、ベンチに出す。\
              その後、自分の山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::PokemonWithTag(CardTag::RapidStrike),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、水ポケモン）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 5）
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              自分のトラッシュから水ポケモンを1枚選び、ベンチに出す。\
              その後、自分の山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::PokemonOfType(EnergyType::Water),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、闘ポケモン）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 5）
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              自分のトラッシュから闘ポケモンを1枚選び、ベンチに出す。\
              その後、自分の山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::PokemonOfType(EnergyType::Fighting),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 自分の場の{kind}の数×{n}枚ぶん、山札を引く。（値 2、炎ポケモン）
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              自分の場の炎ポケモンの数×2枚ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: mul(
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Fire),
                    },
                    n(2),
                ),
            })
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、「いちげき」のポケモン）
    // 規則 そして山札を切る。
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 5）
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              自分の山札から「いちげき」のポケモンを1枚選び、ベンチに出す。\
              そして山札を切る。その後、自分の山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::search_deck(
                    CardFilter::PokemonWithTag(CardTag::SingleStrike),
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカード1枚だけのときにしか使えない。
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。\
              自分の山札から好きなカードを2枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Eq,
                n(0),
            ))
            .into())
        },
    },
    // 規則 このカードは、自分の手札がこのカードをふくめて{n}枚以上なら使えない。（値 6）
    // 句 {count}ぶん、自分の山札を引く。（値 相手の場のポケモンの数）
    Entry {
        key: "このカードは、自分の手札がこのカードをふくめて6枚以上なら使えない。\
              相手の場のポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
            })
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Lt,
                n(5),
            ))
            .into())
        },
    },
    // 全体 このカードは、自分の手札にある「{card_name}」「{card_name}」「{card_name}」を1枚ずつトラッシュしなければ使えない。自分の山札を上から{n}枚見て、その中にあるエネルギーを好きなだけ、自分のポケモンに好きなようにつける。残りのカードは、山札にもどして切る。（値 12）
    Entry {
        key: "このカードは、\
              自分の手札にある「{card_name}」「{card_name}」「{\
              card_name}」を1枚ずつトラッシュしなければ使えない。\
              自分の山札を上から12枚見て、その中にあるエネルギーを好きなだけ、\
              自分のポケモンに好きなようにつける。残りのカードは、山札にもどして切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::SameName(p.card(0)?),
                    Selection::Between(n(1), n(1)),
                    Destination::Discard,
                    Var(0),
                ),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::SameName(p.card(1)?),
                    Selection::Between(n(1), n(1)),
                    Destination::Discard,
                    Var(1),
                ),
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::SameName(p.card(2)?),
                    Selection::Between(n(1), n(1)),
                    Destination::Discard,
                    Var(2),
                ),
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(12),
                    store: Var(3),
                },
                Effect::seq([
                    Effect::when(
                        Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(3)),
                                filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                                selection: Selection::AnyNumber,
                                store: Var(4),
                            },
                            Effect::attach_freely(
                                Var(4),
                                PokemonGroup::Field(PlayerSpec::You),
                                Var(5),
                                Var(6),
                            ),
                        ]),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ]))
            .when(Cond::And(vec![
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
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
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
                        filter: CardFilter::SameName(p.card(1)?),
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
                        filter: CardFilter::SameName(p.card(2)?),
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 規則 このカードは、自分の手札から{cards}を{n}枚トラッシュしなければ使えない。（値 2、水エネルギー）
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、\
              自分の手札にある水エネルギーを2枚トラッシュしなければ使えない。\
              自分の山札にある好きなカードを2枚まで、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::EnergyOf(EnergyType::Water),
                count: 2,
            })
            .into())
        },
    },
    // 全体 このカードは、自分の手札にある{type}エネルギーを{n}枚トラッシュしなければ使えない。自分のトラッシュにあるトレーナーズを1枚、相手に見せてから、山札にもどして切る。（値 鋼、2）
    Entry {
        key: "このカードは、\
              自分の手札にある鋼エネルギーを2枚トラッシュしなければ使えない。\
              自分のトラッシュにあるトレーナーズを1枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::EnergyOf(EnergyType::Metal),
                    Selection::Between(n(2), n(2)),
                    Destination::Discard,
                    Var(0),
                ),
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyTrainer,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Reveal { cards: Var(1) },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ]))
            .when(Cond::And(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::EnergyOf(EnergyType::Metal),
                    },
                    Cmp::Ge,
                    n(2),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AnyTrainer,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 このカードは、自分の手札を{n}枚、ロストゾーンに置かなければ使えない。おたがいの場のポケモンについている「ポケモンのどうぐ」と場に出ている「スタジアム」の中から1枚選び、ロストゾーンに置く。（値 1）
    Entry {
        key: "このカードは、自分の手札を1枚、ロストゾーンに置かなければ使えない。\
              おたがいの場のポケモンについている「ポケモンのどうぐ」と場に出ている「ス\
              タジアム」の中から1枚選び、ロストゾーンに置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::BothFields),
                        filter: CardFilter::Any,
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
                                    from: CardSource::Tools(Target::BothFields),
                                    filter: CardFilter::Any,
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(0),
                                },
                                Effect::MoveCards {
                                    cards: Var(0),
                                    to: Destination::LostZone,
                                },
                            ]),
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Stadium,
                                    filter: CardFilter::Any,
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(1),
                                },
                                Effect::MoveCards {
                                    cards: Var(1),
                                    to: Destination::LostZone,
                                },
                            ]),
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Tools(Target::BothFields),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::LostZone,
                        },
                    ]))),
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Stadium,
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::LostZone,
                        },
                    ])),
                    otherwise: Some(Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![],
                    })),
                })),
            })
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::BothFields),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .cost(UseCost::LoseFromHand { count: 1 })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 {count}ぶん、自分の山札を引く。（値 相手のベンチポケモンの数）
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              相手のベンチポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
            })
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「未来」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              自分の山札から「未来」のポケモンを2枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::Future),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              自分の山札からたねポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、雷ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              自分の山札から雷ポケモンを4枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Lightning),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、超またはドラゴンポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              自分の山札にある超またはドラゴンポケモンを1枚、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Psychic),
                    CardFilter::PokemonOfType(EnergyType::Dragon),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 1）
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "このカードは、自分の手札を1枚トラッシュしなければ使えない。\
              自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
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
                filter: CardFilter::Any,
                count: 1,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。（値 1、「ポケモンGX・EX」）
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              相手のベンチの「ポケモンGX・EX」を1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::GxOrOldEx),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::Opponent,
                    with: Var(0),
                    receiver: SwitchReceiver::Benched,
                },
            ]))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              相手の場のポケモンについているエネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::discard_energy(
                Target::Field(PlayerSpec::Opponent),
                Selection::Units(n(1)),
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 {count}ぶん、自分の山札を引く。（値 相手の場のポケモンの数）
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              相手の場のポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonCount(Target::Field(PlayerSpec::Opponent)),
            })
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、トレーナーズ）
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              相手の手札を見て、その中からトレーナーズを1枚選び、\
              相手の山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::AnyTrainer,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ]))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 全体 このカードは、自分の手札を2枚トラッシュしなければ使えない。自分のトラッシュからトレーナーズを1枚選び、相手に見せてから、手札に加える。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分のトラッシュからトレーナーズを1枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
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
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::AnyTrainer,
                        CardFilter::NotChosen(Var(0)),
                    ]),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ]))
            .when(Cond::And(vec![
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(2),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AnyTrainer,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 このカードは、自分の手札を2枚トラッシュしなければ使えない。自分のトラッシュから基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）（値 4）
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分のトラッシュから基本エネルギーを4枚まで選び、相手に見せて、\
              手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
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
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::BasicEnergy,
                        CardFilter::NotChosen(Var(0)),
                    ]),
                    selection: Selection::UpTo(n(4)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ]))
            .when(Cond::And(vec![
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(2),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札からポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札にあるポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札にある好きなカードを1枚、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、炎エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札にある炎エネルギーを4枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、雷タイプの「ポケモンGX・EX」）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札にある雷タイプの「ポケモンGX・EX」を2枚まで、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Lightning),
                    CardFilter::PokemonWithTag(CardTag::GxOrOldEx),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 自分の山札を{n}枚引く。（値 4）
    Entry {
        key: "このカードは、自分の手札を2枚トラッシュしなければ使えない。\
              自分の山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(4),
            })
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 3）
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードは、自分の手札を3枚トラッシュしなければ使えない。\
              自分の山札から「グッズ」「ポケモンのどうぐ」「サポート」「スタジアム」を\
              1枚ずつ選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Trainer(TrainerKind::Item), Var(0)),
                    (CardFilter::Trainer(TrainerKind::Tool), Var(1)),
                    (CardFilter::Trainer(TrainerKind::Supporter), Var(2)),
                    (CardFilter::Trainer(TrainerKind::Stadium), Var(3)),
                ]))
                .cost(UseCost::DiscardFromHand {
                    filter: CardFilter::Any,
                    count: 3,
                })
                .into(),
            )
        },
    },
    // 全体 このカードは、自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に使う。自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "このカードは、自分の番のはじめに、山札からこのカードを引いたとき、\
              手札に加える前に使う。自分の山札を3枚引く。",
        build: |_| {
            Ok(TrainerText::WhenDrawn(Box::new(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
            ))))
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、1進化ポケモン）
    Entry {
        key: "このカードをつけている1進化ポケモンが、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Stage1),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 40、1進化ポケモン）
    Entry {
        key: "このカードをつけている1進化ポケモンの最大HPは「40」大きくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(40)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Stage1),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}のにげるためのエネルギーは、すべてなくなる。（値 2進化ポケモン）
    Entry {
        key: "このカードをつけている2進化ポケモンのにげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Stage2),
                    ),
                ),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている、名前に「エーフィV」または「ブラッキーV」とつくポケモンは、相手が手札からサポートを出して使ったとき、その効果を受けない。
    Entry {
        key: "このカードをつけている、\
              名前に「エーフィV」または「ブラッキーV」とつくポケモンは、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .name_contains(name_part("エーフィV")?),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .name_contains(name_part("ブラッキーV")?),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、、名前に「ガラル」とつくポケモン）
    Entry {
        key: "このカードをつけている、名前に「ガラル」とつくポケモンが、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).name_contains(name_part("ガラル")?),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている、名前に「シャワーズV」または「サンダースV」または「ブースターV」とつくポケモンがワザを使うためのエネルギーは、無色エネルギー1個ぶん少なくなる。
    Entry {
        key: "このカードをつけている、\
              名前に「シャワーズV」または「サンダースV」または「ブースターV」とつく\
              ポケモンがワザを使うためのエネルギーは、\
              無色エネルギー1個ぶん少なくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("シャワーズV")?),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("サンダースV")?),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("ブースターV")?),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。（値 1、、名前に「ニンフィアV」とつくポケモン）
    Entry {
        key: "このカードをつけている、名前に「ニンフィアV」とつくポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚少なくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .name_contains(name_part("ニンフィアV")?),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている、名前に「リーフィアV」または「グレイシアV」とつくポケモンのにげるためのエネルギーと弱点は、すべてなくなる。
    Entry {
        key: "このカードをつけている、\
              名前に「リーフィアV」または「グレイシアV」とつくポケモンのにげるための\
              エネルギーと弱点は、すべてなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("リーフィアV")?),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("リーフィアV")?),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("グレイシアV")?),
                    ),
                ),
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .name_contains(name_part("グレイシアV")?),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている「{card_name}」「{card_name}」「{card_name}」「{card_name}」が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30）
    Entry {
        key: "このカードをつけている「{card_name}」「{card_name}\
              」「{card_name}」「{card_name}」が、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |p| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).named(p.card(1)?),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).named(p.card(2)?),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).named(p.card(3)?),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「{card_name}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このカードをつけている「{card_name}」が使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |p| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「{card_name}」が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+{n}」される。（値 50）
    Entry {
        key: "このカードをつけている「{card_name}」が使うワザの、\
              相手のバトル場の「ポケモンex」へのダメージは「+50」される。",
        build: |p| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActiveWithTag {
                        amount: 50,
                        tag: CardTag::Ex,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「{card_name}」の最大HPは「＋{n}」される。（値 70）
    Entry {
        key: "このカードをつけている「{card_name}」の最大HPは「70」大き\
              くなる。",
        build: |p| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(70)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                ),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「{card_name}」は、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］
    Entry {
        key: "このカードをつけている「{card_name}」は、\
              このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |p| {
            Ok(TrainerText::Machine {
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    )),
                ],
                discarded_at_end_of_turn: false,
            })
        },
    },
    // 句 このカードをつけている「{card_name}」は、エネルギーがついていなくても、ワザを使える。
    Entry {
        key: "このカードをつけている「{card_name}」は、\
              エネルギーがついていなくても、ワザを使える。",
        build: |p| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoAttackCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).named(p.card(0)?),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、このカードに書かれているワザを使える。（値 「いちげき」のポケモン）
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このカードをつけている「いちげき」のポケモンは、\
              このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::SingleStrike)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、このカードに書かれているワザを使える。（値 「れんげき」のポケモン）
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このカードをつけている「れんげき」のポケモンは、\
              このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::RapidStrike)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、このカードに書かれているワザを使える。（値 「アクア団」のポケモン）
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このカードをつけている「アクア団」のポケモンは、\
              このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("アクア団")?)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは、自分がすでにとったサイド1枚につき「+{n}」される。（値 10、「ウルトラビースト」）
    Entry {
        key: "このカードをつけている「ウルトラビースト」が使うワザの、\
              相手のバトルポケモンへのダメージは、\
              自分がすでにとったサイド1枚につき「+10」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(10),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::UltraBeast)),
                ))
                .per(PassiveCount::PrizesTaken(Whose::Own)),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 70、「シロナのポケモン」）
    Entry {
        key: "このカードをつけている「シロナのポケモン」の最大HPは「＋70」される。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(70)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(owned_by("シロナ")?)),
                    ),
                ),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「テラスタル」のポケモンがワザを使うとき、そのワザを使うためのエネルギーは、{n}個ぶん少なくなる。（少なくなるのは、どのタイプのエネルギーでもよい。）（値 1）
    Entry {
        key: "このカードをつけている「テラスタル」のポケモンがワザを使うとき、\
              そのワザを使うためのエネルギーは、1個ぶん少なくなる。\
              （少なくなるのは、どのタイプのエネルギーでもよい。）",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCostLess(1)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::Terastal)),
                    ),
                ),
            ]
            .into())
        },
    },
    // 規則 注記 このカードをつけている「プラズマ団」のポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードをつけている「プラズマ団」のポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::TeamPlasma)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            }
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、ワザを使うためのエネルギーが無色エネルギー{n}個ぶん少なくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 1、30、「ホップのポケモン」）
    Entry {
        key: "このカードをつけている「ホップのポケモン」は、\
              ワザを使うためのエネルギーが無色エネルギー1個ぶん少なくなり、\
              そのポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(owned_by("ホップ")?)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("ホップ")?)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、最大HPが「{n}」大きくなり、ベンチにいるかぎり、相手のワザのダメージを受けない。（値 20、「ポケモンGX」）
    Entry {
        key: "このカードをつけている「ポケモンGX」は、最大HPが「20」大きくなり、\
              ベンチにいるかぎり、相手のワザのダメージを受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(20)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::Gx)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamage(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Bench)
                        .tagged(TagFilter::With(CardTag::Gx)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「{n}」小さくなり、そのポケモンが相手のワザのダメージできぜつしたとき、とられるサイドは{n}枚少なくなる。（値 100、1、「ポケモンGX・EX」）
    Entry {
        key: "このカードをつけている「ポケモンGX・EX」の最大HPは「100」小さく\
              なり、そのポケモンが相手のワザのダメージできぜつしたとき、\
              とられるサイドは1枚少なくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(-100)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::GxOrOldEx)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::GxOrOldEx)),
                )),
            ]
            .into())
        },
    },
    // 規則 注記 このカードをつけている「ポケモンVMAX」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードをつけている「ポケモンVMAX」が、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::VMax)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけている「ポケモンVMAX」の最大HPは「{n}」小さくなり、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。（このカードを手札からつけるとき、そのポケモンがきぜつするなら、つけられない。）（値 100、1）
    Entry {
        key: "このカードをつけている「ポケモンVMAX」の最大HPは「100」小さくな\
              り、そのポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚少なくなる。\
              （このカードを手札からつけるとき、そのポケモンがきぜつするなら、\
              つけられない。）",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(-100)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::VMax)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::VMax)),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「ポケモンVSTAR・VMAX」は、相手が手札からサポートを出して使ったとき、その効果を受けない。
    Entry {
        key: "このカードをつけている「ポケモンVSTAR・VMAX」は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::VStar)),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::VMax)),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている「ポケモンV」のHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつしたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 8）
    Entry {
        key: "このカードをつけている「ポケモンV」のHPがまんたんの状態で、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを8個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageFromOpponentsAtFullHp,
                },
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::V)),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(8),
                    },
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけている「ポケモンV」は、このVSTARパワーを使える。
    Entry {
        key: "このカードをつけている「ポケモンV」は、このVSTARパワーを使える。",
        build: |_| {
            Ok(TrainerText::Machine {
                passives: vec![
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                    )
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::V)),
                    )),
                ],
                discarded_at_end_of_turn: false,
            })
        },
    },
    // 句 このカードをつけている{holder}は、このカードに書かれているワザを使える。（値 「マグマ団」のポケモン）
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このカードをつけている「マグマ団」のポケモンは、\
              このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("マグマ団")?)),
                )),
            ]
            .into())
        },
    },
    // 規則 注記 このカードをつけている「メガシンカex」が、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードをつけている「メガシンカex」が、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::WithTag(CardTag::MegaEx)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            }
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。（値 1、「リーリエのポケモン」）
    Entry {
        key: "このカードをつけている「リーリエのポケモン」が、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚少なくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("リーリエ")?)),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている{kind}が、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンを{condition}にする。（値 ねむり、「ロケット団のポケモン」）
    Entry {
        key: "このカードをつけている「ロケット団のポケモン」が、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをねむりにする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Matches(
                        Target::This,
                        PokemonFilter::WithTag(owned_by("ロケット団")?),
                    ),
                    Effect::apply_condition(Target::AttackUser, SpecialCondition::Asleep),
                ),
            }
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、最大HPが「＋{n}」され、そのポケモンは、特殊状態にならず、受けている特殊状態は、すべて回復する。（値 60、「古代」のポケモン）
    Entry {
        key: "このカードをつけている「古代」のポケモンは、最大HPが「＋60」され、\
              そのポケモンは、特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(60)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::Ancient)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Ancient)),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Ancient)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、にげるためのエネルギーがすべてなくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、「未来」のポケモン）
    Entry {
        key: "このカードをつけている「未来」のポケモンは、\
              にげるためのエネルギーがすべてなくなり、そのポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::With(CardTag::Future)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(20),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::Future)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が受けるワザのダメージは「-{n}」される。（値 20、たねポケモン）
    Entry {
        key: "このカードをつけているたねポケモンが受けるワザのダメージは「-20」され\
              る。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -20,
                        when: DamageCondition::Always,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の弱点は、すべてなくなる。（値 たねポケモン）
    Entry {
        key: "このカードをつけているたねポケモンの弱点は、すべてなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」され、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 40、10、たねポケモン）
    Entry {
        key: "このカードをつけているたねポケモンの最大HPは「40」大きくなり、\
              そのポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(40)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(10),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 50、たねポケモン）
    Entry {
        key: "このカードをつけているたねポケモンの最大HPは「＋50」される。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(50)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_stage(Stage::Basic),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 50、たねポケモン（「ポケモンGX」をのぞく））
    Entry {
        key: "このカードをつけているたねポケモン（「ポケモンGX」をのぞく）の最大HP\
              は「50」大きくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(50)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .of_stage(Stage::Basic)
                            .tagged(TagFilter::Without(CardTag::Gx)),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 40、どくのポケモン）
    Entry {
        key: "このカードをつけているどくのポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+40」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(40),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているにげるためのエネルギーが{n}個のポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを{n}枚まで選び、自分のベンチポケモンに好きなようにつけ替える。（値 4、3）
    Entry {
        key: "このカードをつけているにげるためのエネルギーが4個のポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンについている基本エネルギーを3枚まで選び、\
              自分のベンチポケモンに好きなようにつけ替える。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamageInActive(
                        DamageCondition::OpponentsPokemon,
                    ),
                },
                effect: Effect::when(
                    Cond::And(vec![
                        Cond::Compare(Expr::RetreatCost(Target::This), Cmp::Eq, n(4)),
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::This),
                                filter: CardFilter::BasicEnergy,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
                    ]),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::This),
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Between(n(1), n(3)),
                            store: Var(0),
                        },
                        Effect::Repeat {
                            times: Expr::Count(Var(0)),
                            body: Box::new(Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Attached(Target::This),
                                    filter: CardFilter::Not(Box::new(CardFilter::NotChosen(Var(
                                        0,
                                    )))),
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(1),
                                },
                                Effect::ChoosePokemon {
                                    chooser: PlayerSpec::You,
                                    from: PokemonGroup::Bench(PlayerSpec::You),
                                    filter: PokemonFilter::Any,
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(2),
                                },
                                Effect::AttachEnergy {
                                    cards: Var(1),
                                    to: Target::Chosen(Var(2)),
                                },
                            ])),
                        },
                    ]),
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけている{type}ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 ドラゴン、3）
    Entry {
        key: "このカードをつけているドラゴンポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを3個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::OfType(EnergyType::Dragon)),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(3),
                    },
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけている{type}ポケモンが、相手の草炎水雷ポケモンから受けるワザのダメージは「-{n}」される。（値 ドラゴン、50）
    Entry {
        key: "このカードをつけているドラゴンポケモンが、\
              相手の草炎水雷ポケモンから受けるワザのダメージは「-50」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTakenFromOpponents {
                        amount: -50,
                        from: AttackerKind::OfAnyType([
                            Some(EnergyType::Grass),
                            Some(EnergyType::Fire),
                            Some(EnergyType::Water),
                            Some(EnergyType::Lightning),
                        ]),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Dragon),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンについているエネルギーを1個選び、相手のベンチポケモンにつけ替える。
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンについているエネルギーを1個選び、\
              相手のベンチポケモンにつけ替える。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::AttackUser,
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::And(vec![
                            Cond::Compare(
                                Expr::CardsMatching {
                                    from: CardSource::Attached(Target::AttackUser),
                                    filter: CardFilter::Any,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                            Cond::has_pokemon(
                                PokemonGroup::Bench(PlayerSpec::Opponent),
                                PokemonFilter::Other(Var(0)),
                            ),
                        ]),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::AttackUser),
                                filter: CardFilter::Any,
                                selection: Selection::Units(n(1)),
                                store: Var(1),
                            },
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::Opponent),
                                filter: PokemonFilter::Other(Var(0)),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::AttachEnergy {
                                cards: Var(1),
                                to: Target::Chosen(Var(2)),
                            },
                        ]),
                    ),
                ]),
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンについているエネルギーを1個選び、\
              相手の手札にもどす。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::AttackUser),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            }
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。その後、このカードをトラッシュする。（値 12）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを12個のせる。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(12),
                }
                .and_then(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::ThisCard,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])),
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 2）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを2個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(2),
                },
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 6）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを6個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(6),
                },
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンを{condition}にする。（値 こんらん）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをこんらんにする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::apply_condition(Target::AttackUser, SpecialCondition::Confused),
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 ワザを使ったポケモンを{condition}にする。（値 どく）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをどくにする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::apply_condition(Target::AttackUser, SpecialCondition::Poisoned),
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              相手は相手自身の手札を1枚選び、トラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::seq([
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
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の山札を2枚引く。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
            }
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについている基本エネルギーを{n}枚まで、自分のベンチポケモン1匹につけ替える。（値 3）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のワザのダメージを受けてきぜつしたとき、\
              そのポケモンについている基本エネルギーを3枚まで、\
              自分のベンチポケモン1匹につけ替える。",
        build: |_| {
            Ok(Trigger {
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
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(n(3)),
                            store: Var(0),
                        },
                        Effect::when(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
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
                        ),
                    ]),
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、バトル場で相手のワザのダメージを受けるたび、自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "このカードをつけているポケモンが、\
              バトル場で相手のワザのダメージを受けるたび、自分の山札を2枚引く。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::And(vec![]),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            }
            .into())
        },
    },
    // 句 このカードをつけているポケモンが、特殊エネルギーがついている相手のポケモンから受けるワザのダメージは「-{n}」される。（値 40）
    Entry {
        key: "このカードをつけているポケモンが、\
              特殊エネルギーがついている相手のポケモンから受けるワザのダメージは「-4\
              0」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -40,
                    from: AttackerKind::WithSpecialEnergy,
                },
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 30、ポケモン、「ポケモンGX・EX」）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の「ポケモンGX・EX」から受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -30,
                    from: AttackerKind::WithTag(CardTag::GxOrOldEx),
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、そのダメージは「-{n}」され、このカードをトラッシュする。（値 ドラゴン、60）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のドラゴンポケモンからワザのダメージを受けるとき、\
              そのダメージは「-60」され、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenThenDiscard {
                    amount: -60,
                    from: AttackerKind::OfType(EnergyType::Dragon),
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンがきぜつしたことで相手がとるサイドは、手札には加えず、トラッシュする。
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンがきぜつしたことで相手がとるサイドは、手札には加えず、\
              トラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::PrizesTakenDiscarded(KnockOutCondition::AttackDamage(
                    DamageCondition::OpponentsPokemon,
                )),
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンについていたすべての基本エネルギーを、\
              トラッシュせずに手札にもどす。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::EventPokemon),
                        filter: CardFilter::BasicEnergy,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    },
                ]),
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 ワザを使ったポケモンにダメカンを{n}個のせる。（値 4）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              ワザを使ったポケモンにダメカンを4個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::PlaceDamageCounters {
                    target: Target::AttackUser,
                    count: n(4),
                },
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 相手の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::DiscardDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(2),
                    store: Var(0),
                },
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              相手の手札からオモテを見ないで1枚選び、トラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::seq([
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
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の山札から好きなカードを3枚まで選び、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ),
            }
            .into())
        },
    },
    // 規則 このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(Trigger {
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
            }
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTaken {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、そのダメージは「-{n}」され、このカードをトラッシュする。（値 悪、60）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の悪ポケモンからワザのダメージを受けるとき、\
              そのダメージは「-60」され、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenThenDiscard {
                    amount: -60,
                    from: AttackerKind::OfType(EnergyType::Darkness),
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、そのダメージは「-{n}」され、このカードをトラッシュする。（値 水、60）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の水ポケモンからワザのダメージを受けるとき、\
              そのダメージは「-60」され、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenThenDiscard {
                    amount: -60,
                    from: AttackerKind::OfType(EnergyType::Water),
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、そのダメージは「-{n}」され、このカードをトラッシュする。（値 炎、60）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の炎ポケモンからワザのダメージを受けるとき、\
              そのダメージは「-60」され、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenThenDiscard {
                    amount: -60,
                    from: AttackerKind::OfType(EnergyType::Fire),
                },
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 30、ポケモン、特性を持つポケモン）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の特性を持つポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenFromOpponents {
                    amount: -30,
                    from: AttackerKind::WithAbility,
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、そのダメージは「-{n}」され、このカードをトラッシュする。（値 超、60）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の超ポケモンからワザのダメージを受けるとき、\
              そのダメージは「-60」され、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenThenDiscard {
                    amount: -60,
                    from: AttackerKind::OfType(EnergyType::Psychic),
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが、相手の{type}ポケモンからワザのダメージを受けるとき、そのダメージは「-{n}」され、このカードをトラッシュする。（値 鋼、60）
    Entry {
        key: "このカードをつけているポケモンが、\
              相手の鋼ポケモンからワザのダメージを受けるとき、\
              そのダメージは「-60」され、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageTakenThenDiscard {
                    amount: -60,
                    from: AttackerKind::OfType(EnergyType::Metal),
                },
            )]
            .into())
        },
    },
    // 句 このカードをつけているポケモンが「{card_name}」になっても、自分の番は終わらない。
    Entry {
        key: "このカードをつけているポケモンが「{card_name}」になっても、\
              自分の番は終わらない。",
        build: |p| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::TurnContinuesOnEvolvingInto(p.card(0)?),
            )]
            .into())
        },
    },
    // 句 このカードをつけているポケモンがきぜつしたとき、相手がとるサイドは{n}枚少なくなる。（値 1）
    Entry {
        key: "このカードをつけているポケモンがきぜつしたとき、\
              相手がとるサイドは1枚少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::PrizesTaken {
                    amount: -1,
                    when: KnockOutCondition::Any,
                },
            )]
            .into())
        },
    },
    // 句 このカードをつけているポケモンがにげるとき、にげるためのエネルギーはトラッシュせず、自分の手札にもどす。
    Entry {
        key: "このカードをつけているポケモンがにげるとき、\
              にげるためのエネルギーはトラッシュせず、自分の手札にもどす。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::RetreatEnergyToHand,
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンがバトル場にいるかぎり、おたがいのバトルポケモンのにげるためのエネルギーは、それぞれ{n}個ぶん多くなる。（値 1）
    Entry {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、\
              おたがいのバトルポケモンのにげるためのエネルギーは、\
              それぞれ1個ぶん多くなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Both, Position::Active)),
                    ContinuousEffect::RetreatCost(1),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンがバトル場にいるかぎり、相手のバトルポケモンについている「ポケモンのどうぐ」（「{card_name}」をのぞく）の効果は、すべてなくなる。
    Entry {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、\
              相手のバトルポケモンについている「ポケモンのどうぐ」（「{card_na\
              me}」をのぞく）の効果は、すべてなくなる。",
        build: |p| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::NegateToolsExcept(p.card(0)?),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）
    Entry {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、\
              自分のポケモン全員は、相手のポケモンが使うワザの効果を受けない。\
              （すでに受けている効果は、なくならない。）",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンがバトル場にいるかぎり、自分の山札は、相手のワザ・特性・グッズ・ポケモンのどうぐ・サポートによる、山札をトラッシュするカードの効果を受けない。
    Entry {
        key: "このカードをつけているポケモンがバトル場にいるかぎり、自分の山札は、\
              相手のワザ・特性・グッズ・ポケモンのどうぐ・サポートによる、\
              山札をトラッシュするカードの効果を受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::Players(Whose::Own), ContinuousEffect::KeepsDeck)
                    .only_while(PassiveCondition::Holder(FieldFilter::new(
                        Whose::Own,
                        Position::Active,
                    ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンがワザを使ったとき、ワザのダメージや効果で自分がコインを投げてウラが出たなら、自分の番の終わりに、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "このカードをつけているポケモンがワザを使ったとき、\
              ワザのダメージや効果で自分がコインを投げてウラが出たなら、\
              自分の番の終わりに、自分の山札を3枚引く。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(
                    Cond::AttackCoinTails(Target::This),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ),
            }
            .into())
        },
    },
    // 句 このカードをつけている{holder}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん多くなる。（値 1、ポケモン）
    // 規則 注記 このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。
    Entry {
        key: "このカードをつけているポケモンが使うワザに必要なエネルギーは、\
              無色エネルギー1個ぶん多くなる。\
              ［このカードがポケモンからはがれたら、\
              このカードを持ち主のトラッシュにおく。］",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::AttackCost(1),
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 10、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+10」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActive(10),
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActive(20),
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンGX・EX」へのダメージは「+{n}」される。（値 30、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の「ポケモンGX・EX」へのダメージは「+30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 30,
                    tag: CardTag::GxOrOldEx,
                },
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンV」へのダメージは「+{n}」される。（値 30、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の「ポケモンV」へのダメージは「+30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 30,
                    tag: CardTag::V,
                },
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+{n}」される。（値 50、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の「ポケモンex」へのダメージは「+50」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 50,
                    tag: CardTag::Ex,
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 ドラゴン、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場のドラゴンポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Dragon),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンGX・EX」へのダメージは「+{n}」される。（値 30、ポケモン）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場のポケモンGX・EXへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 30,
                    tag: CardTag::GxOrOldEx,
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 悪、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の悪ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Darkness),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 水、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の水ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Water),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 炎、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の炎ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Fire),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 草、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の草ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Grass),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 超、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の超ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Psychic),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 鋼、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の鋼ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Metal),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 闘、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の闘ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Fighting),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のバトル場の{type}ポケモンへのダメージは「+{n}」される。（値 雷、30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のバトル場の雷ポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfType(EnergyType::Lightning),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザの、相手のベンチの「ポケモンV・GX」へのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のベンチの「ポケモンV・GX」へのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Bench,
                        receiver: DamageReceiver::WithTag(CardTag::VOrGx),
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のポケモンへのダメージは「-{n}」される。（値 20、ポケモン）
    // 規則 注記 このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。
    Entry {
        key: "このカードをつけているポケモンが使うワザの、\
              相手のポケモンへのダメージは、すべて「-20」される。\
              ［このカードがポケモンからはがれたら、\
              このカードを持ち主のトラッシュにおく。］",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::DamageDealt {
                    amount: -20,
                    when: DamageCondition::OpponentsPokemon,
                },
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンが使うワザのダメージで、相手のバトルポケモンの弱点を計算するとき、弱点は「×{n}」としてダメージ計算をする。（値 3）
    Entry {
        key: "このカードをつけているポケモンが使うワザのダメージで、\
              相手のバトルポケモンの弱点を計算するとき、\
              弱点は「×3」としてダメージ計算をする。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Active)),
                    ContinuousEffect::WeaknessTimes(3),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Active,
                ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンに、手札からエネルギーをつけるたび、そのポケモンのHPを「{n}」回復する。（値 20）
    Entry {
        key: "このカードをつけているポケモンに、手札からエネルギーをつけるたび、\
              そのポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::Heal {
                    target: Target::This,
                    amount: n(20),
                },
            }
            .into())
        },
    },
    // 全体 このカードをつけているポケモンのHPがまんたんの状態で、相手のポケモンからワザのダメージを受けてきぜつするとき、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。
    Entry {
        key: "このカードをつけているポケモンのHPがまんたんの状態で、\
              相手のポケモンからワザのダメージを受けてきぜつするとき、\
              そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::SurviveAttackThenDiscard,
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}のにげるためのエネルギーは、すべてなくなる。（値 ポケモン）
    Entry {
        key: "このカードをつけているポケモンのにげるために必要なエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoRetreatCost,
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "このカードをつけているポケモンの弱点のタイプと、\
              相手のバトルポケモンのタイプが同じなら、\
              このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の山札を3枚引く。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::WeakToTypeOf(Target::This, Target::Active(PlayerSpec::Opponent)),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30）
    Entry {
        key: "このカードをつけているポケモンの弱点のタイプと、\
              相手のバトルポケモンのタイプが同じなら、\
              このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponents {
                        amount: 30,
                        to: Position::Active,
                        receiver: DamageReceiver::OfAttackersWeakness,
                    },
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の弱点は、すべてなくなる。（値 ポケモン）
    Entry {
        key: "このカードをつけているポケモンの弱点は、すべてなくなる。",
        build: |_| Ok(vec![Passive::new(Recipients::This, ContinuousEffect::NoWeakness)].into()),
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 20、ポケモン）
    Entry {
        key: "このカードをつけているポケモンの最大HPは「20」大きくなる。",
        build: |_| Ok(vec![Passive::new(Recipients::This, ContinuousEffect::MaxHp(20))].into()),
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 30、ポケモン）
    Entry {
        key: "このカードをつけているポケモンの最大HPは「30」大きくなる。",
        build: |_| Ok(vec![Passive::new(Recipients::This, ContinuousEffect::MaxHp(30))].into()),
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」される。（値 100、ポケモン）
    Entry {
        key: "このカードをつけているポケモンの最大HPは「＋100」される。",
        build: |_| Ok(vec![Passive::new(Recipients::This, ContinuousEffect::MaxHp(100))].into()),
    },
    // 全体 このカードをつけているポケモンは、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］
    Entry {
        key: "このカードをつけているポケモンは、このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(TrainerText::Machine {
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                )],
                discarded_at_end_of_turn: false,
            })
        },
    },
    // 全体 このカードをつけているポケモンは、このカードに書かれているワザを使える。［ワザを使うためのエネルギーは必要。］ポケモンについているこのカードは、自分の番の終わりにトラッシュする。
    Entry {
        key: "このカードをつけているポケモンは、このカードに書かれているワザを使える。\
              ［ワザを使うためのエネルギーは必要。\
              ］ポケモンについているこのカードは、自分の番の終わりにトラッシュする。",
        build: |_| {
            Ok(TrainerText::Machine {
                passives: vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::UseAttacksOf(AttackLender::ThisTool),
                )],
                discarded_at_end_of_turn: true,
            })
        },
    },
    // 全体 このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなる。そのポケモンの残りHPが「{n}」以下なら、にげるためのエネルギーは、すべてなくなる。（値 30）
    Entry {
        key: "このカードをつけているポケモンは、\
              にげるためのエネルギーが1個ぶん少なくなる。\
              そのポケモンの残りHPが「30」以下なら、にげるためのエネルギーは、\
              すべてなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::RetreatCost(-1)),
                Passive::new(Recipients::This, ContinuousEffect::NoRetreatCost).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .in_state(FieldState::RemainingHpAtMost(Hp(30))),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、にげるためのエネルギーが{n}個ぶん少なくなる。（値 2、ポケモン）
    Entry {
        key: "このカードをつけているポケモンは、\
              にげるためのエネルギーが2個ぶん少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::RetreatCost(-2),
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンは、ねむりまたはマヒでも、ワザが使える。
    Entry {
        key: "このカードをつけているポケモンは、ねむりまたはマヒでも、ワザが使える。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackAsleepOrParalyzed)
                    .only_while(PassiveCondition::Holder(FieldFilter::new(
                        Whose::Own,
                        Position::Any,
                    ))),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンは、ワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。［ポケモン以外のカードは、すべてトラッシュする。］
    Entry {
        key: "このカードをつけているポケモンは、ワザのダメージを受けてきぜつしたとき、\
              トラッシュせずに手札にもどす。\
              ［ポケモン以外のカードは、すべてトラッシュする。］",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::KnockedOutToHand(KnockOutCondition::AttackDamage(
                    DamageCondition::Always,
                )),
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンは、残りHPが「{n}」以下の相手のポケモンから、ワザのダメージを受けない。（値 40）
    Entry {
        key: "このカードをつけているポケモンは、\
              残りHPが「40」以下の相手のポケモンから、ワザのダメージを受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::RemainingHpAtMost(
                        Hp(40),
                    )),
                )
                .only_while(PassiveCondition::Holder(FieldFilter::new(
                    Whose::Own,
                    Position::Any,
                ))),
            ]
            .into())
        },
    },
    // 句 このカードをつけているポケモンは、特殊状態にならず、受けている特殊状態は、すべて回復する。
    Entry {
        key: "このカードをつけているポケモンは、特殊状態にならない。\
              （受けている特殊状態は、すべて回復する。）",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、相手のポケモンから特性の効果を受けない。（値 ポケモン）
    Entry {
        key: "このカードをつけているポケモンは、\
              相手のポケモンから特性の効果を受けない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoOpponentsAbilityEffects,
            )]
            .into())
        },
    },
    // 全体 このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）
    Entry {
        key: "このカードをつけているポケモンは、\
              相手のポケモンが使うワザの効果を受けない。\
              (すでに受けている効果はなくならない。)",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
            )]
            .into())
        },
    },
    // 句 このカードをつけているポケモンは、進化前に持っていたワザを、すべて使える。
    // 規則 注記 ワザを使うためのエネルギーは必要。
    Entry {
        key: "このカードをつけているポケモンは、進化前に持っていたワザを、\
              すべて使える。［ワザを使うためのエネルギーは必要。］",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::This,
                ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
            )]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、バトル場の「ポケモンEX」へのダメージは「+{n}」される。（値 30、ポケモン（「ポケモンEX」をのぞく））
    Entry {
        key: "このカードをつけているポケモン（「ポケモンEX」をのぞく）が使うワザの、\
              バトル場の「ポケモンEX」へのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActiveWithTag {
                        amount: 30,
                        tag: CardTag::OldEx,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::OldEx)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、相手の{attacker}からワザのダメージや効果を受けない。（値 ポケモン（「ポケモンEX」をのぞく）、「プラズマ団」のポケモン）
    Entry {
        key: "このカードをつけているポケモン（「ポケモンEX」をのぞく）は、\
              相手の「プラズマ団」のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(
                        CardTag::TeamPlasma,
                    )),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::OldEx)),
                )),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackEffectsFromOpponents(AttackerKind::WithTag(
                        CardTag::TeamPlasma,
                    )),
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::OldEx)),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモン（「メガシンカex」をのぞく）が、バトル場で相手の「メガシンカex」から「{n}」以上のワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。その後、このカードをトラッシュする。（値 240、12）
    Entry {
        key: "このカードをつけているポケモン（「メガシンカex」をのぞく）が、\
              バトル場で相手の「メガシンカex」から「240」以上のワザのダメージを受\
              けたとき、ワザを使ったポケモンにダメカンを12個のせる。\
              その後、このカードをトラッシュする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::And(vec![
                        Cond::Compare(Expr::CountersReceived, Cmp::Ge, n(24)),
                        Cond::Matches(Target::AttackUser, PokemonFilter::WithTag(CardTag::MegaEx)),
                        Cond::Not(Box::new(Cond::Matches(
                            Target::This,
                            PokemonFilter::WithTag(CardTag::MegaEx),
                        ))),
                    ]),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(12),
                    }
                    .and_then(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ])),
                ),
            }
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。（値 60、ポケモン（「メガシンカex」をのぞく）、「メガシンカex」）
    Entry {
        key: "このカードをつけているポケモン（「メガシンカex」をのぞく）が、\
              相手の「メガシンカex」から受けるワザのダメージは「-60」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTakenFromOpponents {
                        amount: -60,
                        from: AttackerKind::WithTag(CardTag::MegaEx),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::MegaEx)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、ポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "このカードをつけているポケモン（「ルールを持つポケモン」をのぞく）が、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::RuleBox)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+{n}」される。（値 30、ポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "このカードをつけているポケモン（「ルールを持つポケモン」をのぞく）が使う\
              ワザの、相手のバトル場の「ポケモンex」へのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActiveWithTag {
                        amount: 30,
                        tag: CardTag::Ex,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::RuleBox)),
                )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}の最大HPは「＋{n}」され、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚多くなる。（値 100、1、ポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "このカードをつけているポケモン（「ルールを持つポケモン」をのぞく）の最大\
              HPは「＋100」され、そのポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは1枚多くなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(100)).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any)
                            .tagged(TagFilter::Without(CardTag::RuleBox)),
                    ),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: 1,
                        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::Without(CardTag::RuleBox)),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけているポケモン（特性を持つポケモンをのぞく）が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 20）
    Entry {
        key: "このカードをつけているポケモン（特性を持つポケモンをのぞく）が、\
              相手のポケモンから受けるワザのダメージは「-20」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -20,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::HolderWithoutAbility),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている{type}ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 悪、4）
    Entry {
        key: "このカードをつけている悪ポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを4個のせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::OfType(EnergyType::Darkness)),
                    Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(4),
                    },
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけている{kind}が、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンを{condition}にする。（値 やけど、炎ポケモン）
    Entry {
        key: "このカードをつけている炎ポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンをやけどにする。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::OfType(EnergyType::Fire)),
                    Effect::apply_condition(Target::AttackUser, SpecialCondition::Burned),
                ),
            }
            .into())
        },
    },
    // 規則 注記 このカードをつけている超ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、
    // 句 ダメカン{n}個を、相手のポケモンに好きなようにのせる。（値 4）
    Entry {
        key: "このカードをつけている超ポケモンが、\
              相手のワザのダメージを受けてきぜつしたとき、ダメカン4個を、\
              相手のポケモンに好きなようにのせる。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::This,
                    when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
                },
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::OfType(EnergyType::Psychic)),
                    Effect::distribute_damage_counters(
                        PokemonGroup::Field(PlayerSpec::Opponent),
                        n(4),
                        Var(0),
                    ),
                ),
            }
            .into())
        },
    },
    // 全体 このカードをつけている{type}ポケモンは、相手のポケモンから受けるワザのダメージが「-{n}」され、弱点もなくなる。（値 鋼、30）
    Entry {
        key: "このカードをつけている鋼ポケモンは、\
              相手のポケモンから受けるワザのダメージが「-30」され、弱点もなくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                )),
                Passive::new(Recipients::This, ContinuousEffect::NoWeakness).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                    ),
                ),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}は、相手のポケモンから受けるワザのダメージが「-{n}」され、相手のワザや特性の効果によるダメカンものらない。（値 30、鋼ポケモン）
    Entry {
        key: "このカードをつけている鋼ポケモンは、\
              相手のポケモンから受けるワザのダメージが「-30」され、\
              相手のワザや特性の効果によるダメカンものらない。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                )),
                Passive::new(Recipients::This, ContinuousEffect::NoCountersFromOpponents)
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                    )),
            ]
            .into())
        },
    },
    // 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、闘ポケモン）
    Entry {
        key: "このカードをつけている闘ポケモンが、\
              相手のポケモンから受けるワザのダメージは「-30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -30,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::Holder(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                )),
            ]
            .into())
        },
    },
    // 全体 このカードをつけている{type}ポケモンのHPがまんたんの状態で、相手のワザのダメージを受けてきぜつする場合、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。（値 闘）
    Entry {
        key: "このカードをつけている闘ポケモンのHPがまんたんの状態で、\
              相手のワザのダメージを受けてきぜつする場合、そのポケモンはきぜつせず、\
              残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::SurviveAttackThenDiscard)
                    .only_while(PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    )),
            ]
            .into())
        },
    },
    // 規則 このカードを使ったなら、自分の番は終わる。
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 4、1、「基本水エネルギー」、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使ったなら、自分の番は終わる。\
              自分の山札から「基本水エネルギー」を4枚まで選び、\
              自分のポケモン1匹につける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                                filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                                selection: Selection::UpTo(n(4)),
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
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分のベンチポケモンを{n}匹まで選び、山札から{cards}を1枚ずつつける。（値 3、、それぞれちがうタイプの基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分のベンチポケモンを3匹まで選び、山札から、\
              それぞれちがうタイプの基本エネルギーを1枚ずつつける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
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
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::BasicEnergy,
                                    CardFilter::DifferentTypeFromPicked,
                                ]),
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
                ),
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 全体 このカードを使ったら、自分の番は終わる。自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンにも使える。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の山札からグッズを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::search_deck_revealed(
                    CardFilter::Trainer(TrainerKind::Item),
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(0),
                ),
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の山札から{cards}を{n}枚まで選び、手札に加える。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の山札にある好きなカードを3枚まで、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::search_deck(
                    CardFilter::Any,
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(0),
                ),
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 4、1、炎エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の山札にある炎エネルギーを4枚まで、自分のポケモン1匹につける。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                                filter: CardFilter::EnergyOf(EnergyType::Fire),
                                selection: Selection::UpTo(n(4)),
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
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "このカードを使ったら、自分の番は終わる。自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 7）
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の手札が7枚になるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            .into())
        },
    },
    // 規則 このカードを使ったら、自分の番は終わる。
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 8）
    Entry {
        key: "このカードを使ったら、自分の番は終わる。\
              自分の手札をすべて山札にもどして切る。その後、山札を8枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(8),
                }),
                Effect::EndTurn,
            ]))
            .into())
        },
    },
    // 全体 このカードを使った番の終わりに、自分の手札が{n}枚になるように、山札を引く。（値 8）
    Entry {
        key: "このカードを使った番の終わりに、自分の手札が8枚になるように、\
              山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::ListenForYou {
                trigger: Box::new(Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Own),
                    effect: Effect::Draw {
                        player: PlayerSpec::You,
                        count: sub(
                            n(8),
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                        ),
                    },
                }),
                duration: Duration::ThisTurn,
            })
            .into())
        },
    },
    // 句 このカードを使った番の終わりまで、自分のポケモン全員は、ワザが使えない。
    // 規則 注記 （新しく場に出したポケモンもふくむ。）
    // 句 自分の山札から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、基本エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "このカードを使った番の終わりまで、自分のポケモン全員は、ワザが使えない。\
              （新しく場に出したポケモンもふくむ。\
              ）自分の山札から基本エネルギーを2枚まで選び、\
              自分のポケモン1匹につける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::Cannot(PokemonAction::Attack),
                    duration: Duration::ThisTurn,
                    per: None,
                },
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
                ),
            ]))
            .into())
        },
    },
    // 規則 〜なら、：この番、手札から{cards}を出して使っていた（値 サポート） ＋ 規則 プレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 {who}のHPを、それぞれ「{n}」回復する。（値 10、自分のポケモン全員）
    Entry {
        key: "この番、手札からサポートを出して使っていたプレイヤーは、\
              自分の番ごとに1回、自分のポケモン全員のHPを、\
              それぞれ「10」回復してよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(10),
                })
                .when(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::Trainer(TrainerKind::Supporter),
                )),
            ))
        },
    },
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+{n}」される。（値 20、自分の「いちげき」のポケモン）
    Entry {
        key: "この番、自分の「いちげき」のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは、\
              相手がすでにとったサイド1枚につき「+20」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::SingleStrike)),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(20),
                duration: Duration::ThisTurn,
                per: Some(PassiveCount::PrizesTaken(Whose::Opponent)),
            })
            .into())
        },
    },
    // 句 この番、{field}が使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。（値 自分の「ウルトラビースト」）
    Entry {
        key: "この番、自分の「ウルトラビースト」が使うワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::UltraBeast)),
                ),
                effect: ContinuousEffect::IgnoresOpponentsActiveEffects,
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の「フュージョン」のポケモン）
    Entry {
        key: "この番、自分の「フュージョン」のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::FusionStrike)),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(30),
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 この番、{field}が使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。（値 自分の「ポケモンVMAX」）
    Entry {
        key: "この番、自分の「ポケモンVMAX」が使うワザのダメージは、\
              相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::VMax)),
                ),
                effect: ContinuousEffect::IgnoresOpponentsActiveEffects,
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 全体 この番、自分の「メガシンカex」が使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+{n}」される。（値 20）
    Entry {
        key: "この番、自分の「メガシンカex」が使うワザの、\
              相手のバトルポケモンへのダメージは、\
              相手がすでにとったサイド1枚につき「+20」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(CardTag::MegaEx)),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(20),
                duration: Duration::ThisTurn,
                per: Some(PassiveCount::PrizesTaken(Whose::Opponent)),
            })
            .into())
        },
    },
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分のポケモン）
    Entry {
        key: "この番、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::DamageToOpponentsActive(30),
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 この番、{field}が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+{n}」される。（値 40、自分のポケモン）
    Entry {
        key: "この番、自分のポケモンが使うワザの、\
              相手のバトル場の「ポケモンex」へのダメージは「+40」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::DamageToOpponentsActiveWithTag {
                    amount: 40,
                    tag: CardTag::Ex,
                },
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の闘ポケモン）
    Entry {
        key: "この番、自分の闘ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(30),
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 全体 この番、自分の{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。自分の番に、自分の手札（「{card_name}」をのぞく）を{n}枚トラッシュするなら、この「{card_name}」を自分のトラッシュから、相手に見せて、手札に加える。（この効果は、自分の番に使えるサポートの枚数にふくまない。）（値 闘、30、2）
    Entry {
        key: "この番、自分の闘ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。\
              自分の番に、\
              自分の手札（「{card_name}」をのぞく）を2枚トラッシュするなら\
              、この「{card_name}」を自分のトラッシュから、相手に見せて、\
              手札に加える。（この効果は、自分の番に使えるサポートの枚数にふくまない。\
              ）",
        build: |p| {
            Ok(TrainerText::UseAndFromDiscard {
                played: Box::new(UseEffect::new(Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Fighting),
                    ),
                    effect: ContinuousEffect::DamageToOpponentsActive(30),
                    duration: Duration::ThisTurn,
                    per: None,
                })),
                in_discard: Box::new(
                    UseEffect::new(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCardsRevealed {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]))
                    .cost(UseCost::DiscardFromHand {
                        filter: CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        count: 2,
                    }),
                ),
            })
        },
    },
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、自分の雷ポケモン）
    Entry {
        key: "この番、自分の雷ポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Lightning),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(30),
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 規則 〜なら、：この番に、手札から{cards}を出して使っていた（値 、名前に「ロケット団」とつくサポート） ＋ 規則 プレイヤーは、自分の番ごとに1回、
    // 規則 〜してよい。 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "この番に、手札から、\
              名前に「ロケット団」とつくサポートを出して使っていたプレイヤーは、\
              自分の番ごとに1回、自分の山札を2枚引いてよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                })
                .when(Cond::PlayedThisTurn(
                    PlayerSpec::You,
                    CardFilter::AllOf(vec![
                        CardFilter::Trainer(TrainerKind::Supporter),
                        CardFilter::NameContains(name_part("ロケット団")?),
                    ]),
                )),
            ))
        },
    },
    // 全体 この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。（新しくバトル場に出したポケモンもふくむ。）
    Entry {
        key: "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。\
              （新しくバトル場に出したポケモンもふくむ。）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Active)),
                effect: ContinuousEffect::NegateAbilities,
                duration: Duration::ThisTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 {coins}オモテの数ぶん、自分の山札を引く。（値 ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ、オモテの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Heads(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 句 {coins}オモテの数×{n}枚ぶん、自分の山札を引く。（値 2、ウラが出るまでコインを投げ、）
    Entry {
        key: "ウラが出るまでコインを投げ続け、オモテの数×2枚ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(Expr::Heads(Var(0)), n(2)),
                },
            ]))
            .into())
        },
    },
    // 全体 ウラになっている相手のサイド1枚と、相手の手札からオモテを見ないで1枚選び、それぞれオモテを見る。のぞむなら、選んだカードを相手に入れ替えさせる。（対戦が終わるまで、そのサイドはオモテのまま。）
    Entry {
        key: "ウラになっている相手のサイド1枚と、\
              相手の手札からオモテを見ないで1枚選び、それぞれオモテを見る。\
              のぞむなら、選んだカードを相手に入れ替えさせる。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::Opponent,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: true,
                },
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
                Effect::Reveal { cards: Var(1) },
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    ]),
                    optional(Effect::SwapPrize {
                        prize: Var(0),
                        card: Var(1),
                    }),
                ),
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(Expr::FaceDownPrizes(PlayerSpec::Opponent), Cmp::Ge, n(1)),
                Cond::Compare(
                    Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 ウラになっている自分のサイドのオモテをすべて見て、その中にあるカードを1枚、この「{card_name}」と入れ替えて、手札に加える。その後、この「{card_name}」と残りのサイドをすべてウラにして切り、サイドとして置く。
    Entry {
        key: "ウラになっている自分のサイドのオモテをすべて見て、\
              その中にあるカードを1枚、この「{card_name}」と入れ替えて、\
              手札に加える。\
              その後、\
              この「{card_name}」と残りのサイドをすべてウラにして切り、\
              サイドとして置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtPrizes {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::CollectCards {
                    from: CardSource::Playing,
                    filter: CardFilter::Any,
                    store: Var(2),
                },
                Effect::SwapPrize {
                    prize: Var(1),
                    card: Var(2),
                },
                Effect::ShufflePrizes {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::Compare(
                Expr::FaceDownPrizes(PlayerSpec::You),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 ウラになっている自分のサイドのオモテをすべて見る。その中からたねポケモンを1枚選び、相手に見せて、この「{card_name}」と入れ替えて、手札に加える。見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。
    Entry {
        key: "ウラになっている自分のサイドのオモテをすべて見る。\
              その中からたねポケモンを1枚選び、相手に見せて、\
              この「{card_name}」と入れ替えて、手札に加える。\
              見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtPrizes {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::BasicPokemon,
                    selection: Selection::UpTo(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Playing,
                            filter: CardFilter::Any,
                            store: Var(2),
                        },
                        Effect::Reveal { cards: Var(1) },
                        Effect::SwapPrize {
                            prize: Var(1),
                            card: Var(2),
                        },
                    ]),
                ),
                Effect::ShufflePrizes {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::Compare(
                Expr::FaceDownPrizes(PlayerSpec::You),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 ウラになっている自分のサイドのオモテをすべて見て、その中にある{kind}を1枚、相手に見せて、この「{card_name}」と入れ替えて、手札に加えてよい。見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。（値 「ウルトラビースト」）
    Entry {
        key: "ウラになっている自分のサイドのオモテをすべて見る。\
              その中にある「ウルトラビースト」を1枚、相手に見せてから、\
              この「{card_name}」と入れ替えて、手札に加えてよい。\
              見たサイドや入れ替えたカードはすべてウラにして切り、サイドとして置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtPrizes {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::PokemonWithTag(CardTag::UltraBeast),
                    selection: Selection::UpTo(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Playing,
                            filter: CardFilter::Any,
                            store: Var(2),
                        },
                        Effect::Reveal { cards: Var(1) },
                        Effect::SwapPrize {
                            prize: Var(1),
                            card: Var(2),
                        },
                    ]),
                ),
                Effect::ShufflePrizes {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::Compare(
                Expr::FaceDownPrizes(PlayerSpec::You),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。のぞむなら、そのサイドを、自分の山札の一番上のカードと入れ替えてよい。
    Entry {
        key: "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、\
              もとにもどす。\
              のぞむなら、そのサイドを、自分の山札の一番上のカードと入れ替えてよい。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
                Effect::ShowPrize {
                    prize: Var(0),
                    face_up: false,
                },
                Effect::when(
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
                    optional(Effect::SwapPrizeWithDeckTop { prize: Var(0) }),
                ),
            ]))
            .when(Cond::Compare(
                Expr::FaceDownPrizes(PlayerSpec::You),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 句 エネルギーが{n}個以上ついている自分のバトルポケモンのHPを「{n}」回復する。（値 3、80）
    Entry {
        key: "エネルギーが3個以上ついている自分のバトルポケモンのHPを「80」回復す\
              る。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::Compare(
                    Expr::Energies(Target::Active(PlayerSpec::You)),
                    Cmp::Ge,
                    n(3),
                ),
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(80),
                },
            ))
            .into())
        },
    },
    // 句 エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する。
    Entry {
        key: "エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、\
              受けている特殊状態は、すべて回復する。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .with_energy(EnergyFilter::Attached),
                    ),
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::Field(
                        FieldFilter::new(Whose::Both, Position::Any)
                            .with_energy(EnergyFilter::Attached),
                    ),
                    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
                ),
            ]
            .into())
        },
    },
    // 全体 エネルギーがついている自分のポケモンを{n}匹まで選び、HPをそれぞれ「{n}」回復する。（値 2、30）
    Entry {
        key: "エネルギーがついている自分のポケモンを2匹まで選び、\
              HPをそれぞれ「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        energy: Some(EnergyFilter::Attached),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                },
            ]))
            .into())
        },
    },
    // 全体 コインを1回投げる。オモテなら{n}枚、ウラなら{n}枚、自分の山札を引く。（値 4、2）
    Entry {
        key: "コインを1回投げる。オモテなら4枚、ウラなら2枚、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: add(
                        mul(Expr::Heads(Var(0)), n(4)),
                        mul(Expr::Tails(Var(0)), n(2)),
                    ),
                },
            ]))
            .into())
        },
    },
    // 全体 コインを1回投げる。オモテなら{n}枚、ウラなら{n}枚、自分の山札を下から見て、その中からカードを1枚選び、手札に加える。残りのカードは山札にもどして切る。（値 8、3）
    Entry {
        key: "コインを1回投げる。\
              オモテなら8枚、ウラなら3枚、自分の山札を下から見て、\
              その中からカードを1枚選び、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::LookAtDeckBottom {
                    player: PlayerSpec::You,
                    count: add(
                        mul(Expr::Heads(Var(0)), n(8)),
                        mul(Expr::Tails(Var(0)), n(3)),
                    ),
                    store: Var(1),
                },
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Looked(Var(1)),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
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
                ]),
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
            ))
            .into())
        },
    },
    // 全体 コインを1回投げる。オモテなら「{n}」、ウラなら「{n}」、自分のバトルポケモンのHPを回復する。（値 150、30）
    Entry {
        key: "コインを1回投げる。\
              オモテなら「150」、ウラなら「30」、\
              自分のバトルポケモンのHPを回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: add(
                        mul(Expr::Heads(Var(0)), n(150)),
                        mul(Expr::Tails(Var(0)), n(30)),
                    ),
                },
            ]))
            .into())
        },
    },
    // 全体 コインを1回投げる。オモテならポケモンを{n}枚まで、ウラならたねポケモンを{n}枚、自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。（値 2、1）
    Entry {
        key: "コインを1回投げる。\
              オモテならポケモンを2枚まで、ウラならたねポケモンを1枚、\
              自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::If {
                    cond: Cond::heads(Var(0)),
                    then: Box::new(Effect::search_deck_revealed(
                        CardFilter::Pokemon,
                        Selection::UpTo(n(2)),
                        Destination::Hand,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::search_deck_revealed(
                        CardFilter::BasicPokemon,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(1),
                    ))),
                },
            ]))
            .into())
        },
    },
    // 全体 コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から{n}枚選び、相手に見せて、手札に加える。そして山札を切る。（値 1）
    Entry {
        key: "コインを1回投げる。\
              オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::If {
                    cond: Cond::heads(Var(0)),
                    then: Box::new(Effect::search_deck_revealed(
                        CardFilter::AnyOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::PokemonOfStage(Stage::Stage2),
                            CardFilter::PokemonOfStage(Stage::Mega),
                            CardFilter::PokemonOfStage(Stage::VMax),
                            CardFilter::PokemonOfStage(Stage::VStar),
                        ]),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::search_deck_revealed(
                        CardFilter::BasicPokemon,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(1),
                    ))),
                },
            ]))
            .into())
        },
    },
    // 全体 コインを1回投げる。オモテなら進化ポケモンの「ロケット団のポケモン」、ウラならたねポケモンの「ロケット団のポケモン」を自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。
    Entry {
        key: "コインを1回投げる。\
              オモテなら進化ポケモンの「ロケット団のポケモン」、\
              ウラならたねポケモンの「ロケット団のポケモン」を自分の山札から1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::If {
                    cond: Cond::heads(Var(0)),
                    then: Box::new(Effect::search_deck_revealed(
                        CardFilter::AllOf(vec![
                            CardFilter::AnyOf(vec![
                                CardFilter::PokemonOfStage(Stage::Stage1),
                                CardFilter::PokemonOfStage(Stage::Stage2),
                                CardFilter::PokemonOfStage(Stage::Mega),
                                CardFilter::PokemonOfStage(Stage::VMax),
                                CardFilter::PokemonOfStage(Stage::VStar),
                            ]),
                            CardFilter::PokemonWithTag(owned_by("ロケット団")?),
                        ]),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::search_deck_revealed(
                        CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::PokemonWithTag(owned_by("ロケット団")?),
                        ]),
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(1),
                    ))),
                },
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(Cond::heads(Var(1)), Effect::gust_opponent(Var(0))),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 （同じコインの）ウラなら、 ＋ 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。\
              ウラなら、自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(Cond::heads(Var(1)), Effect::gust_opponent(Var(0))),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::switch_own_active(Var(2)),
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}に、ダメカンを{n}個のせる。（値 2、相手のポケモン1匹）
    // 規則 （同じコインの）ウラなら、 ＋ 句 {who}に、ダメカンを{n}個のせる。（値 2、自分のバトルポケモン）
    Entry {
        key: "コインを1回投げオモテなら、相手のポケモン1匹に、ダメカンを2個のせる。\
              ウラなら、自分のバトルポケモンに、ダメカンを2個のせる。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                                count: n(2),
                            },
                        ]),
                    ),
                ]),
                Effect::when(
                    Cond::Compare(Expr::Tails(Var(1)), Cmp::Ge, n(1)),
                    Effect::PlaceDamageCounters {
                        target: Target::Active(PlayerSpec::You),
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手のポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、\
              相手の場のポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、エネルギー）
    Entry {
        key: "コインを1回投げオモテなら、相手の場のポケモンについているエネルギーを、\
              1個トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、そのカードのオモテを見て、相手の山札にもどして切る。（値 3）
    Entry {
        key: "コインを1回投げオモテなら、相手の手札からオモテを見ないで3枚選ぶ。\
              その後、そのカードを見てから相手の山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のトラッシュから基本エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、基本エネルギー、自分のたねポケモン（「ポケモンGX」をのぞく））
    Entry {
        key: "コインを1回投げオモテなら、\
              自分のトラッシュから基本エネルギーを1枚選び、\
              自分のたねポケモン（「ポケモンGX」をのぞく）につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(2),
                },
                Effect::when(
                    Cond::heads(Var(2)),
                    Effect::when(
                        Cond::has_pokemon(
                            PokemonGroup::Field(PlayerSpec::You),
                            PokemonFilter::AllOf(PokemonTraits {
                                stage: Some(Stage::Basic),
                                except_tag: Some(CardTag::Gx),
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
                                        filter: PokemonFilter::AllOf(PokemonTraits {
                                            stage: Some(Stage::Basic),
                                            except_tag: Some(CardTag::Gx),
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
                    ),
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。（値 1、好きなカード）
    Entry {
        key: "コインを1回投げオモテなら、自分のトラッシュから好きなカードを1枚選び、\
              相手に見せてから、山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の場のポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、自分のポケモン1匹と、\
              ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                            filter: PokemonFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分のポケモンを{n}匹選び、そのポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。（値 1、60）
    Entry {
        key: "コインを1回投げオモテなら、自分のポケモン1匹のHPを「60」回復し、\
              特殊状態もすべて回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                            filter: PokemonFilter::DamagedOrInCondition,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::Heal {
                            target: Target::Chosen(Var(0)),
                            amount: n(60),
                        },
                        Effect::RecoverConditions {
                            target: Target::Chosen(Var(0)),
                        },
                    ]),
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から「サポート」を1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 全体 コインを1回投げオモテなら、自分の山札からたねポケモンを{n}枚選び、ベンチに出す。そして山札を切る。ウラなら、この「{card_name}」はトラッシュせずに、山札の下にもどす。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からたねポケモンを1枚選び、\
              ベンチに出す。そして山札を切る。\
              ウラなら、この「{card_name}」はトラッシュせずに、\
              山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::If {
                    cond: Cond::heads(Var(0)),
                    then: Box::new(Effect::search_deck(
                        CardFilter::BasicPokemon,
                        Selection::Exactly(n(1)),
                        Destination::Bench,
                        Var(1),
                    )),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Playing,
                            filter: CardFilter::Any,
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::DeckBottom,
                        },
                    ]))),
                },
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から好きなカードを1枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを山札の上にもどす。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札から好きなカードを1枚選ぶ。\
              残りの山札を切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    ]),
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、グッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にあるグッズを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを1回投げオモテなら、自分の山札にあるポケモンを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "コインを1回投げオモテなら、自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、好きなカード）
    Entry {
        key: "コインを2回投げ、すべてオモテなら、\
              自分のトラッシュから好きなカードを1枚選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(1)), Cmp::Ge, n(2)),
                    Effect::take_cards(
                        CardZone::Discard,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、基本エネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを2回投げ、すべてオモテなら、\
              自分の山札から基本エネルギーを1枚選び、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(2),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(2)), Cmp::Ge, n(2)),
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
                ),
            ]))
            .into())
        },
    },
    // 規則 コインを{n}回投げ、すべてオモテなら、（値 2） ＋ 句 自分の山札から{cards}を{n}枚選び、手札に加える。（値 1、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを2回投げ、すべてオモテなら、\
              自分の山札から好きなカードを1枚選び、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Heads(Var(1)), Cmp::Ge, n(2)),
                    Effect::search_deck(
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Hand,
                        Var(0),
                    ),
                ),
            ]))
            .into())
        },
    },
    // 句 コインを{n}回投げ、オモテの数×{n}枚ぶん、相手の山札を上からトラッシュする。（値 2、2）
    Entry {
        key: "コインを2回投げ、オモテの数×2枚ぶん、\
              相手の山札を上からトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 {coins}オモテの数ぶん、自分のトラッシュから「{card_name}」を選び、相手に見せて、山札にもどして切る。（値 2、コインを{n}回投げ、）
    Entry {
        key: "コインを2回投げ、オモテの数ぶん、\
              自分のトラッシュにある「{card_name}」を、相手に見せてから、\
              山札にもどして切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::Exactly(Expr::Heads(Var(0))),
                        store: Var(1),
                    },
                    Effect::Reveal { cards: Var(1) },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    }),
                ]),
            ]))
            .into())
        },
    },
    // 句 {coins}オモテの数ぶん、自分の山札から{cards}を選び、相手に見せて、手札に加える。（値 2、コインを{n}回投げ、、スタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを2回投げ、オモテの数ぶん、自分の山札にあるスタジアムを、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck_revealed(
                        CardFilter::Trainer(TrainerKind::Stadium),
                        Selection::Exactly(Expr::Heads(Var(0))),
                        Destination::Hand,
                        Var(1),
                    ),
                ),
            ]))
            .into())
        },
    },
    // 句 {coins}オモテの数ぶん、自分の山札から{cards}を選び、相手に見せて、手札に加える。（値 2、コインを{n}回投げ、、進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを2回投げ、オモテの数ぶん、自分の山札にある進化ポケモンを、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::heads(Var(0)),
                    Effect::search_deck_revealed(
                        CardFilter::AnyOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::PokemonOfStage(Stage::Stage2),
                            CardFilter::PokemonOfStage(Stage::Mega),
                            CardFilter::PokemonOfStage(Stage::VMax),
                            CardFilter::PokemonOfStage(Stage::VStar),
                        ]),
                        Selection::Exactly(Expr::Heads(Var(0))),
                        Destination::Hand,
                        Var(1),
                    ),
                ),
            ]))
            .into())
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分のトラッシュから好きなカードを選び、相手に見せて、好きな順番に入れ替えて、山札の上にもどす。（値 2、コインを{n}回投げ、）
    Entry {
        key: "コインを2回投げ、オモテの数ぶんまで、\
              自分のトラッシュから好きなカードを選び、相手に見せて、\
              好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(0),
                },
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::Any,
                    Selection::Between(
                        Expr::Holds(Box::new(Cond::heads(Var(0)))),
                        Expr::Heads(Var(0)),
                    ),
                    Destination::DeckTop,
                    Var(1),
                ),
            ]))
            .into())
        },
    },
    // 句 {coins}オモテの数ぶんまで、自分の山札から{cards}を選び、手札に加える。（値 2、コインを{n}回投げ、、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "コインを2回投げ、オモテの数ぶんまで、自分の山札から好きなカードを選び、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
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
            ]))
            .into())
        },
    },
    // 句 コインを{n}回投げ、オモテの数ぶん、自分のトラッシュから{cards}を選び、相手に見せて、手札に加える。（値 3、進化ポケモン）
    Entry {
        key: "コインを3回投げ、オモテの数ぶん、自分のトラッシュにある進化ポケモンを、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(3)),
                    store: Var(0),
                },
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfStage(Stage::Stage1),
                        CardFilter::PokemonOfStage(Stage::Stage2),
                        CardFilter::PokemonOfStage(Stage::Mega),
                        CardFilter::PokemonOfStage(Stage::VMax),
                        CardFilter::PokemonOfStage(Stage::VStar),
                    ]),
                    Selection::Exactly(Expr::Heads(Var(0))),
                    Destination::Hand,
                    Var(1),
                ),
            ]))
            .into())
        },
    },
    // 全体 ダメカンがのっていない自分のベンチポケモンを{n}匹まで選び、選んだポケモンと、ついているすべてのカードを、トラッシュする。（値 2）
    Entry {
        key: "ダメカンがのっていない自分のベンチポケモンを2匹まで選び、\
              選んだポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithDamageCounters(0),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Bench(PlayerSpec::You),
                PokemonFilter::WithDamageCounters(0),
            ))
            .into())
        },
    },
    // 句 自分の場の{kind}を{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 1、ダメカンがのっているポケモン）
    Entry {
        key: "ダメカンがのっている自分のポケモン1匹と、ついているすべてのカードを、\
              手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 ダメカンがのっている自分の{type}ポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 無色、1）
    Entry {
        key: "ダメカンがのっている自分の無色ポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy_type: Some(EnergyType::Colorless),
                        damaged: true,
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 {type}エネルギーがついているおたがいのポケモン全員のにげるためのエネルギーは、すべてなくなる。（値 フェアリー）
    Entry {
        key: "フェアリーエネルギーがついているおたがいのポケモン全員のにげるために必要\
              なエネルギーは、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Fairy,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoRetreatCost,
            )]
            .into())
        },
    },
    // 句 {type}エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。（値 フェアリー、50）
    Entry {
        key: "フェアリーエネルギーがついている自分のポケモンを1匹選び、\
              HPを「50」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Fairy,
                            count: 1,
                        }),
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
            .into())
        },
    },
    // 全体 ポケモンについているこのカードは、相手の番の終わりにトラッシュする。このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。（値 6）
    Entry {
        key: "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。\
              このカードをつけているポケモンが、\
              バトル場で相手のポケモンからワザのダメージを受けたとき、\
              ワザを使ったポケモンにダメカンを6個のせる。",
        build: |_| {
            Ok(TrainerText::Triggers(vec![
                Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::ThisCard,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        },
                    ]),
                },
                Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: Effect::PlaceDamageCounters {
                        target: Target::AttackUser,
                        count: n(6),
                    },
                },
            ]))
        },
    },
    // 全体 場にある「ポケモンのどうぐ」または「スタジアム」を、2枚までトラッシュする。
    Entry {
        key: "場にある「ポケモンのどうぐ」または「スタジアム」を、\
              2枚までトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::BothFields),
                    filter: CardFilter::Any,
                    selection: Selection::Between(
                        sub(
                            n(1),
                            min(
                                sub(
                                    add(
                                        Expr::CardsMatching {
                                            from: CardSource::Stadium,
                                            filter: CardFilter::Any,
                                        },
                                        n(1),
                                    ),
                                    n(1),
                                ),
                                n(1),
                            ),
                        ),
                        n(2),
                    ),
                    store: Var(0),
                },
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Cond::Compare(sub(n(2), Expr::Count(Var(0))), Cmp::Ge, n(1)),
                    ]),
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        selection: Selection::Between(sub(n(1), Expr::Count(Var(0))), n(1)),
                        store: Var(1),
                    },
                ),
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::BothFields),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 句 場に出ているスタジアムをトラッシュする。
    // 規則 その後、 ＋ 句 相手は相手自身の手札を{n}枚選び、トラッシュする。（値 3）
    Entry {
        key: "場に出ているスタジアムをトラッシュする。\
              その後、相手は相手自身の手札を3枚選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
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
                ])),
            )
            .into())
        },
    },
    // 句 場に出ているスタジアムをトラッシュする。
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 1）
    Entry {
        key: "場に出ているスタジアムをトラッシュする。その後、自分の山札を1枚引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                }),
            )
            .into())
        },
    },
    // 全体 好きなポケモンを相手に紹介しながら、自分の山札を{n}枚引く。相手は、好きな気持ちが伝わったなら、「いいね！」と言ってもよい。（値 3）
    Entry {
        key: "好きなポケモンを相手に紹介しながら、自分の山札を3枚引く。\
              相手は、好きな気持ちが伝わったなら、「いいね！」と言ってもよい。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(3),
            })
            .into())
        },
    },
    // 全体 好きな歌を歌いながら、自分の山札を{n}枚引く。相手は、その歌が上手だと思ったら、はくしゅをしてもよい。（値 3）
    Entry {
        key: "好きな歌を歌いながら、自分の山札を3枚引く。\
              相手は、その歌が上手だと思ったら、はくしゅをしてもよい。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(3),
            })
            .into())
        },
    },
    // 全体 対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、このカードをHP{n}の{type}タイプのたねポケモンとして、ウラにして場に出してよい。（このカードは、対戦準備以外では場に出せない。）自分の番の中でなら、場に出ているこのカードをトラッシュできる。このカードは、特殊状態にならず、にげられない。このカードがきぜつしても、相手はサイドをとれない。（値 120、無色）
    Entry {
        key: "対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、\
              このカードをHP120の無色タイプのたねポケモンとして、\
              ウラにして場に出してよい。（このカードは、対戦準備以外では場に出せない。\
              ）自分の番の中でなら、場に出ているこのカードをトラッシュできる。\
              このカードは、特殊状態にならず、にげられない。\
              このカードがきぜつしても、相手はサイドをとれない。",
        build: |_| {
            Ok(TrainerText::Fossil(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoCondition(ConditionImmunity::All),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any),
                ),
                Passive::new(Recipients::This, ContinuousEffect::OnlyInSetup),
            ]))
        },
    },
    // 句 {type}エネルギーがついているおたがいのポケモン全員の弱点は、すべてなくなる。（値 悪）
    Entry {
        key: "悪エネルギーがついているおたがいのポケモン全員の弱点は、すべてなくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).with_energy(
                    EnergyFilter::AtLeast {
                        energy_type: EnergyType::Darkness,
                        count: 1,
                    },
                )),
                ContinuousEffect::NoWeakness,
            )]
            .into())
        },
    },
    // 規則 このカードは、自分の手札を{n}枚トラッシュしなければ使えない。（値 2）
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、自分の「カスミのポケモン」）
    Entry {
        key: "手札からカードを2枚選んでトラッシュしなければ、このカードは使えない。\
              「カスミのポケモン」が使うワザが対戦ポケモンにダメージを与える時、\
              この番だけ、そのダメージは「+20」される。\
              （控えポケモンへのダメージは、そのまま）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .tagged(TagFilter::With(owned_by("カスミ")?)),
                ),
                effect: ContinuousEffect::DamageToOpponentsActive(20),
                duration: Duration::ThisTurn,
                per: None,
            })
            .cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            })
            .into())
        },
    },
    // 句 次の相手の番、相手のどくのポケモンは、にげられない。
    // 規則 注記 （新しくどくにしたポケモンもふくむ。）
    Entry {
        key: "次の相手の番、相手のどくのポケモンは、にげられない。\
              （新しくどくにしたポケモンもふくむ。）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::Opponent,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any)
                        .in_state(FieldState::InCondition(SpecialCondition::Poisoned)),
                ),
                effect: ContinuousEffect::Cannot(PokemonAction::Retreat),
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 次の相手の番、{field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、自分のポケモン全員）
    // 規則 注記 （新しく場に出したポケモンもふくむ。）
    Entry {
        key: "次の相手の番、自分のポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-30」される。\
              （新しく場に出したポケモンもふくむ。）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                effect: ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::OpponentsPokemon,
                },
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 次の相手の番、{field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 30、自分の鋼ポケモン全員）
    // 規則 注記 （新しく場に出したポケモンもふくむ。）
    Entry {
        key: "次の相手の番、自分の鋼ポケモン全員が、\
              相手のポケモンから受けるワザのダメージは「-30」される。\
              （新しく場に出したポケモンもふくむ。）",
        build: |_| {
            Ok(UseEffect::new(Effect::ApplyContinuousToPlayer {
                player: PlayerSpec::You,
                recipients: Recipients::Field(
                    FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Metal),
                ),
                effect: ContinuousEffect::DamageTaken {
                    amount: -30,
                    when: DamageCondition::OpponentsPokemon,
                },
                duration: Duration::OpponentsNextTurn,
                per: None,
            })
            .into())
        },
    },
    // 句 残りHPが「{n}」以下の自分のポケモン{n}匹のHPを、すべて回復する。（値 30、1）
    Entry {
        key: "残りHPが「30」以下の自分のポケモン1匹のHPを、すべて回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        remaining_hp: Some((Cmp::Le, Hp(30))),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::DamageCounters(Target::Chosen(Var(0))), n(10)),
                },
            ]))
            .into())
        },
    },
    // 句 残りHPが「{n}」以下の自分のポケモン{n}匹のHPを「{n}」回復する。（値 30、1、120）
    Entry {
        key: "残りHPが「30」以下の自分のポケモン1匹のHPを「120」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        remaining_hp: Some((Cmp::Le, Hp(30))),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(120),
                },
            ]))
            .into())
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 50、水エネルギーがついているポケモン）
    Entry {
        key: "水エネルギーがついている自分のポケモン全員のHPを、\
              それぞれ「50」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Water,
                            count: 1,
                        }),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(50),
                },
            ]))
            .into())
        },
    },
    // 句 相手のトラッシュからたねポケモンを{n}枚選び、相手のベンチに出す。（値 1）
    Entry {
        key: "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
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
            ))
            .into())
        },
    },
    // 句 相手のトラッシュにある好きなカードを{n}枚、相手に見せて、相手の山札の下にもどす。（値 1）
    Entry {
        key: "相手のトラッシュにある好きなカードを1枚、相手に見せてから、\
              相手の山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::MoveCardsRevealed {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ]))
            .into())
        },
    },
    // 句 相手のトラッシュにある好きなカードを{n}枚、相手の手札にもどす。（値 1）
    Entry {
        key: "相手のトラッシュにある好きなカードを1枚、相手の手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 {who}についているエネルギーを{n}個選び、トラッシュする。（値 1、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::discard_energy(
                Target::Active(PlayerSpec::Opponent),
                Selection::Units(n(1)),
                Var(0),
            ))
            .into())
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の山札の上にもどす。（値 1）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、\
              相手の山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 相手のバトルポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    // 規則 その後、 ＋ 句 自分の手札から{cards}を{n}枚選び、バトルポケモンにつける。（値 1、エネルギー）
    Entry {
        key: "相手のバトルポケモンについているエネルギーを1個選び、\
              相手の手札にもどす。\
              その後、自分の手札からエネルギーを1枚選び、バトルポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(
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
                ])
                .and_then(Effect::seq([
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
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            )
            .into())
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 どく、こんらん）
    Entry {
        key: "相手のバトルポケモンをどくとこんらんにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Poisoned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ]))
            .into())
        },
    },
    // 句 {who}を{condition}にする。（値 どく、相手のバトルポケモン）
    // 規則 コインを1回投げオモテなら、 ＋ 句 {who}を{condition}にする。（値 ねむり、相手のバトルポケモン）
    Entry {
        key: "相手のバトルポケモンをどくにする。\
              コインを1回投げオモテなら、さらにそのポケモンをねむりにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                            SpecialCondition::Asleep,
                        ),
                    ),
                ]),
            ]))
            .into())
        },
    },
    // 句 相手のバトルポケモンを{condition}と{condition}にする。（値 やけど、こんらん）
    Entry {
        key: "相手のバトルポケモンをやけどとこんらんにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Burned,
                ),
                Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                ),
            ]))
            .into())
        },
    },
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(UseEffect::new(Effect::switch_opponent_active(Var(0))).into()),
    },
    // 句 相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。（値 1、M進化ポケモン）
    Entry {
        key: "相手のベンチのM進化ポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::MegaEvolution),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::Opponent,
                    with: Var(0),
                    receiver: SwitchReceiver::Benched,
                },
            ]))
            .into())
        },
    },
    // 句 {count}ぶん、自分の山札を引く。（値 相手のベンチの「ポケモンV」の数）
    Entry {
        key: "相手のベンチの「ポケモンV」の数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::V),
                },
            })
            .into())
        },
    },
    // 句 {count}ぶん、自分の山札を引く。（値 相手のベンチのたねポケモンの数）
    Entry {
        key: "相手のベンチのたねポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                },
            })
            .into())
        },
    },
    // 句 相手のベンチの{kind}を{n}匹選び、バトルポケモンと入れ替える。（値 1、たねポケモン）
    // 規則 その後、 ＋ 句 新しく出てきたポケモンを{condition}にする。（値 こんらん）
    Entry {
        key: "相手のベンチのたねポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、新しく出てきたポケモンをこんらんにする。",
        build: |_| {
            Ok(UseEffect::new(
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
                ])
                .and_then(Effect::apply_condition(
                    Target::Active(PlayerSpec::Opponent),
                    SpecialCondition::Confused,
                )),
            )
            .into())
        },
    },
    // 句 相手のベンチの残りHPが「{n}」以下のポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 50、1）
    Entry {
        key: "相手のベンチの残りHPが「50」以下のポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::Opponent),
                    filter: PokemonFilter::RemainingHpAtMost(Hp(50)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Switch {
                    player: PlayerSpec::Opponent,
                    with: Var(0),
                    receiver: SwitchReceiver::Benched,
                },
            ]))
            .into())
        },
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| Ok(UseEffect::new(Effect::gust_opponent(Var(0))).into()),
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    // 規則 その後、 ＋ 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              その後、自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::gust_opponent(Var(0)).and_then(Effect::switch_own_active(Var(1))),
            )
            .into())
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、特殊エネルギー）
    Entry {
        key: "相手のポケモンについている特殊エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 全体 相手のポケモンを1匹選び、そのポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を{n}枚ずつトラッシュする。（値 1）
    Entry {
        key: "相手のポケモンを1匹選び、\
              そのポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を1枚ず\
              つトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithToolOrSpecialEnergy,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::Chosen(Var(0))),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Chosen(Var(0))),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
                    selection: Selection::Exactly(n(1)),
                    store: Var(2),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
                Effect::MoveCards {
                    cards: Var(2),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 全体 相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」と、場に出ている「スタジアム」を、すべてトラッシュする。
    Entry {
        key: "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」と\
              、場に出ている「スタジアム」を、すべてトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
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
                ]),
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
            ]))
            .into())
        },
    },
    // 句 相手のポケモン全員についている特殊エネルギーをそれぞれ{n}個ずつ選び、トラッシュする。（値 1）
    Entry {
        key: "相手のポケモン全員についている特殊エネルギーをそれぞれ1個ずつ選び、\
              トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::Any,
                    store: Var(0),
                },
                Effect::ForEachPokemon {
                    pokemon: Var(0),
                    each: Var(1),
                    body: Box::new(Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Attached(Target::Chosen(Var(1))),
                            filter: CardFilter::AllOf(vec![
                                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                                CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                            ]),
                            selection: Selection::Units(n(1)),
                            store: Var(2),
                        },
                        Effect::MoveCards {
                            cards: Var(2),
                            to: Destination::Discard,
                        },
                    ])),
                },
            ]))
            .into())
        },
    },
    // 句 {count}ぶん、自分の山札を引く。（値 相手の場の「メガシンカex」の数）
    Entry {
        key: "相手の場の「メガシンカex」の数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::Opponent),
                    filter: PokemonFilter::WithTag(CardTag::MegaEx),
                },
            })
            .into())
        },
    },
    // 全体 相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から1枚、ロストゾーンに置く。
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場\
              に出ている「スタジアム」の中から1枚、ロストゾーンに置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::And(vec![
                    Cond::Or(vec![
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                    ]),
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::If {
                            cond: Cond::And(vec![
                                Cond::Compare(
                                    Expr::CardsMatching {
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
                                        filter: CardFilter::Any,
                                    },
                                    Cmp::Ge,
                                    n(1),
                                ),
                                Cond::Compare(
                                    Expr::CardsMatching {
                                        from: CardSource::Attached(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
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
                            ]),
                            then: Box::new(Effect::ChooseOne {
                                chooser: PlayerSpec::You,
                                options: vec![
                                    Effect::seq([
                                        Effect::ChooseCards {
                                            chooser: PlayerSpec::You,
                                            from: CardSource::Tools(Target::Field(
                                                PlayerSpec::Opponent,
                                            )),
                                            filter: CardFilter::Any,
                                            selection: Selection::Exactly(n(1)),
                                            store: Var(0),
                                        },
                                        Effect::MoveCards {
                                            cards: Var(0),
                                            to: Destination::LostZone,
                                        },
                                    ]),
                                    Effect::seq([
                                        Effect::ChooseCards {
                                            chooser: PlayerSpec::You,
                                            from: CardSource::Attached(Target::Field(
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
                                            store: Var(1),
                                        },
                                        Effect::MoveCards {
                                            cards: Var(1),
                                            to: Destination::LostZone,
                                        },
                                    ]),
                                ],
                            }),
                            otherwise: Some(Box::new(Effect::If {
                                cond: Cond::Compare(
                                    Expr::CardsMatching {
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
                                        filter: CardFilter::Any,
                                    },
                                    Cmp::Ge,
                                    n(1),
                                ),
                                then: Box::new(Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
                                        filter: CardFilter::Any,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(0),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(0),
                                        to: Destination::LostZone,
                                    },
                                ])),
                                otherwise: Some(Box::new(Effect::when(
                                    Cond::Compare(
                                        Expr::CardsMatching {
                                            from: CardSource::Attached(Target::Field(
                                                PlayerSpec::Opponent,
                                            )),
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
                                    Effect::seq([
                                        Effect::ChooseCards {
                                            chooser: PlayerSpec::You,
                                            from: CardSource::Attached(Target::Field(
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
                                            store: Var(1),
                                        },
                                        Effect::MoveCards {
                                            cards: Var(1),
                                            to: Destination::LostZone,
                                        },
                                    ]),
                                ))),
                            })),
                        },
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::LostZone,
                            },
                        ]),
                    ],
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::Or(vec![
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                                filter: CardFilter::Any,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                    ]),
                    then: Box::new(Effect::If {
                        cond: Cond::And(vec![
                            Cond::Compare(
                                Expr::CardsMatching {
                                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                                    filter: CardFilter::Any,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                            Cond::Compare(
                                Expr::CardsMatching {
                                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                        ]),
                        then: Box::new(Effect::ChooseOne {
                            chooser: PlayerSpec::You,
                            options: vec![
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Tools(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
                                        filter: CardFilter::Any,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(0),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(0),
                                        to: Destination::LostZone,
                                    },
                                ]),
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Attached(Target::Field(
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
                                        store: Var(1),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(1),
                                        to: Destination::LostZone,
                                    },
                                ]),
                            ],
                        }),
                        otherwise: Some(Box::new(Effect::If {
                            cond: Cond::Compare(
                                Expr::CardsMatching {
                                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                                    filter: CardFilter::Any,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                            then: Box::new(Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                                    filter: CardFilter::Any,
                                    selection: Selection::Exactly(n(1)),
                                    store: Var(0),
                                },
                                Effect::MoveCards {
                                    cards: Var(0),
                                    to: Destination::LostZone,
                                },
                            ])),
                            otherwise: Some(Box::new(Effect::when(
                                Cond::Compare(
                                    Expr::CardsMatching {
                                        from: CardSource::Attached(Target::Field(
                                            PlayerSpec::Opponent,
                                        )),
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
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Attached(Target::Field(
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
                                        store: Var(1),
                                    },
                                    Effect::MoveCards {
                                        cards: Var(1),
                                        to: Destination::LostZone,
                                    },
                                ]),
                            ))),
                        })),
                    }),
                    otherwise: Some(Box::new(Effect::when(
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Stadium,
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::MoveCards {
                                cards: Var(2),
                                to: Destination::LostZone,
                            },
                        ]),
                    ))),
                })),
            })
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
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
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 句 相手の場のポケモンについている「ポケモンのどうぐ」を、すべてトラッシュする。
    Entry {
        key: "相手の場のポケモンについている「ポケモンのどうぐ」をすべてトラッシュする\
              。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectCards {
                    from: CardSource::Tools(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 句 相手の場のポケモンについている「特殊エネルギー」と場に出ているスタジアムを1枚ずつ選び、トラッシュする。
    Entry {
        key: "相手の場のポケモンについている「特殊エネルギー」と場に出ている「スタジア\
              ム」を1枚ずつ選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 相手の場のポケモンについているエネルギーを{n}個選び、相手の手札にもどす。（値 1）
    Entry {
        key: "相手の場のポケモンについているエネルギーを1個選び、相手の手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::Opponent)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、特殊エネルギー）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを1個選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 相手の場のポケモンについている特殊エネルギーを{n}個選び、相手の山札の下にもどす。（値 1）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを1個選び、\
              相手の山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ]))
            .into())
        },
    },
    // 句 相手の場のポケモンについている{energy}を{n}個選び、トラッシュする。（値 1、特殊エネルギー）
    Entry {
        key: "相手の場のポケモンについている特殊エネルギーを、1個トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 全体 相手の山札を上から{n}枚見て、その中から好きなカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。（値 3）
    Entry {
        key: "相手の山札を上から3枚見て、その中から好きなカードを1枚選ぶ。\
              残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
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
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
            ]))
            .when(Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::Any,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 相手の山札を上から{n}枚オモテにして、その中からたねポケモンを好きなだけ選び、相手のベンチに出す。残りのカードは山札にもどして切る。（値 5）
    Entry {
        key: "相手の山札を上から5枚オモテにして、\
              その中からたねポケモンを好きなだけ選び、相手のベンチに出す。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .when(Cond::Compare(
                Expr::BenchRoom(PlayerSpec::Opponent),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 相手の山札を上から{n}枚見て、その中からグッズを好きなだけ選び、トラッシュする。残りのカードは山札にもどして切る。（値 5）
    Entry {
        key: "相手の山札を上から5枚見て、その中からグッズを好きなだけ選び、\
              トラッシュする。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(5),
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
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚まで選び、トラッシュする。（値 2、「ポケモンのどうぐ」「スタジアム」「特殊エネルギー」）
    Entry {
        key: "相手の手札を見て、\
              その中から「ポケモンのどうぐ」「スタジアム」「特殊エネルギー」を2枚まで\
              選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::AnyOf(vec![
                        CardFilter::Trainer(TrainerKind::Tool),
                        CardFilter::Trainer(TrainerKind::Stadium),
                        CardFilter::AllOf(vec![
                            CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                CardFilter::Pokemon,
                                CardFilter::AnyTrainer,
                            ]))),
                            CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                        ]),
                    ]),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 全体 相手の手札を見て、その中からたねポケモンを1枚選び、相手のベンチに出す。その後、そのポケモンをバトルポケモンと入れ替える。
    Entry {
        key: "相手の手札を見て、その中からたねポケモンを1枚選び、相手のベンチに出す。\
              その後、そのポケモンをバトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Bench(PlayerSpec::Opponent),
                    store: Var(0),
                },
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
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Bench,
                        },
                    ]),
                )
                .and_then(Effect::seq([
                    Effect::CollectPokemonMatching {
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Other(Var(0)),
                        store: Var(2),
                    },
                    Effect::Switch {
                        player: PlayerSpec::Opponent,
                        with: Var(2),
                        receiver: SwitchReceiver::Benched,
                    },
                ])),
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、エネルギー）
    Entry {
        key: "相手の手札を見て、その中からエネルギーを1枚選び、\
              相手の山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚まで選び、トラッシュする。（値 2、グッズ）
    Entry {
        key: "相手の手札を見て、その中からグッズを2枚まで選び、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、ポケモン）
    Entry {
        key: "相手の手札を見て、その中からポケモンを1枚選び、相手の山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckBottom,
                },
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、相手の山札の下にもどす。（値 1、好きなカード）
    // 規則 その後、 ＋ 句 相手はのぞむなら、山札を{n}枚引く。（値 1）
    Entry {
        key: "相手の手札を見て、その中から好きなカードを1枚選び、\
              相手の山札の下にもどす。その後、相手はのぞむなら、山札を1枚引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                        to: Destination::DeckBottom,
                    },
                ])
                .and_then(Effect::Optional {
                    chooser: PlayerSpec::Opponent,
                    effect: Box::new(Effect::Draw {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                    }),
                }),
            )
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を{n}枚選び、トラッシュする。（値 2、エネルギー）
    Entry {
        key: "相手の手札を見て、その中にあるエネルギーを、2枚トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                        filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        selection: Selection::Exactly(n(2)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数×{n}枚ぶん、自分の山札を引く。（値 2、サポート）
    Entry {
        key: "相手の手札を見て、その中にあるサポートの枚数×2枚ぶん、\
              自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(
                        Expr::CountOf(Var(0), CardFilter::Trainer(TrainerKind::Supporter)),
                        n(2),
                    ),
                },
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数ぶん、自分の山札を引く。（値 トレーナーズ）
    Entry {
        key: "相手の手札を見て、その中にあるトレーナーズの枚数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::CountOf(Var(0), CardFilter::AnyTrainer),
                },
            ]))
            .into())
        },
    },
    // 句 相手の手札を見て、その中にある{cards}の枚数ぶん、自分の山札を引く。（値 ポケモン）
    Entry {
        key: "相手の手札を見て、その中にあるポケモンの枚数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::CountOf(Var(0), CardFilter::Pokemon),
                },
            ]))
            .into())
        },
    },
    // 全体 相手の手札を見て、その中の「グッズ」をすべて相手の山札にもどし、山札を切る。その後、もどしたカードの枚数ぶん、このカードの持ち主は山札を引く。
    Entry {
        key: "相手の手札を見て、その中の「グッズ」をすべて相手の山札にもどし、\
              山札を切る。\
              その後、もどしたカードの枚数ぶん、このカードの持ち主は山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Item),
                    store: Var(1),
                },
                Effect::SetNumber {
                    value: Expr::Count(Var(1)),
                    store: Var(2),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::Opponent,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Count(Var(2)),
                },
            ]))
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 句 相手の手札を見て、その中から{cards}を好きなだけ選び、相手のベンチに出す。（値 たねポケモン）
    Entry {
        key: "相手の手札を見て、その中のたねポケモンを好きなだけ選び、\
              相手のベンチに出す。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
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
            ))
            .into())
        },
    },
    // 句 相手の手札を見る。
    Entry {
        key: "相手の手札を見る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            .into())
        },
    },
    // 句 相手の手札を見る。
    // 規則 その後、 ＋ 句 相手の山札を上から{n}枚見て、もとにもどす。（値 1）
    Entry {
        key: "相手の手札を見る。その後、相手の山札を上から1枚見て、もとにもどす。",
        build: |_| {
            Ok(UseEffect::new(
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
                ])
                .and_then(Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                }),
            )
            .into())
        },
    },
    // 全体 相手の手札を見る。のぞむなら、その中からサポートを1枚選び、そのサポートの効果を、このカードの効果として使う。
    Entry {
        key: "相手の手札を見る。\
              のぞむなら、その中からサポートを1枚選び、そのサポートの効果を、\
              このカードの効果として使う。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                        Expr::SelectableCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::Opponent,
                                zone: CardZone::Hand,
                            },
                            filter: CardFilter::Trainer(TrainerKind::Supporter),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    optional(Effect::seq([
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
                        Effect::UseTrainerEffect(Var(1)),
                    ])),
                ),
            ]))
            .into())
        },
    },
    // 句 相手の手札を見る。
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "相手の手札を見る。自分の山札を2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
            ]))
            .into())
        },
    },
    // 句 相手の手札を見る。
    // 句 自分の手札を好きなだけトラッシュし、その枚数ぶん、自分の山札を引く。
    Entry {
        key: "相手の手札を見る。\
              自分の手札を好きなだけトラッシュし、トラッシュした枚数ぶん、\
              自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: Expr::Count(Var(1)),
                    },
                ]),
            ]))
            .into())
        },
    },
    // 全体 相手の番の終わりに、このカードをつけているたねポケモンのHPを「{n}」回復する。（値 20）
    Entry {
        key: "相手の番の終わりに、\
              このカードをつけているたねポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Opponent),
                effect: Effect::when(
                    Cond::Matches(Target::This, PokemonFilter::OfStage(Stage::Basic)),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(20),
                    },
                ),
            }
            .into())
        },
    },
    // 句 相手は相手自身の手札を、{n}枚になるようにトラッシュする。（値 3）
    Entry {
        key: "相手は相手自身の手札を、3枚になるようにトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                        n(3),
                    )),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は山札を{n}枚引く。（値 4）
    Entry {
        key: "相手は相手自身の手札をすべて山札にもどし、山札を切る。\
              その後、相手は山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: n(4),
                }),
            )
            .into())
        },
    },
    // 句 相手は相手自身の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 相手は相手自身のサイドの残り枚数ぶん、山札を引く。
    Entry {
        key: "相手は相手自身の手札をすべて山札にもどして切る。\
              その後、相手は相手自身のサイドの残り枚数ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::Opponent,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::Opponent,
                    count: Expr::PrizesRemaining(PlayerSpec::Opponent),
                }),
            )
            .into())
        },
    },
    // 全体 相手は相手自身の手札を数えたあと、すべてウラにして切り、山札の下にもどす。その後、相手はもどした枚数ぶん、山札を引く。
    Entry {
        key: "相手は相手自身の手札を数えたあと、すべてウラにして切り、\
              山札の下にもどす。その後、相手はもどした枚数ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
                    count: Expr::Count(Var(0)),
                }),
            )
            .into())
        },
    },
    // 句 自分の{kind}を{n}匹まで選び、HPをそれぞれ「{n}」回復する。（値 2、60、「れんげき」のポケモン）
    Entry {
        key: "自分の「れんげき」のポケモンを2匹まで選び、\
              HPをそれぞれ「60」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::DamagedWithTag(CardTag::RapidStrike),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(60),
                },
            ]))
            .into())
        },
    },
    // 句 自分の{kind}を{n}匹まで選び、山札から「{card_name}」を1枚ずつつける。（値 2、「フュージョン」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の「フュージョン」のポケモンを2匹まで選び、\
              山札から「{card_name}」を1枚ずつつける。そして山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::FusionStrike),
                ),
                Effect::seq([
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::WithTag(CardTag::FusionStrike),
                            selection: Selection::UpTo(n(2)),
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::SameName(p.card(0)?),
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
            ))
            .into())
        },
    },
    // 句 自分の「メガシンカex」{n}匹のHPを、すべて回復する。（値 1）
    // 規則 その後、 ＋ 句 回復したポケモンについているエネルギーを、すべて手札にもどす。
    Entry {
        key: "自分の「メガシンカex」1匹のHPを、すべて回復する。\
              その後、回復したポケモンについているエネルギーを、すべて手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::DamagedWithTag(CardTag::MegaEx),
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
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 自分の「古代」のポケモンを2匹まで選び、トラッシュから基本エネルギーを1枚ずつつける。その後、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の「古代」のポケモンを2匹まで選び、\
              トラッシュから基本エネルギーを1枚ずつつける。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::WithTag(CardTag::Ancient),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(1)),
                            store: Var(3),
                        },
                        Effect::AttachEnergy {
                            cards: Var(3),
                            to: Target::Chosen(Var(0)),
                        },
                    ]),
                    Effect::when(
                        Cond::Compare(
                            Expr::CardsMatching {
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Discard,
                                },
                                filter: CardFilter::BasicEnergy,
                            },
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OtherWithTag(Var(0), CardTag::Ancient),
                                selection: Selection::UpTo(n(1)),
                                store: Var(1),
                            },
                            Effect::when(
                                Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                                Effect::seq([
                                    Effect::ChooseCards {
                                        chooser: PlayerSpec::You,
                                        from: CardSource::Zone {
                                            player: PlayerSpec::You,
                                            zone: CardZone::Discard,
                                        },
                                        filter: CardFilter::BasicEnergy,
                                        selection: Selection::Exactly(n(1)),
                                        store: Var(2),
                                    },
                                    Effect::AttachEnergy {
                                        cards: Var(2),
                                        to: Target::Chosen(Var(1)),
                                    },
                                ]),
                            ),
                        ]),
                    ),
                ])
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            )
            .into())
        },
    },
    // 句 自分の{kind}全員に、トラッシュから{cards}を1枚ずつつける。（値 「未来」のポケモン、基本エネルギー）
    Entry {
        key: "自分の「未来」のポケモン全員に、\
              トラッシュから基本エネルギーを1枚ずつつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::WithTag(CardTag::Future),
                    }),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::Future),
                    selection: Selection::Exactly(Expr::Count(Var(0))),
                    store: Var(1),
                },
                Effect::AttachEnergyToEach {
                    cards: Var(0),
                    to: Var(1),
                },
            ]))
            .into())
        },
    },
    // 句 自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。
    // 規則 注記 （最初の自分の番や、出したばかりのポケモンには使えない。）
    Entry {
        key: "自分のたねポケモン1匹から進化する1進化の上の2進化ポケモンを、\
              手札から1枚選び、そのたねポケモンにのせて進化させる。\
              ［最初の自分の番と、この番出したばかりのたねポケモンには使えない。］",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SkipsStage1,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SkipsStage1Into(Var(0)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Evolve {
                    card: Var(0),
                    pokemon: Var(1),
                },
            ]))
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。（値 40、ポケモン）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              このカードをつけているポケモンが、\
              相手のポケモンから受けるワザのダメージは「-40」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageTaken {
                        amount: -40,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )
                .only_while(PassiveCondition::MorePrizesRemaining),
            ]
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 このカードをつけている{holder}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。（値 1、ポケモン）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              このカードをつけているポケモンがワザを使うためのエネルギーは、\
              無色エネルギー1個ぶん少なくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1))
                    .only_while(PassiveCondition::MorePrizesRemaining),
            ]
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 30、ポケモン）
    Entry {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、\
              このカードをつけているポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+30」される。",
        build: |_| {
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::DamageToOpponentsActive(30),
                )
                .only_while(PassiveCondition::MorePrizesRemaining),
            ]
            .into())
        },
    },
    // 規則 〜なら、：自分のサイドの残り枚数が、相手のサイドの残り枚数より多い ＋ 句 このカードをつけている{holder}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。（値 1、ポケモン）
    Entry {
        key: "自分のサイドの残り枚数が、相手より多いなら、\
              このカードをつけているポケモンが使うワザに必要なエネルギーは、\
              無色エネルギー1個ぶん少なくなる。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::AttackCost(-1))
                    .only_while(PassiveCondition::MorePrizesRemaining),
            ]
            .into())
        },
    },
    // 全体 自分のサイドを{n}枚まで選び、手札に加える。その後、手札から、加えた枚数ぶんのカードを選び、ウラにしてサイドとして置く。（値 3）
    Entry {
        key: "自分のサイドを3枚まで選び、手札に加える。\
              その後、手札から、加えた枚数ぶんのカードを選び、\
              ウラにしてサイドとして置く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ChoosePrizes {
                        up_to: 3,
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
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(Expr::Count(Var(0))),
                        store: Var(1),
                    },
                    Effect::PutInPrizes { cards: Var(1) },
                ])),
            )
            .into())
        },
    },
    // 全体 自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）
    Entry {
        key: "自分のサイドをすべてオモテにする。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_| {
            Ok(UseEffect::new(Effect::Repeat {
                times: Expr::FaceDownPrizes(PlayerSpec::You),
                body: Box::new(Effect::seq([
                    Effect::ChooseFaceDownPrize {
                        player: PlayerSpec::You,
                        store: Var(0),
                    },
                    Effect::ShowPrize {
                        prize: Var(0),
                        face_up: true,
                    },
                ])),
            })
            .when(Cond::Compare(
                Expr::FaceDownPrizes(PlayerSpec::You),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分のサイドを数えたあと、すべてウラにして切り、山札の下にもどす。その後、もどした枚数ぶん、山札を上からサイドとして置く。
    Entry {
        key: "自分のサイドを数えたあと、すべてウラにして切り、山札の下にもどす。\
              その後、もどした枚数ぶん、山札を上からサイドとして置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::ReplacePrizes {
                player: PlayerSpec::You,
            })
            .into())
        },
    },
    // 句 自分のトラッシュからHPが「{n}」以下のポケモンを{n}枚まで選び、相手に見せて、手札に加える。（値 90、2）
    Entry {
        key: "自分のトラッシュからHPが「90」以下のポケモンを2枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![CardFilter::Pokemon, CardFilter::HpAtMost(Hp(90))]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュから、名前に「オーガポン」とつく「ポケモンex」を1枚選び、自分の場の、名前に「オーガポン」とつく「ポケモンex」1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。
    Entry {
        key: "自分のトラッシュから、\
              名前に「オーガポン」とつく「ポケモンex」を1枚選び、自分の場の、\
              名前に「オーガポン」とつく「ポケモンex」1匹と入れ替える（ついているカ\
              ード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              入れ替えたポケモンはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::PokemonWithTag(CardTag::Ex),
                        CardFilter::NameContains(name_part("オーガポン")?),
                    ]),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        name_part: Some(name_part("オーガポン")?),
                        tag: Some(CardTag::Ex),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ReplaceCard {
                    card: Var(0),
                    pokemon: Target::Chosen(Var(1)),
                },
            ]))
            .when(Cond::And(vec![
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::AllOf(PokemonTraits {
                        name_part: Some(name_part("オーガポン")?),
                        tag: Some(CardTag::Ex),
                        ..PokemonTraits::default()
                    }),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::PokemonWithTag(CardTag::Ex),
                            CardFilter::NameContains(name_part("オーガポン")?),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、、名前に「ヒスイ」とつくポケモン）
    Entry {
        key: "自分のトラッシュから、名前に「ヒスイ」とつくポケモンを3枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::NameContains(name_part("ヒスイ")?),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュから「{card_name}」「{card_name}」「{card_name}」を合計{n}枚選び、相手に見せてから、手札に加える。（値 2）
    Entry {
        key: "自分のトラッシュから「{card_name}」「{card_name}」\
              「{card_name}」を合計2枚選び、相手に見せてから、\
              手札に加える。",
        build: |p| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::SameName(p.card(0)?),
                    CardFilter::SameName(p.card(1)?),
                    CardFilter::SameName(p.card(2)?),
                ]),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから「{card_name}」を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 2）
    Entry {
        key: "自分のトラッシュから「{card_name}」を2枚まで選び、\
              相手に見せて、山札にもどして切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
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
            .into())
        },
    },
    // 句 自分のトラッシュから「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    Entry {
        key: "自分のトラッシュから「{card_name}」を2枚まで選び、\
              相手に見せて、手札に加える。",
        build: |p| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「いちげき」のサポート）
    Entry {
        key: "自分のトラッシュから「いちげき」のサポートを1枚選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![
                    CardFilter::Trainer(TrainerKind::Supporter),
                    CardFilter::WithTag(CardTag::SingleStrike),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「プラズマ団」のカード）
    Entry {
        key: "自分のトラッシュから「プラズマ団」のカードを1枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::WithTag(CardTag::TeamPlasma),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{each}を、それぞれ{n}枚まで選び、相手に見せて、山札にもどして切る。（値 1、「ポケモン」と「ポケモンのどうぐ」と「スタジアム」と「エネルギー」）
    Entry {
        key: "自分のトラッシュから「ポケモン」と「ポケモンのどうぐ」と「スタジアム」と\
              「エネルギー」を、それぞれ1枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Between(
                        Expr::Holds(Box::new(Cond::And(vec![
                            Cond::Not(Box::new(Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Trainer(TrainerKind::Tool),
                                },
                                Cmp::Ge,
                                n(1),
                            ))),
                            Cond::Not(Box::new(Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Trainer(TrainerKind::Stadium),
                                },
                                Cmp::Ge,
                                n(1),
                            ))),
                            Cond::Not(Box::new(Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                },
                                Cmp::Ge,
                                n(1),
                            ))),
                        ]))),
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
                    filter: CardFilter::Trainer(TrainerKind::Tool),
                    selection: Selection::Between(
                        Expr::Holds(Box::new(Cond::And(vec![
                            Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)))),
                            Cond::Not(Box::new(Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Trainer(TrainerKind::Stadium),
                                },
                                Cmp::Ge,
                                n(1),
                            ))),
                            Cond::Not(Box::new(Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                },
                                Cmp::Ge,
                                n(1),
                            ))),
                        ]))),
                        n(1),
                    ),
                    store: Var(1),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Stadium),
                    selection: Selection::Between(
                        Expr::Holds(Box::new(Cond::And(vec![
                            Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)))),
                            Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)))),
                            Cond::Not(Box::new(Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                        CardFilter::Pokemon,
                                        CardFilter::AnyTrainer,
                                    ]))),
                                },
                                Cmp::Ge,
                                n(1),
                            ))),
                        ]))),
                        n(1),
                    ),
                    store: Var(2),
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
                    selection: Selection::Between(
                        Expr::Holds(Box::new(Cond::And(vec![
                            Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)))),
                            Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)))),
                            Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)))),
                        ]))),
                        n(1),
                    ),
                    store: Var(3),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: Var(2),
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: Var(3),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Or(vec![
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                        Cond::Compare(Expr::Count(Var(2)), Cmp::Ge, n(1)),
                        Cond::Compare(Expr::Count(Var(3)), Cmp::Ge, n(1)),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 3、「ポケモンのどうぐ」）
    Entry {
        key: "自分のトラッシュから「ポケモンのどうぐ」を3枚選び、相手に見せてから、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Tool),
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
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、「マグマ団」のポケモン）
    Entry {
        key: "自分のトラッシュから「マグマ団」のポケモンを3枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonWithTag(owned_by("マグマ団")?),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、「基本悪エネルギー」、ベンチの悪ポケモン）
    Entry {
        key: "自分のトラッシュから「基本悪エネルギー」を1枚選び、\
              ベンチの悪ポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Darkness),
                ),
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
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
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、「基本超エネルギー」、ベンチの超ポケモン）
    Entry {
        key: "自分のトラッシュから「基本超エネルギー」を1枚選び、\
              ベンチの超ポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Psychic),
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
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{to}{n}匹につける。（値 2、1、自分のトラッシュ、「基本鋼エネルギー」、自分の鋼ポケモン）
    Entry {
        key: "自分のトラッシュから「基本鋼エネルギー」を2枚まで選び、\
              自分の鋼ポケモン1匹につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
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
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Field(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Metal),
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
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    Entry {
        key: "自分のトラッシュからたねポケモンを1枚選び、ベンチに出す。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。
    Entry {
        key: "自分のトラッシュからたねポケモンを1枚選び、\
              自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊\
              状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ReplaceCard {
                    card: Var(0),
                    pokemon: Target::Chosen(Var(1)),
                },
            ]))
            .when(Cond::And(vec![
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfStage(Stage::Basic),
                ),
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
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、サポート）
    Entry {
        key: "自分のトラッシュからサポートを1枚選び、相手に見せてから、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 2、サポート）
    Entry {
        key: "自分のトラッシュからサポートを2枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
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
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、サポート）
    Entry {
        key: "自分のトラッシュからサポートを2枚まで選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュからトレーナーズを1枚選び、相手に見せて、手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。良くないなら、選んだカードをトラッシュにもどし、自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分のトラッシュからトレーナーズを1枚選び、相手に見せて、\
              手札に加えて良いかを相手にたずねる。\
              相手が良いなら、選んだカードを手札に加える。\
              良くないなら、選んだカードをトラッシュにもどし、自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyTrainer,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::ChooseOne {
                        chooser: PlayerSpec::Opponent,
                        options: vec![
                            Effect::MoveCards {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                            Effect::Draw {
                                player: PlayerSpec::You,
                                count: n(3),
                            },
                        ],
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュからポケモンとサポート（「{card_name}」をのぞく）を合計{n}枚まで選び、相手に見せて、山札にもどして切る。（値 3）
    Entry {
        key: "自分のトラッシュからポケモンとサポート（「{card_name}」をのぞ\
              く）を合計3枚まで選び、相手に見せて、山札にもどして切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::AllOf(vec![
                            CardFilter::Trainer(TrainerKind::Supporter),
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                    ]),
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
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、山札にもどして切る。（値 3、ポケモンと基本エネルギー）
    Entry {
        key: "自分のトラッシュからポケモンと基本エネルギーを合計3枚まで選び、\
              相手に見せて、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 5、ポケモンと基本エネルギー）
    Entry {
        key: "自分のトラッシュからポケモンと基本エネルギーを合計5枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]),
                Selection::UpTo(n(5)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚選び、相手に見せて、山札にもどして切る。（値 6、ポケモンと基本エネルギー）
    Entry {
        key: "自分のトラッシュからポケモンと基本エネルギーを合計6枚選び、\
              相手に見せてから、山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]),
                    selection: Selection::Exactly(n(6)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモンまたは基本エネルギー）
    Entry {
        key: "自分のトラッシュからポケモンまたは基本エネルギーを1枚選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札の上にもどす。（値 1、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを1枚選び、相手に見せてから、\
              山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::DeckTop,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚までと、{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 2、2、ポケモン、基本エネルギー）
    // 規則 注記 （ポケモンまたは基本エネルギーのどちらかだけでもよい。）
    Entry {
        key: "自分のトラッシュからポケモンを2枚までと、基本エネルギーを2枚まで選び、\
              相手に見せて、山札にもどして切る。\
              （ポケモンまたは基本エネルギーのどちらかだけでもよい。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Between(
                        Expr::Holds(Box::new(Cond::And(vec![Cond::Not(Box::new(
                            Cond::Compare(
                                Expr::SelectableCards {
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Discard,
                                    },
                                    filter: CardFilter::BasicEnergy,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ))]))),
                        n(2),
                    ),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Between(
                        Expr::Holds(Box::new(Cond::And(vec![Cond::Not(Box::new(
                            Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        ))]))),
                        n(2),
                    ),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Or(vec![
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    ]),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))
            .into())
        },
    },
    // 全体 自分のトラッシュからポケモンを{n}枚までと、基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。（ポケモンまたは基本エネルギーのどちらかだけでもよい。）（値 2、2）
    Entry {
        key: "自分のトラッシュからポケモンを2枚までと、基本エネルギーを2枚まで選び、\
              相手に見せて、手札に加える。\
              （ポケモンまたは基本エネルギーのどちらかだけでもよい。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::UpTo(n(2)),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(0),
                    to: Destination::Hand,
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 5、ポケモン）
    Entry {
        key: "自分のトラッシュからポケモンを5枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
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
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 5、ポケモン）
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 3）
    Entry {
        key: "自分のトラッシュからポケモンを5枚まで選び、相手に見せて、\
              山札にもどして切る。その後、山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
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
                ])
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            )
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 3、ポケモン（「ルールを持つポケモン」をのぞく）と基本エネルギー）
    Entry {
        key: "自分のトラッシュからポケモン（「ルールを持つポケモン」をのぞく）と基本エ\
              ネルギーを合計3枚まで選び、相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::AllOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                    ]),
                    CardFilter::BasicEnergy,
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、基本エネルギー、ベンチの「Nのポケモン」）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、\
              ベンチの「Nのポケモン」につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::WithTag(owned_by("N")?),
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
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::WithTag(owned_by("N")?),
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
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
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
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、基本エネルギー、自分のM進化ポケモン）
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、\
              自分のM進化ポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::MegaEvolution),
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
                                filter: PokemonFilter::WithTag(CardTag::MegaEvolution),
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
            .into())
        },
    },
    // 全体 自分のトラッシュから基本エネルギーを1枚選び、自分のバトル場にいる「アクア団」のポケモンにつける。
    Entry {
        key: "自分のトラッシュから基本エネルギーを1枚選び、\
              自分のバトル場にいる「アクア団」のポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    to: Target::Active(PlayerSpec::You),
                },
            ]))
            .when(Cond::And(vec![
                Cond::Matches(
                    Target::Active(PlayerSpec::You),
                    PokemonFilter::WithTag(owned_by("アクア団")?),
                ),
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                    },
                    Cmp::Ge,
                    n(1),
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュから基本エネルギーを{n}枚まで選び、自分の「ポケモンVMAX」1匹につける。その後、自分の手札をすべてトラッシュする。（値 2）
    Entry {
        key: "自分のトラッシュから基本エネルギーを2枚まで選び、\
              自分の「ポケモンVMAX」1匹につける。\
              その後、自分の手札をすべてトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::VMax),
                    ),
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
                                    filter: PokemonFilter::WithTag(CardTag::VMax),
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
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Any,
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Discard,
                    },
                ]),
            ]))
            .when(Cond::And(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergy,
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::VMax),
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 4、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを4枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::Exactly(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚まで選び、相手に見せて、山札にもどして切る。（値 5、基本エネルギー）
    Entry {
        key: "自分のトラッシュから基本エネルギーを5枚まで選び、相手に見せて、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、水エネルギー、自分の「ポケモンV」）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分のトラッシュから水エネルギーを1枚選び、\
              自分の「ポケモンV」につける。その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::V),
                    ),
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
                                    filter: PokemonFilter::WithTag(CardTag::V),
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
                    count: n(3),
                }),
            )
            .into())
        },
    },
    // 全体 自分のトラッシュから{type}ポケモンと「基本{type}エネルギー」をそれぞれ{n}枚まで選び、相手に見せて、山札にもどして切る。（値 水、水、3）
    Entry {
        key: "自分のトラッシュから水ポケモンと「基本水エネルギー」をそれぞれ3枚まで選\
              び、相手に見せて、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::PokemonOfType(EnergyType::Water),
                    selection: Selection::UpTo(n(3)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                    selection: Selection::UpTo(n(3)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Compare(add(Expr::Count(Var(0)), Expr::Count(Var(1))), Cmp::Ge, n(1)),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 4、水ポケモンと水エネルギー）
    Entry {
        key: "自分のトラッシュから水ポケモンと水エネルギーを合計4枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Water),
                    CardFilter::EnergyOf(EnergyType::Water),
                ]),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、自分の{kind}1匹につける。（値 2、炎エネルギー、炎ポケモン）
    Entry {
        key: "自分のトラッシュから炎エネルギーを2枚選び、\
              自分の炎ポケモン1匹につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Fire),
                ),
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
                                from: PokemonGroup::Field(PlayerSpec::You),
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
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 2、特殊エネルギー）
    Entry {
        key: "自分のトラッシュから特殊エネルギーを2枚選び、相手に見せてから、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        CardFilter::Not(Box::new(CardFilter::BasicEnergy)),
                    ]),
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
                        player: PlayerSpec::You,
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 2、草ポケモン）
    Entry {
        key: "自分のトラッシュから草ポケモンを2枚選び、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::PokemonOfType(EnergyType::Grass),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 4、超ポケモンと「基本超エネルギー」）
    Entry {
        key: "自分のトラッシュから超ポケモンと「基本超エネルギー」を合計4枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Psychic),
                    CardFilter::BasicEnergyOf(EnergyType::Psychic),
                ]),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、鋼エネルギー、ベンチの鋼ポケモン）
    Entry {
        key: "自分のトラッシュから鋼エネルギーを1枚選び、ベンチの鋼ポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Metal),
                ),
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
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Metal),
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
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 4、闘ポケモンと「基本闘エネルギー」）
    Entry {
        key: "自分のトラッシュから闘ポケモンと「基本闘エネルギー」を合計4枚まで選び、\
              相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Fighting),
                    CardFilter::BasicEnergyOf(EnergyType::Fighting),
                ]),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、、名前に「アローラ」とつくポケモン）
    Entry {
        key: "自分のトラッシュにある、名前に「アローラ」とつくポケモンを3枚、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::NameContains(name_part("アローラ")?),
                ]),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚選び、相手に見せて、手札に加える。（値 2、サポートとスタジアム）
    Entry {
        key: "自分のトラッシュにあるサポートとスタジアムを合計2枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::AnyOf(vec![
                    CardFilter::Trainer(TrainerKind::Supporter),
                    CardFilter::Trainer(TrainerKind::Stadium),
                ]),
                Selection::Exactly(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュにあるサポート（「{card_name}」とこのカードの効果でトラッシュされたカードをのぞく）を1枚、相手に見せてから、手札に加える。追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。その場合、自分の山札を{n}枚引く。（値 1、3）
    Entry {
        key: "自分のトラッシュにあるサポート（「{card_name}」とこのカードの\
              効果でトラッシュされたカードをのぞく）を1枚、相手に見せてから、\
              手札に加える。\
              追加で、このカードを使うときに、自分の手札を1枚トラッシュしてよい。\
              その場合、自分の山札を3枚引く。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::If {
                    cond: Cond::Compare(
                        Expr::SelectableCards {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::AllOf(vec![
                                CardFilter::Trainer(TrainerKind::Supporter),
                                CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                            ]),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::when(
                        Cond::And(vec![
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
                        ]),
                        optional(Effect::take_cards(
                            CardZone::Hand,
                            CardFilter::Any,
                            Selection::Exactly(n(1)),
                            Destination::Discard,
                            Var(0),
                        )),
                    )),
                    otherwise: Some(Box::new(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(1)),
                        Destination::Discard,
                        Var(0),
                    ))),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::AllOf(vec![
                            CardFilter::Trainer(TrainerKind::Supporter),
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                        CardFilter::NotChosen(Var(0)),
                    ]),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ),
            ]))
            .when(Cond::Or(vec![
                Cond::Compare(
                    Expr::SelectableCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Trainer(TrainerKind::Supporter),
                            CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                        ]),
                    },
                    Cmp::Ge,
                    n(1),
                ),
                Cond::And(vec![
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
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                ]),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュにあるポケモンと「ポケモンのどうぐ」を{n}枚ずつ、相手に見せて、山札にもどして切る。（値 1）
    Entry {
        key: "自分のトラッシュにあるポケモンと「ポケモンのどうぐ」を1枚ずつ、\
              相手に見せてから、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Trainer(TrainerKind::Tool),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::Reveal { cards: Var(1) },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
                Effect::when(
                    Cond::Compare(add(Expr::Count(Var(0)), Expr::Count(Var(1))), Cmp::Ge, n(1)),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分のトラッシュから{sum}を合計{n}枚選び、相手に見せて、山札にもどして切る。（値 6、ポケモンと基本エネルギー）
    Entry {
        key: "自分のトラッシュにあるポケモンと基本エネルギーを合計6枚、\
              相手に見せてから、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AnyOf(vec![CardFilter::Pokemon, CardFilter::BasicEnergy]),
                    selection: Selection::Exactly(n(6)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::DeckTop,
                }
                .and_then(Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                }),
            ]))
            .into())
        },
    },
    // 全体 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。または、自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 1、3、ポケモン、ポケモン）
    Entry {
        key: "自分のトラッシュにあるポケモンを1枚、相手に見せてから、手札に加える。\
              または、自分のトラッシュにあるポケモンを3枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::Pokemon,
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCardsRevealed {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::Pokemon,
                            selection: Selection::Exactly(n(3)),
                            store: Var(1),
                        },
                        Effect::Reveal { cards: Var(1) },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        }
                        .and_then(Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        }),
                    ]),
                ],
            })
            .when(Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Pokemon,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。または、自分のトラッシュから{cards}を{n}枚選び、相手に見せて、山札にもどして切る。（値 1、3、基本エネルギー、基本エネルギー）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを1枚、相手に見せてから、\
              手札に加える。\
              または、自分のトラッシュにある基本エネルギーを3枚、相手に見せてから、\
              山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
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
                        Effect::MoveCardsRevealed {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Exactly(n(3)),
                            store: Var(1),
                        },
                        Effect::Reveal { cards: Var(1) },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        }
                        .and_then(Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        }),
                    ]),
                ],
            })
            .when(Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::BasicEnergy,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 4、基本エネルギー）
    Entry {
        key: "自分のトラッシュにある基本エネルギーを4枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::BasicEnergy,
                Selection::Exactly(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のトラッシュにある{type}タイプのたねポケモン1枚を、自分の場のポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。（値 悪）
    Entry {
        key: "自分のトラッシュにある悪タイプのたねポケモン1枚を、\
              自分の場のポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態\
              ・かかっている効果などは、すべて引きつぐ）。\
              入れ替えたポケモンはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::PokemonOfType(EnergyType::Darkness),
                        ]),
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::ReplaceCard {
                        card: Var(0),
                        pokemon: Target::Chosen(Var(1)),
                    },
                ]),
            ]))
            .when(Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::BasicPokemon,
                        CardFilter::PokemonOfType(EnergyType::Darkness),
                    ]),
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{to}につける。（値 1、自分のトラッシュ、水エネルギー、ベンチの水ポケモン）
    Entry {
        key: "自分のトラッシュにある水エネルギーを1枚、ベンチの水ポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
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
            ))
            .into())
        },
    },
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、炎エネルギー）
    Entry {
        key: "自分のトラッシュにある炎エネルギーを3枚、相手に見せてから、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                CardFilter::EnergyOf(EnergyType::Fire),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、そのポケモンについている基本エネルギーを1枚選び、このカードをつけているポケモンにつけ替えてよい。
    Entry {
        key: "自分のバトルポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンについていた基本エネルギーを1枚選び、\
              このカードをつけているポケモンにつけ替えてよい。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Own),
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
                                    filter: CardFilter::BasicEnergy,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
                        optional(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::EventPokemon),
                                filter: CardFilter::BasicEnergy,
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
            }
            .into())
        },
    },
    // 全体 自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、そのポケモンについている基本エネルギーを1枚選び、このカードをつけているポケモンにつけ替えてよい。
    Entry {
        key: "自分のバトルポケモンが、\
              相手のポケモンからワザのダメージを受けてきぜつするたび、\
              そのポケモンについている基本エネルギーを1枚選び、\
              このカードをつけているポケモンにつけ替えてよい。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Own),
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
                                    filter: CardFilter::BasicEnergy,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
                        optional(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::EventPokemon),
                                filter: CardFilter::BasicEnergy,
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
            }
            .into())
        },
    },
    // 全体 自分のバトルポケモンが、相手のワザのダメージを受けてきぜつするたび、そのポケモンについていた基本エネルギーを1枚、このカードをつけているポケモンにつけ替えてよい。
    Entry {
        key: "自分のバトルポケモンが、相手のワザのダメージを受けてきぜつするたび、\
              そのポケモンについていた基本エネルギーを1枚、\
              このカードをつけているポケモンにつけ替えてよい。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Own),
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
                                    filter: CardFilter::BasicEnergy,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
                        optional(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::EventPokemon),
                                filter: CardFilter::BasicEnergy,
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
            }
            .into())
        },
    },
    // 全体 自分のバトルポケモンが、相手のポケモンからワザのダメージを受けてきぜつするたび、そのポケモンについている基本エネルギーを1枚選び、このカードをつけているポケモンにつけ替えてよい。
    Entry {
        key: "自分のバトルポケモンが、相手のワザのダメージを受けてきぜつするたび、\
              そのポケモンについていた基本エネルギーを1枚選び、\
              このカードをつけているポケモンにつけ替えてよい。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Active(Whose::Own),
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
                                    filter: CardFilter::BasicEnergy,
                                },
                                Cmp::Ge,
                                n(1),
                            ),
                        ]),
                        optional(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Attached(Target::EventPokemon),
                                filter: CardFilter::BasicEnergy,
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
            }
            .into())
        },
    },
    // 句 自分のバトルポケモンにのっているダメカンを{n}個まで選び、相手のバトルポケモンにのせ替える。（値 3）
    Entry {
        key: "自分のバトルポケモンにのっているダメカンを3個まで選び、\
              相手のバトルポケモンにのせ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::move_damage_counters(
                PokemonGroup::Active(PlayerSpec::You),
                PokemonGroup::Active(PlayerSpec::Opponent),
                3,
                [Var(0), Var(1), Var(2)],
            ))
            .into())
        },
    },
    // 全体 自分のバトルポケモンのHPを「{n}」回復し、特殊状態も1つ回復する。（値 20）
    Entry {
        key: "自分のバトルポケモンのHPを「20」回復し、特殊状態も1つ回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(20),
                },
                Effect::RecoverCondition {
                    target: Target::Active(PlayerSpec::You),
                    condition: None,
                },
            ]))
            .into())
        },
    },
    // 全体 自分のバトルポケモンのHPを「{n}」回復する。その後、コインを1回投げオモテなら、この「{card_name}」はトラッシュせずに、手札にもどす。（値 20）
    Entry {
        key: "自分のバトルポケモンのHPを「20」回復する。\
              その後、コインを1回投げオモテなら、\
              この「{card_name}」はトラッシュせずに、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(20),
                }
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Playing,
                                filter: CardFilter::Any,
                                store: Var(1),
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::Hand,
                            },
                        ]),
                    ),
                ])),
            )
            .into())
        },
    },
    // 全体 自分のバトルポケモンのHPを「{n}」回復する。そのポケモンが「ペパーのポケモン」なら、回復するHPは「{n}」になる。（値 30、100）
    Entry {
        key: "自分のバトルポケモンのHPを「30」回復する。\
              そのポケモンが「ペパーのポケモン」なら、回復するHPは「100」になる。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::WithTag(owned_by("ペパー")?),
                ),
                then: Box::new(Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(100),
                }),
                otherwise: Some(Box::new(Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(30),
                })),
            })
            .into())
        },
    },
    // 全体 自分のバトルポケモンのHPを「{n}」回復する。自分のトラッシュにある「{card_name}」（このカードをのぞく）1枚につき、回復するHPは「{n}」多くなる。（値 30、30）
    Entry {
        key: "自分のバトルポケモンのHPを「30」回復する。\
              自分のトラッシュにある「{card_name}」（このカードをのぞく）1\
              枚につき、回復するHPは「30」多くなる。",
        build: |p| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::Active(PlayerSpec::You),
                amount: add(
                    n(30),
                    mul(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        n(30),
                    ),
                ),
            })
            .into())
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 70、自分のバトルポケモン）
    Entry {
        key: "自分のバトルポケモンのHPを「70」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::Active(PlayerSpec::You),
                amount: n(70),
            })
            .into())
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 90、自分のバトルポケモン）
    Entry {
        key: "自分のバトルポケモンのHPを「90」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::Active(PlayerSpec::You),
                amount: n(90),
            })
            .into())
        },
    },
    // 句 自分のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "自分のバトルポケモンの特殊状態を、すべて回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::RecoverConditions {
                target: Target::Active(PlayerSpec::You),
            })
            .into())
        },
    },
    // 句 {who}を{condition}にする。（値 こんらん、自分のバトルポケモン）
    Entry {
        key: "自分のバトルポケモンをこんらんにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::apply_condition(
                Target::Active(PlayerSpec::You),
                SpecialCondition::Confused,
            ))
            .into())
        },
    },
    // 句 {who}を{condition}にする。（値 やけど、自分のバトルポケモン）
    // 句 {who}のHPを「{n}」回復する。（値 40、自分のバトルポケモン）
    Entry {
        key: "自分のバトルポケモンをやけどにする。\
              自分のバトルポケモンのHPを「40」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::apply_condition(Target::Active(PlayerSpec::You), SpecialCondition::Burned),
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(40),
                },
            ]))
            .into())
        },
    },
    // 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。",
        build: |_| Ok(UseEffect::new(Effect::switch_own_active(Var(0))).into()),
    },
    // 全体 自分のバトルポケモンをベンチポケモンと入れ替える。「ポケモンex」をベンチに入れ替えた場合、そのポケモンのHPを「{n}」回復する。（値 80）
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              「ポケモンex」をベンチに入れ替えた場合、\
              そのポケモンのHPを「80」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::Ex),
                ),
                then: Box::new(Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::You),
                        store: Var(0),
                    },
                    Effect::switch_own_active(Var(1)).and_then(Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(80),
                    }),
                ])),
                otherwise: Some(Box::new(Effect::switch_own_active(Var(2)))),
            })
            .into())
        },
    },
    // 全体 自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを1個選び、新しいバトルポケモンにつけ替える。
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンについているエネルギーを1個選び、\
              新しいバトルポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::You),
                    store: Var(0),
                },
                Effect::switch_own_active(Var(1)).and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        selection: Selection::Units(n(1)),
                        store: Var(2),
                    },
                    Effect::AttachEnergy {
                        cards: Var(2),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            ]))
            .into())
        },
    },
    // 全体 自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを好きなだけ選び、新しいバトルポケモンにつけ替える。
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、\
              ベンチに入れ替えたポケモンについているエネルギーを好きなだけ選び、\
              新しいバトルポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::You),
                    store: Var(0),
                },
                Effect::switch_own_active(Var(1)).and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(2),
                    },
                    Effect::AttachEnergy {
                        cards: Var(2),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            ]))
            .into())
        },
    },
    // 全体 自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「{n}」回復する。（値 30）
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::You),
                    store: Var(0),
                },
                Effect::switch_own_active(Var(1)).and_then(Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                }),
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Bench(PlayerSpec::You),
                PokemonFilter::Any,
            ))
            .into())
        },
    },
    // 全体 自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンについているエネルギーを好きなだけ選び、新しいバトルポケモンにつけ替える。
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、入れ替えたポケモンについているエネルギーを好きなだけ選び、\
              新しくバトル場に出したポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::Active(PlayerSpec::You),
                    store: Var(0),
                },
                Effect::switch_own_active(Var(1)).and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        selection: Selection::AnyNumber,
                        store: Var(2),
                    },
                    Effect::AttachEnergy {
                        cards: Var(2),
                        to: Target::Active(PlayerSpec::You),
                    },
                ])),
            ]))
            .into())
        },
    },
    // 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::switch_own_active(Var(0)).and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }))
                .into(),
            )
        },
    },
    // 句 自分のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 自分の手札が{n}枚になるように、山札を引く。（値 5）
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              その後、自分の手札が5枚になるように、山札を引く。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::switch_own_active(Var(0)).and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(5),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }))
                .into(),
            )
        },
    },
    // 全体 自分のバトルポケモンをベンチポケモンと入れ替える。追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。その場合、ベンチに入れ替えたポケモンのHPを「{n}」回復する。（値 2、120）
    Entry {
        key: "自分のバトルポケモンをベンチポケモンと入れ替える。\
              追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。\
              その場合、ベンチに入れ替えたポケモンのHPを「120」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(2),
                        ),
                        Cond::Matches(Target::Active(PlayerSpec::You), PokemonFilter::Damaged),
                    ]),
                    optional(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(2)),
                        Destination::Discard,
                        Var(0),
                    )),
                ),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::You),
                        store: Var(1),
                    },
                    Effect::switch_own_active(Var(2)),
                ])
                .and_then(Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    Effect::Heal {
                        target: Target::Chosen(Var(1)),
                        amount: n(120),
                    },
                )),
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Bench(PlayerSpec::You),
                PokemonFilter::Any,
            ))
            .into())
        },
    },
    // 句 自分のバトル場の{kind}のHPを「{n}」回復する。（値 50、「ポケモンGX」）
    Entry {
        key: "自分のバトル場の「ポケモンGX」のHPを「50」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::Gx),
                ),
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(50),
                },
            ))
            .into())
        },
    },
    // 句 自分のバトル場の{kind}を、ベンチの{kind}と入れ替える。（値 「ロケット団のポケモン」、「ロケット団のポケモン」）
    // 規則 その後、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "自分のバトル場の「ロケット団のポケモン」を、\
              ベンチの「ロケット団のポケモン」と入れ替える。\
              その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::You),
                        PokemonFilter::WithTag(owned_by("ロケット団")?),
                    ),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::WithTag(owned_by("ロケット団")?),
                            selection: Selection::Exactly(n(1)),
                            store: Var(0),
                        },
                        Effect::Switch {
                            player: PlayerSpec::You,
                            with: Var(0),
                            receiver: SwitchReceiver::Active,
                        },
                    ]),
                )
                .and_then(Effect::gust_opponent(Var(1))),
            )
            .into())
        },
    },
    // 全体 自分のバトル場のたねポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「{n}」回復する。（値 30）
    Entry {
        key: "自分のバトル場のたねポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::OfStage(Stage::Basic),
                ),
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::You),
                        store: Var(0),
                    },
                    Effect::switch_own_active(Var(1)).and_then(Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(30),
                    }),
                ]),
            ))
            .into())
        },
    },
    // 句 自分のバトル場の{kind}のHPを「{n}」回復する。（値 60、ドラゴンポケモン）
    Entry {
        key: "自分のバトル場のドラゴンポケモンのHPを「60」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Active(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Dragon),
                ),
                Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(60),
                },
            ))
            .into())
        },
    },
    // 全体 自分のバトル場の{type}ポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「{n}」回復する。（値 水、30）
    Entry {
        key: "自分のバトル場の水ポケモンをベンチポケモンと入れ替える。\
              その後、ベンチに入れ替えたポケモンのHPを「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::CollectPokemon {
                        target: Target::Active(PlayerSpec::You),
                        store: Var(0),
                    },
                    Effect::switch_own_active(Var(1)),
                ])
                .and_then(Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(30),
                }),
            )
            .when(Cond::And(vec![
                Cond::Matches(
                    Target::Active(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Water),
                ),
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
            ]))
            .into())
        },
    },
    // 句 自分のベンチの{kind}を{n}匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。（値 1、「ポケモンV」）
    Entry {
        key: "自分のベンチの「ポケモンV」を1匹選び、そのポケモンと、\
              ついているすべてのカードを、トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::V),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
            ]))
            .into())
        },
    },
    // 句 自分のベンチポケモンについている{energy}を{n}個選び、バトルポケモンにつけ替える。（値 1、エネルギー）
    Entry {
        key: "自分のベンチポケモンについているエネルギーを1個、\
              自分のバトルポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(1)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::Active(PlayerSpec::You),
                },
            ]))
            .into())
        },
    },
    // 句 自分のベンチポケモンについている{energy}を{n}個まで選び、バトルポケモンにつけ替える。（値 2、エネルギー）
    Entry {
        key: "自分のベンチポケモンについているエネルギーを2個まで選び、\
              バトルポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Bench(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::UpToUnits(n(2)),
                    store: Var(0),
                },
                Effect::AttachEnergy {
                    cards: Var(0),
                    to: Target::Active(PlayerSpec::You),
                },
            ]))
            .into())
        },
    },
    // 全体 自分のポケモン1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべてトラッシュする。
    Entry {
        key: "自分のポケモン1匹のHPを、すべて回復する。\
              その後、そのポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                }
                .and_then(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ])),
            ]))
            .into())
        },
    },
    // 全体 自分のポケモン1匹のHPを「{n}」回復する。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。（値 150）
    Entry {
        key: "自分のポケモン1匹のHPを「150」回復する。\
              このカードは、トラッシュにあるかぎり、手札に加えられず、\
              山札にもどせない。",
        build: |_| {
            Ok(TrainerText::UseWithPassives(
                Box::new(UseEffect::new(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Damaged,
                        selection: Selection::Exactly(n(1)),
                        store: Var(0),
                    },
                    Effect::Heal {
                        target: Target::Chosen(Var(0)),
                        amount: n(150),
                    },
                ]))),
                vec![Passive::new(
                    Recipients::This,
                    ContinuousEffect::StaysInDiscard,
                )],
            ))
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のポケモン1匹）
    Entry {
        key: "自分のポケモン1匹のHPを「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            .into())
        },
    },
    // 全体 自分のポケモン1匹のHPを「{n}」回復し、特殊状態もすべて回復する。（値 60）
    Entry {
        key: "自分のポケモン1匹のHPを「60」回復し、特殊状態もすべて回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::DamagedOrInCondition,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(60),
                },
                Effect::RecoverConditions {
                    target: Target::Chosen(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分のポケモン1匹のHPを「{n}」回復する。その後、回復したポケモンについているエネルギーを1個選び、トラッシュする。（値 60）
    Entry {
        key: "自分のポケモン1匹のHPを「60」回復する。\
              その後、回復したポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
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
                ])
                .and_then(Effect::discard_energy(
                    Target::Chosen(Var(0)),
                    Selection::Units(n(1)),
                    Var(1),
                )),
            )
            .into())
        },
    },
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、基本エネルギー）
    Entry {
        key: "自分のポケモンについている基本エネルギーを1個、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::move_energy(CardFilter::BasicEnergy, Var(0), Var(1))).into())
        },
    },
    // 全体 自分のポケモンを1匹選び、HPを「{n}」回復する。その後、そのポケモンについているエネルギーを{n}個選び、トラッシュする。（エネルギーが{n}個ついていないポケモンには使えない。）（値 120、2、2）
    Entry {
        key: "自分のポケモンを1匹選び、HPを「120」回復する。\
              その後、そのポケモンについているエネルギーを2個選び、トラッシュする。\
              （エネルギーが2個ついていないポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        energy: Some(EnergyFilter::TotalAtLeast(2)),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(120),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Chosen(Var(0))),
                    filter: CardFilter::Any,
                    selection: Selection::Units(n(2)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
                },
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::AllOf(PokemonTraits {
                    damaged: true,
                    energy: Some(EnergyFilter::TotalAtLeast(2)),
                    ..PokemonTraits::default()
                }),
            ))
            .into())
        },
    },
    // 句 {who}のHPを「{n}」回復する。（値 30、自分のポケモン1匹）
    Entry {
        key: "自分のポケモンを1匹選び、HPを「30」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            .into())
        },
    },
    // 全体 自分のポケモン1匹のHPを「{n}」回復する。その後、回復したポケモンについているエネルギーを1個選び、トラッシュする。（値 60）
    Entry {
        key: "自分のポケモンを1匹選び、HPを「60」回復する。\
              回復した場合、そのポケモンについているエネルギーを1個選び、\
              トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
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
                ])
                .and_then(Effect::discard_energy(
                    Target::Chosen(Var(0)),
                    Selection::Units(n(1)),
                    Var(1),
                )),
            )
            .into())
        },
    },
    // 全体 自分のポケモンを1匹選び、HPを「{n}」回復する。その後、そのポケモンについている{type}エネルギーを{n}個選び、トラッシュする。（{type}エネルギーがついていないポケモンには使えない。）（値 80、超、1、超）
    Entry {
        key: "自分のポケモンを1匹選び、HPを「80」回復する。\
              その後、そのポケモンについている超エネルギーを1個選び、トラッシュする。\
              （超エネルギーがついていないポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        damaged: true,
                        energy: Some(EnergyFilter::AtLeast {
                            energy_type: EnergyType::Psychic,
                            count: 1,
                        }),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(80),
                }
                .and_then(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::EnergyOf(EnergyType::Psychic),
                        selection: Selection::Units(n(1)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ])),
            ]))
            .into())
        },
    },
    // 全体 自分のポケモン1匹のHPを、すべて回復する。その後、回復したポケモンについているエネルギーを、すべてトラッシュする。
    Entry {
        key: "自分のポケモンを1匹選び、HPをすべて回復する。\
              その後、そのポケモンについているエネルギーをすべてトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                }
                .and_then(Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Attached(Target::Chosen(Var(0))),
                        filter: CardFilter::Any,
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ])),
            ]))
            .into())
        },
    },
    // 全体 自分のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどす。そして山札を切る。
    Entry {
        key: "自分のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、\
              山札にもどす。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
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
            .into())
        },
    },
    // 句 自分のポケモンを{n}匹選び、そのポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。（値 1、60）
    Entry {
        key: "自分のポケモンを1匹選び、そのポケモンのHPを「60」回復し、\
              特殊状態もすべて回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::DamagedOrInCondition,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(60),
                },
                Effect::RecoverConditions {
                    target: Target::Chosen(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の場のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "自分のポケモンを1匹選び、手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ReturnToHand {
                    target: Target::Chosen(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分のポケモンを1匹選ぶ。ウラが出るまでコインを投げ、オモテの数×{n}ダメージぶん、そのポケモンのHPを回復する。（値 40）
    Entry {
        key: "自分のポケモンを1匹選ぶ。\
              ウラが出るまでコインを投げ、オモテの数×40ダメージぶん、\
              そのポケモンのHPを回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::UntilTails,
                    store: Var(1),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::Heads(Var(1)), n(40)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分のポケモンを1匹選ぶ。コインを{n}回投げ、オモテの数×{n}ダメージぶん、そのポケモンのHPを回復する。（値 2、30）
    Entry {
        key: "自分のポケモンを1匹選ぶ。\
              コインを2回投げ、オモテの数×30ダメージぶん、\
              そのポケモンのHPを回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::FlipCoins {
                    player: PlayerSpec::You,
                    flips: Flips::Times(n(2)),
                    store: Var(1),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: mul(Expr::Heads(Var(1)), n(30)),
                },
            ]))
            .into())
        },
    },
    // 句 自分のポケモンを{n}匹まで選び、HPをそれぞれ「{n}」回復する。（値 2、50）
    Entry {
        key: "自分のポケモンを2匹まで選び、HPをそれぞれ「50」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(50),
                },
            ]))
            .into())
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 20、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを、それぞれ「20」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(20),
            })
            .into())
        },
    },
    // 句 {who}のHPを、それぞれ「{n}」回復する。（値 40、自分のポケモン全員）
    Entry {
        key: "自分のポケモン全員のHPを、それぞれ「40」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::Heal {
                target: Target::Field(PlayerSpec::You),
                amount: n(40),
            })
            .into())
        },
    },
    // 句 自分のポケモン（「ポケモンV・GX」をのぞく）を{n}匹選び、手札にもどす。（値 1）
    // 規則 注記 （ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "自分のポケモン（「ポケモンV・GX」をのぞく）を1匹選び、手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        except_tag: Some(CardTag::VOrGx),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ReturnToHand {
                    target: Target::Chosen(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の場に「テラスタル」のポケモンがいるプレイヤーが、ベンチに出せるポケモンの数は{n}匹になる。（このカードがトラッシュされたときか、自分の場に「テラスタル」のポケモンがいなくなったとき、ベンチが5匹になるまでトラッシュする。おたがいにトラッシュするなら、このカードの持ち主から行う。）（値 8）
    Entry {
        key: "自分の場に「テラスタル」のポケモンがいるプレイヤーが、\
              ベンチに出せるポケモンの数は8匹になる。\
              （このカードがトラッシュされたときか、\
              自分の場に「テラスタル」のポケモンがいなくなったとき、\
              ベンチが5匹になるまでトラッシュする。\
              おたがいにトラッシュするなら、このカードの持ち主から行う。）",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::PlayersWith(Whose::Both, CardTag::Terastal),
                ContinuousEffect::BenchCapacity(8),
            )]
            .into())
        },
    },
    // 全体 自分の場にポケモンが{n}匹いるプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、それぞれ「{n}」回復してよい。（値 6、10）
    Entry {
        key: "自分の場にポケモンが6匹いるプレイヤーは、自分の番ごとに1回、\
              自分のポケモン全員のHPを、それぞれ「10」回復してよい。",
        build: |_| {
            Ok(stadium_use(
                UseEffect::new(Effect::Heal {
                    target: Target::Field(PlayerSpec::You),
                    amount: n(10),
                })
                .when(Cond::Compare(
                    Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                    Cmp::Eq,
                    n(6),
                )),
            ))
        },
    },
    // 句 {count}ぶん、山札を引く。（値 自分の場の「古代」のポケモンの数）
    Entry {
        key: "自分の場の「古代」のポケモンの数ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::PokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::WithTag(CardTag::Ancient),
                },
            })
            .into())
        },
    },
    // 句 自分の場の{kind}を{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 1、たねポケモン）
    Entry {
        key: "自分の場のたねポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 全体 自分の場のたねポケモンを1匹選ぶ。その後、自分の山札からたねポケモンを1枚選び、そのポケモンと入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。そして、入れ替えたポケモンを山札にもどし、山札を切る。
    Entry {
        key: "自分の場のたねポケモンを1匹選ぶ。\
              その後、自分の山札からたねポケモンを1枚選び、\
              そのポケモンと入れ替える（ついているカード・ダメカン・特殊状態・かかって\
              いる効果などは、すべて引きつぐ）。\
              そして、入れ替えたポケモンを山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfStage(Stage::Basic),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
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
                Effect::ReplaceCard {
                    card: Var(0),
                    pokemon: Target::Chosen(Var(1)),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::And(vec![
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfStage(Stage::Basic),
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
            ]))
            .into())
        },
    },
    // 全体 自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番と、この番出したばかりのポケモンには使えない。）
    Entry {
        key: "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、\
              そのポケモンにのせて進化させる。そして山札を切る。\
              （最初の自分の番と、この番出したばかりのポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::EvolvesFrom(
                        Target::Field(PlayerSpec::You),
                        EvolveTiming::ByRule,
                    ),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::EvolvesInto(Var(0), EvolveTiming::ByRule),
                    selection: Selection::Exactly(n(1)),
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
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::Evolvable,
            ))
            .into())
        },
    },
    // 句 自分の場のポケモン{n}匹から進化するカード（特性を持つポケモンをのぞく）を、自分の山札から{n}枚選び、そのポケモンにのせて進化させる。（値 1、1）
    // 規則 そして山札を切る。
    // 規則 注記 （対戦準備で出したポケモンや、この番出したばかりのポケモンにも使える。）
    Entry {
        key: "自分の場のポケモン1匹から進化するカード（特性を持つポケモンをのぞく）を\
              、自分の山札から1枚選び、そのポケモンにのせて進化させる。\
              そして山札を切る。\
              （対戦準備で出したポケモンや、この番出したばかりのポケモンにも使える。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::EvolvesFrom(
                                Target::Field(PlayerSpec::You),
                                EvolveTiming::AnyTime,
                            ),
                            CardFilter::Not(Box::new(CardFilter::PokemonWithAbility)),
                        ]),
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
            ]))
            .into())
        },
    },
    // 全体 自分の場のポケモン1匹についているエネルギーを{n}個まで選び、自分の別のポケモン1匹につけ替える。（値 2）
    Entry {
        key: "自分の場のポケモン1匹についているエネルギーを2個まで選び、\
              自分の別のポケモン1匹につけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        energy: Some(EnergyFilter::Attached),
                        ..PokemonTraits::default()
                    }),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Chosen(Var(0))),
                    filter: CardFilter::Any,
                    selection: Selection::Between(n(1), n(2)),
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
            ]))
            .when(Cond::And(vec![
                Cond::Compare(
                    Expr::PokemonCount(Target::Field(PlayerSpec::You)),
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
            ]))
            .into())
        },
    },
    // 全体 自分の場のポケモン1匹にのっているダメカンを{n}個まで選び、自分の別のポケモンに好きなようにのせ替える。（値 2）
    Entry {
        key: "自分の場のポケモン1匹にのっているダメカンを2個まで選び、\
              自分の別のポケモンに好きなようにのせ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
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
                                store: Var(2),
                            },
                            Effect::RemoveDamageCounters {
                                target: Target::Chosen(Var(0)),
                                count: n(2),
                                store: Var(2),
                            },
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::RemoveDamageCounters {
                        target: Target::Chosen(Var(0)),
                        count: n(1),
                        store: Var(2),
                    })),
                },
                Effect::Repeat {
                    times: Expr::Count(Var(2)),
                    body: Box::new(Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Field(PlayerSpec::You),
                            filter: PokemonFilter::Other(Var(0)),
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::PlaceDamageCounters {
                            target: Target::Chosen(Var(1)),
                            count: n(1),
                        },
                    ])),
                },
            ]))
            .when(Cond::Compare(
                Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                Cmp::Ge,
                n(2),
            ))
            .into())
        },
    },
    // 句 自分の場のポケモン1匹にのっているダメカンを{n}個、自分の別のポケモン1匹にのせ替える。（値 3）
    Entry {
        key: "自分の場のポケモン1匹にのっているダメカンを3個、\
              自分の別のポケモン1匹にのせ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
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
                        count: n(3),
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
            ))
            .into())
        },
    },
    // 全体 自分の場のポケモン1匹（「ポケモンEX」をのぞく）から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）
    Entry {
        key: "自分の場のポケモン1匹（「ポケモンEX」をのぞく）から進化するカードを、\
              自分の山札から1枚選び、そのポケモンにのせて進化させる。\
              そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。\
              ）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::AllOf(PokemonTraits {
                        except_tag: Some(CardTag::OldEx),
                        ..PokemonTraits::default()
                    }),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::EvolvesFrom(Target::Chosen(Var(0)), EvolveTiming::AnyTime),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::EvolvesInto(Var(1), EvolveTiming::AnyTime),
                    selection: Selection::Exactly(n(1)),
                    store: Var(2),
                },
                Effect::Evolve {
                    card: Var(1),
                    pokemon: Var(2),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::AllOf(PokemonTraits {
                    except_tag: Some(CardTag::OldEx),
                    ..PokemonTraits::default()
                }),
            ))
            .into())
        },
    },
    // 句 自分の場のポケモンについている「ポケモンのどうぐ」を{n}枚まで選び、手札にもどす。（値 2）
    Entry {
        key: "自分の場のポケモンについている「ポケモンのどうぐ」を2枚まで選び、\
              手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Tools(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 自分の場のポケモンについているエネルギーを好きなだけ選び、自分の手札にもどす。
    Entry {
        key: "自分の場のポケモンについているエネルギーを好きなだけ選び、\
              自分の手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Attached(Target::Field(PlayerSpec::You)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、基本エネルギー）
    Entry {
        key: "自分の場のポケモンについている基本エネルギーを1個、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::move_energy(CardFilter::BasicEnergy, Var(0), Var(1))).into())
        },
    },
    // 句 自分の場のポケモンについている{cards}を{n}個選び、自分の別のポケモンにつけ替える。（値 1、基本エネルギー）
    Entry {
        key: "自分の場のポケモンについている基本エネルギーを1個選び、\
              自分の別のポケモンにつけ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::move_energy(CardFilter::BasicEnergy, Var(0), Var(1))).into())
        },
    },
    // 句 自分の場のポケモンを{n}匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。（値 1）
    Entry {
        key: "自分の場のポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 全体 自分の場のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）
    Entry {
        key: "自分の場のポケモンを1匹選び、手札にもどす。\
              （ポケモン以外のカードは、すべてトラッシュする。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ReturnToHand {
                    target: Target::Chosen(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。）
    Entry {
        key: "自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、\
              自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。\
              そして山札を切る。\
              （最初の自分の番や、出したばかりのポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Evolvable,
                    selection: Selection::Between(n(1), n(2)),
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
                                EvolveTiming::ByRule,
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
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::Evolvable,
            ))
            .into())
        },
    },
    // 全体 自分の場の{type}ポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。（値 水）
    Entry {
        key: "自分の場の水ポケモンを1匹選び、そのポケモンと、\
              ついているすべてのカードを、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Water),
                    selection: Selection::Exactly(n(1)),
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
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::OfType(EnergyType::Water),
            ))
            .into())
        },
    },
    // 句 {count}ぶん、相手のトラッシュにある好きなカードを、ロストゾーンに置く。（値 自分の場の炎ポケモンの数）
    Entry {
        key: "自分の場の炎ポケモンの数ぶん、相手のトラッシュにある好きなカードを、\
              ロストゾーンに置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Discard,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::OfType(EnergyType::Fire),
                    }),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::LostZone,
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、1進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から1進化ポケモンを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonOfStage(Stage::Stage1),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から、HPが「{n}」以下の{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 120、3、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、HPが「120」以下のたねポケモンを3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::HpAtMost(Hp(120)),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から、HPが「{n}」以下のたねポケモンを{n}枚まで選び、ベンチに出す。（値 70、2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、HPが「70」以下のたねポケモンを2枚まで選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![CardFilter::BasicPokemon, CardFilter::HpAtMost(Hp(70))]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から、HPが「{n}」以下の{cards}を{n}枚選び、相手に見せて、手札に加える。（値 90、1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、HPが「90」以下のポケモンを1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![CardFilter::Pokemon, CardFilter::HpAtMost(Hp(90))]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から、HPが「{n}」以下の{cards}を{n}枚選び、相手に見せて、手札に加える。（値 90、1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、HPが「90」以下のポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![CardFilter::Pokemon, CardFilter::HpAtMost(Hp(90))]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、相手に見せて、どちらか1枚を手札に加え、残りのエネルギーを自分のポケモンにつける。
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを2枚まで選び、\
              相手に見せて、どちらか1枚を手札に加え、\
              残りのエネルギーを自分のポケモンにつける。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::Reveal { cards: Var(0) },
                Effect::If {
                    cond: Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(2)),
                    then: Box::new(Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    }),
                    otherwise: Some(Box::new(Effect::CollectCards {
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::Any,
                        store: Var(1),
                    })),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::CollectCards {
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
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
            ]))
            .into())
        },
    },
    // 全体 自分の山札から、それぞれちがうタイプの基本エネルギーを好きなだけ選び、相手に見せて、手札に加える。そして山札を切る。
    Entry {
        key: "自分の山札から、それぞれちがうタイプの基本エネルギーを好きなだけ選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::BasicEnergy,
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から、たねポケモンの「ポケモンEX」を1枚、またはたねポケモン（「ポケモンEX」をのぞく）を{n}枚まで選び、ベンチに出す。そして山札を切る。（値 3）
    Entry {
        key: "自分の山札から、たねポケモンの「ポケモンEX」を1枚、\
              またはたねポケモン（「ポケモンEX」をのぞく）を3枚まで選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::AllOf(vec![CardFilter::BasicPokemon, CardFilter::CanBeBenched]),
                        CardFilter::PokemonWithTag(CardTag::OldEx),
                    ]),
                    selection: Selection::UpTo(n(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Bench,
                },
                Effect::when(
                    Cond::Not(Box::new(Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)))),
                    Effect::seq([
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
                                CardFilter::Not(Box::new(CardFilter::PokemonWithTag(
                                    CardTag::OldEx,
                                ))),
                            ]),
                            selection: Selection::UpTo(min(n(3), Expr::BenchRoom(PlayerSpec::You))),
                            store: Var(1),
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Bench,
                        },
                    ]),
                ),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::And(vec![
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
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
            ]))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、、にげるためのエネルギーが「3」以上のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、\
              にげるために必要なエネルギーが「3」以上のポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::RetreatCostIs(RetreatCost(0)),
                        CardFilter::RetreatCostIs(RetreatCost(1)),
                        CardFilter::RetreatCostIs(RetreatCost(2)),
                    ]))),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から、にげるために必要なエネルギーの数が「{n}」以上のポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。（値 3）
    Entry {
        key: "自分の山札から、\
              にげるために必要なエネルギーの数が「3」以上のポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                        CardFilter::RetreatCostIs(RetreatCost(0)),
                        CardFilter::RetreatCostIs(RetreatCost(1)),
                        CardFilter::RetreatCostIs(RetreatCost(2)),
                    ]))),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、、にげるためのエネルギーがないポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、にげるためのエネルギーがないポケモンを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::RetreatCostIs(RetreatCost(0)),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から、名前に「ボール」とつく、それぞれちがう名前のグッズを{n}枚まで選び、相手に見せて、手札に加える。そして山札を切る。（値 3）
    Entry {
        key: "自分の山札から、名前に「ボール」とつく、\
              それぞれちがう名前のグッズを3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::AllOf(vec![
                                CardFilter::Trainer(TrainerKind::Item),
                                CardFilter::NameContains(name_part("ボール")?),
                            ]),
                            CardFilter::DifferentNameFromPicked,
                        ]),
                        selection: Selection::UpTo(n(3)),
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
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、、名前に「ロケット団」とつくサポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から、名前に「ロケット団」とつくサポートを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Trainer(TrainerKind::Supporter),
                    CardFilter::NameContains(name_part("ロケット団")?),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から、名前に「ワザマシン」とつく「ポケモンのどうぐ」を{n}枚まで選び、相手に見せて、手札に加える。そして山札を切る。（値 3）
    Entry {
        key: "自分の山札から、\
              名前に「ワザマシン」とつく「ポケモンのどうぐ」を3枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::NameContains(name_part("ワザマシン")?),
                    CardFilter::Trainer(TrainerKind::Tool),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。
    Entry {
        key: "自分の山札から、相手の場のポケモンと同じ名前のポケモンを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::SameNameAsField(PlayerSpec::Opponent),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::SameNameMayRemain(PlayerSpec::Opponent))
            .into())
        },
    },
    // 全体 自分の山札から、自分のトラッシュにあるポケモンと同じ名前のポケモンを{n}枚選び、相手に見せて、手札に加える。そして山札を切る。（値 1）
    Entry {
        key: "自分の山札から、\
              自分のトラッシュにあるポケモンと同じ名前のポケモンを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Deck,
                        },
                        filter: CardFilter::AllOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::SameNameAsDiscarded(PlayerSpec::You),
                        ]),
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
            ]))
            .when(Cond::And(vec![
                Cond::Compare(
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::Pokemon,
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
            ]))
            .into())
        },
    },
    // 全体 自分の山札から、自分の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。
    Entry {
        key: "自分の山札から、自分の場のポケモンと同じ名前のポケモンを1枚選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::SameNameAsField(PlayerSpec::You),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .when(Cond::SameNameMayRemain(PlayerSpec::You))
            .into())
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚選び、{to}につける。（値 1、自分の「プラズマ団」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を1枚選び、\
              自分の「プラズマ団」のポケモンにつける。そして山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::WithTag(CardTag::TeamPlasma),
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))
            .into())
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、ベンチに出す。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「{card_name}」を2枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 「たねポケモン」「1進化ポケモン」「2進化ポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「たねポケモン」「1進化ポケモン」「2進化ポケモン」を1枚\
              ずつ選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::BasicPokemon, Var(0)),
                    (CardFilter::PokemonOfStage(Stage::Stage1), Var(1)),
                    (CardFilter::PokemonOfStage(Stage::Stage2), Var(2)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、「れんげき」のたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「れんげき」のたねポケモンを3枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(CardTag::RapidStrike),
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}をそれぞれ1枚ずつ選び、相手に見せて、手札に加える。（値 「アクア団」のたねポケモンと基本水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「アクア団」のたねポケモンと基本水エネルギーをそれぞれ1枚\
              ずつ選び、相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (
                        CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::PokemonWithTag(owned_by("アクア団")?),
                        ]),
                        Var(0),
                    ),
                    (CardFilter::BasicEnergyOf(EnergyType::Water), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 「グッズ」と「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「グッズ」と「ポケモンのどうぐ」を1枚ずつ選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Trainer(TrainerKind::Item), Var(0)),
                    (CardFilter::Trainer(TrainerKind::Tool), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「テラスタル」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「テラスタル」のポケモンを1枚選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::Terastal),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 3、「ヒビキのポケモン」と「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ヒビキのポケモン」と「基本炎エネルギー」を合計3枚まで選\
              び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonWithTag(owned_by("ヒビキ")?),
                    CardFilter::BasicEnergyOf(EnergyType::Fire),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「フュージョン」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「フュージョン」のポケモンを3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::FusionStrike),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「プラズマ団」のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「プラズマ団」のポケモンを1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::TeamPlasma),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「ポケモンV」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンV」を3枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::V),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、「ポケモンex」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンex」を3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::Ex),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンのどうぐ」を3枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 5、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「ポケモンのどうぐ」を5枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::UpTo(n(5)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}をそれぞれ1枚ずつ選び、相手に見せて、手札に加える。（値 「マグマ団」のたねポケモンと基本闘エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「マグマ団」のたねポケモンと基本闘エネルギーをそれぞれ1枚\
              ずつ選び、相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (
                        CardFilter::AllOf(vec![
                            CardFilter::BasicPokemon,
                            CardFilter::PokemonWithTag(owned_by("マグマ団")?),
                        ]),
                        Var(0),
                    ),
                    (CardFilter::BasicEnergyOf(EnergyType::Fighting), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、「メガシンカex」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「メガシンカex」を1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::MegaEx),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 「基本炎エネルギー」と「基本雷エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本炎エネルギー」と「基本雷エネルギー」を1枚ずつ選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::BasicEnergyOf(EnergyType::Fire), Var(0)),
                    (CardFilter::BasicEnergyOf(EnergyType::Lightning), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 7、「基本炎エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から「基本炎エネルギー」を7枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergyOf(EnergyType::Fire),
                Selection::UpTo(n(7)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 2、たねポケモンの「ホップのポケモン」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンの「ホップのポケモン」を2枚まで選び、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::PokemonWithTag(owned_by("ホップ")?),
                ]),
                Selection::UpTo(n(2)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札からたねポケモンを{n}枚選び、ベンチに出す。そして山札を切る。のぞむなら、出したポケモンとバトルポケモンを入れ替える。（値 1）
    Entry {
        key: "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。\
              のぞむなら、出したポケモンとバトルポケモンを入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    store: Var(1),
                },
                Effect::search_deck(
                    CardFilter::BasicPokemon,
                    Selection::Exactly(n(1)),
                    Destination::Bench,
                    Var(0),
                ),
                Effect::when(
                    Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                    optional(Effect::seq([
                        Effect::CollectPokemonMatching {
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::Other(Var(1)),
                            store: Var(2),
                        },
                        Effect::Switch {
                            player: PlayerSpec::You,
                            with: Var(2),
                            receiver: SwitchReceiver::Active,
                        },
                    ])),
                ),
            ]))
            .when(Cond::Compare(
                Expr::BenchRoom(PlayerSpec::You),
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 句 自分の山札からたねポケモンを{n}枚まで、または基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。（値 2、2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを2枚まで、\
              または基本エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::ChooseOne {
                chooser: PlayerSpec::You,
                options: vec![
                    Effect::search_deck_revealed(
                        CardFilter::BasicPokemon,
                        Selection::UpTo(n(2)),
                        Destination::Hand,
                        Var(0),
                    ),
                    Effect::search_deck_revealed(
                        CardFilter::BasicEnergy,
                        Selection::UpTo(n(2)),
                        Destination::Hand,
                        Var(1),
                    ),
                ],
            })
            .into())
        },
    },
    // 句 自分の山札からたねポケモンを{n}枚まで、または進化ポケモンを{n}枚選び、相手に見せて、手札に加える。（値 2、1）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを2枚まで、または進化ポケモンを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
                            },
                            filter: CardFilter::Pokemon,
                            selection: Selection::UpTo(n(1)),
                            store: Var(0),
                        },
                        Effect::MoveCardsRevealed {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                    Effect::when(
                        Cond::Compare(
                            Expr::CountOf(Var(0), CardFilter::BasicPokemon),
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::BasicPokemon,
                                selection: Selection::UpTo(n(1)),
                                store: Var(1),
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(1),
                                to: Destination::Hand,
                            },
                        ]),
                    ),
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを2枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を好きなだけ選び、ベンチに出す。（値 たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモンを好きなだけ選び、ベンチに出す。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::AnyNumber,
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、たねポケモン（「ルールを持つポケモン」をのぞく））
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からたねポケモン（「ルールを持つポケモン」をのぞく）を3枚まで\
              選び、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 3、サポートとスタジアム）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からサポートとスタジアムを合計3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::Trainer(TrainerKind::Supporter),
                    CardFilter::Trainer(TrainerKind::Stadium),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}をそれぞれ1枚ずつ選び、相手に見せて、手札に加える。（値 サポートと基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からサポートと基本エネルギーをそれぞれ1枚ずつ選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Trainer(TrainerKind::Supporter), Var(0)),
                    (CardFilter::BasicEnergy, Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 スタジアムとエネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からスタジアムとエネルギーを1枚ずつ選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Trainer(TrainerKind::Stadium), Var(0)),
                    (
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        Var(1),
                    ),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からトレーナーズを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からトレーナーズを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyTrainer,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、ドラゴンポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からドラゴンポケモンを3枚まで選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Dragon),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、ポケモン（「ルールを持つポケモン」をのぞく））
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、相手に見せて、手札に加える。そして山札を切る。手札に加えられるポケモンの枚数は、自分のトラッシュにある「{card_name}」（このカードをのぞく）の枚数ぶん多くなる。
    Entry {
        key: "自分の山札からポケモン（「ルールを持つポケモン」をのぞく）を1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。\
              手札に加えられるポケモンの枚数は、\
              自分のトラッシュにある「{card_name}」（このカードをのぞく）の\
              枚数ぶん多くなる。",
        build: |p| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                ]),
                Selection::Exactly(add(
                    n(1),
                    Expr::CardsMatching {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::SameName(p.card(0)?),
                    },
                )),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から基本エネルギーを{n}枚まで選び、相手に見せて、手札に加える。そして山札を切る。追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。その場合、それぞれちがうタイプのポケモンも{n}枚まで選び、手札に加えられる。（値 2、5、3）
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。\
              追加で、このカードを使うときに、自分の手札を5枚トラッシュしてよい。\
              その場合、それぞれちがうタイプのポケモンも3枚まで選び、\
              手札に加えられる。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(5),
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
                    optional(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(5)),
                        Destination::Discard,
                        Var(0),
                    )),
                ),
                Effect::seq([
                    Effect::If {
                        cond: Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        then: Box::new(Effect::seq([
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
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::AllOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::DifferentTypeFromPicked,
                                ]),
                                selection: Selection::UpTo(n(3)),
                                store: Var(2),
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(1),
                                to: Destination::Hand,
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(2),
                                to: Destination::Hand,
                            },
                        ])),
                        otherwise: Some(Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::BasicEnergy,
                                selection: Selection::UpTo(n(2)),
                                store: Var(3),
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(3),
                                to: Destination::Hand,
                            },
                        ]))),
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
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
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを2枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 3、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを3枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::Exactly(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から基本エネルギーを4枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 2、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを2枚まで選び、トラッシュする。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(2)),
                Destination::Discard,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から好きなカードを2枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを好きな順番に入れ替えて、山札の上にもどす。
    Entry {
        key: "自分の山札から好きなカードを2枚選ぶ。\
              残りの山札を切り、選んだカードを好きな順番にして、山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 自分の山札から好きなカードを2枚選ぶ。
    // 規則 注記 残りの山札を切り、選んだカードを好きな順番に入れ替えて、山札の上にもどす。
    Entry {
        key: "自分の山札から好きなカードを2枚選ぶ。\
              残りの山札を切り、選んだカードを好きな順番に入れ替えて、\
              山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 3、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを3枚まで選び、トラッシュする。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(3)),
                Destination::Discard,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、トラッシュする。（値 5、好きなカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から好きなカードを5枚まで選び、トラッシュする。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::Any,
                Selection::UpTo(n(5)),
                Destination::Discard,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 悪ポケモンとエネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から悪ポケモンとエネルギーを1枚ずつ選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::PokemonOfType(EnergyType::Darkness), Var(0)),
                    (
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        Var(1),
                    ),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、水エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水エネルギーを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Water),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}をそれぞれ1枚ずつ選び、相手に見せて、手札に加える。（値 水ポケモンとグッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水ポケモンとグッズをそれぞれ1枚ずつ選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::PokemonOfType(EnergyType::Water), Var(0)),
                    (CardFilter::Trainer(TrainerKind::Item), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、水ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から水ポケモンを1枚選び、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Water),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、無色ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から無色ポケモンを3枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonOfType(EnergyType::Colorless),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、超タイプのたねポケモンまたは超エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から超タイプのたねポケモンまたは超エネルギーを1枚選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::AllOf(vec![
                        CardFilter::BasicPokemon,
                        CardFilter::PokemonOfType(EnergyType::Psychic),
                    ]),
                    CardFilter::EnergyOf(EnergyType::Psychic),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 進化ポケモンとエネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から進化ポケモンとエネルギーを1枚ずつ選び、相手に見せて、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (
                        CardFilter::AnyOf(vec![
                            CardFilter::PokemonOfStage(Stage::Stage1),
                            CardFilter::PokemonOfStage(Stage::Stage2),
                            CardFilter::PokemonOfStage(Stage::Mega),
                            CardFilter::PokemonOfStage(Stage::VMax),
                            CardFilter::PokemonOfStage(Stage::VStar),
                        ]),
                        Var(0),
                    ),
                    (
                        CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                            CardFilter::Pokemon,
                            CardFilter::AnyTrainer,
                        ]))),
                        Var(1),
                    ),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から進化ポケモンを1枚選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfStage(Stage::Stage1),
                    CardFilter::PokemonOfStage(Stage::Stage2),
                    CardFilter::PokemonOfStage(Stage::Mega),
                    CardFilter::PokemonOfStage(Stage::VMax),
                    CardFilter::PokemonOfStage(Stage::VStar),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、進化ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から進化ポケモンを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfStage(Stage::Stage1),
                    CardFilter::PokemonOfStage(Stage::Stage2),
                    CardFilter::PokemonOfStage(Stage::Mega),
                    CardFilter::PokemonOfStage(Stage::VMax),
                    CardFilter::PokemonOfStage(Stage::VStar),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、進化ポケモン（「ルールを持つポケモン」をのぞく））
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から進化ポケモン（「ルールを持つポケモン」をのぞく）を3枚まで\
              選び、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::AnyOf(vec![
                        CardFilter::PokemonOfStage(Stage::Stage1),
                        CardFilter::PokemonOfStage(Stage::Stage2),
                        CardFilter::PokemonOfStage(Stage::Mega),
                        CardFilter::PokemonOfStage(Stage::VMax),
                        CardFilter::PokemonOfStage(Stage::VStar),
                    ]),
                    CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                ]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、闘タイプのたねポケモンまたは「基本闘エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から闘タイプのたねポケモンまたは「基本闘エネルギー」を1枚選び\
              、相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::AllOf(vec![
                        CardFilter::BasicPokemon,
                        CardFilter::PokemonOfType(EnergyType::Fighting),
                    ]),
                    CardFilter::BasicEnergyOf(EnergyType::Fighting),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}をそれぞれ1枚ずつ選び、相手に見せて、手札に加える。（値 闘ポケモンとグッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から闘ポケモンとグッズをそれぞれ1枚ずつ選び、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::PokemonOfType(EnergyType::Fighting), Var(0)),
                    (CardFilter::Trainer(TrainerKind::Item), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札から雷エネルギーを4枚まで選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::EnergyOf(EnergyType::Lightning),
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から、HPが「{n}」以下の{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 60、3、ポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある、HPが「60」以下のポケモンを3枚まで、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![CardFilter::Pokemon, CardFilter::HpAtMost(Hp(60))]),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、ベンチに出す。（値 3、、それぞれちがうタイプのたねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある、それぞれちがうタイプのたねポケモンを3枚まで、\
              ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::AllOf(vec![
                    CardFilter::BasicPokemon,
                    CardFilter::DifferentTypeFromPicked,
                ]),
                Selection::UpTo(n(3)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、、名前に「ボール」とつくグッズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある、名前に「ボール」とつくグッズを2枚まで、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AllOf(vec![
                    CardFilter::Trainer(TrainerKind::Item),
                    CardFilter::NameContains(name_part("ボール")?),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「TAGTEAM」のカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「TAGTEAM」のカードを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::WithTag(CardTag::TagTeam),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から「{card_name}」を{n}枚まで選び、相手に見せて、手札に加える。（値 2）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「{card_name}」を2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::SameName(p.card(0)?),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札にある「スタジアム」を{n}枚、相手に見せてから、手札に加える。そして山札を切る。追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。その場合、「ポケモンのどうぐ」と「特殊エネルギー」も1枚ずつ手札に加えられる。（値 1、2）
    Entry {
        key: "自分の山札にある「スタジアム」を1枚、相手に見せてから、手札に加える。\
              そして山札を切る。\
              追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。\
              その場合、\
              「ポケモンのどうぐ」と「特殊エネルギー」も1枚ずつ手札に加えられる。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(
                            Expr::CardsIn {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
                            },
                            Cmp::Ge,
                            n(2),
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
                    optional(Effect::take_cards(
                        CardZone::Hand,
                        CardFilter::Any,
                        Selection::Exactly(n(2)),
                        Destination::Discard,
                        Var(0),
                    )),
                ),
                Effect::seq([
                    Effect::If {
                        cond: Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        then: Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::Trainer(TrainerKind::Stadium),
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::Trainer(TrainerKind::Tool),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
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
                                selection: Selection::Exactly(n(1)),
                                store: Var(3),
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(1),
                                to: Destination::Hand,
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(2),
                                to: Destination::Hand,
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(3),
                                to: Destination::Hand,
                            },
                        ])),
                        otherwise: Some(Box::new(Effect::seq([
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Zone {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Deck,
                                },
                                filter: CardFilter::Trainer(TrainerKind::Stadium),
                                selection: Selection::Exactly(n(1)),
                                store: Var(4),
                            },
                            Effect::MoveCardsRevealed {
                                cards: Var(4),
                                to: Destination::Hand,
                            },
                        ]))),
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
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
            ))
            .into())
        },
    },
    // 全体 自分の山札にある「ポケモンGX」を{n}枚、相手に見せてから、手札に加える。そして山札を切る。（値 1）
    Entry {
        key: "自分の山札にある「ポケモンGX」を1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::Gx),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「ポケモンGX」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「ポケモンGX」を2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::PokemonWithTag(CardTag::Gx),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、「ポケモンのどうぐ」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある「ポケモンのどうぐ」を2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、ベンチに出す。（値 1、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるたねポケモンを1枚、ベンチに出す。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::Exactly(n(1)),
                Destination::Bench,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、たねポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるたねポケモンを2枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicPokemon,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、にげるためのエネルギーが4個のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるにげるためのエネルギーが4個のポケモンを3枚まで、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::RetreatCostIs(RetreatCost(4)),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 グッズと雷エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるグッズと雷エネルギーを1枚ずつ、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(
                UseEffect::new(Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Trainer(TrainerKind::Item), Var(0)),
                    (CardFilter::EnergyOf(EnergyType::Lightning), Var(1)),
                ]))
                .into(),
            )
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 3、サポート）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるサポートを3枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::UpTo(n(3)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、{mine}につける。（値 1、フェアリーエネルギー、自分のポケモン）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にあるフェアリーエネルギーを1枚、自分のポケモンにつける。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                Effect::seq([
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Deck,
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
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から{cards}を1枚選び、相手に見せて、手札に加える。そして山札を切る。後攻プレイヤーの最初の番なら、手札に加えられる{cards}の枚数は{n}枚までになる。（値 3、基本エネルギー、基本エネルギー）
    Entry {
        key: "自分の山札にある基本エネルギーを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。\
              後攻プレイヤーの最初の番に使ったなら、\
              手札に加えられる基本エネルギーの枚数は3枚までになる。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::SecondPlayersFirstTurn,
                then: Box::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergy,
                    Selection::UpTo(n(3)),
                    Destination::Hand,
                    Var(1),
                )),
                otherwise: Some(Box::new(Effect::search_deck_revealed(
                    CardFilter::BasicEnergy,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))),
            })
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
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 4、基本エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある基本エネルギーを4枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::BasicEnergy,
                Selection::UpTo(n(4)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、草タイプのたねポケモンまたは草エネルギー）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある草タイプのたねポケモンまたは草エネルギーを1枚、\
              相手に見せてから、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::AnyOf(vec![
                    CardFilter::AllOf(vec![
                        CardFilter::BasicPokemon,
                        CardFilter::PokemonOfType(EnergyType::Grass),
                    ]),
                    CardFilter::EnergyOf(EnergyType::Grass),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札から{cards}を1枚選び、相手に見せて、手札に加える。そして山札を切る。後攻プレイヤーの最初の番なら、手札に加えられる{cards}の枚数は{n}枚までになる。（値 5、鋼ポケモン、鋼ポケモン）
    Entry {
        key: "自分の山札にある鋼ポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。\
              後攻プレイヤーの最初の番に使ったなら、\
              手札に加えられる鋼ポケモンの枚数は5枚までになる。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::SecondPlayersFirstTurn,
                then: Box::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Metal),
                    Selection::UpTo(n(5)),
                    Destination::Hand,
                    Var(1),
                )),
                otherwise: Some(Box::new(Effect::search_deck_revealed(
                    CardFilter::PokemonOfType(EnergyType::Metal),
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ))),
            })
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
            ))
            .into())
        },
    },
    // 句 自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、（プリズムスター）のカード）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の山札にある（プリズムスター）のカードを2枚まで、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::search_deck_revealed(
                CardFilter::WithTag(CardTag::PrismStar),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
            ))
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。自分のトラッシュに「{card_name}」（このカードをのぞく）があるなら、その枚数×{n}枚ぶん、さらに山札を引く。（値 1、2）
    Entry {
        key: "自分の山札を1枚引く。\
              自分のトラッシュに「{card_name}」（このカードをのぞく）がある\
              なら、その枚数×2枚ぶん、さらに山札を引く。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(
                        Expr::CardsMatching {
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        n(2),
                    ),
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(2),
            })
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 句 この番、{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。（値 20、自分のポケモン）
    Entry {
        key: "自分の山札を2枚引く。\
              この番、自分のポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+20」される。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::ApplyContinuousToPlayer {
                    player: PlayerSpec::You,
                    recipients: Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    effect: ContinuousEffect::DamageToOpponentsActive(20),
                    duration: Duration::ThisTurn,
                    per: None,
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 規則 コインを1回投げオモテなら、 ＋ 句 この「{card_name}」はトラッシュせず、手札にもどす。
    Entry {
        key: "自分の山札を2枚引く。\
              その後、コインを1回投げオモテなら、\
              この「{card_name}」はトラッシュせずに、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(1),
                    },
                    Effect::when(
                        Cond::heads(Var(1)),
                        Effect::seq([
                            Effect::CollectCards {
                                from: CardSource::Playing,
                                filter: CardFilter::Any,
                                store: Var(0),
                            },
                            Effect::MoveCards {
                                cards: Var(0),
                                to: Destination::Hand,
                            },
                        ]),
                    ),
                ])),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 規則 コインを1回投げオモテなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、水エネルギー、ベンチポケモン）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、コインを1回投げオモテなら、\
              自分のトラッシュから水エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(2),
                    },
                    Effect::when(
                        Cond::heads(Var(2)),
                        Effect::when(
                            Cond::has_pokemon(
                                PokemonGroup::Bench(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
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
                ])),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 規則 コインを1回投げオモテなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、炎エネルギー、ベンチポケモン）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、コインを1回投げオモテなら、\
              自分のトラッシュから炎エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(2),
                    },
                    Effect::when(
                        Cond::heads(Var(2)),
                        Effect::when(
                            Cond::has_pokemon(
                                PokemonGroup::Bench(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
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
                        ),
                    ),
                ])),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 規則 コインを1回投げオモテなら、 ＋ 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分のトラッシュ、雷エネルギー、ベンチポケモン）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、コインを1回投げオモテなら、\
              自分のトラッシュから雷エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(2),
                    },
                    Effect::when(
                        Cond::heads(Var(2)),
                        Effect::when(
                            Cond::has_pokemon(
                                PokemonGroup::Bench(PlayerSpec::You),
                                PokemonFilter::Any,
                            ),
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
                        ),
                    ),
                ])),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 規則 〜なら、：名前に「伝説」とつくスタジアムが場に出ている ＋ 句 この「{card_name}」はトラッシュせず、手札にもどす。
    Entry {
        key: "自分の山札を2枚引く。\
              その後、名前に「伝説」とつくスタジアムが場に出ているなら、\
              この「{card_name}」はトラッシュせず、手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::NameContains(name_part("伝説")?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Playing,
                            filter: CardFilter::Any,
                            store: Var(0),
                        },
                        Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Hand,
                        },
                    ]),
                )),
            )
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。その後、場に「{card_name}」が出ているなら、この「{card_name}」はトラッシュせず、山札にもどして切る。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、場に「{card_name}」が出ているなら、\
              この「{card_name}」はトラッシュせず、山札にもどして切る。",
        build: |p| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Effect::seq([
                        Effect::CollectCards {
                            from: CardSource::Playing,
                            filter: CardFilter::Any,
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
                )),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 句 相手の手札からオモテを見ないで{n}枚選び、トラッシュする。（値 1）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、相手の手札からオモテを見ないで、1枚トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::seq([
                    Effect::PickUnseen {
                        player: PlayerSpec::Opponent,
                        count: n(1),
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ])),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 句 {who}のHPを「{n}」回復する。（値 20、自分のバトルポケモン）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、自分のバトルポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::Heal {
                    target: Target::Active(PlayerSpec::You),
                    amount: n(20),
                }),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 句 自分のバトルポケモンの特殊状態を、すべて回復する。
    Entry {
        key: "自分の山札を2枚引く。\
              その後、自分のバトルポケモンの特殊状態をすべて回復する。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::RecoverConditions {
                    target: Target::Active(PlayerSpec::You),
                }),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 その後、 ＋ 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分の手札、草エネルギー、ベンチポケモン）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、自分の手札から草エネルギーを2枚まで選び、\
              ベンチポケモン1匹につける。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::when(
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
            )
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。その後、自分の手札が{n}枚以上あるなら、さらに{n}枚引く。（値 2、10、2）
    Entry {
        key: "自分の山札を2枚引く。\
              その後、自分の手札が10枚以上あるなら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                }
                .and_then(Effect::when(
                    Cond::Compare(
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        Cmp::Ge,
                        n(10),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                )),
            )
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              ウラになっている自分のサイドのオモテをすべて見てから、もとにもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::LookAtPrizes {
                    player: PlayerSpec::You,
                    store: Var(0),
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 コインを1回投げオモテなら、 ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。コインを1回投げオモテなら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::when(
                        Cond::heads(Var(0)),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(2),
                        },
                    ),
                ]),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：前の相手の番に、自分のポケモンがきぜつしていた ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              前の相手の番に、自分のポケモンがきぜつしていたなら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::KnockedOutLastTurn(PlayerSpec::You),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：場に「{card_name}」が出ている ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              場に「{card_name}」が出ているなら、さらに2枚引く。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::Stadium,
                            filter: CardFilter::SameName(p.card(0)?),
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：場に自分のスタジアムが出ている ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              場に自分のスタジアムが出ているなら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::Compare(
                        Expr::CardsMatching {
                            from: CardSource::StadiumOf(PlayerSpec::You),
                            filter: CardFilter::Any,
                        },
                        Cmp::Ge,
                        n(1),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：後攻プレイヤーの最初の番に使った ＋ 句 さらに{n}枚引く。（値 3）
    Entry {
        key: "自分の山札を2枚引く。\
              後攻プレイヤーの最初の番に使ったなら、さらに3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::SecondPlayersFirstTurn,
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 3） ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              相手のサイドの残り枚数が3枚以下なら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Le, n(3)),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚・{n}枚・{n}枚（値 5、3、1） ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              相手のサイドの残り枚数が5枚・3枚・1枚なら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::Or(vec![
                        Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(5)),
                        Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(3)),
                        Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(1)),
                    ]),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚・{n}枚・{n}枚（値 6、4、2） ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              相手のサイドの残り枚数が6枚・4枚・2枚なら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::Or(vec![
                        Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(6)),
                        Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(4)),
                        Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Eq, n(2)),
                    ]),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンVMAX」） ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              相手のバトルポケモンが「ポケモンVMAX」なら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::WithTag(CardTag::VMax),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：相手のバトルポケモンが{kind}（値 「ポケモンex」） ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              相手のバトルポケモンが「ポケモンex」なら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::Opponent),
                        PokemonFilter::WithTag(CardTag::Ex),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 句 相手の手札を見る。
    // 句 相手の山札を上から{n}枚見て、もとにもどす。（値 1）
    Entry {
        key: "自分の山札を2枚引く。相手の手札を見る。\
              相手の山札を上から1枚見て、もとにもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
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
                Effect::LookAtDeckTop {
                    player: PlayerSpec::Opponent,
                    count: n(1),
                    store: Var(1),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに{n}枚引く。（値 2、2）
    Entry {
        key: "自分の山札を2枚引く。\
              相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::seq([
                    Effect::PlayRockPaperScissors { store: Var(0) },
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(0)), Cmp::Ge, n(1)),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(2),
                        },
                    ),
                ]),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 句 自分のトラッシュから{cards}を{n}枚選び、相手に見せて、手札に加える。（値 1、基本エネルギー）
    Entry {
        key: "自分の山札を2枚引く。\
              自分のトラッシュから基本エネルギーを1枚選び、相手に見せて、\
              手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::take_cards(
                    CardZone::Discard,
                    CardFilter::BasicEnergy,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(0),
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：自分のバトルポケモンが{kind}（値 「TAGTEAM」のポケモン） ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              自分のバトルポケモンが「TAGTEAM」なら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::You),
                        PokemonFilter::WithTag(CardTag::TagTeam),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：自分のバトルポケモンが名前に「ヒスイ」とつくポケモン ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              自分のバトルポケモンが名前に「ヒスイ」とつくポケモンなら、\
              さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Active(PlayerSpec::You),
                        PokemonFilter::NameContains(name_part("ヒスイ")?),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 2）
    // 規則 〜なら、：自分の場に「{card_name}」がいる ＋ 句 さらに{n}枚引く。（値 2）
    Entry {
        key: "自分の山札を2枚引く。\
              自分の場に「{card_name}」がいるなら、さらに2枚引く。",
        build: |p| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(2),
                },
                Effect::when(
                    Cond::has_pokemon(
                        PokemonGroup::Field(PlayerSpec::You),
                        PokemonFilter::SameName(p.card(0)?),
                    ),
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: n(3),
            })
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。その後、相手は相手自身のベンチポケモンが{n}匹になるまで、ポケモンをトラッシュする。（値 3、3）
    Entry {
        key: "自分の山札を3枚引く。\
              その後、相手は相手自身のベンチポケモンが3匹になるまで、\
              ポケモンをトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }
                .and_then(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::Opponent,
                        from: PokemonGroup::Bench(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(sub(
                            Expr::PokemonCount(Target::Bench(PlayerSpec::Opponent)),
                            n(3),
                        )),
                        store: Var(0),
                    },
                    Effect::DiscardPokemon {
                        player: PlayerSpec::Opponent,
                        pokemon: Var(0),
                    },
                ])),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 その後、 ＋ 句 自分の手札を{n}枚トラッシュする。（値 1）
    Entry {
        key: "自分の山札を3枚引く。その後、自分の手札を1枚トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }
                .and_then(Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 規則 その後、 ＋ 句 自分の手札を{n}枚まで選び、トラッシュする。（値 3）
    // 規則 注記 （必ず1枚はトラッシュする。）
    Entry {
        key: "自分の山札を3枚引く。その後、自分の手札を3枚まで選び、トラッシュする。\
              （必ず1枚はトラッシュする。）",
        build: |_| {
            Ok(UseEffect::new(
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }
                .and_then(Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Between(n(1), n(3)),
                    Destination::Discard,
                    Var(0),
                )),
            )
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 句 場に出ているスタジアムをトラッシュする。
    Entry {
        key: "自分の山札を3枚引く。場に出ているスタジアムをトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を{n}枚引く。（値 3）
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "自分の山札を3枚引く。相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                Effect::switch_opponent_active(Var(0)),
            ]))
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。相手は、のぞむなら、山札を{n}枚引く。その場合、自分は、さらに山札を{n}枚引く。（値 3、1、1）
    Entry {
        key: "自分の山札を3枚引く。相手は、のぞむなら、山札を1枚引く。\
              その場合、自分は、さらに山札を1枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                },
                Effect::Optional {
                    chooser: PlayerSpec::Opponent,
                    effect: Box::new(Effect::seq([
                        Effect::Draw {
                            player: PlayerSpec::Opponent,
                            count: n(1),
                        },
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(1),
                        },
                    ])),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。このカードを使った番の終わりに、自分の手札が{n}枚以上あるなら、その手札が{n}枚になるように、山札にもどして切る。（値 4、3、2）
    Entry {
        key: "自分の山札を4枚引く。\
              このカードを使った番の終わりに、自分の手札が3枚以上あるなら、\
              その手札が2枚になるように、山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(4),
                },
                Effect::ListenForYou {
                    trigger: Box::new(Trigger {
                        when: TriggerWhen::EndOfTurn(Whose::Own),
                        effect: Effect::when(
                            Cond::Compare(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                Cmp::Gt,
                                n(2),
                            ),
                            Effect::seq([
                                Effect::ChooseCards {
                                    chooser: PlayerSpec::You,
                                    from: CardSource::Zone {
                                        player: PlayerSpec::You,
                                        zone: CardZone::Hand,
                                    },
                                    filter: CardFilter::Any,
                                    selection: Selection::Exactly(sub(
                                        Expr::CardsIn {
                                            player: PlayerSpec::You,
                                            zone: CardZone::Hand,
                                        },
                                        n(2),
                                    )),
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
                        ),
                    }),
                    duration: Duration::ThisTurn,
                },
            ]))
            .into())
        },
    },
    // 全体 自分の山札を{n}枚引く。このカードを使った番の終わりに、自分の手札が{n}枚以上あるなら、自分の手札をすべてトラッシュする。（値 4、5）
    Entry {
        key: "自分の山札を4枚引く。\
              このカードを使った番の終わりに、自分の手札が5枚以上あるなら、\
              自分の手札をすべてトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(4),
                },
                Effect::ListenForYou {
                    trigger: Box::new(Trigger {
                        when: TriggerWhen::EndOfTurn(Whose::Own),
                        effect: Effect::when(
                            Cond::Compare(
                                Expr::CardsIn {
                                    player: PlayerSpec::You,
                                    zone: CardZone::Hand,
                                },
                                Cmp::Ge,
                                n(5),
                            ),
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
                        ),
                    }),
                    duration: Duration::ThisTurn,
                },
            ]))
            .into())
        },
    },
    // 全体 自分の山札を上から1枚ずつオモテにして、最初に出た「サポート」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。
    Entry {
        key: "自分の山札を上から1枚ずつオモテにして、最初に出た「サポート」を、\
              相手に見せてから手札に加える。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                            Expr::CountOf(Var(1), CardFilter::Trainer(TrainerKind::Supporter)),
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
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    store: Var(2),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(2),
                    to: Destination::Hand,
                },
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
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から1枚ずつオモテにして、最初に出た「サポート」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。
    Entry {
        key: "自分の山札を上から1枚ずつオモテにして、最初に出たサポートを、\
              相手に見せてから手札に加える。\
              その後、オモテにしたカードをすべて山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                            Expr::CountOf(Var(1), CardFilter::Trainer(TrainerKind::Supporter)),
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
                    filter: CardFilter::Trainer(TrainerKind::Supporter),
                    store: Var(2),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(2),
                    to: Destination::Hand,
                },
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
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から1枚オモテにして、そのカードが基本エネルギーなら、自分のポケモンにつける。基本エネルギーでないなら、もとにもどす。
    Entry {
        key: "自分の山札を上から1枚オモテにして、そのカードが基本エネルギーなら、\
              自分のポケモンにつける。基本エネルギーでないなら、もとにもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::when(
                    Cond::Compare(
                        Expr::CountOf(Var(0), CardFilter::BasicEnergy),
                        Cmp::Ge,
                        n(1),
                    ),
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
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から1枚オモテにして、そのカードが{type}エネルギーなら、自分のベンチポケモンにつける。{type}エネルギーでないなら、相手に見せて、手札に加える。（値 闘、闘）
    Entry {
        key: "自分の山札を上から1枚オモテにして、そのカードが闘エネルギーなら、\
              自分のベンチポケモンにつける。\
              闘エネルギーでないなら、相手に見せて、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::Reveal { cards: Var(0) },
                Effect::If {
                    cond: Cond::Compare(
                        Expr::CountOf(Var(0), CardFilter::EnergyOf(EnergyType::Fighting)),
                        Cmp::Ge,
                        n(1),
                    ),
                    then: Box::new(Effect::seq([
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
                    otherwise: Some(Box::new(Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Hand,
                    })),
                },
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Bench(PlayerSpec::You),
                PokemonFilter::Any,
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から1枚見て、そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。
    Entry {
        key: "自分の山札を上から1枚見て、そのカードを手札に加える。\
              または、そのカードをトラッシュし、自分の山札を1枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚見て、もとにもどす。その後、2つの効果から1つを選んで使う。◆自分の手札をすべてトラッシュし、山札を{n}枚引く。◆自分の手札をすべてトラッシュし、山札を下から{n}枚引く。（値 1、5、5）
    Entry {
        key: "自分の山札を上から1枚見て、もとにもどす。\
              その後、2つの効果から1つを選んで使う。\
              ◆自分の手札をすべてトラッシュし、山札を5枚引く。\
              ◆自分の手札をすべてトラッシュし、山札を下から5枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(1),
                },
                Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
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
                            Effect::DrawFromBottom {
                                player: PlayerSpec::You,
                                count: n(5),
                            },
                        ]),
                    ],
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
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から1枚見て、もとにもどす。のぞむなら、ウラになっている自分のサイドを1枚選び、自分の山札の上のカードと、ウラのまま入れ替える。
    Entry {
        key: "自分の山札を上から1枚見て、もとにもどす。\
              のぞむなら、ウラになっている自分のサイドを1枚選び、\
              自分の山札の上のカードと、ウラのまま入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(1),
                    store: Var(0),
                },
                Effect::when(
                    Cond::Compare(Expr::FaceDownPrizes(PlayerSpec::You), Cmp::Ge, n(1)),
                    optional(Effect::seq([
                        Effect::ChooseFaceDownPrize {
                            player: PlayerSpec::You,
                            store: Var(1),
                        },
                        Effect::SwapPrizeWithDeckTop { prize: Var(1) },
                    ])),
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
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュする。（値 2）
    Entry {
        key: "自分の山札を上から2枚トラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: n(2),
                store: Var(0),
            })
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 2、1）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から2枚見て、どちらか1枚を手札に加える。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、どちらか{n}枚を選び、手札に加える。（値 2、1）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。または、そのカードをすべてウラにして切り、山札の下にもどす。（値 3）
    Entry {
        key: "自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。\
              または、そのカードをすべてウラにして切り、山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
                Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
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
                        Effect::ShuffleToDeckBottom { cards: Var(0) },
                    ],
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、2）
    // 規則 注記 残りのカードはすべてウラにして切り、山札の下にもどす。
    Entry {
        key: "自分の山札を上から4枚見て、その中からカードを2枚選び、手札に加える。\
              残りのカードはすべてウラにして切り、山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::ShuffleToDeckBottom { cards: Var(2) },
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。（値 4、サポート）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から4枚見て、その中からサポートを好きなだけ選び、\
              相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(4),
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、2）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から4枚見て、その中にあるカードを2枚、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚見る。そのカードを好きな順番に入れ替えて、山札の上にもどす。または、そのカードを山札にもどして切る。（値 4）
    Entry {
        key: "自分の山札を上から4枚見る。\
              そのカードを好きな順番に入れ替えて、山札の上にもどす。\
              または、そのカードを山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(4),
                    store: Var(2),
                },
                Effect::ChooseOne {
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
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ],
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
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}（「{card_name}」をのぞく）を{n}枚選び、相手に見せて、手札に加える。（値 4、1、トレーナーズ）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から4枚見る。\
              その中からトレーナーズ（「{card_name}」をのぞく）を1枚選び、\
              相手に見せてから、手札に加える。残りのカードは山札にもどし、山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(4),
                CardFilter::AllOf(vec![
                    CardFilter::AnyTrainer,
                    CardFilter::Not(Box::new(CardFilter::SameName(p.card(0)?))),
                ]),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚オモテにして、相手にその中からカードを{n}枚選んでもらう。自分は選ばれたカードをトラッシュし、残りのカードは手札に加える。（値 5、2）
    Entry {
        key: "自分の山札を上から5枚オモテにして、\
              相手にその中からカードを2枚選んでもらう。\
              自分は選ばれたカードをトラッシュし、残りのカードは手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(0),
                    },
                    Effect::Reveal { cards: Var(0) },
                ]),
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(2)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にあるエネルギーをすべて、{to}に好きなようにつける。（値 5、ベンチの闘ポケモン）
    Entry {
        key: "自分の山札を上から5枚トラッシュし、その中にあるエネルギーをすべて、\
              ベンチの闘ポケモンに好きなようにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::attach_freely_among(
                    Var(1),
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Fighting),
                    Var(2),
                    Var(3),
                ),
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、{to}に好きなようにつける。（値 5、2、「基本雷エネルギー」、ベンチの雷ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から5枚見て、\
              その中から「基本雷エネルギー」を2枚まで選び、\
              ベンチの雷ポケモンに好きなようにつける。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Bench(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Lightning),
                ),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(5),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::BasicEnergyOf(EnergyType::Lightning),
                        selection: Selection::UpTo(n(2)),
                        store: Var(1),
                    },
                    Effect::attach_freely_among(
                        Var(1),
                        PokemonGroup::Bench(PlayerSpec::You),
                        PokemonFilter::OfType(EnergyType::Lightning),
                        Var(2),
                        Var(3),
                    ),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚見て、その中からカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。（値 5）
    Entry {
        key: "自分の山札を上から5枚見て、その中からカードを1枚選ぶ。\
              残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::DeckTop,
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 5、3）
    // 規則 注記 残りのカードはロストゾーンに置く。
    Entry {
        key: "自分の山札を上から5枚見て、その中からカードを3枚選び、手札に加える。\
              残りのカードはロストゾーンに置く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(n(3)),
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
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚見て、その中からカードを好きなだけ選び、トラッシュする。残りのカードは好きな順番に入れ替えて、山札の上にもどす。（値 5）
    Entry {
        key: "自分の山札を上から5枚見て、その中からカードを好きなだけ選び、\
              トラッシュする。残りのカードは好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(5),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    selection: Selection::AnyNumber,
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Discard,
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
                        to: Destination::DeckTop,
                    },
                ]),
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 5）
    Entry {
        key: "自分の山札を上から5枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚トラッシュし、その中にある基本エネルギーをすべて、自分のベンチの{type}ポケモン1匹につける。（値 6、ドラゴン）
    Entry {
        key: "自分の山札を上から6枚トラッシュし、その中にある基本エネルギーをすべて、\
              自分のベンチのドラゴンポケモン1匹につける。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::DiscardDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::CollectCards {
                    from: CardSource::Chosen(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    store: Var(1),
                },
                Effect::when(
                    Cond::And(vec![
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                        Cond::has_pokemon(
                            PokemonGroup::Bench(PlayerSpec::You),
                            PokemonFilter::OfType(EnergyType::Dragon),
                        ),
                    ]),
                    Effect::when(
                        Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                        Effect::seq([
                            Effect::ChoosePokemon {
                                chooser: PlayerSpec::You,
                                from: PokemonGroup::Bench(PlayerSpec::You),
                                filter: PokemonFilter::OfType(EnergyType::Dragon),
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
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 6、2）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から6枚見て、その中からカードを2枚選び、手札に加える。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、自分のポケモンにつける。（値 6、1、基本エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から6枚見て、その中から基本エネルギーを1枚選び、\
              自分のポケモンにつける。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(1)),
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 6、2）
    // 規則 注記 残りのカードはトラッシュする。
    Entry {
        key: "自分の山札を上から6枚見て、その中にあるカードを2枚、手札に加える。\
              残りのカードはトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、自分のベンチの{kind}につける。（値 6、1、基本エネルギー、たねポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から6枚見て、その中の基本エネルギーを1枚選び、\
              自分のベンチのたねポケモンにつける。\
              残りのカードは山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(6),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::when(
                    Cond::Compare(Expr::Count(Var(1)), Cmp::Ge, n(1)),
                    Effect::seq([
                        Effect::ChoosePokemon {
                            chooser: PlayerSpec::You,
                            from: PokemonGroup::Bench(PlayerSpec::You),
                            filter: PokemonFilter::OfStage(Stage::Basic),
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚トラッシュし、その中にある{cards}をすべて、相手に見せて、手札に加える。（値 7、グッズ）
    Entry {
        key: "自分の山札を上から7枚トラッシュし、その中にあるグッズをすべて、\
              相手に見せてから、手札に加える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::seq([
                    Effect::DiscardDeckTop {
                        player: PlayerSpec::You,
                        count: n(7),
                        store: Var(0),
                    },
                    Effect::CollectCards {
                        from: CardSource::Chosen(Var(0)),
                        filter: CardFilter::Trainer(TrainerKind::Item),
                        store: Var(1),
                    },
                ]),
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。（値 7、「ポケモンのどうぐ」）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、\
              その中から「ポケモンのどうぐ」を好きなだけ選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Trainer(TrainerKind::Tool),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、サポート）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、その中からサポートを1枚選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 7、ポケモンとトレーナーズ）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、\
              その中からポケモンとトレーナーズを1枚ずつ選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(7),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::AnyTrainer,
                        selection: Selection::Exactly(n(1)),
                        store: Var(2),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(1),
                        to: Destination::Hand,
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(2),
                        to: Destination::Hand,
                    },
                ]),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、その中からポケモンを1枚選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 全体 自分の山札を上から{n}枚見て、その中から{type}ポケモンを1枚選び、ベンチに出す。残りのカードはすべてウラにして切り、山札の下にもどす。（最初の自分の番には使えない。）（値 7、悪）
    Entry {
        key: "自分の山札を上から7枚見て、その中から悪ポケモンを1枚選び、\
              ベンチに出す。残りのカードはすべてウラにして切り、山札の下にもどす。\
              （最初の自分の番には使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: n(7),
                    store: Var(0),
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::AllOf(vec![
                        CardFilter::PokemonOfType(EnergyType::Darkness),
                        CardFilter::CanBeBenched,
                    ]),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Bench,
                },
                Effect::CollectCards {
                    from: CardSource::Looked(Var(0)),
                    filter: CardFilter::Any,
                    store: Var(2),
                },
                Effect::ShuffleToDeckBottom { cards: Var(2) },
            ]))
            .when(Cond::And(vec![
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Cond::Not(Box::new(Cond::FirstTurnOf(PlayerSpec::You))),
            ]))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{sum}を好きなだけ選び、相手に見せて、手札に加える。（値 7、水ポケモンと水エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、\
              その中から水ポケモンと水エネルギーを好きなだけ選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Water),
                    CardFilter::EnergyOf(EnergyType::Water),
                ]),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{sum}を合計{n}枚まで選び、相手に見せて、手札に加える。（値 7、2、草ポケモンと「基本草エネルギー」）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見て、\
              その中から草ポケモンと「基本草エネルギー」を合計2枚まで選び、\
              相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::AnyOf(vec![
                    CardFilter::PokemonOfType(EnergyType::Grass),
                    CardFilter::BasicEnergyOf(EnergyType::Grass),
                ]),
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中からエネルギーを1枚選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。（値 7、エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中からエネルギーを好きなだけ選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、サポート）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中からサポートを1枚選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中からポケモンを1枚選び、相手に見せて、手札に加える。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中からポケモンを1枚選び、相手に見せてから、手札に加えてよい。\
              残りのカードは山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 7、1、エネルギー）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中にあるエネルギーを1枚、相手に見せてから、手札に加えてよい。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                    CardFilter::Pokemon,
                    CardFilter::AnyTrainer,
                ]))),
                Selection::UpTo(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 7、1、サポート）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中にあるサポートを1枚、相手に見せてから、手札に加えてよい。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Trainer(TrainerKind::Supporter),
                Selection::UpTo(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 7、2、トレーナーズ）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中にあるトレーナーズを2枚まで、相手に見せてから、手札に加えてよい。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::AnyTrainer,
                Selection::UpTo(n(2)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 7、1、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から7枚見る。\
              その中にあるポケモンを1枚、相手に見せてから、手札に加えてよい。\
              残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(7),
                CardFilter::Pokemon,
                Selection::UpTo(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を上から{n}枚見て、その中から{cards}を好きなだけ選び、相手に見せて、手札に加える。（値 8、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を上から8枚見て、その中からポケモンを好きなだけ選び、\
              相手に見せて、手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Top,
                n(8),
                CardFilter::Pokemon,
                Selection::AnyNumber,
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を下から{n}枚引く。（値 3）
    Entry {
        key: "自分の山札を下から3枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::DrawFromBottom {
                player: PlayerSpec::You,
                count: n(3),
            })
            .into())
        },
    },
    // 句 自分の山札を下から{n}枚見て、好きな順番に入れ替えて、山札の上にもどす。（値 3）
    Entry {
        key: "自分の山札を下から3枚見て、好きな順番に入れ替えて、山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckBottom {
                    player: PlayerSpec::You,
                    count: n(3),
                    store: Var(0),
                },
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を下から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、2）
    // 規則 注記 残りのカードは好きな順番に入れ替えて、山札の下にもどす。
    Entry {
        key: "自分の山札を下から4枚見て、その中にあるカードを2枚、手札に加える。\
              残りのカードは、好きな順番に入れ替えて、山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckBottom {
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を下から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 4、2）
    // 規則 注記 残りのカードは好きな順番に入れ替えて、山札の下にもどす。
    Entry {
        key: "自分の山札を下から4枚見て、その中にある好きなカードを2枚、\
              手札に加える。残りのカードは好きな順番に入れ替えて、山札の下にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::LookAtDeckBottom {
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
            ]))
            .into())
        },
    },
    // 句 自分の山札を下から{n}枚見て、その中から{cards}を{n}枚選び、相手に見せて、手札に加える。（値 7、1、ポケモン）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を下から7枚見て、その中からポケモンを1枚選び、相手に見せて、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::look_and_take_revealed(
                DeckEnd::Bottom,
                n(7),
                CardFilter::Pokemon,
                Selection::Exactly(n(1)),
                Destination::Hand,
                Var(0),
                Var(1),
            ))
            .into())
        },
    },
    // 句 自分の山札を下から{n}枚見て、その中から「{card_name}」を{n}枚選び、ベンチに出す。（値 7、1）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の山札を下から7枚見る。\
              その中から「{card_name}」を1枚選び、ベンチに出してよい。\
              残りのカードは山札にもどし、山札を切る。",
        build: |p| {
            Ok(UseEffect::new(Effect::when(
                Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, n(1)),
                Effect::seq([
                    Effect::LookAtDeckBottom {
                        player: PlayerSpec::You,
                        count: n(7),
                        store: Var(0),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(0)),
                        filter: CardFilter::SameName(p.card(0)?),
                        selection: Selection::Exactly(n(1)),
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
            .into())
        },
    },
    // 全体 自分の{type}ポケモンを{n}匹まで選び、自分の山札から「基本{type}エネルギー」を1枚ずつつける。そして山札を切る。バトルポケモンにつけた場合、そのポケモンを{condition}にする。（値 悪、2、悪、どく）
    Entry {
        key: "自分の悪ポケモンを2匹まで選び、\
              自分の山札から「基本悪エネルギー」を1枚ずつつける。そして山札を切る。\
              バトルポケモンにつけた場合、そのポケモンをどくにする。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(
                    PokemonGroup::Field(PlayerSpec::You),
                    PokemonFilter::OfType(EnergyType::Darkness),
                ),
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
                                filter: CardFilter::BasicEnergyOf(EnergyType::Darkness),
                                selection: Selection::Exactly(n(1)),
                                store: Var(2),
                            },
                            Effect::AttachEnergy {
                                cards: Var(2),
                                to: Target::Chosen(Var(1)),
                            }
                            .and_then(Effect::when(
                                Cond::IsActive(Target::Chosen(Var(1))),
                                Effect::apply_condition(
                                    Target::Chosen(Var(1)),
                                    SpecialCondition::Poisoned,
                                ),
                            )),
                        ])),
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ]),
            ))
            .into())
        },
    },
    // 句 自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。
    // 規則 注記 （最初の自分の番や、出したばかりのポケモンには使えない。）
    Entry {
        key: "自分の手札から2進化ポケモンを1枚選び、\
              そのポケモンへと進化する自分の場のたねポケモンにのせ、\
              1進化をとばして進化させる。\
              （最初の自分の番と、この番出したばかりのポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SkipsStage1,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SkipsStage1Into(Var(0)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Evolve {
                    card: Var(0),
                    pokemon: Var(1),
                },
            ]))
            .into())
        },
    },
    // 句 自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。
    // 規則 注記 （最初の自分の番や、出したばかりのポケモンには使えない。）
    Entry {
        key: "自分の手札から2進化ポケモンを1枚選び、\
              そのポケモンへと進化する自分の場のたねポケモンにのせ、\
              1進化をとばして進化させる。\
              （最初の自分の番や、出したばかりのポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SkipsStage1,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SkipsStage1Into(Var(0)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Evolve {
                    card: Var(0),
                    pokemon: Var(1),
                },
            ]))
            .into())
        },
    },
    // 句 自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。
    // 規則 注記 （最初の自分の番や、出したばかりのポケモンには使えない。）
    Entry {
        key: "自分の手札から2進化ポケモンを1枚選び、\
              そのポケモンへと進化する自分の場のたねポケモンにのせて進化させる。\
              （最初の自分の番と、この番出したばかりのたねポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SkipsStage1,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SkipsStage1Into(Var(0)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Evolve {
                    card: Var(0),
                    pokemon: Var(1),
                },
            ]))
            .into())
        },
    },
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、「プラズマ団」のカード）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 4）
    Entry {
        key: "自分の手札から「プラズマ団」のカードを1枚選び、トラッシュする。\
              その後、自分の山札を4枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::WithTag(CardTag::TeamPlasma),
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(4),
                }),
            )
            .into())
        },
    },
    // 全体 自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。相手はそのポケモンのHPを答える。ウラにしたポケモンをオモテにして、正解なら、相手は山札を{n}枚引く。不正解なら、自分は山札を{n}枚引く。その後、置いたカードを自分の手札にもどす。（値 4、4）
    Entry {
        key: "自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、\
              ウラにして置く。相手はそのポケモンのHPを答える。\
              ウラにしたポケモンをオモテにして、正解なら、相手は山札を4枚引く。\
              不正解なら、自分は山札を4枚引く。\
              その後、置いたカードを自分の手札にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                        Effect::TellName { card: Var(0) },
                        Effect::AnswerHp {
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
            ]))
            .into())
        },
    },
    // 全体 自分の手札からポケモンを1枚選び、相手に見せて、山札にもどす。もどした場合、自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。
    Entry {
        key: "自分の手札からポケモンを1枚選び、相手に見せてから、山札にもどす。\
              もどした場合、自分の山札からポケモンを1枚選び、相手に見せてから、\
              手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::MoveCardsRevealed {
                    cards: Var(0),
                    to: Destination::DeckTop,
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Deck,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::MoveCardsRevealed {
                    cards: Var(1),
                    to: Destination::Hand,
                },
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
            ]))
            .when(Cond::Compare(
                Expr::CardsMatching {
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Pokemon,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分の手札からポケモンを{n}枚まで選び、相手に見せて、山札にもどす。その後、もどした枚数ぶんまで、自分の山札からポケモンを選び、相手に見せて、手札に加える。そして山札を切る。（値 2）
    Entry {
        key: "自分の手札からポケモンを2枚まで選び、相手に見せて、山札にもどす。\
              その後、もどした枚数ぶんまで、自分の山札からポケモンを選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::Pokemon,
                        selection: Selection::UpTo(n(2)),
                        store: Var(0),
                    },
                    Effect::MoveCardsRevealed {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ])
                .and_then(Effect::search_deck_revealed(
                    CardFilter::Pokemon,
                    Selection::UpTo(Expr::Count(Var(0))),
                    Destination::Hand,
                    Var(1),
                )),
            )
            .into())
        },
    },
    // 句 自分の手札から{cards}を{n}枚までトラッシュし、その枚数×{n}枚ぶん、山札を引く。（値 2、3、ポケモン（「ルールを持つポケモン」をのぞく））
    Entry {
        key: "自分の手札からポケモン（「ルールを持つポケモン」をのぞく）を2枚までトラ\
              ッシュし、その枚数×3枚ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::RuleBox))),
                    ]),
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(Expr::Count(Var(0)), n(3)),
                },
            ]))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚選び、{mine}につける。（値 1、自分の手札、基本エネルギー、ベンチポケモン）
    Entry {
        key: "自分の手札から基本エネルギーを1枚選び、ベンチポケモンにつける。",
        build: |_| {
            Ok(UseEffect::new(Effect::when(
                Cond::has_pokemon(PokemonGroup::Bench(PlayerSpec::You), PokemonFilter::Any),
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
            ))
            .into())
        },
    },
    // 句 自分の手札から{cards}を{n}枚トラッシュする。（値 1、炎エネルギー）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 2）
    Entry {
        key: "自分の手札から炎エネルギーを1枚選び、トラッシュする。\
              その後、自分の山札を2枚引く。",
        build: |_| {
            Ok(UseEffect::new(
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
            )
            .into())
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 4）
    Entry {
        key: "自分の手札が4枚になるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(4),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })
            .into())
        },
    },
    // 全体 自分の手札が{n}枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。（値 5）
    Entry {
        key: "自分の手札が5枚になるように、山札を引く。\
              のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::take_cards(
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
            ))
            .into())
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 5）
    // 規則 〜なら、：前の相手の番に、自分のポケモンがきぜつしていた ＋ 句 {n}枚になるように引く。（値 8）
    Entry {
        key: "自分の手札が5枚になるように、山札を引く。\
              前の相手の番に、自分のポケモンがきぜつしていたなら、\
              8枚になるように引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::KnockedOutLastTurn(PlayerSpec::You),
                then: Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(8),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
                otherwise: Some(Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(5),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })),
            })
            .into())
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 5）
    // 規則 〜なら、：自分の場のポケモンにエネルギーが1枚もついていない ＋ 句 {n}枚になるように引く。（値 7）
    Entry {
        key: "自分の手札が5枚になるように、山札を引く。\
              自分の場のポケモンにエネルギーが1枚もついていないなら、\
              7枚になるように引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::Not(Box::new(Cond::Compare(
                    Expr::Energies(Target::Field(PlayerSpec::You)),
                    Cmp::Ge,
                    n(1),
                ))),
                then: Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(7),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
                otherwise: Some(Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(5),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })),
            })
            .into())
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 5）
    // 規則 〜なら、：自分の場のポケモン全員が{kind}（値 「ロケット団のポケモン」） ＋ 句 {n}枚になるように引く。（値 8）
    Entry {
        key: "自分の手札が5枚になるように、山札を引く。\
              自分の場のポケモン全員が「ロケット団のポケモン」なら、\
              8枚になるように引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::Compare(
                    Expr::PokemonMatching {
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::WithTag(owned_by("ロケット団")?),
                    },
                    Cmp::Eq,
                    Expr::PokemonCount(Target::Field(PlayerSpec::You)),
                ),
                then: Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(8),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
                otherwise: Some(Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(5),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })),
            })
            .into())
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    Entry {
        key: "自分の手札が6枚になるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    n(6),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })
            .into())
        },
    },
    // 句 自分の手札が{n}枚になるように、山札を引く。（値 6）
    // 規則 〜なら、：最初の自分の番 ＋ 句 {n}枚になるように引く。（値 8）
    Entry {
        key: "自分の手札が6枚になるように、山札を引く。\
              最初の自分の番に使ったなら、8枚になるように引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::FirstTurnOf(PlayerSpec::You),
                then: Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(8),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
                otherwise: Some(Box::new(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(6),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                })),
            })
            .into())
        },
    },
    // 全体 自分の手札が、相手の手札と同じ枚数になるように、自分の山札を引く。
    Entry {
        key: "自分の手札が、相手の手札と同じ枚数になるように、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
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
            })
            .into())
        },
    },
    // 句 自分の手札が、相手の手札の枚数より{n}枚多くなるように、山札を引く。（値 1）
    Entry {
        key: "自分の手札が、相手の手札の枚数より1枚多くなるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::Draw {
                player: PlayerSpec::You,
                count: sub(
                    add(
                        Expr::CardsIn {
                            player: PlayerSpec::Opponent,
                            zone: CardZone::Hand,
                        },
                        n(1),
                    ),
                    Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                ),
            })
            .into())
        },
    },
    // 句 自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。
    // 規則 注記 （最初の自分の番や、出したばかりのポケモンには使えない。）
    Entry {
        key: "自分の手札にある2進化ポケモンを1枚、\
              そのポケモンへと進化する自分の場のたねポケモンにのせて進化させる。\
              （最初の自分の番と、この番出したばかりのたねポケモンには使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::SkipsStage1,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::SkipsStage1Into(Var(0)),
                    selection: Selection::Exactly(n(1)),
                    store: Var(1),
                },
                Effect::Evolve {
                    card: Var(0),
                    pokemon: Var(1),
                },
            ]))
            .into())
        },
    },
    // 句 自分の手札から{cards}を{n}枚までトラッシュし、その枚数×{n}枚、自分の山札を引く。（値 2、3、「ウルトラビースト」）
    Entry {
        key: "自分の手札にある「ウルトラビースト」を2枚までトラッシュし、\
              その枚数×3枚、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::PokemonWithTag(CardTag::UltraBeast),
                    selection: Selection::Between(n(1), n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(Expr::Count(Var(0)), n(3)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の手札にあるポケモンを{n}枚、相手に見せてから、山札にもどす。その後、自分の山札にあるポケモンを{n}枚、相手に見せてから、手札に加える。そして山札を切る。（値 1、1）
    Entry {
        key: "自分の手札にあるポケモンを1枚、相手に見せてから、山札にもどす。\
              その後、自分の山札にあるポケモンを1枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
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
                    Effect::MoveCardsRevealed {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ])
                .and_then(Effect::search_deck_revealed(
                    CardFilter::Pokemon,
                    Selection::Exactly(n(1)),
                    Destination::Hand,
                    Var(1),
                )),
            )
            .into())
        },
    },
    // 句 自分の手札から{cards}を{n}枚までトラッシュし、その枚数×{n}枚、自分の山札を引く。（値 2、3、ポケモン（「ポケモンGX・EX」をのぞく））
    Entry {
        key: "自分の手札にあるポケモン（「ポケモンGX・EX」をのぞく）を2枚までトラ\
              ッシュし、その枚数×3枚、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::AllOf(vec![
                        CardFilter::Pokemon,
                        CardFilter::Not(Box::new(CardFilter::PokemonWithTag(CardTag::GxOrOldEx))),
                    ]),
                    selection: Selection::Between(n(1), n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(Expr::Count(Var(0)), n(3)),
                },
            ]))
            .into())
        },
    },
    // 句 {pile}から{cards}を{n}枚まで選び、{mine}{n}匹につける。（値 2、1、自分の手札、炎エネルギー、自分のポケモン）
    // 規則 その後、 ＋ 句 自分の山札を{n}枚引く。（値 3）
    Entry {
        key: "自分の手札にある炎エネルギーを2枚まで、自分のポケモン1匹につける。\
              その後、自分の山札を3枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::when(
                    Cond::has_pokemon(PokemonGroup::Field(PlayerSpec::You), PokemonFilter::Any),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Hand,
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
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            )
            .into())
        },
    },
    // 全体 自分の手札を{n}枚、山札にもどして切る。その後、自分の山札を{n}枚引く。（自分の手札をもどせないなら、このカードは使えない。）（値 1、3）
    Entry {
        key: "自分の手札を1枚、山札にもどして切る。その後、自分の山札を3枚引く。\
              （自分の手札をもどせないなら、このカードは使えない。）",
        build: |_| {
            Ok(UseEffect::new(
                Effect::seq([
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
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    }
                    .and_then(Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    }),
                ])
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(3),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分の手札を1枚トラッシュする。その後、山札を{n}枚引く。トラッシュしたカードがエネルギーなら、さらに{n}枚引く。（値 2、2）
    Entry {
        key: "自分の手札を1枚トラッシュする。その後、山札を2枚引く。\
              トラッシュしたカードがエネルギーなら、さらに2枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(2),
                    },
                    Effect::when(
                        Cond::Compare(
                            Expr::CountOf(
                                Var(0),
                                CardFilter::Not(Box::new(CardFilter::AnyOf(vec![
                                    CardFilter::Pokemon,
                                    CardFilter::AnyTrainer,
                                ]))),
                            ),
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(2),
                        },
                    ),
                ])),
            )
            .into())
        },
    },
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 8、1）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の手札を1枚トラッシュする。\
              その後、自分の山札を上から8枚見て、その中にある好きなカードを1枚、\
              手札に加える。残りのカードは山札にもどして切る。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(8),
                        store: Var(1),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(1)),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Hand,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 自分の手札を{n}枚選び、トラッシュする。その後、自分の山札を{n}枚引く。トラッシュしたカードが「アクア団」のポケモンなら、さらに{n}枚引く。（値 1、3、1）
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。その後、自分の山札を3枚引く。\
              トラッシュしたカードが「アクア団」のポケモンなら、さらに1枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                    Effect::when(
                        Cond::Compare(
                            Expr::CountOf(
                                Var(0),
                                CardFilter::PokemonWithTag(owned_by("アクア団")?),
                            ),
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(1),
                        },
                    ),
                ])),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分の手札を{n}枚選び、トラッシュする。その後、自分の山札を{n}枚引く。トラッシュしたカードが「マグマ団」のポケモンなら、さらに{n}枚引く。（値 1、3、1）
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。その後、自分の山札を3枚引く。\
              トラッシュしたカードが「マグマ団」のポケモンなら、さらに1枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(3),
                    },
                    Effect::when(
                        Cond::Compare(
                            Expr::CountOf(
                                Var(0),
                                CardFilter::PokemonWithTag(owned_by("マグマ団")?),
                            ),
                            Cmp::Ge,
                            n(1),
                        ),
                        Effect::Draw {
                            player: PlayerSpec::You,
                            count: n(1),
                        },
                    ),
                ])),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 句 自分の手札を{n}枚トラッシュする。（値 1）
    // 規則 その後、 ＋ 句 自分の山札を上から{n}枚見て、その中からカードを{n}枚選び、手札に加える。（値 8、1）
    // 規則 注記 残りのカードは山札にもどして切る。
    Entry {
        key: "自分の手札を1枚選び、トラッシュする。\
              その後、自分の山札を上から8枚見て、その中から好きなカードを1枚選び、\
              手札に加える。残りのカードは山札にもどし、山札を切る。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::Discard,
                    Var(0),
                )
                .and_then(Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: n(8),
                        store: Var(1),
                    },
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Looked(Var(1)),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(n(1)),
                        store: Var(2),
                    },
                    Effect::MoveCards {
                        cards: Var(2),
                        to: Destination::Hand,
                    },
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ])),
            )
            .into())
        },
    },
    // 全体 自分の手札を1枚選び、山札の上のカードと入れ替える。
    Entry {
        key: "自分の手札を1枚選び、山札の上のカードと入れ替える。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分の手札を1枚選び、山札の下にもどす。その後、自分の手札が{n}枚になるように、山札を引く。（自分の手札がこのカード1枚だけなら、このカードは使えない。）（値 5）
    Entry {
        key: "自分の手札を1枚選び、山札の下にもどす。\
              その後、自分の手札が5枚になるように、山札を引く。\
              （自分の手札がこのカード1枚だけなら、このカードは使えない。）",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(1)),
                    Destination::DeckBottom,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: sub(
                        n(5),
                        Expr::CardsIn {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                    ),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分の手札を1枚選び、残りの手札をすべてトラッシュする。その後、山札を{n}枚引く。（自分の手札がこのカード1枚だけなら、このカードは使えない。）（値 4）
    Entry {
        key: "自分の手札を1枚選び、残りの手札をすべてトラッシュする。\
              その後、山札を4枚引く。\
              （自分の手札がこのカード1枚だけなら、このカードは使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Hand,
                        },
                        filter: CardFilter::NotChosen(Var(0)),
                        store: Var(1),
                    },
                    Effect::MoveCards {
                        cards: Var(1),
                        to: Destination::Discard,
                    },
                ]),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(4),
                },
            ]))
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(1),
            ))
            .into())
        },
    },
    // 全体 自分の手札を{n}枚、ロストゾーンに置く。その後、自分の山札を{n}枚引く。（自分の手札を{n}枚、ロストゾーンに置けないなら、このカードは使えない。）（値 2、1、2）
    Entry {
        key: "自分の手札を2枚、ロストゾーンに置く。その後、自分の山札を1枚引く。\
              （自分の手札を2枚、ロストゾーンに置けないなら、このカードは使えない。）",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(2)),
                    Destination::LostZone,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(2),
            ))
            .into())
        },
    },
    // 句 自分の手札から{cards}を{n}枚までトラッシュし、その枚数×{n}枚ぶん、山札を引く。（値 2、2、好きなカード）
    Entry {
        key: "自分の手札を2枚までトラッシュし、その枚数×2枚、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(n(2)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Discard,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: mul(Expr::Count(Var(0)), n(2)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の手札を2枚選び、好きな順番に入れ替えて、山札の下にもどす。その後、山札を{n}枚引く。（自分の手札を2枚もどせないなら、このカードは使えない。）（値 4）
    Entry {
        key: "自分の手札を2枚選び、好きな順番に入れ替えて、山札の下にもどす。\
              その後、山札を4枚引く。\
              （自分の手札を2枚もどせないなら、このカードは使えない。）",
        build: |_| {
            Ok(UseEffect::new(
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(2)),
                    Destination::DeckBottom,
                    Var(0),
                )
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(4),
                }),
            )
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(2),
            ))
            .into())
        },
    },
    // 全体 自分の手札を{n}枚選び、山札にもどす。そして山札を切る。その後、自分の山札を{n}枚引く。（自分の手札を{n}枚もどせないなら、このカードは使えない。）（値 2、1、2）
    Entry {
        key: "自分の手札を2枚選び、山札にもどす。そして山札を切る。\
              その後、自分の山札を1枚引く。\
              （自分の手札を2枚もどせないなら、このカードは使えない。）",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::take_cards(
                    CardZone::Hand,
                    CardFilter::Any,
                    Selection::Exactly(n(2)),
                    Destination::DeckTop,
                    Var(0),
                ),
                Effect::ShuffleDeck {
                    player: PlayerSpec::You,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(1),
                },
            ]))
            .when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                Cmp::Ge,
                n(2),
            ))
            .into())
        },
    },
    // 句 自分の手札をすべてトラッシュし、山札を{n}枚引く。（値 7）
    Entry {
        key: "自分の手札をすべてトラッシュし、山札を7枚引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
            ]))
            .into())
        },
    },
    // 句 自分の手札をすべてトラッシュし、自分の山札から{each}を1枚ずつ選び、相手に見せて、手札に加える。（値 「ポケモン」「サポート」「基本エネルギー」）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の手札をすべてトラッシュし、\
              自分の山札から「ポケモン」「サポート」「基本エネルギー」を1枚ずつ選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::search_deck_one_of_each_revealed(vec![
                    (CardFilter::Pokemon, Var(1)),
                    (CardFilter::Trainer(TrainerKind::Supporter), Var(2)),
                    (CardFilter::BasicEnergy, Var(3)),
                ]),
            ]))
            .into())
        },
    },
    // 句 自分の手札をすべてトラッシュし、自分の山札から{cards}を{n}枚まで選び、相手に見せて、手札に加える。（値 2、トレーナーズ）
    // 規則 そして山札を切る。
    Entry {
        key: "自分の手札をすべてトラッシュし、\
              自分の山札からトレーナーズを2枚まで選び、相手に見せて、手札に加える。\
              そして山札を切る。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::search_deck_revealed(
                    CardFilter::AnyTrainer,
                    Selection::UpTo(n(2)),
                    Destination::Hand,
                    Var(1),
                ),
            ]))
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 {count}ぶん、自分の山札を引く。（値 おたがいのベンチポケモンの数）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。\
              その後、おたがいのベンチポケモンの数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 5）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。その後、山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            )
            .into())
        },
    },
    // 全体 自分の手札をすべて山札にもどし、山札を切る。コインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、自分の山札を引く。（値 7、4）
    Entry {
        key: "自分の手札をすべて山札にもどし、山札を切る。\
              コインを1回投げ、オモテなら7枚、ウラなら4枚、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                },
                Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: add(
                            mul(Expr::Heads(Var(0)), n(7)),
                            mul(Expr::Tails(Var(0)), n(4)),
                        ),
                    },
                ]),
            ]))
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 コインを1回投げ、オモテなら{n}枚、ウラなら{n}枚、山札を引く。（値 8、3）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。\
              その後、コインを1回投げ、オモテなら8枚、ウラなら3枚、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::seq([
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(n(1)),
                        store: Var(0),
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: add(
                            mul(Expr::Heads(Var(0)), n(8)),
                            mul(Expr::Tails(Var(0)), n(3)),
                        ),
                    },
                ])),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 4）
    // 規則 〜なら、：前の相手の番に、自分のポケモンがきぜつしていた ＋ 句 引く枚数は{n}枚になる。（値 7）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。\
              前の相手の番に、自分のポケモンがきぜつしていたなら、\
              引く枚数は7枚になる。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::If {
                    cond: Cond::KnockedOutLastTurn(PlayerSpec::You),
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(7),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    })),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 4）
    // 規則 〜なら、：後攻プレイヤーの最初の番に使った ＋ 句 引く枚数は{n}枚になる。（値 8）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。\
              後攻プレイヤーの最初の番に使ったなら、引く枚数は8枚になる。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::If {
                    cond: Cond::SecondPlayersFirstTurn,
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(8),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    })),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 4）
    // 規則 〜なら、：相手のサイドの残り枚数が{n}枚以下（値 3） ＋ 句 引く枚数は{n}枚になる。（値 8）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。\
              相手のサイドの残り枚数が3枚以下なら、引く枚数は8枚になる。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::If {
                    cond: Cond::Compare(Expr::PrizesRemaining(PlayerSpec::Opponent), Cmp::Le, n(3)),
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(8),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    })),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 4）
    // 規則 〜なら、：自分がすでにGXワザを使っていた ＋ 句 引く枚数は{n}枚になる。（値 7）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。\
              自分がすでにGXワザを使っていたなら、引く枚数は7枚になる。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::If {
                    cond: Cond::GxAttackUsed(PlayerSpec::You),
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(7),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    })),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 4）
    // 規則 〜なら、：自分の場のポケモンがバトルポケモンだけ ＋ 句 引く枚数は{n}枚になる。（値 8）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を4枚引く。\
              自分の場のポケモンがバトルポケモンだけなら、引く枚数は8枚になる。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::If {
                    cond: Cond::Not(Box::new(Cond::Compare(
                        Expr::PokemonCount(Target::Bench(PlayerSpec::You)),
                        Cmp::Ge,
                        n(1),
                    ))),
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(8),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(4),
                    })),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 5）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を5枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(5),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 6）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: n(6),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 山札を{n}枚引く。（値 6）
    // 規則 〜なら、：自分のサイドの残り枚数が{n}枚（値 6） ＋ 句 引く枚数は{n}枚になる。（値 8）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。その後、山札を6枚引く。\
              自分のサイドの残り枚数が6枚なら、引く枚数は8枚になる。",
        build: |_| {
            Ok(UseEffect::new(
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::If {
                    cond: Cond::Compare(Expr::PrizesRemaining(PlayerSpec::You), Cmp::Eq, n(6)),
                    then: Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(8),
                    }),
                    otherwise: Some(Box::new(Effect::Draw {
                        player: PlayerSpec::You,
                        count: n(6),
                    })),
                }),
            )
            .into())
        },
    },
    // 句 自分の手札をすべて山札にもどして切る。
    // 規則 その後、 ＋ 句 {count}ぶん、自分の山札を引く。（値 相手の手札の枚数）
    Entry {
        key: "自分の手札をすべて山札にもどして切る。\
              その後、相手の手札の枚数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(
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
            )
            .into())
        },
    },
    // 全体 自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。その後、もどした枚数ぶん、山札を引く。
    Entry {
        key: "自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。\
              その後、もどした枚数ぶん、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    to: Destination::DeckBottom,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Count(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。その後、もどした枚数ぶん、山札を引く。
    Entry {
        key: "自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。\
              その後、もどした枚数ぶん、自分の山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    to: Destination::DeckBottom,
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Count(Var(0)),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の手札を数えたあと、すべて山札にもどして切る。その後、もどした枚数より{n}枚多くなるように、山札を引く。（値 1）
    Entry {
        key: "自分の手札を数えたあと、すべて山札にもどして切る。\
              その後、もどした枚数より1枚多くなるように、山札を引く。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::SetNumber {
                    value: Expr::CardsIn {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    store: Var(0),
                },
                Effect::ShuffleHandIntoDeck {
                    player: PlayerSpec::You,
                }
                .and_then(Effect::Draw {
                    player: PlayerSpec::You,
                    count: add(Expr::Count(Var(0)), n(1)),
                }),
            ]))
            .into())
        },
    },
    // 全体 自分の番ごとに1回、このカードをつけている{type}ポケモンのワザで自分がコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。（値 無色）
    Entry {
        key: "自分の番ごとに1回、\
              このカードをつけている無色ポケモンのワザで自分がコインを投げたとき、\
              そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。",
        build: |_| {
            Ok(vec![
                Passive::new(Recipients::This, ContinuousEffect::ReflipAttackCoins).only_while(
                    PassiveCondition::Holder(
                        FieldFilter::new(Whose::Own, Position::Any).of_type(EnergyType::Colorless),
                    ),
                ),
            ]
            .into())
        },
    },
    // 規則 自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、
    // 句 そのポケモンのHPを「{n}」回復する。（値 20）
    Entry {
        key: "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、\
              そのポケモンのHPを「20」回復する。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::Heal {
                        target: Target::This,
                        amount: n(20),
                    },
                ),
            }
            .into())
        },
    },
    // 全体 自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。
    Entry {
        key: "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、\
              自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。",
        build: |_| {
            Ok(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(
                    Cond::IsActive(Target::This),
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Zone {
                                player: PlayerSpec::You,
                                zone: CardZone::Discard,
                            },
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::Between(n(0), n(1)),
                            store: Var(0),
                        },
                        Effect::AttachEnergy {
                            cards: Var(0),
                            to: Target::This,
                        },
                    ]),
                ),
            }
            .into())
        },
    },
    // 句 自分の{type}ポケモン{n}匹のHPを「{n}」回復する。（値 超、1、150）
    Entry {
        key: "自分の超ポケモン1匹のHPを「150」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(150),
                },
            ]))
            .into())
        },
    },
    // 全体 自分の進化している{type}ポケモンを1匹選び、「進化カード」を好きなだけはがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］（値 超）
    Entry {
        key: "自分の進化している超ポケモンを1匹選び、\
              「進化カード」を好きなだけはがして退化させる。\
              はがしたカードは、手札にもどす。\
              ［退化したポケモンは、その番に進化できない。］",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::EvolvedOfType(EnergyType::Psychic),
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Devolve {
                    target: Target::Chosen(Var(0)),
                    to: Destination::Hand,
                },
                Effect::when(
                    Cond::HasPreEvolution(Target::Chosen(Var(0))),
                    optional(Effect::Devolve {
                        target: Target::Chosen(Var(0)),
                        to: Destination::Hand,
                    }),
                ),
            ]))
            .into())
        },
    },
    // 句 自分の{kind}全員のHPを、すべて回復する。（値 進化ポケモン）
    // 規則 その後、 ＋ 句 回復したポケモンについているエネルギーを、すべてトラッシュする。
    Entry {
        key: "自分の進化ポケモン全員のHPを、すべて回復する。\
              その後、回復したポケモンについているエネルギーを、すべてトラッシュする。",
        build: |_| {
            Ok(UseEffect::new(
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
            )
            .into())
        },
    },
    // 句 自分の{kind}全員のHPを、それぞれ「{n}」回復する。（値 60、雷ポケモン）
    Entry {
        key: "自分の雷ポケモン全員のHPを、それぞれ「60」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::CollectPokemonMatching {
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::OfType(EnergyType::Lightning),
                    store: Var(0),
                },
                Effect::Heal {
                    target: Target::Chosen(Var(0)),
                    amount: n(60),
                },
            ]))
            .into())
        },
    },
    // 全体 自分または相手の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードをトラッシュしてよい。
    Entry {
        key: "自分または相手の山札を上から1枚見て、もとにもどす。\
              のぞむなら、そのカードをトラッシュしてよい。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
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
                then: Box::new(Effect::If {
                    cond: Cond::Compare(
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
                    then: Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![
                            Effect::seq([
                                Effect::LookAtDeckTop {
                                    player: PlayerSpec::You,
                                    count: n(1),
                                    store: Var(0),
                                },
                                optional(Effect::MoveCards {
                                    cards: Var(0),
                                    to: Destination::Discard,
                                }),
                            ]),
                            Effect::seq([
                                Effect::LookAtDeckTop {
                                    player: PlayerSpec::Opponent,
                                    count: n(1),
                                    store: Var(1),
                                },
                                optional(Effect::MoveCards {
                                    cards: Var(1),
                                    to: Destination::Discard,
                                }),
                            ]),
                        ],
                    }),
                    otherwise: Some(Box::new(Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(1),
                            store: Var(0),
                        },
                        optional(Effect::MoveCards {
                            cards: Var(0),
                            to: Destination::Discard,
                        }),
                    ]))),
                }),
                otherwise: Some(Box::new(Effect::If {
                    cond: Cond::Compare(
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
                    then: Box::new(Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::Opponent,
                            count: n(1),
                            store: Var(1),
                        },
                        optional(Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::Discard,
                        }),
                    ])),
                    otherwise: Some(Box::new(Effect::ChooseOne {
                        chooser: PlayerSpec::You,
                        options: vec![],
                    })),
                })),
            })
            .when(Cond::Or(vec![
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
            ]))
            .into())
        },
    },
    // 全体 自分または相手の山札を上から{n}枚見て、その中から好きなカードを1枚選ぶ。残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。（値 5）
    Entry {
        key: "自分または相手の山札を上から5枚見て、その中から好きなカードを1枚選ぶ。\
              残りのカードを山札にもどして切り、選んだカードを山札の上にもどす。",
        build: |_| {
            Ok(UseEffect::new(Effect::If {
                cond: Cond::And(vec![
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
                ]),
                then: Box::new(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::seq([
                            Effect::LookAtDeckTop {
                                player: PlayerSpec::You,
                                count: n(5),
                                store: Var(0),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(0)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(1),
                            },
                            Effect::ShuffleDeck {
                                player: PlayerSpec::You,
                            },
                            Effect::MoveCards {
                                cards: Var(1),
                                to: Destination::DeckTop,
                            },
                        ]),
                        Effect::seq([
                            Effect::LookAtDeckTop {
                                player: PlayerSpec::Opponent,
                                count: n(5),
                                store: Var(2),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(2)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(3),
                            },
                            Effect::ShuffleDeck {
                                player: PlayerSpec::Opponent,
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ],
                }),
                otherwise: Some(Box::new(Effect::If {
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
                    then: Box::new(Effect::seq([
                        Effect::LookAtDeckTop {
                            player: PlayerSpec::You,
                            count: n(5),
                            store: Var(0),
                        },
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: CardSource::Looked(Var(0)),
                            filter: CardFilter::Any,
                            selection: Selection::Exactly(n(1)),
                            store: Var(1),
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                        Effect::MoveCards {
                            cards: Var(1),
                            to: Destination::DeckTop,
                        },
                    ])),
                    otherwise: Some(Box::new(Effect::when(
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
                        Effect::seq([
                            Effect::LookAtDeckTop {
                                player: PlayerSpec::Opponent,
                                count: n(5),
                                store: Var(2),
                            },
                            Effect::ChooseCards {
                                chooser: PlayerSpec::You,
                                from: CardSource::Looked(Var(2)),
                                filter: CardFilter::Any,
                                selection: Selection::Exactly(n(1)),
                                store: Var(3),
                            },
                            Effect::ShuffleDeck {
                                player: PlayerSpec::Opponent,
                            },
                            Effect::MoveCards {
                                cards: Var(3),
                                to: Destination::DeckTop,
                            },
                        ]),
                    ))),
                })),
            })
            .when(Cond::Or(vec![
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
            ]))
            .into())
        },
    },
    // 句 {type}エネルギーがついている自分のポケモン1匹のHPを「{n}」回復する。（値 草、80）
    Entry {
        key: "草エネルギーがついている自分のポケモン1匹のHPを「80」回復する。",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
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
                    amount: n(80),
                },
            ]))
            .into())
        },
    },
    // 句 {type}または{type}エネルギーがついているおたがいのポケモン全員のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。（値 超、悪、2）
    Entry {
        key: "超または悪エネルギーがついているおたがいのポケモン全員のにげるためのエネ\
              ルギーは、それぞれ2個ぶん少なくなる。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any).with_energy(
                    EnergyFilter::OfEither(EnergyType::Psychic, EnergyType::Darkness),
                )),
                ContinuousEffect::RetreatCost(-2),
            )]
            .into())
        },
    },
    // 全体 自分の進化しているポケモンを1匹選び、そのポケモンの上から「進化カード」を1枚はがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］
    Entry {
        key: "進化している自分のポケモンを1匹選び、\
              そのポケモンの上から「進化カード」を1枚はがして退化させる。\
              はがしたカードは、手札にもどす。\
              ［退化したポケモンは、その番に進化できない。］",
        build: |_| {
            Ok(UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Evolved,
                    selection: Selection::Exactly(n(1)),
                    store: Var(0),
                },
                Effect::Devolve {
                    target: Target::Chosen(Var(0)),
                    to: Destination::Hand,
                },
            ]))
            .when(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::Evolved,
            ))
            .into())
        },
    },
];
