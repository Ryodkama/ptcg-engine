//! グッズとサポートの効果を受けない ◇（プリズムスター）のスタジアムの、効果文の全体の型（#344）。

use ptcg_cards::parts::TrainerText;
use ptcg_engine::{
    CardFilter, Cond, ContinuousEffect, DamageCondition, Destination, Effect, EnergyFilter, Expr,
    FieldFilter, KnockOutCondition, Passive, PlayerSpec, PokemonGroup, PokemonTraits, Position,
    Recipients, Target, UseEffect, Whose,
};

use super::Whole;
use super::decks::small;
use super::pool_attacks::{choose, move_to};
use super::sword_shield::matching;
use crate::phrase::usage::draw;
use crate::phrase::{Bound, BuildError, at_least_one, choose_pokemon, exactly, hand_of};
use crate::slot::traits;

const YOU: PlayerSpec = PlayerSpec::You;

/// 最初の文のあとに、グッズとサポートの効果を受けない文が続く型。
macro_rules! shielded {
    ($first:literal) => {
        concat!(
            $first,
            "このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたは\
             サポートを出して使ったとき、その効果を受けない。"
        )
    };
}

fn shield() -> Passive {
    Passive::new(Recipients::This, ContinuousEffect::StadiumIgnoresTrainers)
}

/// 自分の番ごとに 1 回使えて、グッズとサポートの効果を受けないスタジアム。
fn usable(usage: UseEffect) -> TrainerText {
    TrainerText::StadiumUseWithPassives(Box::new(usage), vec![shield()])
}

/// おたがいの `field` のポケモンに働き、グッズとサポートの効果を受けないスタジアム。
fn lasting(field: FieldFilter, effect: ContinuousEffect) -> TrainerText {
    let field = Passive::new(Recipients::Field(field), effect);
    TrainerText::Passives(vec![field, shield()])
}

fn both() -> FieldFilter {
    FieldFilter::new(Whose::Both, Position::Any)
}

/// `p` の `index` 番目の数を、増減する量にする。
fn amount(p: &Bound, index: usize) -> Result<i8, BuildError> {
    i8::try_from(p.n(index)?).map_err(|_| BuildError::Unsupported("数が大きすぎる"))
}

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 山札が無くてもトラッシュできる（公式 Q&A）。
    Whole {
        key: shielded!(
            "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札にある{type}エネルギーを、\
             {n}枚トラッシュしてよい。トラッシュした場合、自分の山札を{n}枚引く。"
        ),
        build: |p, v| {
            let card = v.fresh()?;
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let count = p.n(0)?;
            if count != 1 {
                return Err(BuildError::Unsupported("トラッシュするのは 1 枚だけ"));
            }
            let held = at_least_one(matching(hand_of(YOU), energy.clone()));
            let discard = Effect::seq([
                choose(hand_of(YOU), energy, exactly(count), card),
                move_to(card, Destination::Discard),
            ]);
            let redraw = discard.and_then(draw(YOU, Expr::Const(p.n(1)?)));
            Ok(usable(UseEffect::new(redraw).when(held)))
        },
    },
    // HP がまんたんでも、特殊状態なら選べる（公式 Q&A）。
    Whole {
        key: shielded!(
            "おたがいのプレイヤーは、自分の番ごとに1回、自分の{type}ポケモン1匹のHPを\
             「{n}」回復し、特殊状態もすべて回復してよい。"
        ),
        build: |p, v| {
            let healed = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let target = Target::Chosen(healed);
            let hurt = traits(PokemonTraits {
                energy_type: Some(p.params.energy_type(0)?),
                damaged_or_in_condition: true,
                ..PokemonTraits::default()
            });
            let heal = Effect::seq([
                choose_pokemon(field, hurt, 1, healed),
                Effect::Heal {
                    target,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverConditions { target },
            ]);
            let possible = Cond::has_pokemon(field, hurt);
            Ok(usable(UseEffect::new(heal).when(possible)))
        },
    },
    Whole {
        key: shielded!(
            "おたがいの場のポケモン（{type}ポケモンをのぞく）がワザを使うためのエネルギーは、\
             それぞれ無色エネルギー{n}個ぶん多くなる。"
        ),
        build: |p, _| {
            let others = FieldFilter {
                except_type: Some(p.params.energy_type(0)?),
                ..both()
            };
            Ok(lasting(others, ContinuousEffect::AttackCost(amount(p, 0)?)))
        },
    },
    Whole {
        key: shielded!(
            "おたがいの場の{type}ポケモンがワザを使うためのエネルギーは、\
             それぞれ{type}エネルギー{n}個ぶん少なくなる。"
        ),
        build: |p, _| {
            let less = ContinuousEffect::AttackCostLessOf {
                energy_type: p.params.energy_type(1)?,
                count: small(p.n(0)?)?,
            };
            Ok(lasting(both().of_type(p.params.energy_type(0)?), less))
        },
    },
    // きぜつの処理でサイドをとるときの、エネルギーと場のスタジアムで決める（公式 Q&A）。
    Whole {
        key: shielded!(
            "おたがいの{type}エネルギーがついている{type}ポケモンが、相手のポケモンからワザのダメージを\
             受けてきぜつしたとき、とられるサイドは{n}枚少なくなる。"
        ),
        build: |p, _| {
            let energy = EnergyFilter::AtLeast {
                energy_type: p.params.energy_type(0)?,
                count: 1,
            };
            let holders = FieldFilter {
                energy: Some(energy),
                ..both().of_type(p.params.energy_type(1)?)
            };
            let fewer = ContinuousEffect::PrizesTaken {
                amount: -amount(p, 0)?,
                when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
            };
            Ok(lasting(holders, fewer))
        },
    },
];
