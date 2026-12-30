//! XY 期のカードの、新しい仕組みを使う句の型（#346）。

use ptcg_cards::parts::{also_damage_without_weakness, usable_asleep};
use ptcg_engine::{
    ContinuousEffect, DamageSpec, Duration, Effect, EnergyType, Expr, FieldFilter, Passive,
    PassiveCondition, PlayerSpec, PokemonFilter, PokemonGroup, Position, Recipients,
    SpecialCondition, Stage, Target, Trigger, TriggerWhen, Whose,
};

use super::field::for_each;
use super::passive::{PassivePhrase, field, holder};
use super::{BENCH_NOTE, Bound, BuildError, Follow, Phrase, Piece, Vars, effect, mul};

const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn this(effect: ContinuousEffect) -> Vec<Passive> {
    vec![Passive::new(Recipients::This, effect)]
}

/// `group` のポケモンそれぞれに、にげるためのエネルギーの数×`{n}` のダメージを与える。
fn hit_by_retreat_cost(
    group: PokemonGroup,
    p: &Bound,
    vars: &mut Vars,
) -> Result<Effect, BuildError> {
    let unit = p.n(0)?;
    for_each(group, PokemonFilter::Any, vars, |each, _| {
        let amount = mul(Expr::RetreatCost(each), unit);
        Ok(Effect::Damage(DamageSpec::new(each, amount)))
    })
}

/// ワザに必要な `energy_type` のエネルギーが `{n}` 個ぶん少なくなる。無色エネルギーの句と重ならないように、型には
/// タイプを書く。
fn less_of(energy_type: EnergyType, p: &Bound) -> Result<ContinuousEffect, BuildError> {
    let count = u8::try_from(p.n(0)?).map_err(|_| BuildError::Unsupported("個数が大きすぎる"))?;
    Ok(ContinuousEffect::AttackCostLessOf { energy_type, count })
}

/// ねむりのポケモンが使えるワザ。
fn asleep(p: &Bound) -> Result<Piece, BuildError> {
    if p.params.condition(0)? != SpecialCondition::Asleep {
        return Err(BuildError::Unsupported("使えるのは、ねむりのときだけ"));
    }
    Ok(Piece::Usable(usable_asleep()))
}

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    Phrase {
        key: "このワザは、このポケモンが{condition}でも使える。",
        build: |p, _| asleep(p),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "弱点の計算をせずに、このポケモンにも{n}ダメージ。",
        build: |p, _| {
            let damage = also_damage_without_weakness(Target::This, p.n(0)?);
            Ok(Piece::DamageRule(damage))
        },
        follow: Follow::Nothing,
    },
    // ねむりでないときは、続く文で失敗する。
    Phrase {
        key: "このワザは、このポケモンが{condition}なら、使える。",
        build: |p, _| asleep(p),
        follow: Follow::Nothing,
    },
    Phrase {
        key: "相手のベンチポケモン全員にも、それぞれのにげるためのエネルギーの数×{n}ダメージ。",
        build: |p, v| effect(hit_by_retreat_cost(PokemonGroup::Bench(OPPONENT), p, v)?),
        follow: Follow::Note(BENCH_NOTE),
    },
    Phrase {
        key: "相手のポケモン全員に、それぞれにげるためのエネルギーの数×{n}ダメージ。",
        build: |p, v| {
            let hits = hit_by_retreat_cost(PokemonGroup::Field(OPPONENT), p, v)?;
            Ok(Piece::EffectWithoutPrinted(hits))
        },
        follow: Follow::Note(BENCH_NOTE),
    },
    // ベンチにもどれば、効果はなくなる（公式 Q&A のギルガルド「しをきざむ」）。
    Phrase {
        key: "次の自分の番、このワザを受けたポケモンは、ワザのダメージを受けたらきぜつする。",
        build: |_, _| {
            effect(Effect::Listen {
                target: Target::Active(OPPONENT),
                trigger: Box::new(Trigger {
                    when: TriggerWhen::Damaged,
                    effect: Effect::KnockOut {
                        target: Target::This,
                    },
                }),
                duration: Duration::OwnNextTurn,
            })
        },
        follow: Follow::Nothing,
    },
];

/// 特性の継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "このポケモンの最大HPは「{n}」になる。",
        build: |p| Ok(this(ContinuousEffect::MaxHpIs(p.n(0)?))),
    },
    PassivePhrase {
        key: "自分の場の「{card_name}」の最大HPは「{n}」になる。",
        build: |p| {
            let named = FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(0)?);
            let hp = ContinuousEffect::MaxHpIs(p.n(0)?);
            Ok(vec![Passive::new(Recipients::Field(named), hp)])
        },
    },
    PassivePhrase {
        key: "{field}がワザを使うためのエネルギーは、それぞれフェアリーエネルギー{n}個ぶん少なくなる。",
        build: |p| field(p, less_of(EnergyType::Fairy, p)?),
    },
    PassivePhrase {
        key: "このポケモンが使うワザのダメージは、弱点・抵抗力を計算しない。",
        build: |_| {
            let ignored = [
                ContinuousEffect::IgnoresWeakness,
                ContinuousEffect::IgnoresResistance,
            ];
            Ok(ignored.into_iter().flat_map(this).collect())
        },
    },
    PassivePhrase {
        key: "このポケモンについているエネルギーは、すべて{type}タイプになる。",
        build: |p| {
            let energy_type = p.params.energy_type(0)?;
            Ok(this(ContinuousEffect::EnergiesAre(energy_type)))
        },
    },
    PassivePhrase {
        key: "自分のたねポケモンについている基本エネルギーは、\
              相手のワザ・特性・トレーナーズのトラッシュする効果を受けない。",
        build: |_| {
            let basics = FieldFilter {
                stage: Some(Stage::Basic),
                ..FieldFilter::new(Whose::Own, Position::Any)
            };
            let keeps = ContinuousEffect::KeepsBasicEnergies;
            Ok(vec![Passive::new(Recipients::Field(basics), keeps)])
        },
    },
];

/// どうぐの継続効果の句の型。
pub(crate) const TOOL_PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "このカードをつけている{holder}の最大HPは「{n}」になる。",
        build: |p| holder(p, ContinuousEffect::MaxHpIs(p.n(0)?)),
    },
    PassivePhrase {
        key: "このカードをつけている「{card_name}」の最大HPは「{n}」になる。",
        build: |p| {
            let named = FieldFilter::new(Whose::Own, Position::Any).named(p.params.card(0)?);
            let hp = Passive::new(Recipients::This, ContinuousEffect::MaxHpIs(p.n(0)?));
            Ok(vec![hp.only_while(PassiveCondition::Holder(named))])
        },
    },
    PassivePhrase {
        key: "このカードをつけているポケモンは、そのポケモン自身が使うワザのダメージを受けない。",
        build: |_| Ok(this(ContinuousEffect::NoDamageFromOwnAttacks)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、{type}ポケモンになる。",
        build: |p| holder(p, ContinuousEffect::TypeIs(p.params.energy_type(0)?)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}がワザを使うためのエネルギーは、闘エネルギー{n}個ぶん少なくなる。",
        build: |p| holder(p, less_of(EnergyType::Fighting, p)?),
    },
];
