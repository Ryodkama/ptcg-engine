//! サン&ムーン期のカードの、新しい仕組みを使う句の型（#344）。

use ptcg_cards::parts::usable_when;
use ptcg_engine::{
    Cond, Hp, LastAttacker, PlayerSpec, PokemonFilter, PokemonGroup, PokemonTraits, Target,
};

use super::{Condition, Follow, Phrase, Piece};
use crate::slot::traits;

/// 句の型。
pub(crate) const PHRASES: &[Phrase] = &[
    Phrase {
        key: "このワザは、前の自分の番に「{card_name}」が「{card_name}」を使っていなければ使えない。",
        build: |p, _| {
            Ok(Piece::Usable(usable_when(Cond::AttackedLastTurn {
                player: PlayerSpec::You,
                user: LastAttacker::Named(p.params.card(0)?),
                attack: Some(p.params.card_name(1)?.to_owned()),
            })))
        },
        follow: Follow::Nothing,
    },
    Phrase {
        key: "このワザは、相手のバトルポケモンが特殊状態なら、使える。",
        build: |_, _| {
            let active = Target::Active(PlayerSpec::Opponent);
            Ok(Piece::Usable(usable_when(Cond::InCondition(active, None))))
        },
        follow: Follow::Nothing,
    },
];

/// 条件の句の型。
pub(crate) const CONDITIONS: &[Condition] = &[
    Condition {
        key: "前の相手の番に、相手のポケモンがGXワザを使っていた",
        build: |_| Ok(Cond::GxAttackedLastTurn(PlayerSpec::Opponent)),
    },
    // 残り HP ではなく、最大 HP を見る（公式 Q&A のシビビール「こものぐい」）。
    Condition {
        key: "相手のバトルポケモンの最大HPが「{n}」以上",
        build: |p| {
            let large = traits(PokemonTraits {
                max_hp_at_least: Some(Hp(p.n(0)?)),
                ..PokemonTraits::default()
            });
            Ok(Cond::Matches(Target::Active(PlayerSpec::Opponent), large))
        },
    },
    Condition {
        key: "相手の場に、自分の場のポケモンと同じ名前のポケモンがいる",
        build: |_| {
            let same = traits(PokemonTraits {
                same_name_as_field: Some(PlayerSpec::You),
                ..PokemonTraits::default()
            });
            let field = PokemonGroup::Field(PlayerSpec::Opponent);
            Ok(Cond::has_pokemon(field, same))
        },
    },
    Condition {
        key: "おたがいのバトルポケモンが同じタイプ",
        build: |_| {
            let same = PokemonFilter::SharesTypeWithActive(PlayerSpec::Opponent);
            Ok(Cond::Matches(Target::Active(PlayerSpec::You), same))
        },
    },
];
