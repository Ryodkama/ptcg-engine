//! サン＆ムーン期のカードで足した、場にあるかぎり働く効果と、その条件の句の型（#327）。

use ptcg_cards::skill_name_id;
use ptcg_engine::{
    AttackerKind, CardTag, ContinuousEffect, DamageCondition, EnergyFilter, FieldFilter,
    FieldState, Hp, KnockOutCondition, Passive, PassiveCondition, PassiveCount, PokemonAction,
    PokemonFilter, Position, PrizeCondition, Recipients, Skill, SpecialCondition, Stage, TagFilter,
    TrainerKind, Whose,
};

use super::passive::{PassivePhrase, While, attacker_at, energies, holder};
use super::{Bound, BuildError};
use crate::slot::SlotValue;

const OWN: Whose = Whose::Own;
const OPPONENT: Whose = Whose::Opponent;
const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn field(filter: FieldFilter, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(filter), effect)
}

fn player(whose: Whose, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Players(whose), effect)
}

fn any(whose: Whose) -> FieldFilter {
    FieldFilter::new(whose, Position::Any)
}

/// 「自分の「●●」」。
fn own_named(p: &Bound, index: usize) -> Result<FieldFilter, BuildError> {
    Ok(any(OWN).named(p.params.card(index)?))
}

fn field_of(p: &Bound) -> Result<FieldFilter, BuildError> {
    let SlotValue::Field(filter) = p.slot(0)? else {
        return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
    };
    Ok(*filter)
}

/// ワザ「●●」を持つポケモン。
fn having_attack(p: &Bound, whose: Whose) -> Result<FieldFilter, BuildError> {
    let name = skill_name_id(p.params.card_name(0)?);
    let skill = name.ok_or(BuildError::Unsupported("一覧に無いワザ"))?;
    Ok(any(whose).with_skill(Skill::Attack(skill)))
}

fn with_energy(filter: FieldFilter, p: &Bound, index: usize) -> Result<FieldFilter, BuildError> {
    Ok(filter.with_energy(EnergyFilter::AtLeast {
        energy_type: p.params.energy_type(index)?,
        count: 1,
    }))
}

/// 相手のワザの、バトルポケモンへのダメージが、`n` 番めの数だけ大きくなる。
fn more_damage(p: &Bound, n: usize) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageToOpponentsActive(
        p.params.signed(n)?,
    ))
}

fn less_damage(p: &Bound) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::DamageTaken {
        amount: -p.params.signed(0)?,
        when: FROM_OPPONENT,
    })
}

/// とられるサイドが少なくなる。
fn fewer_prizes(p: &Bound, n: usize) -> Result<ContinuousEffect, BuildError> {
    Ok(ContinuousEffect::PrizesTaken {
        amount: -energies(p.n(n)?)?,
        when: KnockOutCondition::AttackDamage(FROM_OPPONENT),
    })
}

/// 種類で絞った、場のポケモン。
fn of_kind(p: &Bound, whose: Whose) -> Result<FieldFilter, BuildError> {
    match *p.kind(0)? {
        [PokemonFilter::WithTag(tag)] => Ok(any(whose).tagged(TagFilter::With(tag))),
        [PokemonFilter::OfType(t)] => Ok(any(whose).of_type(t)),
        _ => Err(BuildError::Unsupported("継続効果の条件にできない種類")),
    }
}

fn holder_state(filter: FieldFilter) -> PassiveCondition {
    PassiveCondition::Holder(filter)
}

fn at_least_one(filter: FieldFilter) -> PassiveCondition {
    PassiveCondition::AtLeast { filter, count: 1 }
}

/// 「〜なら、」の「〜」。
pub(crate) const WHILES: &[While] = &[
    While {
        key: "自分のトラッシュに「ポケモンのどうぐ」が{n}枚以上ある",
        build: |p| {
            let count = small(p.n(0)?)?;
            Ok(PassiveCondition::OwnDiscardedAtLeast(
                TrainerKind::Tool,
                count,
            ))
        },
    },
    While {
        key: "相手のサイドの残り枚数が{n}枚以下",
        build: |p| {
            let most = PrizeCondition::OpponentsAtMost(small(p.n(0)?)?);
            Ok(PassiveCondition::Prizes(most))
        },
    },
    While {
        key: "自分の場に{type}ポケモンがいる",
        build: |p| Ok(at_least_one(any(OWN).of_type(p.params.energy_type(0)?))),
    },
    While {
        key: "自分の場に「{card_name}」「{card_name}」がいる",
        build: |p| {
            let named = [Some(p.params.card(0)?), Some(p.params.card(1)?), None, None];
            Ok(PassiveCondition::AllInPlay(named))
        },
    },
    While {
        key: "自分の場のポケモンの数が{n}匹以下",
        build: |p| {
            Ok(PassiveCondition::FewerThan {
                filter: any(OWN),
                count: small(p.n(0)?)?.saturating_add(1),
            })
        },
    },
    While {
        key: "このポケモンの残りHPが「{n}」以下",
        build: |p| {
            let weak = FieldState::RemainingHpAtMost(Hp(p.n(0)?));
            Ok(holder_state(any(OWN).in_state(weak)))
        },
    },
    While {
        key: "このポケモンについているエネルギーが{n}個以下",
        build: |p| {
            let few = EnergyFilter::AtMost(small(p.n(0)?)?);
            Ok(holder_state(any(OWN).with_energy(few)))
        },
    },
    While {
        key: "場にスタジアムが出ている",
        build: |_| Ok(PassiveCondition::AnyStadiumInPlay(Whose::Both)),
    },
];

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    // --- このポケモン ---
    // 「相手の」と書いていないので、自分のポケモンのワザのダメージも受けない。
    PassivePhrase {
        key: "このポケモンは{type}ポケモンから、ワザのダメージを受けない。",
        build: |p| {
            let from = AttackerKind::OfType(p.params.energy_type(0)?);
            Ok(vec![this(ContinuousEffect::NoAttackDamageFrom(from))])
        },
    },
    PassivePhrase {
        key: "このポケモンは、ついているエネルギーが{n}個以下の相手のポケモンから、ワザのダメージを受けない。",
        build: |p| {
            let from = AttackerKind::EnergiesAtMost(small(p.n(0)?)?);
            let immune = ContinuousEffect::NoAttackDamageFromOpponents(from);
            Ok(vec![this(immune)])
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手の「TAGTEAM」「ウルトラビースト」と、特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。",
        build: |_| {
            let from = [
                AttackerKind::WithTag(CardTag::TagTeam),
                AttackerKind::WithTag(CardTag::UltraBeast),
                AttackerKind::WithSpecialEnergy,
            ];
            let damage = from.map(ContinuousEffect::NoAttackDamageFromOpponents);
            let effects = from.map(ContinuousEffect::NoAttackEffectsFromOpponents);
            Ok(damage.into_iter().chain(effects).map(this).collect())
        },
    },
    PassivePhrase {
        key: "このポケモンが、相手の{type}または{type}ポケモンから受けるワザのダメージは、「-{n}」される。",
        build: |p| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let from = AttackerKind::OfAnyType([Some(first), Some(second), None, None]);
            let amount = -p.params.signed(0)?;
            Ok(vec![this(ContinuousEffect::DamageTakenFromOpponents {
                amount,
                from,
            })])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、相手の場の{kind}1匹につき「+{n}」される。",
        build: |p| {
            let each = PassiveCount::Pokemon(of_kind(p, OPPONENT)?);
            Ok(vec![this(more_damage(p, 0)?).per(each)])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、自分がすでにとったサイド1枚につき「+{n}」される。",
        build: |p| {
            let each = PassiveCount::PrizesTaken(OWN);
            Ok(vec![this(more_damage(p, 0)?).per(each)])
        },
    },
    PassivePhrase {
        key: "このポケモンのにげるためのエネルギーは、自分のベンチの「{card_name}」の数ぶん少なくなる。",
        build: |p| {
            let bench = FieldFilter::new(OWN, Position::Bench).named(p.params.card(0)?);
            let less = this(ContinuousEffect::RetreatCost(-1));
            Ok(vec![less.per(PassiveCount::Pokemon(bench))])
        },
    },
    PassivePhrase {
        key: "このポケモンの弱点は、すべてなくなる。",
        build: |_| Ok(vec![this(ContinuousEffect::NoWeakness)]),
    },
    // --- 場のポケモン ---
    PassivePhrase {
        key: "{field}がワザを使うためのエネルギーは、無色エネルギー{n}個ぶん多くなる。",
        build: |p| {
            let more = ContinuousEffect::AttackCost(energies(p.n(0)?)?);
            Ok(vec![field(field_of(p)?, more)])
        },
    },
    PassivePhrase {
        key: "{field}はワザが使えない。",
        build: |p| {
            let forbidden = ContinuousEffect::Cannot(PokemonAction::Attack);
            Ok(vec![field(field_of(p)?, forbidden)])
        },
    },
    PassivePhrase {
        key: "おたがいの場の残りHPが「{n}」以下のポケモンは、ワザが使えない。",
        build: |p| {
            let weak = FieldState::RemainingHpAtMost(Hp(p.n(0)?));
            let forbidden = ContinuousEffect::Cannot(PokemonAction::Attack);
            Ok(vec![field(any(Whose::Both).in_state(weak), forbidden)])
        },
    },
    PassivePhrase {
        key: "相手の特殊状態のポケモンは、にげられない。",
        build: |_| {
            let conditions = [
                SpecialCondition::Poisoned,
                SpecialCondition::Burned,
                SpecialCondition::Asleep,
                SpecialCondition::Paralyzed,
                SpecialCondition::Confused,
            ];
            let forbidden = ContinuousEffect::Cannot(PokemonAction::Retreat);
            Ok(conditions
                .map(|c| any(OPPONENT).in_state(FieldState::InCondition(c)))
                .map(|filter| field(filter, forbidden))
                .to_vec())
        },
    },
    PassivePhrase {
        key: "相手のバトル場のたねポケモンのにげるためのエネルギーは、{n}個ぶん多くなる。",
        build: |p| {
            let active = FieldFilter::new(OPPONENT, Position::Active).of_stage(Stage::Basic);
            let more = ContinuousEffect::RetreatCost(energies(p.n(0)?)?);
            Ok(vec![field(active, more)])
        },
    },
    PassivePhrase {
        key: "{field}は、相手の{attacker}からワザのダメージを受けない。",
        build: |p| {
            let immune = ContinuousEffect::NoAttackDamageFromOpponents(attacker_at(p, 1)?);
            Ok(vec![field(field_of(p)?, immune)])
        },
    },
    PassivePhrase {
        key: "{field}は、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。",
        build: |p| {
            let from = AttackerKind::WithSpecialEnergy;
            let immune = ContinuousEffect::NoAttackDamageFromOpponents(from);
            Ok(vec![field(field_of(p)?, immune)])
        },
    },
    PassivePhrase {
        key: "{field}は、相手のワザのダメージを受けず、相手のワザや特性の効果によるダメカンものらない。",
        build: |p| {
            let filter = field_of(p)?;
            Ok(vec![
                field(filter, ContinuousEffect::NoAttackDamage(FROM_OPPONENT)),
                field(filter, ContinuousEffect::NoCountersFromOpponents),
            ])
        },
    },
    PassivePhrase {
        key: "{field}は、相手のワザのダメージや効果を受けない。",
        build: |p| {
            let filter = field_of(p)?;
            Ok(vec![
                field(filter, ContinuousEffect::NoAttackDamage(FROM_OPPONENT)),
                field(filter, ContinuousEffect::NoAttackEffects(FROM_OPPONENT)),
            ])
        },
    },
    PassivePhrase {
        key: "自分のベンチの{type}ポケモン全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |p| {
            let bench = FieldFilter::new(OWN, Position::Bench).of_type(p.params.energy_type(0)?);
            let immune = ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter);
            Ok(vec![field(bench, immune)])
        },
    },
    PassivePhrase {
        key: "自分の場のポケモンについているすべての基本{type}エネルギーは、それぞれ{type}エネルギー{n}個ぶんとしてはたらく。",
        build: |p| {
            let energy_type = p.params.energy_type(0)?;
            if energy_type != p.params.energy_type(1)? {
                return Err(BuildError::Unsupported("働くタイプが違う"));
            }
            let units = small(p.n(0)?)?;
            let units = ContinuousEffect::BasicEnergyUnits { energy_type, units };
            Ok(vec![field(any(OWN), units)])
        },
    },
    // --- 特性とどうぐをなくす ---
    PassivePhrase {
        key: "おたがいの場のダメカンがのっている「ポケモンGX」の特性は、すべてなくなる。",
        build: |_| {
            let damaged = any(Whose::Both)
                .in_state(FieldState::CountersAtLeast(1))
                .tagged(TagFilter::With(CardTag::Gx));
            Ok(vec![field(damaged, ContinuousEffect::NegateAbilities)])
        },
    },
    PassivePhrase {
        key: "おたがいの場の{type}ポケモン（「ポケモンGX・EX」をのぞく）の特性は、すべてなくなる。",
        build: |p| {
            let typed = any(Whose::Both)
                .of_type(p.params.energy_type(0)?)
                .tagged(TagFilter::Without(CardTag::GxOrOldEx));
            Ok(vec![field(typed, ContinuousEffect::NegateAbilities)])
        },
    },
    PassivePhrase {
        key: "相手の場にある「ポケモンのどうぐ」の効果は、すべてなくなる。",
        build: |_| Ok(vec![field(any(OPPONENT), ContinuousEffect::NegateTools)]),
    },
    PassivePhrase {
        key: "おたがいの場にある「ポケモンのどうぐ」の効果は、すべてなくなる。",
        build: |_| {
            let every = any(Whose::Both);
            Ok(vec![field(every, ContinuousEffect::NegateTools)])
        },
    },
    // --- 名前で決まるポケモン ---
    PassivePhrase {
        key: "自分の「{card_name}」全員は、最大HPが「{n}」大きくなり、使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let named = own_named(p, 0)?;
            Ok(vec![
                field(named, ContinuousEffect::MaxHp(p.params.signed(0)?)),
                field(named, more_damage(p, 1)?),
            ])
        },
    },
    PassivePhrase {
        key: "自分の「{card_name}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| Ok(vec![field(own_named(p, 0)?, more_damage(p, 0)?)]),
    },
    PassivePhrase {
        key: "自分の「{card_name}」が使うワザの、相手のバトル場の進化ポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveEvolved(p.params.signed(0)?);
            Ok(vec![field(own_named(p, 0)?, more)])
        },
    },
    PassivePhrase {
        key: "自分の「{card_name}」全員のにげるためのエネルギーは、すべてなくなる。",
        build: |p| {
            Ok(vec![field(
                own_named(p, 0)?,
                ContinuousEffect::NoRetreatCost,
            )])
        },
    },
    PassivePhrase {
        key: "自分の場の「{card_name}」と「{card_name}」が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let less = less_damage(p)?;
            Ok(vec![
                field(own_named(p, 0)?, less),
                field(own_named(p, 1)?, less),
            ])
        },
    },
    PassivePhrase {
        key: "自分の場にいるワザ「{card_name}」を持つポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |p| {
            let free = ContinuousEffect::NoAttackCost;
            Ok(vec![field(having_attack(p, OWN)?, free)])
        },
    },
    PassivePhrase {
        key: "おたがいの「{card_name}」が使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let named = any(Whose::Both).named(p.params.card(0)?);
            Ok(vec![field(named, more_damage(p, 0)?)])
        },
    },
    PassivePhrase {
        key: "おたがいの「{card_name}」が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let named = any(Whose::Both).named(p.params.card(0)?);
            Ok(vec![field(named, less_damage(p)?)])
        },
    },
    // --- プレイヤー ---
    PassivePhrase {
        key: "相手は手札からサポートを出して使えない。",
        build: |_| {
            let forbidden = ContinuousEffect::CannotPlay(TrainerKind::Supporter);
            Ok(vec![player(OPPONENT, forbidden)])
        },
    },
    PassivePhrase {
        key: "相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられず「スタジアム」も出せない。",
        build: |_| {
            Ok(vec![
                player(OPPONENT, ContinuousEffect::CannotPlay(TrainerKind::Tool)),
                player(OPPONENT, ContinuousEffect::CannotAttachSpecialEnergy),
                player(OPPONENT, ContinuousEffect::CannotPlay(TrainerKind::Stadium)),
            ])
        },
    },
    // --- スタジアム ---
    PassivePhrase {
        key: "おたがいの{type}または{type}タイプのたねポケモンが、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let basic = any(Whose::Both)
                .of_either_type(first, second)
                .of_stage(Stage::Basic);
            Ok(vec![field(basic, less_damage(p)?)])
        },
    },
    PassivePhrase {
        key: "おたがいの{type}または{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let either = any(Whose::Both).of_either_type(first, second);
            Ok(vec![field(either, more_damage(p, 0)?)])
        },
    },
    PassivePhrase {
        key: "{type}または{type}エネルギーがついているおたがいのポケモン全員のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。",
        build: |p| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let either = any(Whose::Both).with_energy(EnergyFilter::OfEither(first, second));
            let less = ContinuousEffect::RetreatCost(-energies(p.n(0)?)?);
            Ok(vec![field(either, less)])
        },
    },
    PassivePhrase {
        key: "おたがいの場のポケモン（{type}ポケモンをのぞく）がワザを使うためのエネルギーは、それぞれ無色エネルギー{n}個ぶん多くなる。",
        build: |p| {
            let others = any(Whose::Both).except_type(p.params.energy_type(0)?);
            let more = ContinuousEffect::AttackCost(energies(p.n(0)?)?);
            Ok(vec![field(others, more)])
        },
    },
    PassivePhrase {
        key: "おたがいの場の{type}ポケモンと{type}ポケモン全員の弱点は、すべてなくなる。",
        build: |p| {
            let (first, second) = (p.params.energy_type(0)?, p.params.energy_type(1)?);
            let either = any(Whose::Both).of_either_type(first, second);
            Ok(vec![field(either, ContinuousEffect::NoWeakness)])
        },
    },
    PassivePhrase {
        key: "おたがいの{type}タイプのたねポケモン全員のにげるためのエネルギーは、すべてなくなる。",
        build: |p| {
            let basic = any(Whose::Both)
                .of_type(p.params.energy_type(0)?)
                .of_stage(Stage::Basic);
            Ok(vec![field(basic, ContinuousEffect::NoRetreatCost)])
        },
    },
    PassivePhrase {
        key: "おたがいの{type}エネルギーがついている{type}ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。",
        build: |p| {
            let typed = any(Whose::Both).of_type(p.params.energy_type(1)?);
            Ok(vec![field(with_energy(typed, p, 0)?, fewer_prizes(p, 0)?)])
        },
    },
    PassivePhrase {
        key: "おたがいのやけどのポケモンは、ポケモンチェックのときに投げるコインがオモテでも、やけどは回復しない。",
        build: |_| {
            let keeps = ContinuousEffect::KeepsConditionOnHeads(SpecialCondition::Burned);
            Ok(vec![field(any(Whose::Both), keeps)])
        },
    },
    PassivePhrase {
        key: "おたがいのプレイヤーがねむりで投げるコインは{n}回になり、すべてオモテが出ないと回復しない。",
        build: |p| {
            let coins = ContinuousEffect::SleepCoins(small(p.n(0)?)?);
            Ok(vec![field(any(Whose::Both), coins)])
        },
    },
    PassivePhrase {
        key: "おたがいの特殊状態のポケモンは、進化・退化しても特殊状態が回復しない。",
        build: |_| {
            let conditions = [
                SpecialCondition::Poisoned,
                SpecialCondition::Burned,
                SpecialCondition::Asleep,
                SpecialCondition::Paralyzed,
                SpecialCondition::Confused,
            ];
            Ok(conditions
                .map(|c| field(any(Whose::Both), ContinuousEffect::KeepsCondition(c)))
                .to_vec())
        },
    },
];

/// 名前の決まった「●●」をつけているあいだ。
fn holder_named(p: &Bound, index: usize) -> Result<PassiveCondition, BuildError> {
    Ok(PassiveCondition::Holder(own_named(p, index)?))
}

/// どうぐの継続効果の句の型。
pub(crate) const TOOL_PASSIVES: &[PassivePhrase] = &[
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、相手のバトル場の「ポケモンGX・EX」へのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActiveWithTag {
                amount: p.params.signed(0)?,
                tag: CardTag::GxOrOldEx,
            };
            holder(p, more)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}の最大HPは「＋{n}」され、そのポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let mut passives = holder(p, ContinuousEffect::MaxHp(p.params.signed(0)?))?;
            passives.extend(holder(p, more_damage(p, 1)?)?);
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}の最大HPは「{n}」小さくなり、そのポケモンが相手のワザのダメージできぜつしたとき、とられるサイドは{n}枚少なくなる。",
        build: |p| {
            let mut passives = holder(p, ContinuousEffect::MaxHp(-p.params.signed(0)?))?;
            passives.extend(holder(p, fewer_prizes(p, 1)?)?);
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、最大HPが「{n}」大きくなり、ベンチにいるかぎり、相手のワザのダメージを受けない。",
        build: |p| {
            let SlotValue::Holder(Some(filter)) = p.slot(0)? else {
                return Err(BuildError::Unsupported("種類を絞ったものだけ"));
            };
            let benched = FieldFilter {
                position: Position::Bench,
                ..*filter
            };
            let immune = this(ContinuousEffect::NoAttackDamage(FROM_OPPONENT));
            let mut passives = holder(p, ContinuousEffect::MaxHp(p.params.signed(0)?))?;
            passives.push(immune.only_while(PassiveCondition::Holder(benched)));
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}が使うワザの、相手のバトルポケモンへのダメージは、自分がすでにとったサイド1枚につき「+{n}」される。",
        build: |p| {
            let each = PassiveCount::PrizesTaken(OWN);
            let more = holder(p, more_damage(p, 0)?)?;
            Ok(more.into_iter().map(|passive| passive.per(each)).collect())
        },
    },
    PassivePhrase {
        key: "このカードをつけている{holder}は、相手のポケモンから受けるワザのダメージが「-{n}」され、相手のワザや特性の効果によるダメカンものらない。",
        build: |p| {
            let mut passives = holder(p, less_damage(p)?)?;
            passives.extend(holder(p, ContinuousEffect::NoCountersFromOpponents)?);
            Ok(passives)
        },
    },
    PassivePhrase {
        key: "このカードをつけている「{card_name}」「{card_name}」「{card_name}」「{card_name}」が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let less = less_damage(p)?;
            (0..4)
                .map(|index| Ok(this(less).only_while(holder_named(p, index)?)))
                .collect()
        },
    },
    PassivePhrase {
        key: "このカードをつけているポケモンがにげるとき、にげるためのエネルギーはトラッシュせず、自分の手札にもどす。",
        build: |_| Ok(vec![this(ContinuousEffect::RetreatEnergyToHand)]),
    },
];
