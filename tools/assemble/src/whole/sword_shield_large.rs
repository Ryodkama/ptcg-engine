//! ソード＆シールドのカードのうち、場や手札のほかで使うカードなど、大きな仕組みを使う効果文の全体の型
//! （[`super`]、#294）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_in_discard, activated_when, activated_when_drawn, effects,
    passives,
};
use ptcg_engine::{
    Ability, AbilityLimit, CardFilter, CardSource, Cmp, Cond, ContinuousEffect, DamageCondition,
    Destination, Duration, Effect, EnergyType, Expr, FieldFilter, Passive, PlayerSpec, Position,
    Recipients, Stage, Target, UseCost, UseEffect, Var, Whose,
};

use super::Whole;
use super::decks::{draw, small};
use super::pool_attacks::{attach, choose, move_to};
use crate::phrase::field::own_discard;
use crate::phrase::passive::at;
use crate::phrase::{at_least_one, continuous, exactly, hand, up_to};

const YOU: PlayerSpec = PlayerSpec::You;

/// このカードを `card` に入れる。
fn collect_this(card: Var) -> Effect {
    Effect::CollectCards {
        from: CardSource::ThisCard,
        filter: CardFilter::Any,
        store: card,
    }
}

/// このカードを `card` に入れて、自分のベンチに出し、`then` を行う。ベンチに空きが無ければ使えない。
pub(super) fn bench_this(card: Var, then: impl IntoIterator<Item = Effect>) -> UseEffect {
    let bench = [collect_this(card), move_to(card, Destination::Bench)];
    UseEffect::new(Effect::seq(bench.into_iter().chain(then)))
        .when(at_least_one(Expr::BenchRoom(YOU)))
}

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "このカードがトラッシュにあるなら、自分の番に1回使える。このカードをベンチに出す。\
              その後、このポケモンにダメカンを{n}個のせる。",
        build: |p, v| {
            let card = v.fresh()?;
            let place = Effect::PlaceDamageCounters {
                target: Target::Chosen(card),
                count: Expr::Const(p.n(0)?),
            };
            Ok(activated_in_discard(bench_this(card, [place])))
        },
    },
    // トラッシュに基本エネルギーが無くても使える（公式 Q&A のホウオウV）。
    Whole {
        key: "このカードがトラッシュにあるなら、自分の番に1回使えて、使ったなら、自分の番は終わる。\
              このカードをベンチに出す。その後、自分のトラッシュから基本エネルギーを{n}枚まで選び、\
              このポケモンにつける。",
        build: |p, v| {
            let (card, energies) = (v.fresh()?, v.fresh()?);
            let most = up_to(p.n(0)?);
            let revive = [
                choose(own_discard(), CardFilter::BasicEnergy, most, energies),
                attach(energies, Target::Chosen(card)),
                Effect::EndTurn,
            ];
            Ok(activated_in_discard(bench_this(card, revive)))
        },
    },
    // 山札が無くても使え、引かないことは選べない（公式 Q&A のエンペルト）。
    Whole {
        key: "自分の番に、このカードがトラッシュにあり、自分の手札が1枚もないなら、1回使える。\
              このカードをベンチに出す。その後、自分の山札を{n}枚引く。",
        build: |p, v| {
            let usage = bench_this(v.fresh()?, [draw(p.n(0)?)]);
            let empty = Cond::Compare(hand(YOU), Cmp::Eq, Expr::Const(0));
            let both = Cond::And(vec![usage.condition.clone(), empty]);
            Ok(activated_in_discard(usage.when(both)))
        },
    },
    Whole {
        key: "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。\
              このカードを、自分の手札にもどす。",
        build: |_, v| {
            let card = v.fresh()?;
            let back = Effect::seq([collect_this(card), move_to(card, Destination::Hand)]);
            Ok(activated_in_discard(UseEffect::new(back)))
        },
    },
    Whole {
        key: "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、\
              手札に加える前に1回使える。このカードを自分のベンチに出す。",
        build: |_, v| Ok(activated_when_drawn(bench_this(v.fresh()?, []))),
    },
    Whole {
        key: "自分の番のはじめに、山札からこのカードを引いたとき、自分のベンチに空きがあるなら、\
              手札に加える前に1回使える。このカードを自分のベンチに出す。その後、自分の山札を{n}枚引く。",
        build: |p, v| {
            let draws = draw(p.n(0)?);
            Ok(activated_when_drawn(bench_this(v.fresh()?, [draws])))
        },
    },
    // 場に出せないポケモンも選べ、使ったことになる（公式 Q&A のイルカマンex）。
    Whole {
        key: "自分の番に1回使える。自分のトラッシュから1進化ポケモン（「{card_name}」をのぞく）を1枚選ぶ。\
              その後、このポケモンと、ついているすべてのカードを、トラッシュし、\
              このポケモンがいた場所に、選んだポケモンを出す。",
        build: |p, v| {
            let chosen = v.fresh()?;
            let other = CardFilter::Not(Box::new(CardFilter::SameName(p.params.card(0)?)));
            let stage1 = CardFilter::PokemonOfStage(Stage::Stage1).and(other);
            let found = Expr::CardsMatching {
                from: own_discard(),
                filter: stage1.clone(),
            };
            let change = Effect::seq([
                choose(own_discard(), stage1, exactly(1), chosen),
                Effect::PutInPlaceOf {
                    card: chosen,
                    pokemon: Target::This,
                },
            ]);
            let usage = UseEffect::new(change).when(at_least_one(found));
            Ok(activated_when(AbilityLimit::OncePerTurn, usage))
        },
    },
    // エネルギーを選ぶことはできる（公式 Q&A のホーホーとクラッシュハンマー）。
    Whole {
        key: "このポケモンがいるかぎり、自分のベンチポケモンについている基本エネルギーは、\
              相手のグッズまたはサポートによる、トラッシュする効果を受けない。",
        build: |_, _| {
            let keeps = ContinuousEffect::KeepsEnergies {
                basic_only: true,
                returning: false,
            };
            Ok(passives(vec![own_field(Position::Bench, keeps)]))
        },
    },
    // どうぐの効果では、手札にもどせる（公式 Q&A のヨクバリスといかついメット）。
    Whole {
        key: "このポケモンがいるかぎり、自分のポケモンについているエネルギーは、\
              相手のグッズまたはサポートによる、トラッシュする効果と手札や山札にもどす効果を受けない。",
        build: |_, _| {
            let keeps = ContinuousEffect::KeepsEnergies {
                basic_only: false,
                returning: true,
            };
            Ok(passives(vec![own_field(Position::Any, keeps)]))
        },
    },
    Whole {
        key: "このポケモンがバトル場にいるかぎり、相手の手札にあるサポートの効果は、\
              すべて「自分の山札を{n}枚引く。」になる。",
        build: |p, _| {
            let draws = ContinuousEffect::SupportersOnlyDraw(small(p.n(0)?)?);
            let theirs = Recipients::Players(Whose::Opponent);
            Ok(passives(vec![
                Passive::new(theirs, draws).only_while(at(Position::Active)),
            ]))
        },
    },
];

fn own_field(position: Position, effect: ContinuousEffect) -> Passive {
    let own = FieldFilter::new(Whose::Own, position);
    Passive::new(Recipients::Field(own), effect)
}

/// 闘ポケモンのように、タイプ `of_type` の自分のポケモン全員。
fn own_field_of(of_type: EnergyType) -> Recipients {
    Recipients::Field(FieldFilter {
        pokemon_type: Some(of_type),
        ..FieldFilter::new(Whose::Own, Position::Any)
    })
}

/// 相手とジャンケンをし、勝ったなら `then` を行う。
fn when_won(won: Var, then: Effect) -> Effect {
    Effect::seq([
        Effect::PlayRockPaperScissors { store: won },
        Effect::If {
            cond: at_least_one(Expr::Count(won)),
            then: Box::new(then),
            otherwise: None,
        },
    ])
}

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[Whole {
    key: "相手プレイヤーとジャンケンをし、自分が勝ったなら、次の相手の番、\
          このポケモンはワザのダメージや効果を受けない。",
    build: |_, v| {
        let guarded = [
            ContinuousEffect::NoAttackDamage(DamageCondition::Always),
            ContinuousEffect::NoAttackEffects(DamageCondition::Always),
        ]
        .map(|guard| continuous(Target::This, guard, Duration::OpponentsNextTurn));
        Ok(effects(when_won(v.fresh()?, Effect::seq(guarded))))
    },
}];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // 自分の場に闘ポケモンがいなくても使える（公式 Q&A のザクロ）。
    Whole {
        key: "この番、自分の{type}ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+{n}」される。\
              自分の番に、自分の手札（「{card_name}」をのぞく）を{n}枚トラッシュするなら、\
              この「{card_name}」を自分のトラッシュから、相手に見せて、手札に加える。\
              （この効果は、自分の番に使えるサポートの枚数にふくまない。）",
        build: |p, v| {
            let this = p.params.card(0)?;
            let stronger = Effect::ApplyContinuousToPlayer {
                player: YOU,
                recipients: own_field_of(p.params.energy_type(0)?),
                effect: ContinuousEffect::DamageToOpponentsActive(p.params.signed(0)?),
                duration: Duration::ThisTurn,
                per: None,
            };
            let card = v.fresh()?;
            let to = Destination::Hand;
            let back = [
                collect_this(card),
                Effect::MoveCardsRevealed { cards: card, to },
            ];
            let others = CardFilter::Not(Box::new(CardFilter::SameName(this)));
            // {n} の 0 番目はダメージ。
            let count = small(p.n(1)?)?;
            Ok(TrainerText::UseAndFromDiscard {
                played: Box::new(UseEffect::new(stronger)),
                in_discard: Box::new(UseEffect::new(Effect::seq(back)).cost(
                    UseCost::DiscardFromHand {
                        filter: others,
                        count,
                    },
                )),
            })
        },
    },
    Whole {
        key: "このカードは、自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に使う。\
              自分の山札を{n}枚引く。",
        build: |p, _| {
            let usage = UseEffect::new(draw(p.n(0)?));
            Ok(TrainerText::WhenDrawn(Box::new(usage)))
        },
    },
    Whole {
        key: "このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。\
              自分の山札からポケモンを{n}枚選び、ベンチに出す。そして山札を切る。",
        build: |p, v| {
            let (count, bench) = (exactly(p.n(0)?), Destination::Bench);
            let search = Effect::search_deck(CardFilter::Pokemon, count, bench, v.fresh()?);
            let usage = UseEffect::new(search);
            Ok(TrainerText::WhenTakenAsPrize(Box::new(usage)))
        },
    },
    // 山札が 2 枚でも、ジャンケンをする（公式 Q&A のダンペイ）。
    Whole {
        key: "自分の山札を{n}枚引く。相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに{n}枚引く。",
        build: |p, v| {
            let more = when_won(v.fresh()?, draw(p.n(1)?));
            let usage = UseEffect::new(Effect::seq([draw(p.n(0)?), more]));
            Ok(TrainerText::Use(Box::new(usage)))
        },
    },
];
