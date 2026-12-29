//! 場にあるかぎり働く効果と、その条件の句の型のうち、#218 で足したもの。

use ptcg_cards::skill_name_id;
use ptcg_engine::{
    AttackerKind, CardTag, ContinuousEffect, DamageCondition, FieldFilter, FieldState,
    HandCondition, KnockOutCondition, Passive, PassiveCondition, PassiveCount, PokemonAction,
    Position, Recipients, Skill, Stage, TagFilter, Whose,
};

use super::passive::{PassivePhrase, While};
use super::{Bound, BuildError};
use crate::slot::SlotValue;

const OWN: Whose = Whose::Own;
const OPPONENT: Whose = Whose::Opponent;

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn field(filter: FieldFilter, effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::Field(filter), effect)
}

fn any(whose: Whose) -> FieldFilter {
    FieldFilter::new(whose, Position::Any)
}

/// `{field}`。
fn field_of(p: &Bound) -> Result<FieldFilter, BuildError> {
    let SlotValue::Field(filter) = p.slot(0)? else {
        return Err(BuildError::Unsupported("{field} ではない変数を引いた"));
    };
    Ok(*filter)
}

fn attacker(p: &Bound, index: usize) -> Result<AttackerKind, BuildError> {
    let SlotValue::Attacker(kind) = p.slot(index)? else {
        return Err(BuildError::Unsupported("{attacker} ではない変数を引いた"));
    };
    Ok(*kind)
}

/// 自分の場に、`count` 個の「」の名前のポケモンがすべている。
fn all_in_play(p: &Bound, count: usize) -> Result<PassiveCondition, BuildError> {
    let mut named = [None; 4];
    for (index, slot) in named.iter_mut().enumerate().take(count) {
        *slot = Some(p.params.card(index)?);
    }
    Ok(PassiveCondition::AllInPlay(named))
}

/// 数ぶん、ワザを使うための無色エネルギーが少なくなる。
fn cheaper(count: PassiveCount) -> Vec<Passive> {
    vec![this(ContinuousEffect::AttackCost(-1)).per(count)]
}

/// `filter` のポケモンのうち、「」の特性を持つもの以外の特性をなくす。
pub(super) fn negate(p: &Bound, filter: FieldFilter) -> Result<Vec<Passive>, BuildError> {
    let name = skill_name_id(p.params.card_name(0)?);
    let skill = name.ok_or(BuildError::Unsupported("一覧に無い特性"))?;
    let others = filter.except_skill(Skill::Ability(skill));
    Ok(vec![field(others, ContinuousEffect::NegateAbilities)])
}

/// 「このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。」
fn evolve_any_turn(position: Option<Position>) -> Vec<Passive> {
    let evolve = this(ContinuousEffect::EvolveAnyTurn);
    vec![match position {
        Some(position) => {
            evolve.only_while(PassiveCondition::Holder(FieldFilter::new(OWN, position)))
        }
        None => evolve,
    }]
}

/// 弱点の計算のしかたの注記。タイプだけを変え、計算のしかたはカードのままなので、部品は変わらない。
pub(crate) const WEAKNESS_NOTE: &str = "弱点は「×2」で計算する。";

/// ベンチポケモンのタイプを足す効果の注記。どのポケモンのタイプもすべて足すので、部品は変わらない。
pub(crate) const BENCH_TYPES_NOTE: &str =
    "（2種類以上のタイプのポケモンがいるなら、それぞれのタイプも持つ。）";

/// 「〜なら、」の「〜」。
pub(crate) const WHILES: &[While] = &[
    While {
        key: "自分の場に「{card_name}」がいる",
        build: |p| all_in_play(p, 1),
    },
    While {
        key: "自分の場に「{card_name}」「{card_name}」「{card_name}」がいる",
        build: |p| all_in_play(p, 3),
    },
    While {
        key: "自分の場に「{card_name}」「{card_name}」「{card_name}」「{card_name}」がいる",
        build: |p| all_in_play(p, 4),
    },
    While {
        key: "自分の場に{type}タイプの「メガシンカex」がいる",
        build: |p| {
            let mega = any(OWN)
                .of_type(p.params.energy_type(0)?)
                .tagged(TagFilter::With(CardTag::MegaEx));
            Ok(PassiveCondition::AtLeast {
                filter: mega,
                count: 1,
            })
        },
    },
    While {
        key: "相手の場に{kind}がいる",
        build: |p| {
            Ok(PassiveCondition::AtLeast {
                filter: any(OPPONENT).tagged(TagFilter::With(p.tag(0)?)),
                count: 1,
            })
        },
    },
    While {
        key: "相手のバトルポケモンが{kind}",
        build: |p| {
            let active = FieldFilter::new(OPPONENT, Position::Active);
            Ok(PassiveCondition::AtLeast {
                filter: active.tagged(TagFilter::With(p.tag(0)?)),
                count: 1,
            })
        },
    },
    While {
        key: "相手の手札が{n}枚",
        build: |p| {
            let count = small(p.n(0)?)?;
            Ok(PassiveCondition::Hand(HandCondition::OpponentsExactly(
                count,
            )))
        },
    },
    While {
        key: "自分の手札が{n}枚",
        build: |p| {
            let count = small(p.n(0)?)?;
            Ok(PassiveCondition::Hand(HandCondition::OwnExactly(count)))
        },
    },
    While {
        key: "自分のロストゾーンにカードが{n}枚以上ある",
        build: |p| Ok(PassiveCondition::OwnLostZoneAtLeast(small(p.n(0)?)?)),
    },
    While {
        key: "自分の手札と相手の手札が同じ枚数",
        build: |_| Ok(PassiveCondition::Hand(HandCondition::Same)),
    },
    While {
        key: "このポケモンのHPがまんたんの状態",
        build: |_| {
            Ok(PassiveCondition::Holder(
                any(OWN).in_state(FieldState::Undamaged),
            ))
        },
    },
    While {
        key: "このポケモンにダメカンが{n}個以上のっている",
        build: |p| {
            let state = FieldState::CountersAtLeast(small(p.n(0)?)?);
            Ok(PassiveCondition::Holder(any(OWN).in_state(state)))
        },
    },
];

/// 継続効果の句の型。
pub(crate) const PASSIVES: &[PassivePhrase] = &[
    // --- 進化 ---
    PassivePhrase {
        key: "このポケモンは、最初の自分の番や、出したばかりの番でも進化できる。",
        build: |_| Ok(evolve_any_turn(None)),
    },
    PassivePhrase {
        key: "このポケモンは、バトル場にいるかぎり、最初の自分の番や、出したばかりの番でも進化できる。",
        build: |_| Ok(evolve_any_turn(Some(Position::Active))),
    },
    // --- ワザを使うためのエネルギー ---
    PassivePhrase {
        key: "相手がすでにとったサイドの枚数ぶん、このポケモンが「{card_name}」を使うための無色エネルギーは少なくなる。",
        build: |p| {
            let effect = ContinuousEffect::AttackCostOf {
                attack: p.params.attack(0)?,
                amount: -1,
            };
            Ok(vec![this(effect).per(PassiveCount::PrizesTaken(OPPONENT))])
        },
    },
    PassivePhrase {
        key: "相手がすでにとったサイドの枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| Ok(cheaper(PassiveCount::PrizesTaken(OPPONENT))),
    },
    PassivePhrase {
        key: "相手のベンチポケモンの数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |_| {
            let bench = FieldFilter::new(OPPONENT, Position::Bench);
            Ok(cheaper(PassiveCount::Pokemon(bench)))
        },
    },
    PassivePhrase {
        key: "自分のトラッシュにある「{card_name}」の枚数ぶん、このポケモンがワザを使うための無色エネルギーは少なくなる。",
        build: |p| Ok(cheaper(PassiveCount::Discarded(p.params.card(0)?))),
    },
    PassivePhrase {
        key: "このポケモンがワザを使うためのエネルギーは、すべてなくなる。",
        build: |_| Ok(vec![this(ContinuousEffect::NoAttackCost)]),
    },
    PassivePhrase {
        key: "このポケモンはワザを使うための無色エネルギーが、すべてなくなる。",
        build: |_| Ok(vec![this(ContinuousEffect::NoColorlessAttackCost)]),
    },
    PassivePhrase {
        key: "このポケモンがワザを使うための無色エネルギーは、すべてなくなる。",
        build: |_| Ok(vec![this(ContinuousEffect::NoColorlessAttackCost)]),
    },
    PassivePhrase {
        key: "自分の手札が{n}枚以上のときにしか、このポケモンはワザが使えない。",
        build: |p| {
            let few = PassiveCondition::Hand(HandCondition::OwnFewerThan(small(p.n(0)?)?));
            let cannot = this(ContinuousEffect::Cannot(PokemonAction::Attack));
            Ok(vec![cannot.only_while(few)])
        },
    },
    // --- 最大 HP とダメージ ---
    PassivePhrase {
        key: "このポケモンについている{type}エネルギー1個につき、このポケモンの最大HPは「＋{n}」される。",
        build: |p| {
            let per = PassiveCount::EnergiesOnThis(p.params.energy_type(0)?);
            Ok(vec![
                this(ContinuousEffect::MaxHp(p.params.signed(0)?)).per(per),
            ])
        },
    },
    PassivePhrase {
        key: "相手がすでにとったサイド1枚につき、このポケモンの最大HPは「＋{n}」される。",
        build: |p| {
            let per = PassiveCount::PrizesTaken(OPPONENT);
            Ok(vec![
                this(ContinuousEffect::MaxHp(p.params.signed(0)?)).per(per),
            ])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            Ok(vec![this(more).per(PassiveCount::PrizesTaken(OPPONENT))])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p| {
            Ok(vec![this(ContinuousEffect::DamageToOpponentsActive(
                p.params.signed(0)?,
            ))])
        },
    },
    PassivePhrase {
        key: "このポケモンが相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            Ok(vec![this(ContinuousEffect::DamageTaken {
                amount: -p.params.signed(0)?,
                when: DamageCondition::OpponentsPokemon,
            })])
        },
    },
    PassivePhrase {
        key: "このポケモンと、自分の別の「{card_name}」がいるかぎり、自分の{type}タイプのたねポケモン全員が、相手のポケモンから受けるワザのダメージは「-{n}」される。",
        build: |p| {
            let another = any(OWN).named(p.params.card(0)?).except_this();
            let recipients = any(OWN)
                .of_type(p.params.energy_type(0)?)
                .of_stage(Stage::Basic);
            let less = ContinuousEffect::DamageTaken {
                amount: -p.params.signed(0)?,
                when: DamageCondition::OpponentsPokemon,
            };
            Ok(vec![field(recipients, less).only_while(
                PassiveCondition::AtLeast {
                    filter: another,
                    count: 1,
                },
            )])
        },
    },
    PassivePhrase {
        key: "このポケモンは、相手の{attacker}からワザのダメージや効果を受けない。",
        build: |p| {
            let from = attacker(p, 0)?;
            Ok(vec![
                this(ContinuousEffect::NoAttackDamageFromOpponents(from)),
                this(ContinuousEffect::NoAttackEffectsFromOpponents(from)),
            ])
        },
    },
    // --- 特性をなくす ---
    PassivePhrase {
        key: "相手のバトルポケモンの特性（「{card_name}」をのぞく）は、すべてなくなる。",
        build: |p| negate(p, FieldFilter::new(OPPONENT, Position::Active)),
    },
    PassivePhrase {
        key: "おたがいの場のたねポケモンの特性（「{card_name}」をのぞく）は、すべてなくなる。",
        build: |p| negate(p, any(Whose::Both).of_stage(Stage::Basic)),
    },
    PassivePhrase {
        key: "相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。",
        build: |_| {
            let damaged = any(OPPONENT)
                .tagged(TagFilter::Without(CardTag::Ex))
                .in_state(FieldState::CountersAtLeast(1));
            Ok(vec![field(damaged, ContinuousEffect::NegateAbilities)])
        },
    },
    // --- 弱点、回復 ---
    PassivePhrase {
        key: "相手の場の{type}ポケモン全員の弱点は、すべて{type}タイプになる。",
        build: |p| {
            let weakness = ContinuousEffect::WeaknessType(p.params.energy_type(1)?);
            Ok(vec![field(
                any(OPPONENT).of_type(p.params.energy_type(0)?),
                weakness,
            )])
        },
    },
    PassivePhrase {
        key: "{field}のHPは、回復しない。",
        build: |p| Ok(vec![field(field_of(p)?, ContinuousEffect::NoHeal)]),
    },
    // --- 名前で決まるポケモン ---
    PassivePhrase {
        key: "おたがいの「{card_name}」全員のにげるためのエネルギーは、それぞれ{n}個ぶん少なくなる。",
        build: |p| {
            let less = i8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            Ok(vec![field(
                any(Whose::Both).named(p.params.card(0)?),
                ContinuousEffect::RetreatCost(-less),
            )])
        },
    },
    // きぜつの処理でサイドをとるときに、「」のポケモンがいるかを見る。
    PassivePhrase {
        key: "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の場に「{card_name}」がいるなら、とられるサイドは{n}枚少なくなる。",
        build: |p| {
            let less = i8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
            let prizes = ContinuousEffect::PrizesTaken {
                amount: -less,
                when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
            };
            Ok(vec![this(prizes).only_while(all_in_play(p, 1)?)])
        },
    },
    // --- #260 で足したもの ---
    // ワザのダメージのほか、特性の効果やポケモンチェックできぜつしても働く（公式 Q&A のキュウコン「まやかし」）。
    PassivePhrase {
        key: "このポケモンがきぜつしても、相手はサイドをとれない。",
        build: |_| {
            Ok(vec![this(ContinuousEffect::NoPrizesTaken(
                KnockOutCondition::Any,
            ))])
        },
    },
    // 「相手」は、きぜつしたポケモンの持ち主の相手。
    PassivePhrase {
        key: "{field}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。",
        build: |p| {
            let recipients = field_of(p)?;
            if recipients.whose == OPPONENT {
                return Err(BuildError::Unsupported(
                    "「相手」がどちらを指すか決まらない",
                ));
            }
            let less = i8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
            let prizes = ContinuousEffect::PrizesTaken {
                amount: -less,
                when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
            };
            Ok(vec![field(recipients, prizes)])
        },
    },
    PassivePhrase {
        key: "{field}は、HPを回復するとき、回復するHPが2倍になる。",
        build: |p| Ok(vec![field(field_of(p)?, ContinuousEffect::HealsDouble)]),
    },
    PassivePhrase {
        key: "{field}が使うワザの、相手のベンチポケモンへのダメージは「+{n}」される。",
        build: |p| {
            let more = ContinuousEffect::DamageToOpponentsBench(p.params.signed(0)?);
            Ok(vec![field(field_of(p)?, more)])
        },
    },
    PassivePhrase {
        key: "このポケモンが使うワザのダメージは、抵抗力と、相手のバトルポケモンにかかっている効果を計算しない。",
        build: |_| {
            Ok(vec![
                this(ContinuousEffect::IgnoresResistance),
                this(ContinuousEffect::IgnoresOpponentsActiveEffects),
            ])
        },
    },
    // 効果で使えるほかのカードのワザにも働く（公式 Q&A のルチャブル「みなぎるおうえん」）。
    PassivePhrase {
        key: "{field}は、ワザ「{card_name}」を使うためのエネルギーが、無色エネルギー{n}個ぶん少なくなる。",
        build: |p| {
            let attack = skill_name_id(p.params.card_name(0)?);
            let less = i8::try_from(p.n(0)?)
                .map_err(|_| BuildError::Unsupported("エネルギーの数が多すぎる"))?;
            let cheaper = ContinuousEffect::AttackCostNamed {
                attack: attack.ok_or(BuildError::Unsupported("一覧に無いワザ"))?,
                amount: -less,
            };
            Ok(vec![field(field_of(p)?, cheaper)])
        },
    },
    PassivePhrase {
        key: "このポケモンは、場にいるかぎりもとのタイプに加え、自分のベンチポケモン全員と同じタイプも持つ。",
        build: |_| Ok(vec![this(ContinuousEffect::AddTypesOfOwnBench)]),
    },
];
