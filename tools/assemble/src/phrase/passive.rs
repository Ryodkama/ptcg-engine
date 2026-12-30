//! 場にあるかぎり働く効果（継続効果）の句の型。1 文が 1 つ以上の [`Passive`] になる。

use ptcg_engine::{
    AttackLender, AttackerKind, CardTag, ConditionImmunity, ContinuousEffect, CounterChange,
    CounterCondition, DamageCondition, EnergyFilter, FieldFilter, KnockOutCondition, Passive,
    PassiveCondition, PokemonAction, PokemonFilter, PokemonTraits, Position, PrizeSource,
    Recipients, Stage, TagFilter, TrainerKind, Whose,
};

use super::{Bound, BuildError, Keyed, condition};
use crate::slot::SlotValue;

/// 継続効果の句の型。
#[derive(Debug)]
pub(crate) struct PassivePhrase {
    /// 型。
    pub(crate) key: &'static str,
    /// 型の値から効果を作る。
    pub(crate) build: fn(&Bound) -> Result<Vec<Passive>, BuildError>,
}

impl Keyed for PassivePhrase {
    fn key(&self) -> &'static str {
        self.key
    }
}

/// 継続効果が働く条件の句の型（「〜なら、」の「〜」）。
#[derive(Debug)]
pub(crate) struct While {
    /// 型。
    pub(crate) key: &'static str,
    /// 型の値から条件を作る。
    pub(crate) build: fn(&Bound) -> Result<PassiveCondition, BuildError>,
}

impl Keyed for While {
    fn key(&self) -> &'static str {
        self.key
    }
}

const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

pub(crate) fn at(position: Position) -> PassiveCondition {
    PassiveCondition::Holder(FieldFilter::new(Whose::Own, position))
}

fn with_energy(energy: EnergyFilter) -> PassiveCondition {
    PassiveCondition::Holder(FieldFilter::new(Whose::Own, Position::Any).with_energy(energy))
}

/// 決まった言い回しと、それが表す条件。
type Place = (&'static str, fn() -> PassiveCondition);

/// 「〜かぎり、」。特性を持つポケモンの場所で決まる。
pub(crate) const PLACES: &[Place] = &[
    ("このポケモンがいるかぎり、", || {
        PassiveCondition::Always
    }),
    (
        "このポケモンがバトル場にいるかぎり、",
        || at(Position::Active),
    ),
    ("このポケモンがベンチにいるかぎり、", || at(Position::Bench)),
];

/// 「〜なら、」の「〜」。
pub(crate) const WHILES: &[While] = &[
    While {
        key: "このポケモンにエネルギーがついている",
        build: |_| Ok(with_energy(EnergyFilter::Attached)),
    },
    While {
        key: "このポケモンにエネルギーがついていない",
        build: |_| Ok(with_energy(EnergyFilter::NotAttached)),
    },
    While {
        key: "このポケモンに特殊エネルギーがついている",
        build: |_| Ok(with_energy(EnergyFilter::Special)),
    },
    While {
        key: "このポケモンに{type}エネルギーがついている",
        build: |p| {
            Ok(with_energy(EnergyFilter::AtLeast {
                energy_type: p.params.energy_type(0)?,
                count: 1,
            }))
        },
    },
    While {
        key: "このポケモンに{type}エネルギーが{n}個以上ついている",
        build: |p| {
            Ok(with_energy(EnergyFilter::AtLeast {
                energy_type: p.params.energy_type(0)?,
                count: small(p.n(0)?)?,
            }))
        },
    },
    While {
        key: "このポケモンに「ポケモンのどうぐ」がついている",
        build: |_| Ok(PassiveCondition::AnyToolAttached),
    },
    While {
        key: "相手の場に{kind}がいない",
        build: |p| {
            let filter = FieldFilter::new(Whose::Opponent, Position::Any);
            Ok(PassiveCondition::FewerThan {
                filter: filter.tagged(TagFilter::With(p.tag(0)?)),
                count: 1,
            })
        },
    },
    While {
        key: "場に「{card_name}」が出ている",
        build: |p| Ok(PassiveCondition::StadiumInPlay(p.params.card(0)?)),
    },
    While {
        key: "自分のサイドの残り枚数が、相手のサイドの残り枚数より多い",
        build: |_| Ok(PassiveCondition::MorePrizesRemaining),
    },
];

/// すでに受けている効果は、効果を受けなくなっても残る（上級ガイド p.36）。効果を受けるときにだけ
/// 防ぐので、この注記で部品は変わらない。
pub(crate) const KEPT_NOTE: &str = "（すでに受けている効果は、なくならない。）";

/// 使えるようになったほかのカードのワザの、いつもどおりの決まり。
pub(crate) const COST_NOTE: &str = "ワザを使うためのエネルギーは必要。";

/// 2 回連続で使うワザの、いつもどおりの順番。
pub(crate) const TWICE_NOTE: &str = "（1回目のワザで相手のバトルポケモンがきぜつしたなら、次のバトルポケモンが出たあと、2回目のワザを使う。）";

/// 重ならない効果にする文。
pub(crate) const ONCE_NOTES: [&str; 2] = [
    "この効果は、この特性を持つポケモンが何匹いても、重ならない。",
    "この特性の効果は重ならない。",
];

/// 「特殊状態にならず、受けている特殊状態は、すべて回復する。」
pub(super) const NO_CONDITIONS: [ContinuousEffect; 2] = [
    ContinuousEffect::NoCondition(ConditionImmunity::All),
    ContinuousEffect::RecoversFrom(ConditionImmunity::All),
];

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// エネルギーの増減。
pub(super) fn energies(n: u16) -> Result<i8, BuildError> {
    i8::try_from(n).map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))
}

/// このポケモンが受ける。
fn this(effect: ContinuousEffect) -> Result<Vec<Passive>, BuildError> {
    Ok(vec![Passive::new(Recipients::This, effect)])
}

/// このポケモンが、ベンチにいるあいだ受ける。
pub(super) fn this_on_bench(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect).only_while(at(Position::Bench))
}

/// `{field}` のポケモンが受ける。
pub(super) fn field(p: &Bound, effect: ContinuousEffect) -> Result<Vec<Passive>, BuildError> {
    let SlotValue::Field(filter) = p.slot(0)? else {
        return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
    };
    Ok(vec![Passive::new(Recipients::Field(*filter), effect)])
}

/// `{kind}` の自分のポケモン。
pub(super) fn own_kind(p: &Bound) -> Result<FieldFilter, BuildError> {
    let own = FieldFilter::new(Whose::Own, Position::Any);
    match *p.kind(0)? {
        [PokemonFilter::WithTag(tag)] => Ok(own.tagged(TagFilter::With(tag))),
        [PokemonFilter::OfType(t)] => Ok(own.of_type(t)),
        [
            PokemonFilter::AllOf(
                traits @ PokemonTraits {
                    energy_type: Some(t),
                    stage: Some(stage),
                    ..
                },
            ),
        ] if traits
            == PokemonTraits {
                energy_type: Some(t),
                stage: Some(stage),
                ..PokemonTraits::default()
            } =>
        {
            Ok(own.of_type(t).of_stage(stage))
        }
        _ => Err(BuildError::Unsupported("継続効果の範囲にできない種類")),
    }
}

/// どうぐをつけている `{holder}` が受ける。
pub(super) fn holder(p: &Bound, effect: ContinuousEffect) -> Result<Vec<Passive>, BuildError> {
    let SlotValue::Holder(filter) = p.slot(0)? else {
        return Err(BuildError::Unsupported("{holder} ではない変数を引いた"));
    };
    let condition = filter.map_or(PassiveCondition::Always, PassiveCondition::Holder);
    Ok(vec![
        Passive::new(Recipients::This, effect).only_while(condition),
    ])
}

fn attacker(p: &Bound) -> Result<AttackerKind, BuildError> {
    attacker_at(p, 0)
}

pub(super) fn attacker_at(p: &Bound, index: usize) -> Result<AttackerKind, BuildError> {
    let SlotValue::Attacker(kind) = p.slot(index)? else {
        return Err(BuildError::Unsupported("{attacker} ではない変数を引いた"));
    };
    Ok(*kind)
}

fn less_damage(p: &Bound) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageTaken {
        amount: -p.params.signed(0)?,
        when: FROM_OPPONENT,
    })
}

fn more_damage(p: &Bound) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageToOpponentsActive(
        p.params.signed(0)?,
    ))
}

/// 相手の特殊状態のポケモンに、ダメカンを多くのせる。その特殊状態のポケモンにだけ働く。
fn more_counters(p: &Bound, condition: CounterCondition) -> Result<Vec<Passive>, BuildError> {
    let change = CounterChange::More(small(p.n(0)?)?);
    Ok(vec![Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
        ContinuousEffect::ConditionCounters { condition, change },
    )])
}

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    // --- このポケモンが受ける ---
    PassivePhrase {
        key: "このポケモンが受けるワザのダメージは「-{n}」される。",
        build: |p| {
            this(ContinuousEffect::DamageTaken {
                amount: -p.params.signed(0)?,
                when: DamageCondition::Always,
            })
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザのダメージは、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| this(ContinuousEffect::IgnoresOpponentsActiveEffects),
    },
    PassivePhrase {
        key: "このポケモンの最大HPは「＋{n}」される。",
        build: |p| this(ContinuousEffect::MaxHp(p.params.signed(0)?)),
    },
    PassivePhrase {
        key: "このポケモンは最大HPが「＋{n}」される。",
        build: |p| this(ContinuousEffect::MaxHp(p.params.signed(0)?)),
    },
    PassivePhrase {
        key: "このポケモンの最大HPは「＋{n}」され、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let damage = ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?);
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::MaxHp(p.params.signed(0)?),
                ),
                Passive::new(Recipients::This, damage),
            ])
        },
    },
    PassivePhrase {
        key: "このポケモンのにげるためのエネルギーは、すべてなくなる。",
        build: |_| this(ContinuousEffect::NoRetreatCost),
    },
    PassivePhrase {
        key: "このポケモンはにげるためのエネルギーが、すべてなくなる。",
        build: |_| this(ContinuousEffect::NoRetreatCost),
    },
    PassivePhrase {
        key: "このポケモンは、先攻プレイヤーの最初の番でも、ワザが使える。",
        build: |_| this(ContinuousEffect::AttackOnFirstTurn),
    },
    // 後攻プレイヤーの最初の番に場に出しても、その番に進化できる（公式 Q&A のオニスズメ「ぬけがけしんか」）。
    PassivePhrase {
        key: "このポケモンは、後攻プレイヤーの最初の番なら、出したばかりでも進化できる。",
        build: |_| {
            let evolve = Passive::new(Recipients::This, ContinuousEffect::EvolveAnyTurn);
            Ok(vec![
                evolve.only_while(PassiveCondition::SecondPlayersFirstTurn),
            ])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザのダメージで、相手のたねポケモンがきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p| {
            this(ContinuousEffect::MorePrizes {
                count: small(p.n(0)?)?,
                from: PrizeSource::OfStage(Stage::Basic),
            })
        },
    },
    PassivePhrase {
        key: "{field}は、そのポケモン自身をきぜつさせる効果の特性が、すべてなくなる。",
        build: |p| field(p, ContinuousEffect::NegateSelfKnockOutAbilities),
    },
    // 進化していなければ、進化前のカードが無いので働かない。
    PassivePhrase {
        key: "自分の進化しているポケモン全員は、進化前に持っていたワザを、すべて使える。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                ContinuousEffect::UseAttacksOf(AttackLender::EvolvedFrom),
            )])
        },
    },
    PassivePhrase {
        key: "このポケモンは、自分のベンチポケモンが持つワザを、すべて使える。",
        build: |_| this(ContinuousEffect::UseAttacksOf(AttackLender::OwnBench)),
    },
    PassivePhrase {
        key: "このポケモンは、持っているワザを2回連続で使える。",
        build: |_| this(ContinuousEffect::AttackTwice { own_only: true }),
    },
    // 効果で使えるようになったワザも、2 回連続で使える（公式 Q&A のパーモット「にれんげき」）。
    PassivePhrase {
        key: "このポケモンは、ワザを2回連続で使える。",
        build: |_| this(ContinuousEffect::AttackTwice { own_only: false }),
    },
    PassivePhrase {
        key: "このポケモンはワザが使えない。",
        build: |_| this(ContinuousEffect::Cannot(PokemonAction::Attack)),
    },
    // 「●●」には、このポケモン自身も数える（公式 Q&A のロケット団のミュウツーex）。
    PassivePhrase {
        key: "{field}が{n}匹以上のときにしか、このポケモンはワザが使えない。",
        build: |p| {
            let SlotValue::Field(filter) = p.slot(0)? else {
                return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
            };
            let cannot = ContinuousEffect::Cannot(PokemonAction::Attack);
            let few = PassiveCondition::FewerThan {
                filter: *filter,
                count: small(p.n(0)?)?,
            };
            Ok(vec![Passive::new(Recipients::This, cannot).only_while(few)])
        },
    },
    PassivePhrase {
        key: "エネルギーがついているおたがいのポケモン全員は、特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |_| {
            let field = FieldFilter::new(Whose::Both, Position::Any);
            let recipients = Recipients::Field(field.with_energy(EnergyFilter::Attached));
            Ok(NO_CONDITIONS
                .map(|effect| Passive::new(recipients, effect))
                .to_vec())
        },
    },
    PassivePhrase {
        key: "このポケモンは特殊状態にならない。",
        build: |_| this(ContinuousEffect::NoCondition(ConditionImmunity::All)),
    },
    PassivePhrase {
        key: "このポケモンは{condition}にならない。",
        build: |p| {
            let only = ConditionImmunity::Only(condition(p)?);
            this(ContinuousEffect::NoCondition(only))
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手の{attacker}からワザのダメージを受けない。",
        build: |p| this(ContinuousEffect::NoAttackDamageFromOpponents(attacker(p)?)),
    },
    PassivePhrase {
        key: "このポケモンは、相手の{attacker}からワザのダメージを受けず、{condition}にならない。",
        build: |p| {
            let only = ConditionImmunity::Only(condition(p)?);
            Ok(vec![
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::NoAttackDamageFromOpponents(attacker(p)?),
                ),
                Passive::new(Recipients::This, ContinuousEffect::NoCondition(only)),
            ])
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手のポケモンが使うワザの効果を受けない。",
        build: |_| this(ContinuousEffect::NoAttackEffects(FROM_OPPONENT)),
    },
    PassivePhrase {
        key: "このポケモンは、相手が手札からグッズを出して使ったとき、その効果を受けない。",
        build: |_| this(ContinuousEffect::NoTrainerEffects(TrainerKind::Item)),
    },
    PassivePhrase {
        key: "このポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。",
        build: |_| {
            Ok([TrainerKind::Item, TrainerKind::Supporter]
                .map(|kind| {
                    Passive::new(Recipients::This, ContinuousEffect::NoTrainerEffects(kind))
                })
                .to_vec())
        },
    },
    PassivePhrase {
        key: "このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。",
        build: |_| {
            let block = ContinuousEffect::NoAttackDamage(DamageCondition::Always);
            Ok(vec![this_on_bench(block)])
        },
    },
    PassivePhrase {
        key: "このポケモンは、ベンチにいるかぎり、相手のポケモンからワザのダメージや効果を受けない。",
        build: |_| {
            Ok(vec![
                this_on_bench(ContinuousEffect::NoAttackDamage(FROM_OPPONENT)),
                this_on_bench(ContinuousEffect::NoAttackEffects(FROM_OPPONENT)),
            ])
        },
    },
    // カードに書かれたタイプも 2 つのうちの 1 つなので、両方を足すと 2 つのタイプになる。
    PassivePhrase {
        key: "このポケモンは、場にいるかぎり{type}と{type}の2つのタイプになる。",
        build: |p| {
            let add = |t| Passive::new(Recipients::This, ContinuousEffect::AddType(t));
            Ok(vec![
                add(p.params.energy_type(0)?),
                add(p.params.energy_type(1)?),
            ])
        },
    },
    // どうぐの効果がなくなっていても働く（公式 Q&A のテツノワダチ「デュアルコア」とツールジャマー）。
    PassivePhrase {
        key: "このポケモンに「{card_name}」がついているかぎり、このポケモンは{type}と{type}の2つのタイプになる。",
        build: |p| {
            let attached = PassiveCondition::ToolAttached(p.params.card(0)?);
            let add = |t| {
                Passive::new(Recipients::This, ContinuousEffect::AddType(t)).only_while(attached)
            };
            Ok(vec![
                add(p.params.energy_type(0)?),
                add(p.params.energy_type(1)?),
            ])
        },
    },
    // 置き換える効果（docs/design-effects.md 5 章）。
    PassivePhrase {
        key: "このポケモンのHPがまんたんの状態で、このポケモンがワザのダメージを受けてきぜつするとき、きぜつせず、残りHPが「10」の状態で場に残る。",
        build: |_| {
            this(ContinuousEffect::SurviveAttack {
                full_hp: true,
                when: DamageCondition::Always,
            })
        },
    },
    // --- 場のポケモンが受ける ---
    PassivePhrase {
        key: "{field}が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| field(p, less_damage(p)?),
    },
    PassivePhrase {
        key: "{field}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| field(p, more_damage(p)?),
    },
    PassivePhrase {
        key: "自分の{kind}（「{card_name}」をのぞく）が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let others = Recipients::Field(own_kind(p)?.except_named(p.params.card(0)?));
            Ok(vec![Passive::new(others, more_damage(p)?)])
        },
    },
    PassivePhrase {
        key: "自分の場の{kind}（「{card_name}」をのぞく）全員の最大HPは、それぞれ「＋{n}」される。",
        build: |p| {
            let others = Recipients::Field(own_kind(p)?.except_named(p.params.card(0)?));
            let more = ContinuousEffect::MaxHp(p.params.signed(0)?);
            Ok(vec![Passive::new(others, more)])
        },
    },
    PassivePhrase {
        key: "{field}が使うワザのダメージは「-{n}」される。",
        build: |p| {
            let less = ContinuousEffect::DamageDealt {
                amount: -p.params.signed(0)?,
                when: DamageCondition::Always,
            };
            field(p, less)
        },
    },
    PassivePhrase {
        key: "{field}のにげるためのエネルギーは、すべてなくなる。",
        build: |p| field(p, ContinuousEffect::NoRetreatCost),
    },
    PassivePhrase {
        key: "{field}は、にげるためのエネルギーが、すべてなくなる。",
        build: |p| field(p, ContinuousEffect::NoRetreatCost),
    },
    PassivePhrase {
        key: "{field}のにげるためのエネルギーは、{n}個ぶん多くなる。",
        build: |p| field(p, ContinuousEffect::RetreatCost(energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "{field}は、にげるためのエネルギーが{n}個ぶん多くなる。",
        build: |p| field(p, ContinuousEffect::RetreatCost(energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "{field}のにげるためのエネルギーは、{n}個ぶん少なくなる。",
        build: |p| field(p, ContinuousEffect::RetreatCost(-energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "{field}のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。",
        build: |p| field(p, ContinuousEffect::RetreatCost(-energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "{field}は、ワザを使うためのエネルギーが、無色エネルギー{n}個ぶん多くなる。",
        build: |p| field(p, ContinuousEffect::AttackCost(energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "{field}がワザを使うためのエネルギーは、それぞれ無色エネルギー{n}個ぶん多くなる。",
        build: |p| field(p, ContinuousEffect::AttackCost(energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "{field}は、相手のワザのダメージを受けない。",
        build: |p| field(p, ContinuousEffect::NoAttackDamage(FROM_OPPONENT)),
    },
    PassivePhrase {
        key: "{field}は、相手のポケモンからワザのダメージや効果を受けない。",
        build: |p| {
            let mut passives = field(p, ContinuousEffect::NoAttackDamage(FROM_OPPONENT))?;
            passives.extend(field(p, ContinuousEffect::NoAttackEffects(FROM_OPPONENT))?);
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "{field}は、相手のポケモンが使うワザの効果を受けない。",
        build: |p| field(p, ContinuousEffect::NoAttackEffects(FROM_OPPONENT)),
    },
    PassivePhrase {
        key: "{field}は、相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |p| {
            field(
                p,
                ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
            )
        },
    },
    PassivePhrase {
        key: "{field}の最大HPは、それぞれ「＋{n}」される。",
        build: |p| field(p, ContinuousEffect::MaxHp(p.params.signed(0)?)),
    },
    PassivePhrase {
        key: "{field}の最大HPは、それぞれ「-{n}」される。",
        build: |p| field(p, ContinuousEffect::MaxHp(-p.params.signed(0)?)),
    },
    PassivePhrase {
        key: "{field}の弱点は、すべてなくなる。",
        build: |p| field(p, ContinuousEffect::NoWeakness),
    },
    PassivePhrase {
        key: "{field}の特性は、すべてなくなる。",
        build: |p| field(p, ContinuousEffect::NegateAbilities),
    },
    PassivePhrase {
        key: "おたがいの場の進化ポケモン全員は、特性がすべてなくなる。",
        build: |_| {
            let every = FieldFilter::new(Whose::Both, Position::Any);
            let evolved = Stage::EVOLVED.map(|stage| every.of_stage(stage));
            Ok(evolved
                .map(|filter| {
                    Passive::new(Recipients::Field(filter), ContinuousEffect::NegateAbilities)
                })
                .to_vec())
        },
    },
    // 最初の自分の番に進化できない決まりは、エンジンの進化の時期の制限のまま残る。
    PassivePhrase {
        key: "{field}は、出したばかりの番（最初の自分の番をのぞく）でも{type}ポケモンに進化できる。",
        build: |p| {
            field(
                p,
                ContinuousEffect::EvolveOnEnteredTurn(p.params.energy_type(0)?),
            )
        },
    },
    PassivePhrase {
        key: "{field}についている「ポケモンのどうぐ」の効果は、すべてなくなる。",
        build: |p| field(p, ContinuousEffect::NegateTools),
    },
    PassivePhrase {
        key: "相手のどくのポケモンは、どくでのせるダメカンの数が{n}個多くなる。",
        build: |p| more_counters(p, CounterCondition::Poisoned),
    },
    PassivePhrase {
        key: "相手のやけどのポケモンは、やけどでのせるダメカンの数が{n}個多くなる。",
        build: |p| more_counters(p, CounterCondition::Burned),
    },
    // プレイヤーが受けるので、ポケモンを守る効果では防げない（上級ガイド p.37）。
    PassivePhrase {
        key: "相手は手札からグッズを出して使えない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::CannotPlay(TrainerKind::Item),
            )])
        },
    },
    PassivePhrase {
        key: "相手は手札から「ACE SPEC」のカードを出して使えない。",
        build: |_| {
            Ok(vec![Passive::new(
                Recipients::Players(Whose::Opponent),
                ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
            )])
        },
    },
    // つけられるポケモンの制限が残るかは、公式の資料に無い。
    PassivePhrase {
        key: "おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            Ok(vec![Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateSpecialEnergy(small(p.n(0)?)?),
            )])
        },
    },
];

/// どうぐの継続効果の句の型。特殊エネルギーの同じ文にも使う。
pub(crate) const TOOL_PASSIVES: &[PassivePhrase] = &[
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
        key: "このカードをつけている{holder}は、にげるためのエネルギーが{n}個ぶん少なくなる。",
        build: |p| holder(p, ContinuousEffect::RetreatCost(-energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}のにげるためのエネルギーは、すべてなくなる。",
        build: |p| holder(p, ContinuousEffect::NoRetreatCost),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}の最大HPは「＋{n}」される。",
        build: |p| holder(p, ContinuousEffect::MaxHp(p.params.signed(0)?)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| holder(p, less_damage(p)?),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| holder(p, more_damage(p)?),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::Ex,
            };
            holder(p, more)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンV」へのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::V,
            };
            holder(p, more)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、にげるためのエネルギーがすべてなくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let mut passives = holder(p, ContinuousEffect::NoRetreatCost)?;
            passives.extend(holder(p, more_damage(p)?)?);
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、ワザを使うためのエネルギーが無色エネルギー{n}個ぶん少なくなり、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?);
            let mut passives = holder(p, ContinuousEffect::AttackCost(-energies(p.n(0)?)?))?;
            passives.extend(holder(p, more)?);
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。",
        build: |p| {
            let prizes = ContinuousEffect::PrizesTaken {
                amount: -energies(p.n(0)?)?,
                when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
            };
            holder(p, prizes)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が、相手の{attacker}から受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let SlotValue::Attacker(from) = *p.slot(1)? else {
                return Err(BuildError::Unsupported("{attacker} ではない変数を引いた"));
            };
            let amount = -p.params.signed(0)?;
            holder(
                p,
                ContinuousEffect::DamageTakenFromOpponents { amount, from },
            )
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、最大HPが「＋{n}」され、そのポケモンは、特殊状態にならず、受けている特殊状態は、すべて回復する。",
        build: |p| {
            let mut passives = holder(p, ContinuousEffect::MaxHp(p.params.signed(0)?))?;
            for effect in NO_CONDITIONS {
                passives.extend(holder(p, effect)?);
            }
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}の弱点は、すべてなくなる。",
        build: |p| holder(p, ContinuousEffect::NoWeakness),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん少なくなる。",
        build: |p| holder(p, ContinuousEffect::AttackCost(-energies(p.n(0)?)?)),
    },
    PassivePhrase {
        key: "このカードをつけている{holder}の最大HPは「＋{n}」され、そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚多くなる。",
        build: |p| {
            let prizes = ContinuousEffect::PrizesTaken {
                amount: energies(p.n(1)?)?,
                when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
            };
            let mut passives = holder(p, ContinuousEffect::MaxHp(p.params.signed(0)?))?;
            passives.extend(holder(p, prizes)?);
            Ok(passives)
        },
    },
];
