//! サン＆ムーン期のカードのうち、ほかのカードのワザやサポートの効果を使う文の全体の型（#344）。

use ptcg_cards::parts::{AttackText, effects};
use ptcg_engine::{
    AttackSource, CardFilter, CardSource, Destination, Effect, PlayerSpec, PokemonFilter,
    PokemonGroup, TrainerKind, Var,
};

use super::Whole;
use super::pool_attacks::choose;
use super::sword_shield::move_to;
use super::vstar::use_one_of;
use crate::phrase::{Vars, look_at_hand, up_to};

const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// 相手の手札を見て、`filter` のカードを 1 枚まで選んでトラッシュし、`store` に入れる。
fn discard_seen(
    filter: CardFilter,
    store: Var,
    v: &mut Vars,
) -> Result<Effect, crate::phrase::BuildError> {
    let seen = v.fresh()?;
    Ok(Effect::seq([
        look_at_hand(seen),
        choose(CardSource::Chosen(seen), filter, up_to(1), store),
        move_to(store, Destination::Discard),
    ]))
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    Whole {
        key: "前の相手の番に、相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、\
              そのワザをこのワザとして使う。",
        build: |_, _| {
            Ok(effects(Effect::UseRecordedAttack {
                player: OPPONENT,
                except_gx: true,
                order: None,
            }))
        },
    },
    Whole {
        key: "相手のバトルポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。",
        build: |_, v| {
            let active = AttackSource::Pokemon(PokemonGroup::Active(OPPONENT), PokemonFilter::Any);
            Ok(effects(use_one_of(
                AttackSource::ExceptGx(Box::new(active)),
                v.fresh()?,
            )))
        },
    },
    // 使う条件を満たさないサポートも、トラッシュはできる（公式 Q&A のニンフィアとグラジオ）。
    Whole {
        key: "相手の手札を見る。のぞむなら、その中にあるサポートを、1枚トラッシュする。\
              その場合、そのサポートの効果を、このワザの効果として使う。",
        build: |_, v| {
            let card = v.fresh()?;
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            Ok(effects(Effect::seq([
                discard_seen(supporter, card, v)?,
                Effect::UseTrainerEffect(card),
            ])))
        },
    },
    // ロストゾーンに置かれるカードのワザも使える（公式 Q&A のカラマネロとプリズムスターのカード）。
    Whole {
        key: "相手の手札を見る。のぞむなら、その中にあるポケモンを、1枚トラッシュする。\
              その場合、そのポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。",
        build: |_, v| {
            let (card, attack) = (v.fresh()?, v.fresh()?);
            let from = AttackSource::Cards(card, CardFilter::Any);
            Ok(effects(Effect::seq([
                discard_seen(CardFilter::Pokemon, card, v)?,
                use_one_of(AttackSource::ExceptGx(Box::new(from)), attack),
            ])))
        },
    },
];
