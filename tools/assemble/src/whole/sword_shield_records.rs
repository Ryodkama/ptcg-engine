//! ソード＆シールドのカードのうち、前の番に起きたことやコインの結果など、ほかのカードに無い記録や仕組みを使う
//! 効果文の全体の型（[`super`]、#314）。

use ptcg_cards::parts::{
    AttackText, TrainerText, activated_in_hand_once, also_damage_by, before_damage, bonus_damage,
    effects, passives, unprinted,
};
use ptcg_engine::{
    Ability, CardFilter, CardSource, CardZone, Cond, ContinuousEffect, DamageCondition,
    Destination, Duration, Effect, Expr, KnockOutCondition, Passive, PlayerSpec, PokemonAction,
    PokemonFilter, PokemonGroup, Recipients, Selection, Target, Trigger, TriggerWhen, UseEffect,
    Whose,
};

use super::Whole;
use super::decks::{draw, small};
use super::pool_attacks::move_to;
use crate::phrase::usage::heal_all;
use crate::phrase::{BuildError, choose_pokemon, indicator, mul};

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;
const HAND: CardSource = CardSource::Zone {
    player: YOU,
    zone: CardZone::Hand,
};

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "このポケモンがいるかぎり、このカードの持ち主とその手札は、相手が手札からサポートを出して使ったとき、\
              その効果を受けない。",
        build: |_, _| {
            let shield = ContinuousEffect::NoSupporterEffectsOnPlayer;
            let owner = Recipients::Players(Whose::Own);
            Ok(passives(vec![Passive::new(owner, shield)]))
        },
    },
    // 山札が無くても使える。もどしたこのカードを引く（公式 Q&A のナマコブシ）。
    Whole {
        key: "このカードが手札にあるなら、自分の番に1回使える。このカードを山札の下にもどす。\
              その後、自分の山札を{n}枚引く。\
              この番、すでに別の「{card_name}」を使っていたなら、この特性は使えない。",
        build: |p, v| {
            let card = v.fresh()?;
            let this = Effect::CollectCards {
                from: CardSource::ThisCard,
                filter: CardFilter::Any,
                store: card,
            };
            let back = Effect::seq([this, move_to(card, Destination::DeckBottom)]);
            let effect = back.and_then(draw(p.n(0)?));
            Ok(activated_in_hand_once(UseEffect::new(effect)))
        },
    },
];

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 使ったポケモンが「オトスパス」でなければ、効果は働かない（公式 Q&A のオトスパスとメタモン）。
    Whole {
        key: "このワザを受けたポケモンは、ワザを使うためのエネルギーが無色エネルギー{n}個ぶん多くなり、\
              にげられない。この効果は、この「{card_name}」がバトル場をはなれるまで続き、重ならない。",
        build: |p, _| {
            let more = i8::try_from(p.n(0)?);
            let more = more.map_err(|_| BuildError::Unsupported("個数が大きすぎる"))?;
            let given = [
                ContinuousEffect::AttackCost(more),
                ContinuousEffect::Cannot(PokemonAction::Retreat),
            ];
            let given = given.map(|effect| Effect::ApplyContinuous {
                target: Target::Active(OPPONENT),
                effect,
                duration: Duration::WhileUserActive,
            });
            let named = PokemonFilter::SameName(p.params.card(0)?);
            let user = Cond::Matches(Target::This, named);
            Ok(effects(Effect::when(user, Effect::seq(given))))
        },
    },
    Whole {
        key: "相手のベンチポケモン1匹に、{n}ダメージ。\
              前の相手の番に、そのポケモンがバトル場からにげていたなら、\
              このワザのダメージは「{n}」になる。［ベンチは弱点・抵抗力を計算しない。］",
        build: |p, v| {
            let (less, more) = (p.n(0)?, p.n(1)?);
            let added = more.checked_sub(less);
            let added = added.ok_or(BuildError::Unsupported("ダメージが減る"))?;
            let chosen = v.fresh()?;
            let bench = PokemonGroup::Bench(OPPONENT);
            let choose = choose_pokemon(bench, PokemonFilter::Any, 1, chosen);
            let retreated = Cond::RetreatedLastTurn(Target::Chosen(chosen));
            let added = mul(indicator(&retreated), added);
            let amount = Expr::Add(Box::new(Expr::Const(less)), Box::new(added));
            Ok(before_damage(choose)
                .and(also_damage_by(Target::Chosen(chosen), amount))
                .and(unprinted()))
        },
    },
    Whole {
        key: "前の相手の番に、相手のバトルポケモンが、ベンチからバトル場に出ていたなら、{n}ダメージ追加。",
        build: |p, _| {
            let moved = Cond::MovedFromBenchLastTurn(Target::Active(OPPONENT));
            Ok(bonus_damage(mul(indicator(&moved), p.n(0)?)))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    // ウラが何回出ても 1 回だけ引く（公式 Q&A のからぶりほけん）。
    Whole {
        key: "このカードをつけているポケモンがワザを使ったとき、ワザのダメージや効果で自分がコインを投げて\
              ウラが出たなら、自分の番の終わりに、自分の山札を{n}枚引く。",
        build: |p, _| {
            let tails = Cond::AttackCoinTails(Target::This);
            Ok(TrainerText::Triggers(vec![Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: Effect::when(tails, draw(p.n(0)?)),
            }]))
        },
    },
    Whole {
        key: "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、\
              そのポケモンがきぜつしたことで相手がとるサイドは、手札には加えず、トラッシュする。",
        build: |_, _| {
            let by_attack = KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);
            let discarded = ContinuousEffect::PrizesTakenDiscarded(by_attack);
            let passive = Passive::new(Recipients::This, discarded);
            Ok(TrainerText::Passives(vec![passive]))
        },
    },
    Whole {
        key: "「{card_name}」は、{n}枚または{n}枚同時に使え、使った枚数によって効果が変わる。\
              ◆{n}枚使ったなら、自分のバトルポケモンのHPを「{n}」回復する。\
              ◆{n}枚同時に使ったなら、自分のポケモン全員のHPを、すべて回復する。\
              （この効果は、{n}枚で1回はたらく。）",
        build: |p, _| {
            let numbers = [p.n(0)?, p.n(1)?, p.n(2)?, p.n(4)?, p.n(5)?];
            let copies = numbers[1];
            if numbers != [1, copies, 1, copies, copies] {
                return Err(BuildError::Unsupported("使う枚数が違う"));
            }
            let every = UseEffect::new(heal_all(Target::Field(YOU)));
            let one = UseEffect::new(Effect::Heal {
                target: Target::Active(YOU),
                amount: Expr::Const(p.n(3)?),
            });
            Ok(one
                .or_together(every.played_together(small(copies)?))
                .into())
        },
    },
    // サイドのオモテは、手札に加えるまで見られない。サイドをとったことにはならない（公式 Q&A のシャクヤ）。
    Whole {
        key: "自分のサイドを{n}枚まで選び、手札に加える。その後、手札から、加えた枚数ぶんのカードを選び、\
              ウラにしてサイドとして置く。",
        build: |p, v| {
            let (prizes, back) = (v.fresh()?, v.fresh()?);
            let take = Effect::seq([
                Effect::ChoosePrizes {
                    up_to: small(p.n(0)?)?,
                    store: prizes,
                },
                move_to(prizes, Destination::Hand),
            ]);
            let put = Effect::seq([
                Effect::ChooseCards {
                    chooser: YOU,
                    from: HAND,
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(Expr::Count(prizes)),
                    store: back,
                },
                Effect::PutInPrizes { cards: back },
            ]);
            Ok(UseEffect::new(take.and_then(put)).into())
        },
    },
];
