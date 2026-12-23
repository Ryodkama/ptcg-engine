//! 自動で組み立てたワザの登録：場のポケモンの句から始まる効果文。
//!
//! @generated `tools/assemble` の `generate` が書く。手で直さない。

use ptcg_engine::{
    CardFilter, CardSource, CardZone, Cond, Destination, Effect, EnergyType, Flips, PlayerSpec,
    Selection, Target, Var,
};

use super::{n, optional};
use crate::registry::{AttackText, Entry, effects};

pub(super) const ATTACKS: &[Entry<AttackText>] = &[
    // 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。",
        build: |_| Ok(effects(Effect::switch_own_active(Var(0)))),
    },
    // 句 このポケモンをベンチポケモンと入れ替える。
    // 規則 その後、 ＋ 句 自分のトラッシュから{cards}を{n}枚選び、このポケモンにつける。（値 1、「基本鋼エネルギー」）
    Entry {
        key: "このポケモンをベンチポケモンと入れ替える。\
              その後、自分のトラッシュから「基本鋼エネルギー」を1枚選び、\
              このポケモンにつける。",
        build: |_| {
            Ok(effects(Effect::switch_own_active(Var(0)).and_then(
                Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Zone {
                            player: PlayerSpec::You,
                            zone: CardZone::Discard,
                        },
                        filter: CardFilter::BasicEnergyOf(EnergyType::Metal),
                        selection: Selection::Exactly(n(1)),
                        store: Var(1),
                    },
                    Effect::AttachEnergy {
                        cards: Var(1),
                        to: Target::This,
                    },
                ]),
            )))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンと、ついているすべてのカードを、手札にもどす。
    Entry {
        key: "のぞむなら、このポケモンと、ついているすべてのカードを、手札にもどす。",
        build: |_| {
            Ok(effects(optional(Effect::seq([
                Effect::CollectPokemon {
                    target: Target::This,
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]))))
        },
    },
    // 規則 のぞむなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "のぞむなら、このポケモンをベンチポケモンと入れ替える。",
        build: |_| Ok(effects(optional(Effect::switch_own_active(Var(0))))),
    },
    // 規則 のぞむなら、 ＋ 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "のぞむなら、相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(effects(optional(Effect::switch_opponent_active(Var(0))))),
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 このポケモンをベンチポケモンと入れ替える。
    Entry {
        key: "コインを1回投げオモテなら、このポケモンをベンチポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(Cond::heads(Var(1)), Effect::switch_own_active(Var(0))),
            ])))
        },
    },
    // 規則 コインを1回投げオモテなら、 ＋ 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、\
              バトルポケモンと入れ替える。",
        build: |_| {
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    flips: Flips::Times(n(1)),
                    store: Var(1),
                },
                Effect::when(Cond::heads(Var(1)), Effect::gust_opponent(Var(0))),
            ])))
        },
    },
    // 句 相手のバトルポケモンをベンチポケモンと入れ替える。
    // 規則 注記 バトル場に出すポケモンは相手が選ぶ。
    Entry {
        key: "相手のバトルポケモンをベンチポケモンと入れ替える。\
              ［バトル場に出すポケモンは相手が選ぶ。］",
        build: |_| Ok(effects(Effect::switch_opponent_active(Var(0)))),
    },
    // 句 相手のベンチポケモンを{n}匹選び、バトルポケモンと入れ替える。（値 1）
    Entry {
        key: "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。",
        build: |_| Ok(effects(Effect::gust_opponent(Var(0)))),
    },
];
