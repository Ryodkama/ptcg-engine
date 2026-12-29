//! スタンダードの M6a とプロモのカードの、効果文の全体の型（[`super`]）。

use ptcg_cards::parts::{
    AttackText, TrainerText, before_damage, effects, passives, times_damage, triggered,
};
use ptcg_engine::{
    Ability, CardFilter, CardSource, Cmp, Cond, ContinuousEffect, Destination, Effect, EnergyType,
    Expr, FieldFilter, Flips, Hp, Passive, PassiveCondition, PlayerSpec, PokemonFilter,
    PokemonGroup, Position, Recipients, Selection, Target, TrainerKind, Trigger, TriggerWhen,
    UseEffect, Whose,
};

use super::Whole;
use super::decks::{draw, place, search, small};
use super::pool_attacks::{attach, choose, when_heads};
use super::pool_trainers::when_damaged;
use crate::phrase::usage::heal_all;
use crate::phrase::{choose_pokemon, exactly, hand, mul, own_deck, up_to};
use crate::slot::name_part;

const YOU: PlayerSpec = PlayerSpec::You;
const OPPONENT: PlayerSpec = PlayerSpec::Opponent;

/// ワザの効果文の全体の型。
pub(crate) const ATTACKS: &[Whole<AttackText>] = &[
    // 1 回目がウラなら、山札は見ず、切らない（好きなカードを選ぶ同じ形のワザの公式 Q&A）。
    Whole {
        key: "ウラが出るまでコインを投げ、オモテの数ぶんまで、自分の山札から「基本{type}エネルギー」を選び、\
              このポケモンにつける。そして山札を切る。",
        build: |p, v| {
            let (coins, chosen) = (v.fresh()?, v.fresh()?);
            let basics = CardFilter::BasicEnergyOf(p.params.energy_type(0)?);
            let most = Selection::UpTo(Expr::Heads(coins));
            let search = Effect::seq([
                choose(own_deck(), basics, most, chosen),
                attach(chosen, Target::This),
                Effect::ShuffleDeck { player: YOU },
            ]);
            Ok(effects(when_heads(Flips::UntilTails, coins, search)))
        },
    },
    Whole {
        key: "自分の山札を上から{n}枚トラッシュし、その中からカードを1枚選び、相手に見せて、手札に加える。",
        build: |p, v| {
            let (discarded, taken) = (v.fresh()?, v.fresh()?);
            Ok(effects(Effect::seq([
                Effect::DiscardDeckTop {
                    player: YOU,
                    count: Expr::Const(p.n(0)?),
                    store: discarded,
                },
                choose(
                    CardSource::Chosen(discarded),
                    CardFilter::Any,
                    exactly(1),
                    taken,
                ),
                Effect::MoveCardsRevealed {
                    cards: taken,
                    to: Destination::Hand,
                },
            ])))
        },
    },
    // ちょうどこの枚数のときだけ。とったサイドも、手札といっしょに山札にもどす（公式 Q&A のサーフゴー
    // 「セレブレイト」）。
    Whole {
        key: "自分の手札が{n}枚なら、自分のサイドを{n}枚とる。その後、自分の手札をすべて山札にもどして切る。",
        build: |p, _| {
            let exact = Cond::Compare(hand(YOU), Cmp::Eq, Expr::Const(p.n(0)?));
            let take = Effect::TakePrizes {
                player: YOU,
                count: small(p.n(1)?)?,
            };
            let put_back = Effect::ShuffleHandIntoDeck { player: YOU };
            Ok(effects(Effect::when(exact, take.and_then(put_back))))
        },
    },
    // 場に出せない条件のあるポケモンと、山札の中ではポケモンでない化石は選べない（公式 Q&A のメタモン
    // 「どっきりへんしん」）。ウラなら、山札は見ない。
    Whole {
        key: "コインを1回投げオモテなら、自分の山札からポケモンを1枚選び、このポケモンと入れ替える\
              （ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。\
              入れ替えたなら、このカードは山札にもどす。そして山札を切る。",
        build: |_, v| {
            let (coin, card) = (v.fresh()?, v.fresh()?);
            let playable = CardFilter::Pokemon.and(CardFilter::CanBeBenched);
            let replace = Effect::seq([
                choose(own_deck(), playable, exactly(1), card),
                Effect::ReplaceCard {
                    card,
                    pokemon: Target::This,
                },
                Effect::ShuffleDeck { player: YOU },
            ]);
            let once = Flips::Times(Expr::Const(1));
            Ok(effects(when_heads(once, coin, replace)))
        },
    },
    // 特殊エネルギーは、どのタイプとして働いていても数えない。
    Whole {
        key: "自分のポケモン全員についている基本エネルギーのタイプの数×{n}ダメージ。",
        build: |p, v| {
            let attached = v.fresh()?;
            let collect = Effect::CollectCards {
                from: CardSource::Attached(Target::Field(YOU)),
                filter: CardFilter::BasicEnergy,
                store: attached,
            };
            Ok(before_damage(collect).and(times_damage(Expr::TypesOf(attached), p.n(0)?)))
        },
    },
    Whole {
        key: "最大HPが「{n}」の自分のベンチポケモンの数×{n}ダメージ。",
        build: |p, _| {
            let count = Expr::PokemonMatching {
                from: PokemonGroup::Bench(YOU),
                filter: PokemonFilter::MaxHpIs(Hp(p.n(0)?)),
            };
            Ok(times_damage(count, p.n(1)?))
        },
    },
    Whole {
        key: "このポケモンについている炎水雷エネルギーを1個ずつ選び、トラッシュする。",
        build: |_, v| {
            let types = vec![EnergyType::Fire, EnergyType::Water, EnergyType::Lightning];
            let each = Selection::OneOfEach(types);
            Ok(effects(Effect::discard_energy(
                Target::This,
                each,
                v.fresh()?,
            )))
        },
    },
    Whole {
        key: "自分の場の「{card_name}」の数ぶんコインを投げ、オモテの数×{n}枚ぶん、\
              相手の山札を上からトラッシュする。",
        build: |p, v| {
            let (coins, discarded) = (v.fresh()?, v.fresh()?);
            let named = Expr::PokemonMatching {
                from: PokemonGroup::Field(YOU),
                filter: PokemonFilter::SameName(p.params.card(0)?),
            };
            Ok(effects(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(named),
                    store: coins,
                },
                Effect::DiscardDeckTop {
                    player: OPPONENT,
                    count: mul(Expr::Heads(coins), p.n(0)?),
                    store: discarded,
                },
            ])))
        },
    },
];

/// 特性の効果文の全体の型。
pub(crate) const ABILITIES: &[Whole<Ability>] = &[
    Whole {
        key: "自分の場に「{card_name}」がいるなら、はたらく。\
              このポケモンがいるかぎり、おたがいのバトルポケモンの弱点は「×{n}」で計算する。",
        build: |p, _| {
            let partner = [Some(p.params.card(0)?), None, None, None];
            let active = Recipients::Field(FieldFilter::new(Whose::Both, Position::Active));
            let times = Passive::new(active, ContinuousEffect::WeaknessTimes(p.n(0)?));
            Ok(passives(vec![
                times.only_while(PassiveCondition::AllInPlay(partner)),
            ]))
        },
    },
    // 何匹いても、それぞれが働く（公式 Q&A のヨワシ「むれのはんげき」）。
    Whole {
        key: "このポケモンがいるかぎり、自分のバトル場の「{card_name}（『ポケモンex』をふくむ）」が、\
              相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを{n}個のせる。",
        build: |p, _| {
            let names = [p.params.card(0)?, p.params.ex_card(0)?];
            Ok(triggered(Trigger {
                when: TriggerWhen::OwnNamedDamagedInActiveByOpponent(names),
                effect: place(Target::AttackUser, Expr::Const(p.n(0)?)),
            }))
        },
    },
    Whole {
        key: "このポケモンがねむりのとき、ポケモンチェックで、このポケモンがねむりから回復しなかったなら、\
              このポケモンのHPを、すべて回復する。",
        build: |_, _| {
            Ok(triggered(Trigger {
                when: TriggerWhen::StayedAsleep,
                effect: heal_all(Target::This),
            }))
        },
    },
];

/// トレーナーズの効果文の全体の型。
pub(crate) const TRAINERS: &[Whole<TrainerText>] = &[
    Whole {
        key: "自分の山札から、名前に「ワザマシン」とつく「ポケモンのどうぐ」を{n}枚まで選び、\
              相手に見せて、手札に加える。そして山札を切る。",
        build: |p, v| {
            let machine = CardFilter::NameContains(name_part("ワザマシン")?);
            let filter = machine.and(CardFilter::Trainer(TrainerKind::Tool));
            Ok(UseEffect::new(search(filter, up_to(p.n(0)?), v)?).into())
        },
    },
    // HPがまんたんでも、特殊状態なら選べる（公式 Q&A のポケモンセンターのお姉さん）。
    Whole {
        key: "自分のポケモン1匹のHPを「{n}」回復し、特殊状態もすべて回復する。",
        build: |p, v| {
            let healed = v.fresh()?;
            let field = PokemonGroup::Field(YOU);
            let target = Target::Chosen(healed);
            Ok(UseEffect::new(Effect::seq([
                choose_pokemon(field, PokemonFilter::DamagedOrInCondition, 1, healed),
                Effect::Heal {
                    target,
                    amount: Expr::Const(p.n(0)?),
                },
                Effect::RecoverConditions { target },
            ]))
            .into())
        },
    },
    Whole {
        key: "このカードをつけているポケモンの弱点のタイプと、相手のバトルポケモンのタイプが同じなら、\
              このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、\
              自分の山札を{n}枚引く。",
        build: |p, _| {
            let same = Cond::WeakToTypeOf(Target::This, Target::Active(OPPONENT));
            Ok(when_damaged(same, draw(p.n(0)?)))
        },
    },
    // 紹介と「いいね！」は、場を変えない。
    Whole {
        key: "好きなポケモンを相手に紹介しながら、自分の山札を{n}枚引く。\
              相手は、好きな気持ちが伝わったなら、「いいね！」と言ってもよい。",
        build: |p, _| Ok(UseEffect::new(draw(p.n(0)?)).into()),
    },
    Whole {
        key: "コインを1回投げる。オモテなら「{n}」、ウラなら「{n}」、自分のバトルポケモンのHPを回復する。",
        build: |p, v| {
            let coin = v.fresh()?;
            let amount = Expr::Add(
                Box::new(mul(Expr::Heads(coin), p.n(0)?)),
                Box::new(mul(Expr::Tails(coin), p.n(1)?)),
            );
            Ok(UseEffect::new(Effect::seq([
                Effect::FlipCoins {
                    player: YOU,
                    flips: Flips::Times(Expr::Const(1)),
                    store: coin,
                },
                Effect::Heal {
                    target: Target::Active(YOU),
                    amount,
                },
            ]))
            .into())
        },
    },
];
