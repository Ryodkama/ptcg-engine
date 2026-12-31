//! サン＆ムーン期のカードのうち、手札とトラッシュで働く特性、何枚か同時に使うグッズ、GX ワザをもう 1 回使えるように
//! するサポートの、効果文の全体の型（#344）。

use ptcg_cards::parts::{TrainerText, activated_in_hand, triggered};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardZone, Cmp, Cond, ContinuousEffect, Destination, Duration,
    Effect, Expr, FieldFilter, PlayerSpec, Position, Recipients, Selection, Target, TrainerKind,
    Trigger, TriggerWhen, UseCost, UseEffect, Whose,
};

use super::Whole;
use super::decks::{place, small};
use super::pool_attacks::choose;
use super::sun_moon::anything;
use super::sword_shield::{
    call_up, compare, extra_cost, look_top, matching, mill, move_to, optional, paid, reveal_to,
};
use crate::phrase::{
    Bound, BuildError, discard_all, exactly, hand_of, own_deck, short_of, shuffled, up_to,
};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// このカードが、自分の使った「」のトレーナーズの効果でトラッシュされたときの効果。
fn when_discarded_by(p: &Bound, effect: Effect) -> Result<Ability, BuildError> {
    let when = TriggerWhen::DiscardedByOwnTrainer(p.params.card(0)?);
    Ok(triggered(Trigger { when, effect }))
}

/// 「●●」は、1 枚か、何枚か同時に使え、`one` と `every` のどちらかの効果になる。`numbers` は、効果文の枚数の並び。
fn one_or_together(
    [one_copy, copies, first, second, counted]: [u16; 5],
    one: UseEffect,
    every: UseEffect,
) -> Result<TrainerText, BuildError> {
    if [one_copy, first, second, counted] != [1, 1, copies, copies] {
        return Err(BuildError::Unsupported("使う枚数が違う"));
    }
    let every = every.played_together(small(copies)?);
    Ok(one.or_together(every).into())
}

/// この番、`filter` の自分のポケモンは、すでに GX ワザを使っていても、GX ワザが使える。効果と、もう受けている条件。
fn gx_again(filter: FieldFilter) -> (Effect, Cond) {
    let recipients = Recipients::Field(filter);
    let effect = ContinuousEffect::GxAttackAgain;
    let given = Effect::ApplyContinuousToPlayer {
        player: YOU,
        recipients,
        effect,
        duration: Duration::ThisTurn,
        per: None,
    };
    let already = Cond::UnderEffectThisTurn {
        player: YOU,
        recipients: Box::new(recipients),
        effect: Box::new(effect),
    };
    (given, already)
}

fn deck_of(player: PlayerSpec) -> CardSource {
    CardSource::Zone {
        player,
        zone: CardZone::Deck,
    }
}

pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    // --- 自分のトレーナーズの効果でトラッシュされたとき ---
    Whole {
        key: "自分の番に、このカードが「{card_name}」の効果でトラッシュされたとき、1回使える。\
              相手のポケモン全員に、それぞれダメカンを{n}個のせる。\
              （ダメカンをのせるのは「{card_name}」の効果のあと。）",
        build: |p, _| {
            let all = place(Target::Field(OPPONENT), Expr::Const(p.n(0)?));
            when_discarded_by(p, optional(YOU, all))
        },
    },
    Whole {
        key: "自分の番に、このカードが「{card_name}」の効果でトラッシュされたとき、1回使える。\
              相手は相手自身の手札を、{n}枚トラッシュする。\
              （トラッシュするのは「{card_name}」の効果のあと。）",
        build: |p, v| {
            let chosen = v.fresh()?;
            let discard = Effect::seq([
                Effect::ChooseCards {
                    chooser: OPPONENT,
                    from: hand_of(OPPONENT),
                    filter: CardFilter::Any,
                    selection: exactly(p.n(0)?),
                    store: chosen,
                },
                move_to(chosen, Destination::Discard),
            ]);
            let able = anything(hand_of(OPPONENT));
            when_discarded_by(p, Effect::when(able, optional(YOU, discard)))
        },
    },
    Whole {
        key: "このポケモンが、「{card_name}」の効果でトラッシュされたとき、\
              相手の山札を上から{n}枚トラッシュする。",
        build: |p, v| when_discarded_by(p, mill(OPPONENT, Expr::Const(p.n(0)?), v.fresh()?)),
    },
    // --- 手札で使う ---
    // 相手は、見たカードが何かを知らない（公式 Q&A のケララッパ）。
    Whole {
        key: "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、\
              このカードをロストゾーンに置く。相手の山札を上から{n}枚見て、もとにもどす。\
              そのカードがサポートの場合、のぞむなら、ロストゾーンに置く。",
        build: |p, v| {
            let (seen, lost) = (v.fresh()?, v.fresh()?);
            let supporter = CardFilter::Trainer(TrainerKind::Supporter);
            let look = Effect::seq([
                look_top(OPPONENT, p.n(0)?, seen),
                choose(CardSource::Chosen(seen), supporter, up_to(1), lost),
                move_to(lost, Destination::LostZone),
            ]);
            let usage = UseEffect::new(look).cost(UseCost::LoseThis);
            Ok(activated_in_hand(usage.when(anything(deck_of(OPPONENT)))))
        },
    },
    Whole {
        key: "自分の番に、このカードが手札にあり、自分のベンチに空きがあるなら、1回使える。\
              このカードを手札から直接バトル場に出す。その場合、バトルポケモンはベンチへもどす。",
        build: |_, _| {
            let nothing = Effect::Seq(Vec::new());
            Ok(activated_in_hand(
                UseEffect::new(nothing).cost(UseCost::ActiveThis),
            ))
        },
    },
    // エネルギーは枚数で数える（公式 Q&A の超ブーストエネルギー◇）。
    Whole {
        key: "自分の番に、このカードが手札にあり、自分の場に{type}エネルギーが合計{n}枚以上あるなら、\
              1回使える。このカードをベンチに出す。\
              その後、自分の場のポケモンについている{type}エネルギーを好きなだけ、このカードにつけ替える。",
        build: |p, v| {
            let energy = p.params.energy_type(0)?;
            if p.params.energy_type(1)? != energy {
                return Err(BuildError::Unsupported("タイプが違う"));
            }
            let energy = CardFilter::EnergyOf(energy);
            let attached = CardSource::Attached(Target::Field(YOU));
            let moving = v.fresh()?;
            let gather = Effect::seq([
                choose(attached, energy.clone(), Selection::AnyNumber, moving),
                Effect::AttachEnergy {
                    cards: moving,
                    to: Target::This,
                },
            ]);
            let enough = compare(matching(attached, energy), Cmp::Ge, p.n(0)?);
            let usage = UseEffect::new(gather).cost(UseCost::BenchThis);
            Ok(activated_in_hand(usage.when(enough)))
        },
    },
];

pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // --- 1 枚か、何枚か同時に使う ---
    Whole {
        key: "「{card_name}」は、{n}枚または{n}枚同時に使え、使った枚数によって効果が変わる。\
              ◆{n}枚使ったなら、自分の手札が{n}枚になるように、山札を引く。\
              ◆{n}枚同時に使ったなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。\
              （この効果は、{n}枚で1回はたらく。）",
        build: |p, v| {
            let numbers = [p.n(0)?, p.n(1)?, p.n(2)?, p.n(4)?, p.n(5)?];
            let draw = Effect::Draw {
                player: YOU,
                count: short_of(p.n(3)?),
            };
            one_or_together(numbers, UseEffect::new(draw), UseEffect::new(call_up(v)?))
        },
    },
    Whole {
        key: "「{card_name}」は、{n}枚または{n}枚同時に使え、使った枚数によって効果が変わる。\
              ◆{n}枚使ったなら、自分のバトルポケモンの特殊状態を1つ回復する。\
              ◆{n}枚同時に使ったなら、自分のバトルポケモンのHPを「{n}」回復し、特殊状態もすべて回復する。\
              （この効果は、{n}枚で1回はたらく。）",
        build: |p, _| {
            let numbers = [p.n(0)?, p.n(1)?, p.n(2)?, p.n(3)?, p.n(5)?];
            let target = Target::Active(YOU);
            let one = Effect::RecoverCondition {
                target,
                condition: None,
            };
            let every = Effect::seq([
                Effect::Heal {
                    target,
                    amount: Expr::Const(p.n(4)?),
                },
                Effect::RecoverConditions { target },
            ]);
            one_or_together(numbers, UseEffect::new(one), UseEffect::new(every))
        },
    },
    Whole {
        key: "「{card_name}」は、{n}枚または{n}枚同時に使え、使った枚数によって効果が変わる。\
              ◆{n}枚使ったなら、自分の山札を上から1枚見て、もとにもどす。\
              ◆{n}枚同時に使ったなら、自分のサイドを1枚とる。（この効果は、{n}枚で1回はたらく。）",
        build: |p, v| {
            let numbers = [p.n(0)?, p.n(1)?, p.n(2)?, p.n(3)?, p.n(4)?];
            let look = look_top(YOU, 1, v.fresh()?);
            let take = Effect::TakePrizes {
                player: YOU,
                count: 1,
            };
            one_or_together(numbers, UseEffect::new(look), UseEffect::new(take))
        },
    },
    // --- GX ワザをもう 1 回 ---
    // トラッシュできないスタジアムが出ているときも、まだ GX ワザを使っていないときも使える（公式 Q&A のユリーカ）。
    Whole {
        key: "このカードは、場にスタジアムが出ていなければ使えない。場に出ているスタジアムをトラッシュする。\
              この番、自分の「{card_name}」は、自分がすでにGXワザを使っていても、GXワザが使える。",
        build: |p, v| {
            let mut named = FieldFilter::new(Whose::Own, Position::Any);
            named.name = Some(p.params.card(0)?);
            let (again, _) = gx_again(named);
            let discard = discard_all(CardSource::Stadium, CardFilter::Any, v.fresh()?);
            Ok(UseEffect::new(Effect::seq([discard, again]))
                .when(anything(CardSource::Stadium))
                .into())
        },
    },
    // 追加のコストは、まだ GX ワザを使っていないときと、この番にもう使えるようになっているときは払えない（公式 Q&A の
    // カスミ&カンナ）。
    Whole {
        key: "自分の山札にある{type}エネルギーを{n}枚まで、相手に見せてから、手札に加える。\
              そして山札を切る。追加で、このカードを使うときに、自分の手札を{n}枚トラッシュしてよい。\
              その場合、この番、自分の{type}ポケモンは、自分がすでにGXワザを使っていても、GXワザが使える。",
        build: |p, v| {
            let (cost, found) = (v.fresh()?, v.fresh()?);
            let typed = FieldFilter::new(Whose::Own, Position::Any);
            let (again, already) = gx_again(typed.of_type(p.params.energy_type(1)?));
            let possible = Cond::And(vec![Cond::GxAttackUsed(YOU), Cond::Not(Box::new(already))]);
            let energy = CardFilter::EnergyOf(p.params.energy_type(0)?);
            let search = shuffled(Effect::seq([
                choose(own_deck(), energy, up_to(p.n(0)?), found),
                reveal_to(found, Destination::Hand),
            ]));
            let deck = anything(own_deck());
            Ok(UseEffect::new(Effect::seq([
                extra_cost(p.n(1)?, possible, cost),
                search,
                Effect::when(paid(cost), again),
            ]))
            .when(deck)
            .into())
        },
    },
];
