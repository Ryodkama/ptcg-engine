//! サン＆ムーン期のカードの、場にあるかぎり働く効果の文の全体の型（#344）。

use ptcg_cards::parts::{AttackText, TrainerText, bonus_damage, effects, passives, unprinted};
use ptcg_cards::skill_name_id;
use ptcg_engine::{
    Ability, AttackerKind, CardFilter, CardSource, CardTag, Cmp, Cond, ContinuousEffect,
    DamageCondition, DamageSpec, Duration, Effect, Expr, FieldFilter, Passive, PassiveCondition,
    PlayerSpec, PokemonAction, PokemonFilter, PokemonGroup, Position, PrizeCondition, PrizeSource,
    Recipients, Skill, TagFilter, Target, TrainerKind, Trigger, TriggerWhen, WeaknessRule, Whose,
};

use super::decks::{place, small};

use super::{Whole, machine};
use crate::phrase::{Bound, BuildError, choose_pokemon, discard_all, indicator, mul};

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

fn own() -> FieldFilter {
    FieldFilter::new(Whose::Own, Position::Any)
}

fn both() -> FieldFilter {
    FieldFilter::new(Whose::Both, Position::Any)
}

/// 効果を使った次の相手の番の、自分のポケモン全員が受ける効果。
fn shelter(effect: ContinuousEffect) -> Effect {
    Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::You,
        recipients: Recipients::Field(own()),
        effect,
        duration: Duration::OpponentsNextTurn,
        per: None,
    }
}

fn played(p: &Bound, index: usize) -> Result<Cond, BuildError> {
    let named = CardFilter::SameName(p.params.card(index)?);
    Ok(Cond::PlayedThisTurn(PlayerSpec::You, named))
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 使うことはできて、ほかのポケモンとプレイヤーへの部分は行う（公式 Q&A）。
    Whole {
        key: "次の相手の番、このワザを受けたポケモンは、\
              相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。",
        build: |_, _| {
            let immune =
                [TrainerKind::Item, TrainerKind::Supporter].map(|kind| Effect::ApplyContinuous {
                    target: Target::Active(PlayerSpec::Opponent),
                    effect: ContinuousEffect::NoOwnersTrainerEffects(kind),
                    duration: Duration::OpponentsNextTurn,
                });
            Ok(effects(Effect::seq(immune)))
        },
    },
    // 手札から使ったときだけ。別のカードの効果として使っても数えない（公式 Q&A のナツメの暗示）。
    Whole {
        key: "この番、手札から「{card_name}」を出して使っていたなら、{n}ダメージ追加。\
              「{card_name}」を出して使っていたなら、\
              次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。",
        build: |p, _| {
            let safe = Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::NoAttackDamageFrom(AttackerKind::Basic),
                duration: Duration::OpponentsNextTurn,
            };
            let more = mul(indicator(&played(p, 0)?), p.n(0)?);
            Ok(bonus_damage(more).and(effects(Effect::when(played(p, 1)?, safe))))
        },
    },
    // このポケモンがベンチにもどっても続く（公式 Q&A のグズマ）。
    Whole {
        key: "追加でこの番、手札から「{card_name}」を出して使っていたなら、\
              次の相手の番、自分のポケモン全員は、ワザのダメージや効果を受けない。",
        build: |p, _| {
            let shelter = Effect::seq([
                shelter(ContinuousEffect::NoAttackDamage(DamageCondition::Always)),
                shelter(ContinuousEffect::NoAttackEffects(DamageCondition::Always)),
            ]);
            Ok(effects(Effect::when(played(p, 0)?, shelter)))
        },
    },
    Whole {
        key: "相手のポケモン{n}匹に、弱点・抵抗力を計算せず、それぞれ{n}ダメージ。\
              このワザのダメージできぜつしたポケモンと、ついているすべてのカードはトラッシュせず、\
              ロストゾーンに置く。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let hit = DamageSpec {
                weakness: WeaknessRule::Never,
                ..DamageSpec::new(Target::Chosen(chosen), Expr::Const(p.n(1)?))
            };
            Ok(effects(Effect::seq([
                Effect::ApplyContinuous {
                    target: Target::This,
                    effect: ContinuousEffect::KnocksOutToLostZone,
                    duration: Duration::ThisTurn,
                },
                choose_pokemon(
                    PokemonGroup::Field(PlayerSpec::Opponent),
                    PokemonFilter::Any,
                    p.n(0)?,
                    chosen,
                ),
                Effect::Damage(hit),
            ]))
            .and(unprinted()))
        },
    },
];

pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "このポケモンのワザのダメージで、相手のポケモンがきぜつしたなら、そのポケモンと、\
              ついているすべてのカードはトラッシュせず、ロストゾーンに置く。",
        build: |_, _| Ok(passives(vec![this(ContinuousEffect::KnocksOutToLostZone)])),
    },
    // バトル場に出てきた番から働く。サイドからとったときに使う特性は、場に無いので使える（公式 Q&A）。
    Whole {
        key: "このポケモンがベンチにいるかぎり、おたがいの場の（プリズムスター）のポケモンは、\
              ワザが使えず、特性もすべてなくなる。",
        build: |_, _| {
            let among = Recipients::Field(both().tagged(TagFilter::With(CardTag::PrismStar)));
            let benched = FieldFilter::new(Whose::Own, Position::Bench);
            let benched = PassiveCondition::Holder(benched);
            let effects = [
                ContinuousEffect::Cannot(PokemonAction::Attack),
                ContinuousEffect::NegateAbilities,
            ];
            let effects = effects.map(|effect| Passive::new(among, effect).only_while(benched));
            Ok(passives(effects.to_vec()))
        },
    },
    Whole {
        key: "このポケモンがいるかぎり、自分の場のポケモンの数が、相手より少ないなら、\
              相手は手札からグッズを出して使えない。",
        build: |_, _| {
            let forbid = ContinuousEffect::CannotPlay(TrainerKind::Item);
            let forbid = Passive::new(Recipients::Players(Whose::Opponent), forbid);
            let fewer = PassiveCondition::OwnFieldSmaller;
            Ok(passives(vec![forbid.only_while(fewer)]))
        },
    },
    // 弱点のタイプを変える効果のあとの弱点で決める。弱点は、なくならない（公式 Q&A）。
    Whole {
        key: "このポケモンがいるかぎり、おたがいの場の{type}タイプの弱点を持つポケモンが、\
              ワザのダメージを受けるとき、弱点を計算しない。",
        build: |p, _| {
            let ignored = ContinuousEffect::WeaknessNotCalculated(p.params.energy_type(0)?);
            Ok(passives(vec![Passive::new(
                Recipients::Field(both()),
                ignored,
            )]))
        },
    },
];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // ワザを持つかは、いちばん上のカードで見る（公式 Q&A）。
    Whole {
        key: "このカードをつけている、ワザ「{card_name}」を持つポケモンは、\
              このカードに書かれているGXワザを使える。［ワザを使うためのエネルギーは必要。］",
        build: |p, _| {
            let attack = skill_name_id(p.params.card_name(0)?);
            let attack = attack.ok_or(BuildError::Unsupported("一覧に無いワザの名前"))?;
            let holder = own().with_skill(Skill::Attack(attack));
            Ok(machine(PassiveCondition::Holder(holder), false))
        },
    },
    Whole {
        key: "自分のサイドの残り枚数が{n}枚のとき、このカードをつけている「ウルトラビースト」のワザの\
              ダメージで、相手のバトル場の「ポケモンGX・EX」がきぜつしたなら、サイドを{n}枚多くとる。",
        build: |p, _| {
            let beast = own().tagged(TagFilter::With(CardTag::UltraBeast));
            let left = PrizeCondition::OwnExactly(small(p.n(0)?)?);
            let more = ContinuousEffect::MorePrizes {
                count: small(p.n(1)?)?,
                from: PrizeSource::ActiveWithEitherTag(CardTag::GxOrOldEx, CardTag::GxOrOldEx),
            };
            let when = PassiveCondition::HolderWhilePrizes(beast, left);
            Ok(TrainerText::Passives(vec![this(more).only_while(when)]))
        },
    },
    Whole {
        key: "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。\
              このカードをつけているポケモンが、バトル場で相手のポケモンから「{n}」以上の\
              ワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let least = p.n(0)?;
            if least % 10 != 0 {
                return Err(BuildError::Unsupported("ダメカンの数にできないダメージ"));
            }
            let heavy = Cond::Compare(Expr::CountersReceived, Cmp::Ge, Expr::Const(least / 10));
            let counters = place(Target::AttackUser, Expr::Const(p.n(1)?));
            let discard = discard_all(CardSource::ThisCard, CardFilter::Any, v.fresh()?);
            Ok(TrainerText::Triggers(vec![
                Trigger {
                    when: TriggerWhen::EndOfTurn(Whose::Opponent),
                    effect: discard,
                },
                Trigger {
                    when: TriggerWhen::DamagedInActiveByOpponent,
                    effect: Effect::when(heavy, counters),
                },
            ]))
        },
    },
    // 手札にもどすかは選べない（公式 Q&A）。
    Whole {
        key: "このカードをつけているポケモンは、にげるためのエネルギーが{n}個ぶん少なくなる。\
              このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。",
        build: |p, _| {
            let less = i8::try_from(p.n(0)?);
            let less = less.map_err(|_| BuildError::Unsupported("個数が大きすぎる"))?;
            Ok(TrainerText::Passives(vec![
                this(ContinuousEffect::RetreatCost(-less)),
                this(ContinuousEffect::DiscardedToHand),
            ]))
        },
    },
];
