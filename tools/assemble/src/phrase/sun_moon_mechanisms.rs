//! サン&ムーン期のカードの、新しい仕組みを使う句の型（#344）。

use ptcg_cards::parts::usable_when;
use ptcg_engine::{Cond, LastAttacker, PlayerSpec, Target};

use super::{Follow, Phrase, Piece};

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
