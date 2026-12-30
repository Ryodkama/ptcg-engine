//! 特殊エネルギーの効果文の組み立て。

use std::collections::BTreeSet;

use ptcg_cards::parts::TrainerText;
use ptcg_engine::{
    AttachTo, AttachedTo, CardFilter, CardSource, CardTag, ConditionImmunity, ContinuousEffect,
    DamageCondition, Destination, Effect, EnergyType, FieldFilter, KnockOutCondition, Passive,
    PassiveCondition, Position, Provides, ProvidesWhen, Provision, Recipients, SpecialEnergyDef,
    Target, TrainerKind, Trigger, TriggerWhen, Var, Whose,
};

use super::usage::trainer;
use super::{assembler, card_of};
use crate::phrase::energy::{ENERGIES, ENERGY_PASSIVES, ENERGY_PHRASES};
use crate::phrase::{sun_moon_energy, xy_energy};
use crate::usage::UsageAssembly;
use crate::{CardContext, Rejection};

const NAME: &str = "ヒカリエネルギー";
const COLORLESS: &str =
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。";

fn read(text: &str) -> Result<UsageAssembly<SpecialEnergyDef>, Rejection> {
    let card = CardContext {
        card_of: &card_of,
        attacks: &[],
    };
    assembler().special_energy(text, NAME, card)
}

fn energy(text: &str) -> SpecialEnergyDef {
    read(text)
        .unwrap_or_else(|e| panic!("{text}: {e}"))
        .definition
}

/// 無色 1 個ぶんの文のあとに続けた文。
fn after_colorless(text: &str) -> SpecialEnergyDef {
    energy(&format!("{COLORLESS}{text}"))
}

fn colorless(units: u8) -> Provision {
    Provision::new(Provides::Type(EnergyType::Colorless), units)
}

fn plain() -> SpecialEnergyDef {
    SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1)
}

const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

/// 型ごとの例。どの型も、どれかに現れる。
const EXAMPLES: &[&str] = &[
    "このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。このカードをつけているポケモンに、このカード以外の特殊エネルギーがついているなら、無色エネルギー1個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。2進化ポケモンについているなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。たねポケモンについているなら、炎エネルギー1個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードは、進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、すべてのタイプのエネルギー3個ぶんとしてはたらく。",
    "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。進化ポケモンについているなら、無色エネルギー3個ぶんとしてはたらく。",
    "このカードは「ロケット団のポケモン」にしかつけられず、「ロケット団のポケモン」以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー2個ぶんとしてはたらく。",
    "このカードはドラゴンポケモンにしかつけられず、ついているかぎりすべてのタイプのエネルギー2個ぶんとしてはたらく。（このカードがドラゴンポケモン以外についているなら、トラッシュする。）",
    "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは「-20」される。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンはねむり・マヒ・こんらんにならず、受けているねむり・マヒ・こんらんは、すべて回復する。",
    "このカードは、ポケモンについているかぎり、水エネルギー1個ぶんとしてはたらく。このカードをつけている水ポケモンは、特殊状態にならず、受けている特殊状態は、すべて回復する。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。（すでに受けている効果は、なくならない。）",
    "このカードは、ポケモンについているかぎり、草エネルギー1個ぶんとしてはたらく。このカードをつけている草ポケモンは、最大HPが「＋20」される。",
    "このカードは、ポケモンについているかぎり、鋼エネルギー1個ぶんとしてはたらく。このカードをつけている鋼ポケモンは、にげるためのエネルギーが、すべてなくなる。",
    "このカードは、ポケモンについているかぎり、悪エネルギー1個ぶんとしてはたらく。このカードをつけている悪ポケモンは、ベンチにいるかぎり、相手のワザのダメージを受けない。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からベンチポケモンにつけたとき、このカードをつけたポケモンを、バトルポケモンと入れ替える。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、もとのポケモンにつけなおす。",
    "このカードは、ポケモンについているかぎり、炎エネルギー1個ぶんとしてはたらく。このカードをつけている炎ポケモンが使うワザの効果で、このカードがトラッシュされたなら、ワザのダメージや効果のあとに、手札にもどす。",
    "このカードは「いちげき」のポケモンにしかつけられず、「いちげき」のポケモン以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、闘悪の2つのタイプのエネルギー1個ぶんとしてはたらき、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。",
    "このカードは「れんげき」のポケモンにしかつけられず、「れんげき」のポケモン以外についているなら、トラッシュする。このカードは、ポケモンについているかぎり、水闘の2つのタイプのエネルギー2個ぶんとしてはたらく。",
    "このカードは、手札からポケモンにつけるとき、自分の手札を1枚トラッシュしなければつけられない。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。",
    "このカードは、進化ポケモンにしかつけられず、つけた番の終わりにトラッシュする。このカードはポケモンについているかぎり無色エネルギー3個ぶんとしてはたらく。（このカードが進化ポケモン以外についているなら、トラッシュする。）",
    "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。「ポケモンV・GX」についているなら、無色エネルギー1個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に、このカードを自分のポケモンにつけてよい。",
    "このカードは超ポケモンにしかつけられず、ついているかぎり超エネルギー1個ぶんとしてはたらく。（このカードが超ポケモン以外についているなら、トラッシュする。）",
    "このカードを手札からポケモンにつけたとき、そのポケモンにダメカンを1個のせる。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、草炎水の3つのタイプのエネルギー1個ぶんとしてはたらく。ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、雷超鋼の3つのタイプのエネルギー1個ぶんとしてはたらく。ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
    "このカードは、ポケモンについているかぎり、闘悪フェアリーの3つのタイプのエネルギー1個ぶんとしてはたらく。ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。",
    "このカードは、無色エネルギー1個ぶんとしてはたらく。ポケモンについているかぎり、水雷闘鋼の4つのタイプのエネルギー1個ぶんとしてはたらく。",
    "このカードは、無色エネルギー1個ぶんとしてはたらく。ポケモンについているかぎり、草炎超悪の4つのタイプのエネルギー1個ぶんとしてはたらく。",
    "このカードは無色エネルギー1個ぶんとしてはたらく。このカードは、自分のポケモン（「ポケモンGX・EX」をのぞく）についているとき、自分のサイドの残り枚数が相手のサイドの残り枚数より多いなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。",
    "このカードは無色エネルギー1個ぶんとしてはたらく。このカードは、2進化ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらき、自分の場に2進化ポケモンが3匹以上いるなら、すべてのタイプのエネルギー4個ぶんとしてはたらく。",
    "このカードは無色エネルギー1個ぶんとしてはたらく。このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。",
    "このカードは、無色エネルギー1個ぶんとしてはたらく。このカードを手札からバトルポケモンにつけたとき、このカードをつけたポケモンをベンチポケモンと入れ替える。",
    "このカードは水ポケモンにしかつけられず、ついているかぎり水エネルギー1個ぶんとしてはたらく。 このカードをつけている水ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。） （このカードが水ポケモン以外についているなら、トラッシュする。）",
    "このカードは「アクア団」のポケモンにしかつけられず、つけた番の終わりにトラッシュする。 このカードはポケモンについているかぎり、水エネルギー2個ぶんとしてはたらく。 （このカードが「アクア団」のポケモン以外についているなら、トラッシュする。）",
];

#[test]
fn every_special_energy_phrase_has_an_example() {
    let mut used = BTreeSet::new();
    for text in EXAMPLES {
        let assembly = read(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let phrases = assembly.steps.iter().flat_map(|step| &step.phrase);
        used.extend(phrases.map(|phrase| phrase.key));
    }
    let keys = ENERGIES
        .iter()
        .chain(sun_moon_energy::ENERGIES)
        .chain(xy_energy::ENERGIES)
        .map(|p| p.key);
    for key in keys
        .chain(ENERGY_PASSIVES.iter().map(|p| p.key))
        .chain(xy_energy::ENERGY_PASSIVES.iter().map(|p| p.key))
        .chain(ENERGY_PHRASES.iter().map(|p| p.key))
        .chain(sun_moon_energy::ENERGY_PHRASES.iter().map(|p| p.key))
    {
        assert!(used.contains(key), "例の無い型：{key}");
    }
}

/// 条件のある文は、いつも働く文のあとに並べる。
#[test]
fn provisions_keep_the_order_of_the_text() {
    let any = |units| Provision::new(Provides::AllTypes, units);
    let provisions = |text: &str| after_colorless(text).provisions;
    assert_eq!(
        provisions(
            "2進化ポケモンについているなら、すべてのタイプのエネルギー2個ぶんとしてはたらく。"
        ),
        [colorless(1), any(2).only_when([ProvidesWhen::OnStage2])]
    );
    assert_eq!(
        provisions(
            "たねポケモンについているなら、すべてのタイプのエネルギー1個ぶんとしてはたらく。"
        ),
        [colorless(1), any(1).only_when([ProvidesWhen::OnBasic])]
    );
    let behind = "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードは、進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、すべてのタイプのエネルギー3個ぶんとしてはたらく。";
    let when = [
        ProvidesWhen::MorePrizesRemaining,
        ProvidesWhen::OnEvolved,
        ProvidesWhen::OnPokemonWithout(CardTag::RuleBox),
    ];
    assert_eq!(provisions(behind), [colorless(1), any(3).only_when(when)]);
    let less_on_v = "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。「ポケモンV・GX」についているなら、無色エネルギー1個ぶんとしてはたらく。";
    assert_eq!(
        energy(less_on_v).provisions,
        [
            colorless(2),
            colorless(1).only_when([ProvidesWhen::OnPokemonWith(CardTag::VOrGx)])
        ]
    );
    // 条件のある文だけでは、条件を満たさないときに何として働くかが決まらない
    let conditional =
        "たねポケモンについているなら、すべてのタイプのエネルギー1個ぶんとしてはたらく。";
    assert!(matches!(read(conditional), Err(Rejection::Rule { .. })));
}

#[test]
fn attach_restrictions_and_the_end_of_turn() {
    let [rocket, dragon] = [EXAMPLES[5], EXAMPLES[6]].map(energy);
    assert!(matches!(
        rocket.attach_to,
        Some(AttachTo::Tagged(CardTag::OwnedBy(_)))
    ));
    let psychic_dark = Provides::TwoTypes(EnergyType::Psychic, EnergyType::Darkness);
    assert_eq!(rocket.provisions, [Provision::new(psychic_dark, 2)]);
    assert_eq!(dragon.attach_to, Some(AttachTo::OfType(EnergyType::Dragon)));
    assert_eq!(dragon.discarded_at_end_of_turn, None);
    let discarded = energy(EXAMPLES[4]);
    assert_eq!(
        discarded.discarded_at_end_of_turn,
        Some(ptcg_engine::DiscardTurn::Own)
    );
    assert_eq!(discarded.attach_to, None);
}

/// 「このカードをつけている炎ポケモン」は、ついているポケモンの条件にする。
#[test]
fn passives_follow_the_holder() {
    let own = |position| FieldFilter::new(Whose::Own, position);
    let holder = |filter| PassiveCondition::Holder(filter);
    let this = |effect| Passive::new(Recipients::This, effect);
    let water = holder(own(Position::Any).of_type(EnergyType::Water));
    assert_eq!(
        energy(EXAMPLES[9]).passives,
        [
            this(ContinuousEffect::NoCondition(ConditionImmunity::All)).only_while(water),
            this(ContinuousEffect::RecoversFrom(ConditionImmunity::All)).only_while(water),
        ]
    );
    let benched = holder(own(Position::Bench).of_type(EnergyType::Darkness));
    assert_eq!(
        energy(EXAMPLES[13]).passives,
        [this(ContinuousEffect::NoAttackDamage(FROM_OPPONENT)).only_while(benched)]
    );
    assert_eq!(
        energy(EXAMPLES[7]).passives,
        [this(ContinuousEffect::DamageDealt {
            amount: -20,
            when: FROM_OPPONENT,
        })]
    );
}

#[test]
fn events_of_the_energy_become_triggers() {
    let triggers = |text: &str| after_colorless(text).triggers;
    let this_energy = Effect::CollectCards {
        from: CardSource::ThisCard,
        filter: CardFilter::Any,
        store: Var(0),
    };
    let to_hand = Effect::MoveCards {
        cards: Var(0),
        to: Destination::Hand,
    };
    assert_eq!(
        energy(EXAMPLES[16]).triggers,
        [Trigger {
            when: TriggerWhen::DiscardedByHoldersAttack(Some(EnergyType::Fire)),
            effect: Effect::seq([this_energy, to_hand]),
        }]
    );
    assert_eq!(
        triggers("このカードを手札からポケモンにつけたとき、そのポケモンのHPを「30」回復する。"),
        [Trigger {
            when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
            effect: Effect::Heal {
                target: Target::This,
                amount: ptcg_engine::Expr::Const(30),
            },
        }]
    );
    assert_eq!(
        energy(EXAMPLES[14]).triggers.first().map(|t| t.when),
        Some(TriggerWhen::AttachedFromHand(AttachedTo::Bench))
    );
}

/// 対戦中 1 回だけの効果は、「」がこのカードの名前のときだけ読む。
#[test]
fn once_per_game_needs_the_name_of_the_card() {
    let taken = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。";
    let once = |name: &str| {
        format!("{COLORLESS}{taken}対戦中、自分の「{name}」のこの効果は、1回しかはたらかない。")
    };
    let when = KnockOutCondition::AttackDamage(FROM_OPPONENT);
    let effects = |def: SpecialEnergyDef| def.passives.into_iter().map(|p| p.effect);
    assert!(
        effects(after_colorless(taken)).eq([ContinuousEffect::PrizesTaken { amount: -1, when }])
    );
    assert!(
        effects(energy(&once(NAME)))
            .eq([ContinuousEffect::PrizesTakenOncePerGame { amount: -1, when }])
    );
    assert!(matches!(
        read(&once("ほかのエネルギー")),
        Err(Rejection::Rule { .. })
    ));
}

#[test]
fn unknown_sentences_are_not_dropped() {
    assert_eq!(energy(COLORLESS), plain());
    let unknown = format!("{COLORLESS}このカードをつけているポケモンは、とても強くなる。");
    assert!(read(&unknown).is_err());
    // 注記は、前の句に付くときだけ読む
    let note = format!("{COLORLESS}（すでに受けている効果は、なくならない。）");
    assert!(read(&note).is_err());
}

/// 特殊エネルギーの効果をなくすスタジアム。
#[test]
fn stadium_that_negates_special_energies() {
    let text = "おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。";
    let TrainerText::Passives(passives) = trainer(TrainerKind::Stadium, text) else {
        panic!("継続効果ではない");
    };
    let effects: Vec<_> = passives.iter().map(|p| p.effect).collect();
    assert_eq!(effects, [ContinuousEffect::NegateSpecialEnergy(1)]);
}
