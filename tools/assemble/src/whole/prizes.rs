//! サイドを置き直す、足す、トラッシュする、オモテにする効果文の全体の型（#344）。

use ptcg_cards::parts::{
    AttackText, TrainerText, before_damage, bonus_damage, declared, effects, unprinted,
};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardZone, Cond, Declared, DeclaredWhen, Destination, Effect,
    Expr, PlayerSpec, PokemonFilter, PokemonGroup, Var,
};

use super::Whole;
use super::decks::small;
use super::pool_attacks::choose;
use super::sword_shield::move_to;
use crate::phrase::{
    BuildError, Vars, all_cards, at_least_one, attach_to_one_of, exactly, hand_of, look_at_hand,
    mul, own_deck, return_and_shuffle,
};
use crate::slot::any_energy;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

fn collect_prizes(player: PlayerSpec, store: Var) -> Effect {
    Effect::CollectPrizes { player, store }
}

/// `player` のサイドをすべて山札にもどして切る。
fn return_prizes(player: PlayerSpec, v: &mut Vars) -> Result<Effect, BuildError> {
    let prizes = v.fresh()?;
    Ok(Effect::seq([
        collect_prizes(player, prizes),
        return_and_shuffle(player, prizes),
    ]))
}

/// 自分のサイドの枚数を `store` に入れる。
fn count_prizes(store: Var) -> Effect {
    Effect::SetNumber {
        value: Expr::PrizesRemaining(YOU),
        store,
    }
}

/// 自分のサイドをすべて、対戦が終わるまでオモテにする。
fn turn_up_prizes(v: &mut Vars) -> Result<Effect, BuildError> {
    let prizes = v.fresh()?;
    Ok(Effect::seq([
        collect_prizes(YOU, prizes),
        Effect::ShowPrize {
            prize: prizes,
            face_up: true,
        },
    ]))
}

pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // オモテになっていたサイドも、ウラにして置く（公式 Q&A のアーゴヨンGXとロケット団参上！）。
    Whole {
        key: "おたがいのプレイヤーは、それぞれサイドをすべて山札にもどして切る。\
              その後、それぞれ山札を上から{n}枚、サイドとして置く。",
        build: |p, v| {
            let place = |player| {
                Ok::<_, BuildError>(Effect::PutDeckTopInPrizes {
                    player,
                    count: Expr::Const(p.n(0)?),
                })
            };
            Ok(effects(Effect::seq([
                return_prizes(YOU, v)?,
                return_prizes(OPPONENT, v)?,
                place(YOU)?,
                place(OPPONENT)?,
            ])))
        },
    },
    Whole {
        key: "相手の手札を見て、その中にあるカードを{n}枚、ウラにして相手のサイドとして置く。",
        build: |p, v| {
            let (seen, chosen) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                look_at_hand(seen),
                choose(hand_of(OPPONENT), CardFilter::Any, exactly(p.n(0)?), chosen),
                Effect::PutInPrizes { cards: chosen },
            ])))
        },
    },
    Whole {
        key: "相手の山札を上から{n}枚、相手のサイドとして置く。",
        build: |p, _| {
            Ok(effects(Effect::PutDeckTopInPrizes {
                player: OPPONENT,
                count: Expr::Const(p.n(0)?),
            }))
        },
    },
    // トラッシュのカードは誰にも見えるので、「見せ」る命令は要らない。
    Whole {
        key: "相手のトラッシュにある好きなカードを{n}枚、相手に見せてから、\
              ウラにして相手のサイドとして置く。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let discard = CardSource::Zone {
                player: OPPONENT,
                zone: CardZone::Discard,
            };
            Ok(effects(Effect::seq([
                choose(discard, CardFilter::Any, exactly(p.n(0)?), chosen),
                Effect::PutInPrizes { cards: chosen },
            ])))
        },
    },
    // トラッシュしたカードの効果は使えない（公式 Q&A のズガドーンGXと欲張りダイス）。
    Whole {
        key: "自分のサイドを{n}枚トラッシュし、そのカードがエネルギーなら、自分のポケモンにつける。",
        build: |p, v| {
            let (prize, energy) = (v.fresh()?, v.fresh()?);
            let own = PokemonGroup::Field(YOU);
            let attach = attach_to_one_of(energy, own, PokemonFilter::Any, v)?;
            Ok(effects(Effect::seq([
                Effect::ChoosePrizes {
                    up_to: small(p.n(0)?)?,
                    store: prize,
                },
                move_to(prize, Destination::Discard),
                Effect::CollectCards {
                    from: CardSource::Chosen(prize),
                    filter: any_energy(),
                    store: energy,
                },
                Effect::when(at_least_one(Expr::Count(energy)), attach),
            ])))
        },
    },
    // サイドは、きぜつさせた相手のポケモンのぶんをとる前にオモテにする（公式 Q&A のテッカグヤGX）。
    Whole {
        key: "自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |_, v| Ok(effects(turn_up_prizes(v)?)),
    },
    Whole {
        key: "自分のサイドをすべてオモテにする（対戦が終わるまで、そのサイドはオモテのまま）。\
              追加で{type}エネルギーと{type}エネルギーが1個ずつついているなら、\
              自分のサイドを{n}枚とる。",
        build: |p, v| {
            let extra = [p.params.energy_type(0)?, p.params.energy_type(1)?];
            let extra = Cond::EnergiesOverCostOfEach(extra.to_vec());
            let take = Effect::TakePrizes {
                player: YOU,
                count: small(p.n(0)?)?,
            };
            Ok(effects(Effect::seq([
                turn_up_prizes(v)?,
                Effect::when(extra, take),
            ])))
        },
    },
    // ウラのサイドが無ければ、追加のダメージだけが無い（公式 Q&A のズガドーンとタウンマップ）。
    Whole {
        key: "ウラになっている自分のサイドを1枚、オモテにする。\
              そのカードが{type}エネルギーなら、{n}ダメージ追加。\
              （対戦が終わるまで、そのサイドはオモテのまま。）",
        build: |p, v| {
            let prize = v.fresh()?;
            let turn_up = Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: YOU,
                    store: prize,
                },
                Effect::ShowPrize {
                    prize,
                    face_up: true,
                },
            ]);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let bonus = mul(Expr::CountOf(prize, energy), p.n(0)?);
            Ok(before_damage(turn_up).and(bonus_damage(bonus)))
        },
    },
    Whole {
        key: "自分のサイドを数えたあと、すべて手札に加える。\
              その後、山札の上から、加えた枚数ぶんのカードを、サイドとして置く。\
              数えた枚数ぶんのサイドを置けないなら、このワザは失敗。",
        build: |_, v| {
            let (count, prizes) = (v.fresh()?, v.fresh()?);
            let short = Cond::Compare(
                all_cards(own_deck()),
                ptcg_engine::Cmp::Lt,
                Expr::PrizesRemaining(YOU),
            );
            let replace = Effect::seq([
                count_prizes(count),
                collect_prizes(YOU, prizes),
                move_to(prizes, Destination::Hand),
                Effect::PutDeckTopInPrizes {
                    player: YOU,
                    count: Expr::Count(count),
                },
            ]);
            Ok(before_damage(Effect::when(short, Effect::FailAttack))
                .and(effects(replace))
                .and(unprinted()))
        },
    },
];

pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // ウラのサイドか山札が無ければ使えない（公式 Q&A のバリヤード）。
    Whole {
        key: "自分の番に、このカードを手札からベンチに出したとき、1回使える。\
              ウラになっている自分のサイドを1枚、自分の山札の一番上のカードと入れ替える。",
        build: |_, v| {
            let prize = v.fresh()?;
            let swap = Effect::seq([
                Effect::ChooseFaceDownPrize {
                    player: YOU,
                    store: prize,
                },
                Effect::SwapPrizeWithDeckTop { prize },
            ]);
            let possible = Cond::And(vec![
                at_least_one(Expr::FaceDownPrizes(YOU)),
                at_least_one(all_cards(own_deck())),
            ]);
            let on_bench = Declared::new(DeclaredWhen::PlayedToBench, swap);
            Ok(declared(on_bench.when(possible)))
        },
    },
];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // オモテになっていたサイドがあっても、ウラにして置く（公式 Q&A のロトム図鑑）。
    Whole {
        key: "自分のサイドを数えたあと、すべて山札にもどして切る。\
              その後、山札の上から、もどした枚数ぶんのカードを、サイドとして置く。",
        build: |_, v| {
            let count = v.fresh()?;
            Ok(Effect::seq([
                count_prizes(count),
                return_prizes(YOU, v)?,
                Effect::PutDeckTopInPrizes {
                    player: YOU,
                    count: Expr::Count(count),
                },
            ])
            .into())
        },
    },
];
