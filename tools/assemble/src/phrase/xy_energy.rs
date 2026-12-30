//! XY 期の特殊エネルギーの句の型（#346）。

use ptcg_cards::owner_id;
use ptcg_engine::{
    AttachTo, CardTag, ContinuousEffect, DamageCondition, DiscardTurn, KnockOutCondition,
};

use super::BuildError;
use super::energy::{EnergyParts, EnergyPhrase};
use super::passive::{PassivePhrase, holder};

pub(crate) const ENERGIES: &[EnergyPhrase] = &[
    EnergyPhrase {
        key: "このカードは{kind}にしかつけられず、つけた番の終わりにトラッシュする。",
        build: |p| {
            Ok(EnergyParts {
                attach_to: Some(AttachTo::Tagged(p.tag(0)?)),
                discarded_at_end_of_turn: Some(DiscardTurn::Attached),
                ..EnergyParts::default()
            })
        },
    },
    EnergyPhrase {
        key: "（このカードが「{card_name}」のポケモン以外についているなら、トラッシュする。）",
        build: |p| {
            let owner = owner_id(p.params.card_name(0)?);
            let owner = owner.ok_or(BuildError::Unsupported("持ち主の一覧に無い"))?;
            Ok(EnergyParts {
                attach_to: Some(AttachTo::Tagged(CardTag::OwnedBy(owner))),
                ..EnergyParts::default()
            })
        },
    },
];

pub(crate) const ENERGY_PASSIVES: &[PassivePhrase] = &[PassivePhrase {
    key: "このカードをつけている{holder}が、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
          トラッシュせずに手札にもどす。",
    build: |p| {
        let when = KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);
        holder(p, ContinuousEffect::KnockedOutToHand(when))
    },
}];
