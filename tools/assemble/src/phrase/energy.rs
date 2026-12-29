//! 特殊エネルギーの句の型。1 文が、働くタイプと個数、つけられるポケモン、ついているあいだの効果のどれかになる。

use ptcg_engine::{
    AttachTo, CardFilter, CardSource, ConditionImmunity, ContinuousEffect, DamageCondition,
    Destination, Effect, EnergyType, FieldFilter, Passive, PassiveCondition, PlayerSpec, Position,
    Provides, ProvidesWhen, Provision, Recipients, SpecialCondition, Stage, SwitchReceiver,
    TagFilter, Target, Whose,
};

use super::passive::{PassivePhrase, holder};
use super::{Bound, BuildError, Follow, Keyed, Phrase, effect};
use crate::slot::SlotValue;

/// 特殊エネルギーの文の型。
#[derive(Debug)]
pub(crate) struct EnergyPhrase {
    /// 型。
    pub(crate) key: &'static str,
    /// 型の値から、文が決めることを作る。
    pub(crate) build: fn(&Bound) -> Result<EnergyParts, BuildError>,
}

impl Keyed for EnergyPhrase {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// 1 つの文が決めること。
#[derive(Debug, Default)]
pub(crate) struct EnergyParts {
    pub(crate) provision: Option<Provision>,
    pub(crate) attach_to: Option<AttachTo>,
    pub(crate) discarded_at_end_of_turn: bool,
    pub(crate) hand_cost: u8,
    pub(crate) attachable_as_prize: bool,
}

impl From<Provision> for EnergyParts {
    fn from(provision: Provision) -> Self {
        Self {
            provision: Some(provision),
            ..Self::default()
        }
    }
}

fn units(p: &Bound, index: usize) -> Result<u8, BuildError> {
    u8::try_from(p.n(index)?).map_err(|_| BuildError::Unsupported("個数が大きすぎる"))
}

/// `{type}エネルギー{n}個ぶん`。
fn typed(p: &Bound) -> Result<Provision, BuildError> {
    let provides = Provides::Type(p.params.energy_type(0)?);
    Ok(Provision::new(provides, units(p, 0)?))
}

/// `すべてのタイプのエネルギー{n}個ぶん`。
fn every_type(p: &Bound) -> Result<Provision, BuildError> {
    Ok(Provision::new(Provides::AllTypes, units(p, 0)?))
}

/// `{holder}についているなら`。
fn on_holder(p: &Bound) -> Result<ProvidesWhen, BuildError> {
    let plain = FieldFilter::new(Whose::Own, Position::Any);
    let unsupported = Err(BuildError::Unsupported(
        "たねポケモン、2進化ポケモン、区分だけ",
    ));
    let SlotValue::Holder(Some(filter)) = p.slot(0)? else {
        return unsupported;
    };
    if *filter == plain.of_stage(Stage::Basic) {
        Ok(ProvidesWhen::OnBasic)
    } else if *filter == plain.of_stage(Stage::Stage2) {
        Ok(ProvidesWhen::OnStage2)
    } else if let Some(TagFilter::With(tag)) = filter.tag
        && *filter == plain.tagged(TagFilter::With(tag))
    {
        Ok(ProvidesWhen::OnPokemonWith(tag))
    } else {
        unsupported
    }
}

/// 働くタイプと個数、つけられるポケモン、番の終わりのトラッシュ、サイドからとったときの使い方を決める文。
pub(crate) const ENERGIES: &[EnergyPhrase] = &[
    EnergyPhrase {
        key: "自分の番に、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に、このカードを自分のポケモンにつけてよい。",
        build: |_| {
            Ok(EnergyParts {
                attachable_as_prize: true,
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| Ok(typed(p)?.into()),
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| Ok(every_type(p)?.into()),
    },
    // 続けて並ぶタイプは型の変数にできないので、今ある組だけを書く。
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、水闘の2つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let provides = Provides::TwoTypes(EnergyType::Water, EnergyType::Fighting);
            Ok(Provision::new(provides, units(p, 0)?).into())
        },
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、闘悪の2つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let provides = Provides::TwoTypes(EnergyType::Fighting, EnergyType::Darkness);
            Ok(Provision::new(provides, units(p, 0)?).into())
        },
    },
    EnergyPhrase {
        key: "このカードは、ポケモンについているかぎり、超悪の2つのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let provides = Provides::TwoTypes(EnergyType::Psychic, EnergyType::Darkness);
            Ok(Provision::new(provides, units(p, 0)?).into())
        },
    },
    EnergyPhrase {
        key: "このカードは{type}ポケモンにしかつけられず、ついているかぎり{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let provides = Provides::Type(p.params.energy_type(1)?);
            Ok(EnergyParts {
                attach_to: Some(AttachTo::OfType(p.params.energy_type(0)?)),
                ..Provision::new(provides, units(p, 0)?).into()
            })
        },
    },
    EnergyPhrase {
        key: "{holder}についているなら、{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| Ok(typed(p)?.only_when([on_holder(p)?]).into()),
    },
    EnergyPhrase {
        key: "{holder}についているなら、すべてのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| Ok(every_type(p)?.only_when([on_holder(p)?]).into()),
    },
    EnergyPhrase {
        key: "進化ポケモンについているなら、{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| Ok(typed(p)?.only_when([ProvidesWhen::OnEvolved]).into()),
    },
    EnergyPhrase {
        key: "このカードをつけているポケモンに、このカード以外の特殊エネルギーがついているなら、{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let when = ProvidesWhen::WithOtherSpecialEnergy;
            Ok(typed(p)?.only_when([when]).into())
        },
    },
    EnergyPhrase {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、このカードは、\
              進化ポケモン（「ルールを持つポケモン」をのぞく）についているかぎり、\
              すべてのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let when = [
                ProvidesWhen::MorePrizesRemaining,
                ProvidesWhen::OnEvolved,
                ProvidesWhen::OnPokemonWithout(ptcg_engine::CardTag::RuleBox),
            ];
            Ok(every_type(p)?.only_when(when).into())
        },
    },
    // ほかのポケモンについているときのトラッシュは、つけられるポケモンの制限に含まれる（上級ガイド p.30）。
    EnergyPhrase {
        key: "このカードは{type}ポケモンにしかつけられず、ついているかぎりすべてのタイプのエネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            Ok(EnergyParts {
                attach_to: Some(AttachTo::OfType(p.params.energy_type(0)?)),
                ..every_type(p)?.into()
            })
        },
    },
    EnergyPhrase {
        key: "このカードは、進化ポケモンにしかつけられず、つけた番の終わりにトラッシュする。",
        build: |_| {
            Ok(EnergyParts {
                attach_to: Some(AttachTo::Evolved),
                discarded_at_end_of_turn: true,
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "（このカードが進化ポケモン以外についているなら、トラッシュする。）",
        build: |_| {
            Ok(EnergyParts {
                attach_to: Some(AttachTo::Evolved),
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "（このカードが{type}ポケモン以外についているなら、トラッシュする。）",
        build: |p| {
            Ok(EnergyParts {
                attach_to: Some(AttachTo::OfType(p.params.energy_type(0)?)),
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "このカードは{kind}にしかつけられず、{kind}以外についているなら、トラッシュする。",
        build: |p| {
            let tag = p.tag(0)?;
            if p.tag(1)? != tag {
                return Err(BuildError::Unsupported("2 つのポケモンの種類が違う"));
            }
            Ok(EnergyParts {
                attach_to: Some(AttachTo::Tagged(tag)),
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "このカードは、手札からポケモンにつけるとき、自分の手札を{n}枚トラッシュしなければつけられない。",
        build: |p| {
            Ok(EnergyParts {
                hand_cost: units(p, 0)?,
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "ポケモンについているこのカードは、自分の番の終わりにトラッシュする。",
        build: |_| {
            Ok(EnergyParts {
                discarded_at_end_of_turn: true,
                ..EnergyParts::default()
            })
        },
    },
];

const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

/// 特殊状態にならず、受けている特殊状態も回復する。
fn immune(p: &Bound, conditions: &[ConditionImmunity]) -> Result<Vec<Passive>, BuildError> {
    let mut passives = Vec::new();
    for &immunity in conditions {
        passives.extend(holder(p, ContinuousEffect::NoCondition(immunity))?);
        passives.extend(holder(p, ContinuousEffect::RecoversFrom(immunity))?);
    }
    Ok(passives)
}

/// ついているあいだ働く効果。ポケモンのどうぐの句の型と合わせて使う。
pub(crate) const ENERGY_PASSIVES: &[PassivePhrase] = &[
    // バトルポケモンとベンチポケモンのどちらへのダメージにも働く。自分のポケモンへのダメージには働かない
    // （公式 Q&A のヒノヤコマ「ヒートダイブ」とダブルターボエネルギー）。
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、相手のポケモンへのダメージは「-{n}」される。",
        build: |p| {
            let less = ContinuousEffect::DamageDealt {
                amount: -p.params.signed(0)?,
                when: FROM_OPPONENT,
            };
            holder(p, less)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}はねむり・マヒ・こんらんにならず、受けているねむり・マヒ・こんらんは、すべて回復する。",
        build: |p| {
            let conditions = [
                SpecialCondition::Asleep,
                SpecialCondition::Paralyzed,
                SpecialCondition::Confused,
            ];
            immune(p, &conditions.map(ConditionImmunity::Only))
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |p| immune(p, &[ConditionImmunity::All]),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、相手のポケモンが使うワザの効果を受けない。",
        build: |p| holder(p, ContinuousEffect::NoAttackEffects(FROM_OPPONENT)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、最大HPが「＋{n}」される。",
        build: |p| holder(p, ContinuousEffect::MaxHp(p.params.signed(0)?)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、にげるためのエネルギーが、すべてなくなる。",
        build: |p| holder(p, ContinuousEffect::NoRetreatCost),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、ベンチにいるかぎり、相手のワザのダメージを受けない。",
        build: |p| {
            let SlotValue::Holder(filter) = p.slot(0)? else {
                return Err(BuildError::Unsupported("{holder} ではない変数を引いた"));
            };
            let own = FieldFilter::new(Whose::Own, Position::Any);
            let benched = FieldFilter {
                position: Position::Bench,
                ..filter.unwrap_or(own)
            };
            let immune = ContinuousEffect::NoAttackDamage(FROM_OPPONENT);
            Ok(vec![
                Passive::new(Recipients::This, immune)
                    .only_while(PassiveCondition::Holder(benched)),
            ])
        },
    },
];

/// 特殊エネルギーの出来事だけが使う句の型。
pub(crate) const ENERGY_PHRASES: &[Phrase] = &[
    // 必ず入れ替える（公式 Q&A のジェットエネルギー）。
    Phrase {
        key: "このカードをつけたポケモンを、バトルポケモンと入れ替える。",
        build: |_, v| {
            let store = v.fresh()?;
            effect(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store,
                },
                Effect::Switch {
                    player: PlayerSpec::You,
                    with: store,
                    receiver: SwitchReceiver::Benched,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "もとのポケモンにつけなおす。",
        build: |_, v| {
            let cards = v.fresh()?;
            effect(Effect::seq([
                this_energy(cards),
                Effect::AttachEnergy {
                    cards,
                    to: Target::This,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "手札にもどす。",
        build: |_, v| {
            let cards = v.fresh()?;
            effect(Effect::seq([
                this_energy(cards),
                Effect::MoveCards {
                    cards,
                    to: Destination::Hand,
                },
            ]))
        },
        follow: Follow::Nothing,
    },
];

/// この特殊エネルギーを `store` に入れる。
fn this_energy(store: ptcg_engine::Var) -> Effect {
    Effect::CollectCards {
        from: CardSource::ThisCard,
        filter: CardFilter::Any,
        store,
    }
}

/// 出来事の言い回しで、つけているポケモンを指す言葉と、そのタイプ。`None` なら「ポケモン」。
pub(crate) fn typed_pokemon() -> impl Iterator<Item = (String, Option<EnergyType>)> {
    let typed = crate::slot::TYPES
        .into_iter()
        .map(|(label, energy_type)| (format!("{label}ポケモン"), Some(energy_type)));
    std::iter::once(("ポケモン".to_owned(), None)).chain(typed)
}
