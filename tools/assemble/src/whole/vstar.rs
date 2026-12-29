//! ポケモン VMAX、ポケモン VSTAR と VSTAR パワーの効果文の全体の型（[`super`]、#282）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_when, also_damage, before_damage, bonus_damage, declared,
    effects, passives, triggered, usable_when,
};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, AbilityLimit, AttackSource, AttackerKind, CardFilter, CardSource, CardTag, CardZone,
    Cmp, Cond, ContinuousEffect, DamageCondition, Declared, DeclaredWhen, Destination, Duration,
    Effect, Expr, FieldFilter, KnockOutCondition, LastAttacker, Passive, PassiveCondition,
    PlayerSpec, PokemonFilter, PokemonGroup, Position, PrizeSource, Recipients, Selection, Skill,
    SpecialCondition, Stage, SwitchReceiver, TagFilter, Target, TrainerKind, Trigger,
    TriggerPokemon, TriggerWhen, UseEffect, Var, Whose,
};

use super::pool_attacks::{attach, choose};
use super::{Whole, machine};
use crate::phrase::field::{attach_one_to_up_to, own_discard, place, place_until};
use crate::phrase::usage::draw;
use crate::phrase::{
    Bound, BuildError, Vars, at_least_one, attach_chosen_among, attach_to_one_of, choose_pokemon,
    discard_all, exactly, hand, hand_of, indicator, mul, only_one, up_to,
};
use crate::slot::any_energy;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const THIS_ENERGIES: CardSource = CardSource::Attached(Target::This);

fn own() -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any)
}

fn theirs() -> FieldFilter {
    FieldFilter::new(Whose::Opponent, Position::Any)
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn small(n: u16) -> Result<u8, BuildError> {
    u8::try_from(n).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

/// VSTAR パワーの特性。
fn vstar_power(usage: UseEffect) -> Ability {
    activated_when(AbilityLimit::VstarPower, usage)
}

/// このポケモンが、`filter` のポケモンに `effect` が働く特性を持つ。
fn grant_ability(filter: FieldFilter, effect: ContinuousEffect) -> AttackText {
    effects(Effect::GrantAbility {
        target: Target::This,
        ability: Box::new(Passive::new(Recipients::Field(filter), effect)),
    })
}

/// 自分の場のポケモン全員が `other` でない。
fn none_of(other: FieldFilter) -> PassiveCondition {
    PassiveCondition::FewerThan {
        filter: other,
        count: 1,
    }
}

/// 相手の `group` の `filter` のポケモン全員を `store` に入れる。
fn collect(from: PokemonGroup, filter: PokemonFilter, store: Var) -> Effect {
    Effect::CollectPokemonMatching {
        from,
        filter,
        store,
    }
}

/// `chosen` に入れた、このポケモンのエネルギーの枚数×`unit` ダメージを足し、ダメージのあとにトラッシュする。
fn discard_for_damage(choose: Effect, chosen: Var, unit: u16) -> AttackText {
    before_damage(choose)
        .and(bonus_damage(mul(Expr::Count(chosen), unit)))
        .and(effects(Effect::MoveCards {
            cards: chosen,
            to: Destination::Discard,
        }))
}

/// このポケモンの、2 つのタイプのどちらか一方の基本エネルギーを選んでトラッシュする。両方のタイプは選べない
/// （公式 Q&A のレックウザVMAX「ダイバースト」）。
fn discard_of_either_type(
    p: &Bound,
    selection: Selection,
    unit: u16,
    v: &mut Vars,
) -> Result<AttackText, BuildError> {
    let chosen = v.fresh()?;
    let types = [p.params.energy_type(0)?, p.params.energy_type(1)?];
    let basics = types.map(CardFilter::BasicEnergyOf);
    let has = |filter: &CardFilter| {
        at_least_one(Expr::CardsMatching {
            from: THIS_ENERGIES,
            filter: filter.clone(),
        })
    };
    let [first, second] = &basics;
    let [has_first, has_second] = [has(first), has(second)];
    let [first, second] = basics
        .clone()
        .map(|filter| choose(THIS_ENERGIES, filter, selection.clone(), chosen));
    let either = Effect::ChooseOne {
        chooser: YOU,
        options: vec![first.clone(), second.clone()],
    };
    let choose = Effect::If {
        cond: has_first,
        then: Box::new(Effect::If {
            cond: has_second,
            then: Box::new(either),
            otherwise: Some(Box::new(first)),
        }),
        otherwise: Some(Box::new(second)),
    };
    Ok(discard_for_damage(choose, chosen, unit))
}

/// 自分の手札からエネルギーを 1 枚選んで `to` の 1 匹につけ、そのポケモンの HP を回復する。つけたエネルギーが
/// 場をはなれていても回復する（公式 Q&A のニンフィアVMAX）。
fn attach_and_heal(p: &Bound, to: PokemonGroup, v: &mut Vars) -> Result<AttackText, BuildError> {
    // 手札には、エネルギーでないカードもある
    let mut energy = p.cards(0)?;
    if energy == CardFilter::Any {
        energy = any_energy();
    }
    let any = PokemonFilter::Any;
    let attach = attach_chosen_among(hand_of(YOU), energy, exactly(p.n(0)?), to, any, v)?;
    let heal = Effect::Heal {
        target: v.chosen_pokemon()?,
        amount: Expr::Const(p.n(1)?),
    };
    Ok(effects(Effect::seq([attach, heal])))
}

/// この番が終わったら、もう 1 回自分の番を始める。
fn extra_turn(times: u16) -> Result<Effect, BuildError> {
    only_one(times)?;
    Ok(Effect::ExtraTurn)
}

/// 自分のトラッシュから `selection` のエネルギーを選び、`to` につける。
fn attach_from_discard(
    energy: CardFilter,
    selection: Selection,
    to: Target,
    v: &mut Vars,
) -> Result<Effect, BuildError> {
    let chosen = v.fresh()?;
    Ok(Effect::seq([
        choose(own_discard(), energy, selection, chosen),
        attach(chosen, to),
    ]))
}

/// 自分の山札の上のカードをトラッシュし、`store` に入れる。
fn discard_top(count: u16, store: Var) -> Effect {
    Effect::DiscardDeckTop {
        player: YOU,
        count: Expr::Const(count),
        store,
    }
}

fn forbid_from_hand(effect: ContinuousEffect) -> Effect {
    Effect::ApplyContinuousToPlayer {
        player: OPPONENT,
        recipients: Recipients::Players(Whose::Own),
        effect,
        duration: Duration::OpponentsNextTurn,
        per: None,
    }
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "このポケモンについている{type}または{type}タイプのどちらかの基本エネルギーを好きなだけ\
              トラッシュし、その枚数×{n}ダメージ追加。",
        build: |p, v| discard_of_either_type(p, Selection::AnyNumber, p.n(0)?, v),
    },
    Whole {
        key: "のぞむなら、このポケモンについている{type}または{type}タイプのどちらかの基本エネルギーを\
              {n}枚までトラッシュし、その枚数×{n}ダメージ追加。",
        build: |p, v| discard_of_either_type(p, up_to(p.n(0)?), p.n(1)?, v),
    },
    // ダメージを与えられなければ、つけられない。「ヒート炎エネルギー」は選べない（公式 Q&A のマルヤクデVMAX
    // 「キョダイヒャッカ」）。
    Whole {
        key: "このポケモンについている{type}エネルギーの数×{n}ダメージ追加。のぞむなら、\
              ダメージを与えたあとに、自分のトラッシュから{type}エネルギーを{n}枚選び、このポケモンにつける。",
        build: |p, v| {
            let count = Expr::EnergiesOf(Target::This, p.params.energy_type(0)?);
            let energy = CardFilter::EnergyOf(p.params.energy_type(1)?);
            let add = attach_from_discard(energy, up_to(p.n(1)?), Target::This, v)?;
            Ok(bonus_damage(mul(count, p.n(0)?))
                .and(effects(Effect::when(at_least_one(Expr::DamageDealt), add))))
        },
    },
    Whole {
        key: "このポケモンは、場をはなれるまで「相手の場のポケモン全員の弱点は、すべて{type}タイプになる。」\
              という効果の特性を持つ。［弱点は「×2」で計算する。］",
        build: |p, _| {
            let weakness = ContinuousEffect::WeaknessType(p.params.energy_type(0)?);
            Ok(grant_ability(theirs(), weakness))
        },
    },
    Whole {
        key: "このポケモンは、場をはなれるまで「相手の場の『ポケモンV』（『{card_name}』をのぞく）の特性は、\
              すべてなくなる。」という効果の特性を持つ。",
        build: |p, _| {
            let others = theirs()
                .tagged(TagFilter::With(CardTag::V))
                .except_named(p.params.card(0)?);
            Ok(grant_ability(others, ContinuousEffect::NegateAbilities))
        },
    },
    Whole {
        key: "この番が終わったら、もう{n}回自分の番を始める。",
        build: |p, _| Ok(effects(extra_turn(p.n(0)?)?)),
    },
    // 続けて使えないことは、自分のポケモンが自分のワザとして使ったときだけ数える（公式 Q&A のチャーレムV）。
    Whole {
        key: "相手のポケモン1匹に、ダメカンを{n}個のせる。\
              このワザで相手のポケモンがきぜつしたなら、この番が終わったら、もう{n}回自分の番を始める。\
              前の自分の番に、自分のポケモンが「{card_name}」を使っていたなら、このワザは使えない。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let target = Target::Chosen(chosen);
            let any = PokemonFilter::Any;
            let left = Expr::RemainingCounters(target);
            let knocked_out = Cond::And(vec![
                at_least_one(Expr::Count(chosen)),
                Cond::Compare(left, Cmp::Eq, Expr::Const(0)),
            ]);
            let place = Effect::seq([
                choose_pokemon(PokemonGroup::Field(OPPONENT), any, 1, chosen),
                place(target, Expr::Const(p.n(0)?)),
                Effect::when(knocked_out, extra_turn(p.n(1)?)?),
            ]);
            let used = Cond::AttackedLastTurn {
                player: YOU,
                user: LastAttacker::Any,
                attack: Some(p.params.card_name(0)?.to_owned()),
            };
            Ok(usable_when(Cond::Not(Box::new(used))).and(effects(place)))
        },
    },
    Whole {
        key: "のぞむなら、このポケモンについている{energy}を{n}枚まで選び、トラッシュする。\
              その場合、トラッシュした枚数×{n}ダメージ追加。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let choose = choose(THIS_ENERGIES, p.cards(0)?, up_to(p.n(0)?), chosen);
            Ok(discard_for_damage(choose, chosen, p.n(1)?))
        },
    },
    Whole {
        key: "自分の手札から{energy}を{n}枚選び、自分のベンチポケモンにつける。\
              その後、そのポケモンのHPを「{n}」回復する。",
        build: |p, v| attach_and_heal(p, PokemonGroup::Bench(YOU), v),
    },
    Whole {
        key: "自分の手札から{energy}を{n}枚選び、自分のポケモンにつける。\
              その後、そのポケモンのHPを「{n}」回復する。",
        build: |p, v| attach_and_heal(p, PokemonGroup::Field(YOU), v),
    },
    Whole {
        key: "相手のベンチの「ポケモンV」1匹にも、{n}ダメージ。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let chosen = v.fresh()?;
            let (bench, kind) = (
                PokemonGroup::Bench(OPPONENT),
                PokemonFilter::WithTag(CardTag::V),
            );
            Ok(before_damage(choose_pokemon(bench, kind, 1, chosen))
                .and(also_damage(Target::Chosen(chosen), p.n(0)?)))
        },
    },
    // エネルギーが 1 枚なら 1 匹だけにつけてよい（公式 Q&A のバシャーモVMAX「ダイブレイズ」）。
    Whole {
        key: "自分のベンチの「れんげき」のポケモンを{n}匹まで選び、\
              自分のトラッシュからエネルギーを1枚ずつつける。",
        build: |p, v| {
            let (bench, from) = (PokemonGroup::Bench(YOU), own_discard());
            let kind = PokemonFilter::WithTag(CardTag::RapidStrike);
            let most = p.n(0)?;
            let attach = attach_one_to_up_to(from, any_energy(), bench, kind, most, v)?;
            Ok(effects(attach))
        },
    },
    Whole {
        key: "自分のベンチの「フュージョン」のポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |_, v| {
            let kind = PokemonFilter::WithTag(CardTag::FusionStrike);
            let from = AttackSource::Pokemon(PokemonGroup::Bench(YOU), kind);
            Ok(effects(use_one_of(from, v.fresh()?)))
        },
    },
    Whole {
        key: "自分のトラッシュにある{type}ポケモンが持っているワザを1つ選び、このワザとして使う。",
        build: |p, v| {
            let (pokemon, attack) = (v.fresh()?, v.fresh()?);
            let collect = Effect::CollectCards {
                from: own_discard(),
                filter: CardFilter::PokemonOfType(p.params.energy_type(0)?),
                store: pokemon,
            };
            let from = AttackSource::Cards(pokemon, CardFilter::Any);
            Ok(effects(Effect::seq([collect, use_one_of(from, attack)])))
        },
    },
    Whole {
        key: "このワザを使うためのエネルギーより、多くついている{type}エネルギーの数×{n}ダメージ追加。\
              追加できるダメージは{type}エネルギー{n}個ぶんまで。",
        build: |p, _| {
            let energy_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != energy_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let over = Expr::EnergiesOverCostOf(energy_type);
            let most = Expr::Const(p.n(1)?);
            let count = Expr::Min(Box::new(over), Box::new(most));
            Ok(bonus_damage(mul(count, p.n(0)?)))
        },
    },
    Whole {
        key: "自分のトラッシュから{type}ポケモンを1枚選び、ベンチに出す。\
              その後、自分のトラッシュから{type}エネルギーを{n}枚まで選び、出したポケモンにつける。",
        build: |p, v| {
            let called = v.fresh()?;
            let pokemon = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let bench = Destination::Bench;
            let call = Effect::take_cards(CardZone::Discard, pokemon, exactly(1), bench, called);
            let energy = CardFilter::EnergyOf(p.params.energy_type(1)?);
            let add = attach_from_discard(energy, up_to(p.n(0)?), Target::Chosen(called), v)?;
            let came = at_least_one(Expr::Count(called));
            Ok(effects(Effect::seq([call, Effect::when(came, add)])))
        },
    },
    // 効果を受けないポケモンも選べるが、きぜつしない（公式 Q&A のルガルガンVMAX「ダイハント」）。
    Whole {
        key: "相手の場の残りHPが「{n}」以下のポケモンを1匹選び、きぜつさせる。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let weak = PokemonFilter::RemainingHpAtMost(ptcg_engine::Hp(p.n(0)?));
            Ok(effects(Effect::seq([
                choose_pokemon(PokemonGroup::Field(OPPONENT), weak, 1, chosen),
                Effect::KnockOut {
                    target: Target::Chosen(chosen),
                },
            ])))
        },
    },
    // 2 枚使っていても、数は変わらない（公式 Q&A のミミッキュVMAX「ダイホロウ」）。
    Whole {
        key: "ダメカン{n}個を、相手のポケモンに好きなようにのせる。\
              この番、自分の手札から「{card_name}」を出して使っていたなら、\
              のせるダメカンの数は{n}個になる。",
        build: |p, v| {
            let more = p.n(1)?.checked_sub(p.n(0)?);
            let more = more.ok_or(BuildError::Unsupported("ダメカンが減る"))?;
            let named = CardFilter::SameName(p.params.card(0)?);
            let played = Cond::PlayedThisTurn(YOU, named);
            let count = Expr::Add(
                Box::new(Expr::Const(p.n(0)?)),
                Box::new(mul(indicator(&played), more)),
            );
            let field = PokemonGroup::Field(OPPONENT);
            Ok(effects(Effect::distribute_damage_counters(
                field,
                count,
                v.fresh()?,
            )))
        },
    },
    Whole {
        key: "次の相手の番、相手は手札から、「ポケモンのどうぐ」「特殊エネルギー」を出してつけられない。",
        build: |_, _| {
            Ok(effects(Effect::seq([
                forbid_from_hand(ContinuousEffect::CannotPlay(TrainerKind::Tool)),
                forbid_from_hand(ContinuousEffect::CannotAttachSpecialEnergy),
            ])))
        },
    },
    // 山札はウラのまま、枚数だけを選ぶ。
    Whole {
        key: "のぞむなら、自分の山札を上から{n}枚までトラッシュする。\
              その後、トラッシュした枚数×{n}ダメージ追加。",
        build: |p, v| {
            let discarded = v.fresh()?;
            let discard = Effect::ChooseOne {
                chooser: YOU,
                options: (0..=p.n(0)?).map(|n| discard_top(n, discarded)).collect(),
            };
            let bonus = bonus_damage(mul(Expr::Count(discarded), p.n(1)?));
            Ok(before_damage(discard).and(bonus))
        },
    },
    // ダメージを与えられなくても、特殊エネルギーでもつける（公式 Q&A のセキタンザンVMAX「キョダイフンセキ」）。
    Whole {
        key: "自分の山札を上から1枚トラッシュし、そのカードがエネルギーなら、{n}ダメージ追加。\
              その後、トラッシュしたエネルギーをこのポケモンにつける。",
        build: |p, v| {
            let (discarded, energy) = (v.fresh()?, v.fresh()?);
            let from = CardSource::Chosen(discarded);
            let is_energy = at_least_one(Expr::CardsMatching {
                from,
                filter: any_energy(),
            });
            let add = Effect::seq([
                Effect::CollectCards {
                    from,
                    filter: any_energy(),
                    store: energy,
                },
                attach(energy, Target::This),
            ]);
            Ok(before_damage(discard_top(1, discarded))
                .and(bonus_damage(mul(indicator(&is_energy), p.n(0)?)))
                .and(effects(add)))
        },
    },
    Whole {
        key: "相手の「ポケモンV」全員に、それぞれ残りHPが「{n}」になるように、ダメカンをのせる。",
        build: |p, v| {
            let (all, each) = (v.fresh()?, v.fresh()?);
            let kind = PokemonFilter::WithTag(CardTag::V);
            Ok(effects(Effect::seq([
                collect(PokemonGroup::Field(OPPONENT), kind, all),
                Effect::ForEachPokemon {
                    pokemon: all,
                    each,
                    body: Box::new(place_until(Target::Chosen(each), p.n(0)?)?),
                },
            ])))
        },
    },
];

/// `from` のワザを 1 つ選び、このワザとして使う。
fn use_one_of(from: AttackSource, attack: Var) -> Effect {
    Effect::seq([
        Effect::ChooseAttack {
            chooser: YOU,
            from,
            optional: false,
            store: attack,
        },
        Effect::UseAttack(attack),
    ])
}

/// 自分の場のダメカンを `most` 個まで、1 個ずつ選んで取り除き、相手のバトルポケモンにのせる。ちがう
/// ポケモンから選んでもよい。
fn move_counters_to_active(most: u16, v: &mut Vars) -> Result<Effect, BuildError> {
    let mut steps = Vec::new();
    let mut total = Expr::Const(0);
    for index in 0..most {
        // 2 個目からは選ばなくてもよい
        let least = if index == 0 { 1 } else { 0 };
        let selection = Selection::Between(Expr::Const(least), Expr::Const(1));
        let (from, removed) = (v.fresh()?, v.fresh()?);
        steps.push(Effect::ChoosePokemon {
            chooser: YOU,
            from: PokemonGroup::Field(YOU),
            filter: PokemonFilter::Damaged,
            selection,
            store: from,
        });
        steps.push(Effect::RemoveDamageCounters {
            target: Target::Chosen(from),
            count: Expr::Const(1),
            store: removed,
        });
        total = Expr::Add(Box::new(total), Box::new(Expr::Count(removed)));
    }
    steps.push(place(Target::Active(OPPONENT), total));
    Ok(Effect::seq(steps))
}

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // ベンチの数は、少ない数が優先される。ほかの「ムゲンゾーン」があれば続く（公式 Q&A のムゲンダイナVMAX）。
    Whole {
        key: "自分の場のポケモン全員が{type}タイプならはたらく。\
              自分のベンチに出せる{type}ポケモンの数は{n}匹になり、別のタイプは場に出せない。\
              （この特性がはたらかなくなったとき、ベンチが5匹になるまでトラッシュする。）",
        build: |p, _| {
            let energy_type = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != energy_type {
                return Err(BuildError::Unsupported("2 つのタイプが違う"));
            }
            let only = none_of(own().except_type(energy_type));
            let you = |effect| Passive::new(Recipients::Players(Whose::Own), effect);
            Ok(passives(vec![
                you(ContinuousEffect::BenchCapacity(small(p.n(0)?)?)).only_while(only),
                you(ContinuousEffect::OnlyTypeInPlay(energy_type)).only_while(only),
            ]))
        },
    },
    Whole {
        key: "このポケモンは、特殊エネルギーがついている相手のポケモンから、ワザのダメージを受けない。",
        build: |_, _| {
            Ok(passives(vec![this(
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithSpecialEnergy),
            )]))
        },
    },
    Whole {
        key: "このポケモンは、相手の「ポケモンVMAX」（「{card_name}」をのぞく）からワザのダメージを受けない。",
        build: |p, _| {
            let kind = AttackerKind::WithTagExcept(CardTag::VMax, p.params.card(0)?);
            Ok(passives(vec![this(
                ContinuousEffect::NoAttackDamageFromOpponents(kind),
            )]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の場にいるワザ「みんなでころがる」を持つポケモン全員は、\
              相手の「ポケモンVMAX」からワザのダメージを受けない。",
        build: |_, _| {
            let skill = skill_name_id("みんなでころがる");
            let skill = skill.ok_or(BuildError::Unsupported("ワザの名前が無い"))?;
            Ok(passives(vec![Passive::new(
                Recipients::Field(own().with_skill(Skill::Attack(skill))),
                ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::WithTag(CardTag::VMax)),
            )]))
        },
    },
    Whole {
        key: "自分の場のポケモン全員が「フュージョン」のポケモンなら、はたらく。\
              このポケモンがいるかぎり、相手の場の「ポケモンVMAX」全員の最大HPは、それぞれ「-{n}」される。",
        build: |p, _| {
            let other = own().tagged(TagFilter::Without(CardTag::FusionStrike));
            let vmax = theirs().tagged(TagFilter::With(CardTag::VMax));
            let less = ContinuousEffect::MaxHp(-p.params.signed(0)?);
            let less = Passive::new(Recipients::Field(vmax), less);
            Ok(passives(vec![less.only_while(none_of(other))]))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の{type}タイプのたねポケモンが使うワザの、\
              相手のバトルポケモンへのダメージは「+{n}」される。",
        build: |p, _| {
            let basics = own()
                .of_type(p.params.energy_type(0)?)
                .of_stage(Stage::Basic);
            Ok(passives(vec![Passive::new(
                Recipients::Field(basics),
                ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?),
            )]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手は手札から「ポケモンのどうぐ」を出してつけられない。",
        build: |_, _| {
            let forbid = ContinuousEffect::CannotPlay(TrainerKind::Tool);
            let forbid = Passive::new(Recipients::Players(Whose::Opponent), forbid);
            let active = FieldFilter::new(Whose::Own, Position::Active);
            let active = PassiveCondition::Holder(active);
            Ok(passives(vec![forbid.only_while(active)]))
        },
    },
    // 残りHPより多いダメージを受けていても、受けたダメージぶんのせる（公式 Q&A のガラル デスバーン）。
    Whole {
        key: "このポケモンが、バトル場で相手の「ポケモンVMAX」からワザのダメージを受けたとき、\
              受けたダメージぶんのダメカンを、ワザを使ったポケモンにのせる。",
        build: |_, _| {
            let is_vmax = Cond::Matches(Target::AttackUser, PokemonFilter::WithTag(CardTag::VMax));
            let place = place(Target::AttackUser, Expr::CountersReceived);
            Ok(triggered(Trigger {
                when: TriggerWhen::DamagedInActiveByOpponent,
                effect: Effect::when(is_vmax, place),
            }))
        },
    },
    Whole {
        key: "自分の番に使える。自分のトラッシュから{type}ポケモン（「ルールを持つポケモン」をのぞく）を\
              {n}枚まで選び、ベンチに出す。",
        build: |p, v| {
            let pokemon = CardFilter::PokemonOfType(p.params.energy_type(0)?);
            let pokemon = pokemon.except(CardFilter::PokemonWithTag(CardTag::RuleBox));
            Ok(vstar_power(UseEffect::new(Effect::take_cards(
                CardZone::Discard,
                pokemon,
                up_to(p.n(0)?),
                Destination::Bench,
                v.fresh()?,
            ))))
        },
    },
    Whole {
        key: "自分の番に使える。自分のベンチの{type}ポケモン全員のHPを、それぞれ「{n}」回復する。",
        build: |p, v| {
            let all = v.fresh()?;
            let of_type = PokemonFilter::OfType(p.params.energy_type(0)?);
            Ok(vstar_power(UseEffect::new(Effect::seq([
                collect(PokemonGroup::Bench(YOU), of_type, all),
                Effect::Heal {
                    target: Target::Chosen(all),
                    amount: Expr::Const(p.n(0)?),
                },
            ]))))
        },
    },
    Whole {
        key: "自分の番に使える。相手のバトルポケモンを{condition}と{condition}にする。\
              このどくでのせるダメカンの数は{n}個になる。",
        build: |p, _| {
            if p.params.condition(0)? != SpecialCondition::Poisoned {
                return Err(BuildError::Unsupported("どくが初めにない"));
            }
            let target = Target::Active(OPPONENT);
            Ok(vstar_power(UseEffect::new(Effect::seq([
                Effect::ApplyCondition {
                    target,
                    condition: SpecialCondition::Poisoned,
                    counters: Some(small(p.n(0)?)?),
                },
                Effect::apply_condition(target, p.params.condition(1)?),
            ]))))
        },
    },
    // 相手のベンチにポケモンがいなくても使える（公式 Q&A のクチートVSTAR「スターロンド」）。
    Whole {
        key: "このポケモンがベンチにいるなら、自分の番に使える。\
              このポケモンを自分のバトルポケモンと入れ替える。\
              その後、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_, v| {
            let (this, called) = (v.fresh()?, v.fresh()?);
            let switch = Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: this,
                },
                Effect::Switch {
                    player: YOU,
                    with: this,
                    receiver: SwitchReceiver::Active,
                },
                choose_pokemon(PokemonGroup::Bench(OPPONENT), PokemonFilter::Any, 1, called),
                Effect::Switch {
                    player: OPPONENT,
                    with: called,
                    receiver: SwitchReceiver::Benched,
                },
            ]);
            let benched = Cond::Not(Box::new(Cond::IsActive(Target::This)));
            Ok(vstar_power(UseEffect::new(switch).when(benched)))
        },
    },
    // 効果を受けないポケモンも選べる（公式 Q&A のレジギガスVSTAR「スターガーディアン」）。
    Whole {
        key: "相手のサイドの残り枚数が{n}枚なら、自分の番に使える。\
              相手のベンチポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、トラッシュする。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let left = Expr::PrizesRemaining(OPPONENT);
            let left = Cond::Compare(left, Cmp::Eq, Expr::Const(p.n(0)?));
            let discard = Effect::seq([
                choose_pokemon(PokemonGroup::Bench(OPPONENT), PokemonFilter::Any, 1, chosen),
                Effect::MoveCards {
                    cards: chosen,
                    to: Destination::Discard,
                },
            ]);
            Ok(vstar_power(UseEffect::new(discard).when(left)))
        },
    },
    Whole {
        key: "自分の番に使える。自分の手札を好きなだけトラッシュし、その枚数ぶん、山札を引く。",
        build: |_, v| {
            let chosen = v.fresh()?;
            Ok(vstar_power(
                UseEffect::new(Effect::seq([
                    choose(hand_of(YOU), CardFilter::Any, Selection::AnyNumber, chosen),
                    Effect::MoveCards {
                        cards: chosen,
                        to: Destination::Discard,
                    },
                    draw(YOU, Expr::Count(chosen)),
                ]))
                .when(at_least_one(hand(YOU))),
            ))
        },
    },
    // あとから場に出したポケモンにも働き、重なる（公式 Q&A の空の封印石）。
    Whole {
        key: "自分の番に使える。この番、自分のたねポケモンの「ポケモンV」が使うワザのダメージで、\
              相手のバトル場の「ポケモンVSTAR・VMAX」がきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p, _| {
            let users = own()
                .of_stage(Stage::Basic)
                .tagged(TagFilter::With(CardTag::V));
            Ok(vstar_power(UseEffect::new(
                Effect::ApplyContinuousToPlayer {
                    player: YOU,
                    recipients: Recipients::Field(users),
                    effect: ContinuousEffect::MorePrizes {
                        count: small(p.n(0)?)?,
                        from: PrizeSource::ActiveWithEitherTag(CardTag::VStar, CardTag::VMax),
                    },
                    duration: Duration::ThisTurn,
                    per: None,
                },
            )))
        },
    },
    // 基本水エネルギーなら必ずつける。
    Whole {
        key: "自分の番に1回使える。自分の山札を上から1枚トラッシュし、\
              そのカードが{type}エネルギーなら、自分のポケモンにつける。",
        build: |p, v| {
            let (discarded, energy) = (v.fresh()?, v.fresh()?);
            let (own, any) = (PokemonGroup::Field(YOU), PokemonFilter::Any);
            let usage = UseEffect::new(Effect::seq([
                discard_top(1, discarded),
                Effect::CollectCards {
                    from: CardSource::Chosen(discarded),
                    filter: CardFilter::EnergyOf(p.params.energy_type(0)?),
                    store: energy,
                },
                attach_to_one_of(energy, own, any, v)?,
            ]));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に1回使える。自分の場のポケモンにのっているダメカンを{n}個まで選び、\
              相手のバトルポケモンにのせ替える。",
        build: |p, v| {
            let usage = UseEffect::new(move_counters_to_active(p.n(0)?, v)?);
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    Whole {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使えて、使ったなら、\
              自分の番は終わる。自分の山札から「ポケモンVMAX」を{n}枚まで選び、ベンチに出す。\
              そして山札を切る。",
        build: |p, v| {
            let vmax = CardFilter::PokemonWithTag(CardTag::VMax);
            let bench = Destination::Bench;
            let search = Effect::search_deck(vmax, up_to(p.n(0)?), bench, v.fresh()?);
            Ok(declared(Declared::new(
                DeclaredWhen::PlayedToBench,
                Effect::seq([search, Effect::EndTurn]),
            )))
        },
    },
];

fn holder_with(tag: CardTag) -> PassiveCondition {
    PassiveCondition::Holder(own().tagged(TagFilter::With(tag)))
}

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "このカードをつけている「ポケモンV」は、このVSTARパワーを使える。",
        build: |_, _| Ok(machine(holder_with(CardTag::V), false)),
    },
    // 基本エネルギーか「ポケモンVMAX」が無ければ使えない。手札がこのカードだけでも使える（公式 Q&A のローズ）。
    Whole {
        key: "自分のトラッシュから基本エネルギーを{n}枚まで選び、自分の「ポケモンVMAX」1匹につける。\
              その後、自分の手札をすべてトラッシュする。",
        build: |p, v| {
            let field = PokemonGroup::Field(YOU);
            let vmax = PokemonFilter::WithTag(CardTag::VMax);
            let basics = CardFilter::BasicEnergy;
            let has_energy = at_least_one(Expr::CardsMatching {
                from: own_discard(),
                filter: basics.clone(),
            });
            let most = up_to(p.n(0)?);
            let attach = attach_chosen_among(own_discard(), basics, most, field, vmax, v)?;
            let discard = discard_all(hand_of(YOU), CardFilter::Any, v.fresh()?);
            let usable = Cond::And(vec![has_energy, Cond::has_pokemon(field, vmax)]);
            Ok(UseEffect::new(Effect::seq([attach, discard]))
                .when(usable)
                .into())
        },
    },
    Whole {
        key: "このカードをつけている「ポケモンVSTAR・VMAX」は、\
              相手が手札からサポートを出して使ったとき、その効果を受けない。",
        build: |_, _| {
            let immune = ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter);
            let while_on = |tag| this(immune).only_while(holder_with(tag));
            let passives = [CardTag::VStar, CardTag::VMax].map(while_on);
            Ok(TrainerText::Passives(passives.to_vec()))
        },
    },
    // きぜつするならつけられないことは、最大HPを小さくするどうぐの決まりとして、エンジンが持つ。
    Whole {
        key: "このカードをつけている「ポケモンVMAX」の最大HPは「{n}」小さくなり、\
              そのポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              とられるサイドは{n}枚少なくなる。\
              （このカードを手札からつけるとき、そのポケモンがきぜつするなら、つけられない。）",
        build: |p, _| {
            let fewer = i8::try_from(p.n(1)?)
                .map_err(|_| BuildError::Unsupported("サイドの枚数が多すぎる"))?;
            let hp = ContinuousEffect::MaxHp(-p.params.signed(0)?);
            let prizes = ContinuousEffect::PrizesTaken {
                amount: -fewer,
                when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
            };
            let on_vmax = |effect| this(effect).only_while(holder_with(CardTag::VMax));
            Ok(TrainerText::Passives([hp, prizes].map(on_vmax).to_vec()))
        },
    },
    Whole {
        key: "おたがいのプレイヤーが、自分の番に、手札から「ポケモンVMAX」を出して「ポケモンV」を\
              進化させるたび、そのポケモンのHPを「{n}」回復する。",
        build: |p, _| {
            let target = Target::EventPokemon;
            let is_vmax = Cond::Matches(target, PokemonFilter::WithTag(CardTag::VMax));
            let heal = Effect::Heal {
                target,
                amount: Expr::Const(p.n(0)?),
            };
            Ok(TrainerText::Triggers(vec![Trigger {
                when: TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Both)),
                effect: Effect::when(is_vmax, heal),
            }]))
        },
    },
];
