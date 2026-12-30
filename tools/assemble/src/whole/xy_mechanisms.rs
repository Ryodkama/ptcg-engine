//! XY 期のカードの、新しい仕組みを使う効果文の全体の型（[`super`]、#346）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, before_damage, before_evolving, bonus_damage,
    declared, effects, passives, times_damage, triggered,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, AbilityHolder, AbilityLimit, CardFilter, CardId, CardSource, CardTag, Cond,
    ConditionImmunity, ContinuousEffect, DamageCondition, Declared, DeclaredWhen, Destination,
    Duration, Effect, EnergyType, Expr, FieldFilter, Passive, PlayerSpec, PokemonFilter,
    PokemonGroup, PokemonTraits, Position, Recipients, Selection, Skill, SpecialCondition, Stage,
    TagFilter, Target, Trigger, TriggerPokemon, TriggerWhen, UseEffect, Whose,
};

use super::Whole;
use super::decks::{place, search};
use super::pool_attacks::{attach, choose, move_to};
use crate::phrase::field::own_discard;
use crate::phrase::passive::at;
use crate::phrase::{
    Bound, BuildError, Vars, at_least_one, choose_pokemon, exactly, indicator, mul, up_to,
};
use crate::slot::traits;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 基本エネルギーのタイプ。
const BASIC_TYPES: [EnergyType; 9] = [
    EnergyType::Grass,
    EnergyType::Fire,
    EnergyType::Water,
    EnergyType::Lightning,
    EnergyType::Psychic,
    EnergyType::Fighting,
    EnergyType::Darkness,
    EnergyType::Metal,
    EnergyType::Fairy,
];

/// 次の相手の番の終わりまで、`player` の場、手札、トラッシュのポケモンの特性がなくなる。
fn negate_everywhere(player: PlayerSpec) -> [Effect; 2] {
    let field = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let apply = |recipients, effect| Effect::ApplyContinuousToPlayer {
        player,
        recipients,
        effect,
        duration: Duration::UntilEndOfOpponentsNextTurn,
        per: None,
    };
    [
        apply(field, ContinuousEffect::NegateAbilities),
        apply(
            Recipients::Players(Whose::Own),
            ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::Any),
        ),
    ]
}

/// `whose` の、場の `field` と、手札とトラッシュの `holder` の特性が、すべてなくなる。
fn negate_in_and_out(whose: Whose, field: FieldFilter, holder: AbilityHolder) -> [Passive; 2] {
    let outside = ContinuousEffect::NegateAbilitiesOutOfPlay(holder);
    [
        Passive::new(Recipients::Field(field), ContinuousEffect::NegateAbilities),
        Passive::new(Recipients::Players(whose), outside),
    ]
}

/// 名前が `name` か `or_name` のポケモン。
fn either(name: CardId, or_name: CardId) -> PokemonFilter {
    traits(PokemonTraits {
        name: Some(name),
        or_name: Some(or_name),
        ..PokemonTraits::default()
    })
}

/// 「「●●（GXをふくむ）」」のカード。
fn named_or_gx(p: &Bound) -> Result<CardFilter, BuildError> {
    let (plain, gx) = (p.params.card(0)?, p.params.gx_card(0)?);
    Ok(CardFilter::SameName(plain).or(CardFilter::SameName(gx)))
}

/// `whose` の場の、`types` のどれか。
fn typed(whose: Whose, [a, b]: [EnergyType; 2]) -> FieldFilter {
    FieldFilter {
        or_type: Some(b),
        ..FieldFilter::new(whose, Position::Any).of_type(a)
    }
}

/// `whose` のポケモンは `conditions` にならず、受けていれば回復する。
fn healthy(whose: Whose, conditions: [SpecialCondition; 2]) -> impl Iterator<Item = Passive> {
    let field = Recipients::Field(FieldFilter::new(whose, Position::Any));
    conditions.into_iter().flat_map(move |condition| {
        let only = ConditionImmunity::Only(condition);
        [
            ContinuousEffect::NoCondition(only),
            ContinuousEffect::RecoversFrom(only),
        ]
        .map(|effect| Passive::new(field, effect))
    })
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "次の相手の番の終わりまで、相手の場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。\
              （新しく場に出したカードもふくむ。）",
        build: |_, _| Ok(effects(Effect::seq(negate_everywhere(OPPONENT)))),
    },
    Whole {
        key: "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。\
              次の自分の番の終わりまで、このポケモンは選ばれたタイプになる。",
        build: |_, _| {
            let become_type = |to| Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::TypeIs(to),
                duration: Duration::UntilEndOfOwnNextTurn,
            };
            let basic = BASIC_TYPES.into_iter().chain([EnergyType::Dragon]);
            Ok(effects(Effect::ChooseOne {
                chooser: YOU,
                options: basic.map(become_type).collect(),
            }))
        },
    },
    Whole {
        key: "相手の場に「{card_name}（EXをふくむ）」がいるなら、{n}ダメージを追加。",
        build: |p, _| {
            let foe = PokemonGroup::Field(OPPONENT);
            let here = Cond::has_pokemon(foe, either(p.params.card(0)?, p.params.old_ex_card(0)?));
            Ok(bonus_damage(mul(indicator(&here), p.n(0)?)))
        },
    },
    // 自分のこのポケモンも数える（公式 Q&A のケンタロス「いかりのむれ」）。
    Whole {
        key: "自分の場の「{card_name}（GXをふくむ）」にのっているダメカンの数×{n}ダメージ追加。",
        build: |p, v| {
            let herd = v.fresh()?;
            let collect = Effect::CollectPokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: either(p.params.card(0)?, p.params.gx_card(0)?),
                store: herd,
            };
            let hurt = mul(Expr::DamageCounters(Target::Chosen(herd)), p.n(0)?);
            Ok(before_damage(collect).and(bonus_damage(hurt)))
        },
    },
    Whole {
        key: "自分の場の「{card_name}（GXをふくむ）」の数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: either(p.params.card(0)?, p.params.gx_card(0)?),
            };
            Ok(times_damage(count, p.n(0)?))
        },
    },
    Whole {
        key: "自分の山札にある「{card_name}（GXをふくむ）」を{n}枚、相手に見せてから、手札に加える。\
              そして山札を切る。",
        build: |p, v| Ok(effects(search(named_or_gx(p)?, up_to(p.n(0)?), v)?)),
    },
    Whole {
        key: "自分の山札にある「{card_name}（GXをふくむ）」を好きなだけ、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let to = Destination::Bench;
            let call = Effect::search_deck(named_or_gx(p)?, Selection::AnyNumber, to, v.fresh()?);
            Ok(effects(call))
        },
    },
    Whole {
        key: "自分の場の「{card_name}」「{card_name}」「{card_name}」のにげるためのエネルギーの数\
              ×{n}ダメージ追加。",
        build: |p, v| {
            let named = [p.params.card(0)?, p.params.card(1)?, p.params.card(2)?];
            let herds = [v.fresh()?, v.fresh()?, v.fresh()?];
            let collect =
                named
                    .into_iter()
                    .zip(herds)
                    .map(|(name, store)| Effect::CollectPokemonMatching {
                        from: PokemonGroup::Field(YOU),
                        filter: PokemonFilter::SameName(name),
                        store,
                    });
            let [first, second, third] = herds.map(|herd| Expr::RetreatCost(Target::Chosen(herd)));
            let add = |a, b| Expr::Add(Box::new(a), Box::new(b));
            let cost = mul(add(add(first, second), third), p.n(0)?);
            Ok(before_damage(Effect::seq(collect)).and(bonus_damage(cost)))
        },
    },
    // 使ったポケモンが「オノノクス」でなければ、効果は働かない（公式 Q&A のオノノクスとミュウEX）。
    Whole {
        key: "この「{card_name}」が使うワザのダメージは「+{n}」される。\
              この効果は、このポケモンがバトル場をはなれるまで続き、重ならない。",
        build: |p, _| {
            let more = Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::DamageDealt {
                    amount: p.params.signed(0)?,
                    when: DamageCondition::Always,
                },
                duration: Duration::WhileUserActive,
            };
            let named = PokemonFilter::SameName(p.params.card(0)?);
            Ok(effects(Effect::when(
                Cond::Matches(Target::This, named),
                more,
            )))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "自分の番に、自分の手札から{type}エネルギーをこのポケモンにつけるたび、1回使える。\
              自分の山札から「{card_name}」を{n}枚選び、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let when = DeclaredWhen::EnergyOfAttached(p.params.energy_type(0)?);
            let named = CardFilter::SameName(p.params.card(0)?);
            let to = Destination::Bench;
            let call = Effect::search_deck(named, up_to(p.n(0)?), to, v.fresh()?);
            Ok(declared(Declared::new(when, call)))
        },
    },
    Whole {
        key: "自分の手札からこのポケモンにエネルギーをつけるたび、このポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
                effect: Effect::Heal {
                    target: Target::This,
                    amount: Expr::Const(p.n(0)?),
                },
            }))
        },
    },
    // 何匹いても、それぞれが働く（公式 Q&A のジガルデ「セルカンパニー」）。
    Whole {
        key: "このポケモンがベンチにいるかぎり、自分の「{card_name}（GXをふくむ）」が使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let more = ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?);
            let (plain, gx) = (p.params.card(0)?, p.params.gx_card(0)?);
            let own = FieldFilter::new(Whose::Own, Position::Any);
            // 「GX」のカードが無ければ `gx` は `plain` と同じなので、2 回数えないように除く。
            let given = [own.named(plain), own.named(gx).except_named(plain)];
            let given = given.map(|field| {
                Passive::new(Recipients::Field(field), more).only_while(at(Position::Bench))
            });
            Ok(passives(given.into()))
        },
    },
    Whole {
        key: "この特性は、手札から「{card_name}」を出して、このポケモンが進化するとき、1回使える。\
              進化する前に、相手のバトルポケモンにダメカンを{n}個のせ、\
              相手のベンチポケモン1匹にもダメカンを{n}個のせる。",
        build: |p, v| {
            let benched = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            let counters = Effect::seq([
                place(Target::Active(OPPONENT), Expr::Const(p.n(0)?)),
                choose_pokemon(bench, PokemonFilter::Any, 1, benched),
                place(Target::Chosen(benched), Expr::Const(p.n(1)?)),
            ]);
            Ok(before_evolving(p.params.card(0)?, counters))
        },
    },
    // タイプの違う組が無ければ使えない。
    Whole {
        key: "自分のバトルポケモンについている基本エネルギーを1枚選び、\
              自分のトラッシュにある別のタイプの基本エネルギー1枚とつけ替える。\
              この特性は、自分の番に1回使える。",
        build: |_, v| {
            let (old, new) = (v.fresh()?, v.fresh()?);
            let attached = CardSource::Attached(Target::Active(YOU));
            let other = CardFilter::BasicEnergy.and(CardFilter::DifferentTypeFrom(old));
            let swap = Effect::seq([
                move_to(old, Destination::Discard),
                attach(new, Target::Active(YOU)),
            ]);
            let effect = Effect::seq([
                choose(attached, CardFilter::BasicEnergy, exactly(1), old),
                choose(own_discard(), other, exactly(1), new),
                Effect::when(at_least_one(Expr::Count(new)), swap),
            ]);
            let count = |from, filter| at_least_one(Expr::CardsMatching { from, filter });
            let pairs = BASIC_TYPES.map(|energy_type| {
                let same = CardFilter::BasicEnergyOf(energy_type);
                let others = CardFilter::BasicEnergy.except(same.clone());
                Cond::And(vec![count(attached, same), count(own_discard(), others)])
            });
            let usage = UseEffect::new(effect).when(Cond::Or(pairs.to_vec()));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手の場・手札・トラッシュにある「ポケモンGX・EX」の特性\
              （「いてつくひとみ」をのぞく）は、すべてなくなる。",
        build: |_, _| {
            let this = skill_name_id("いてつくひとみ").map(Skill::Ability);
            let except = this.ok_or(BuildError::Unsupported("名前で指す特性の一覧に無い"))?;
            let tag = CardTag::GxOrOldEx;
            let field = FieldFilter::new(Whose::Opponent, Position::Any)
                .tagged(TagFilter::With(tag))
                .except_skill(except);
            let holder = AbilityHolder::TaggedExceptSkill { tag, except };
            let negate = negate_in_and_out(Whose::Opponent, field, holder);
            let active = |passive: Passive| passive.only_while(at(Position::Active));
            Ok(passives(negate.map(active).to_vec()))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、おたがいの場・手札・トラッシュにあるたねポケモンの特性は、\
              すべてなくなる。",
        build: |_, _| {
            let basic = FieldFilter {
                stage: Some(Stage::Basic),
                ..FieldFilter::new(Whose::Both, Position::Any)
            };
            let holder = AbilityHolder::OfStage(Stage::Basic);
            Ok(passives(
                negate_in_and_out(Whose::Both, basic, holder).to_vec(),
            ))
        },
    },
];

/// ポケモンチェックのたび、おたがいの `filter` のポケモン全員に、ダメカンを `count` 個ずつのせる。
fn counters_at_checkup(
    filter: PokemonFilter,
    count: u16,
    v: &mut Vars,
) -> Result<TrainerText, BuildError> {
    let all = v.fresh()?;
    Ok(TrainerText::from(Trigger {
        when: TriggerWhen::Checkup,
        effect: Effect::seq([
            Effect::CollectPokemonMatching {
                from: PokemonGroup::BothFields,
                filter,
                store: all,
            },
            place(Target::Chosen(all), Expr::Const(count)),
        ]),
    }))
}

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "ポケモンチェックのたび、おたがいの「ポケモンGX・EX」全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| counters_at_checkup(PokemonFilter::WithTag(CardTag::GxOrOldEx), p.n(0)?, v),
    },
    Whole {
        key: "ポケモンチェックのたび、おたがいのM進化ポケモン全員に、それぞれダメカンを{n}個のせる。",
        build: |p, v| {
            let mega = traits(PokemonTraits {
                stage: Some(Stage::Mega),
                ..PokemonTraits::default()
            });
            counters_at_checkup(mega, p.n(0)?, v)
        },
    },
    Whole {
        key: "自分の山札から「{card_name}」または「{card_name}」を{n}枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let named = [p.params.card(0)?, p.params.card(1)?].map(CardFilter::SameName);
            let kind = CardFilter::AnyOf(named.to_vec()).and(CardFilter::CanBeBenched);
            let to = Destination::Bench;
            let search = Effect::search_deck(kind, up_to(p.n(0)?), to, v.fresh()?);
            Ok(UseEffect::new(search).into())
        },
    },
    Whole {
        key: "次の相手の番の終わりまで、おたがいの場・手札・トラッシュのカードに書かれている特性は、すべてなくなる。\
              （新しく場に出したカードもふくむ。）",
        build: |_, _| {
            let both = [YOU, OPPONENT].into_iter().flat_map(negate_everywhere);
            Ok(UseEffect::new(Effect::seq(both)).into())
        },
    },
    // かかっているワザの効果が無ければ、何も変わらないので使えない（上級ガイド p.7）。
    Whole {
        key: "おたがいのプレイヤーと、おたがいのポケモンにかかっているワザの効果は、すべてなくなる。",
        build: |_, _| {
            let both = [YOU, OPPONENT].map(|player| Effect::EndAttackEffects { player });
            Ok(UseEffect::new(Effect::seq(both)).into())
        },
    },
    Whole {
        key: "このカードの持ち主と、自分のポケモン全員にかかっているワザの効果は、すべてなくなる。",
        build: |_, _| Ok(UseEffect::new(Effect::EndAttackEffects { player: YOU }).into()),
    },
    // 上下の向きがあるスタジアム。上側に書かれた効果は「自分」に、下側は「相手」に働く。
    // 下側の「-20」は、自分のベンチポケモンへのダメージにも、弱点の計算より前に働く（公式 Q&A のパラレルシティ）。
    // 2 つのタイプを持つポケモンにも 1 回だけ働くように、条件が重ならない 2 つの効果に分ける。
    Whole {
        key: "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーがベンチに出せるポケモンの数は、\
              {n}匹になる。（このカードが場に出たとき、ベンチに{n}匹以上いる場合は、こちら側のプレイヤーが、\
              ベンチが{n}匹になるまでポケモンをトラッシュする。）\
              このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場の、\
              草炎水ポケモンが使うワザのダメージは、すべて「-{n}」される。",
        build: |p, _| {
            let room = p.n(0)?;
            if p.n(1)? != room + 1 || p.n(2)? != room {
                return Err(BuildError::Unsupported("ベンチの数が合わない"));
            }
            let room = u8::try_from(room).map_err(|_| BuildError::Unsupported("数が大きすぎる"))?;
            let less = ContinuousEffect::DamageDealt {
                amount: -p.params.signed(3)?,
                when: DamageCondition::Always,
            };
            let grass = FieldFilter::new(Whose::Opponent, Position::Any).of_type(EnergyType::Grass);
            let others = FieldFilter {
                except_type: Some(EnergyType::Grass),
                ..typed(Whose::Opponent, [EnergyType::Fire, EnergyType::Water])
            };
            Ok(TrainerText::SidedStadium(vec![
                Passive::new(
                    Recipients::Players(Whose::Own),
                    ContinuousEffect::BenchCapacity(room),
                ),
                Passive::new(Recipients::Field(grass), less),
                Passive::new(Recipients::Field(others), less),
            ]))
        },
    },
    Whole {
        key: "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる{type}ポケモンが、\
              相手のポケモンから受けるワザのダメージは「-{n}」される。\
              このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる{type}ポケモンが使う\
              ワザの、相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let of = |whose, index| {
                let field = FieldFilter::new(whose, Position::Any);
                Ok::<_, BuildError>(Recipients::Field(
                    field.of_type(p.params.energy_type(index)?),
                ))
            };
            let taken = ContinuousEffect::DamageTaken {
                amount: -p.params.signed(0)?,
                when: DamageCondition::OpponentsPokemon,
            };
            let dealt = ContinuousEffect::DamageToOpponentsActive(p.params.signed(1)?);
            Ok(TrainerText::SidedStadium(vec![
                Passive::new(of(Whose::Own, 0)?, taken),
                Passive::new(of(Whose::Opponent, 1)?, dealt),
            ]))
        },
    },
    Whole {
        key: "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいるポケモンは\
              {condition}と{condition}にならない。（受けている{condition}と{condition}は、すべて回復する。）\
              このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいるポケモンは\
              {condition}と{condition}にならない。（受けている{condition}と{condition}は、すべて回復する。）",
        build: |p, _| {
            let two = |first| {
                Ok::<_, BuildError>([p.params.condition(first)?, p.params.condition(first + 1)?])
            };
            let (upper, lower) = (two(0)?, two(4)?);
            if two(2)? != upper || two(6)? != lower {
                return Err(BuildError::Unsupported(
                    "ならない特殊状態と、回復する特殊状態が違う",
                ));
            }
            let upper = healthy(Whose::Own, upper);
            Ok(TrainerText::SidedStadium(
                upper.chain(healthy(Whose::Opponent, lower)).collect(),
            ))
        },
    },
];
