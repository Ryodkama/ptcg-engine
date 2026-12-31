//! 効果を持つ試験用のカードで無作為な対戦を回し、panic、不変条件の違反、打ち切りが無いかを確かめる
//! （#91、M2 の完了確認）。
//!
//! カードは M2 の仕組み（トレーナーズ、特性、トリガー、特殊状態、選ぶ効果、きぜつの効果、継続効果）を
//! 一通り使う。大量に回すときは、無視したテストを `cargo test --release -p ptcg-engine
//! many_random_games -- --ignored` で動かす。対戦の数は環境変数 `PTCG_RANDOM_GAMES` で変えられる。

use std::sync::Arc;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};

use crate::applied::Duration;
use crate::catalog::{
    AbilityHolder, AbilityLimit, AttackLender, CardCatalog, CardTag, ConditionImmunity,
    ContinuousEffect, CounterChange, CounterCondition, DamageCondition, DeclaredWhen, EnergyType,
    FieldFilter, KnockOutCondition, MovedPokemon, Passive, PassiveCondition, PokemonAction,
    Position, Provides, Recipients, ReflipLimit, SpecialEnergyDef, Stage, TrainerKind, Trigger,
    TriggerPokemon, TriggerWhen, UseCost, UseEffect, UseFrom, Whose,
};
use crate::condition::SpecialCondition;
use crate::config::{GameConfig, RuleSet};
use crate::damage::DamageSpec;
use crate::decision::{Outcome, StepResult};
use crate::effect::{
    AttackSource, CardFilter, CardSource, CardZone, Cmp, Cond, Destination, Effect, EvolveTiming,
    Expr, Flips, PlayerSpec, PokemonFilter, PokemonGroup, Selection, Target, Var,
};
use crate::ids::{AttackIndex, CardId};
use crate::state::GameState;
use crate::testing::{TestCatalog, TestPokemon};

const V0: Var = Var(0);
const V1: Var = Var(1);
const V2: Var = Var(2);

/// 炎のたねポケモン。コインでオモテならマヒ、2 つ目のワザはどく。
const EMBER: CardId = CardId(1);
/// [`EMBER`] から進化する。ワザのダメージを受けたとき、相手のバトルポケモンにダメカンを 1 個のせる。
/// ワザは自分のエネルギーを 1 枚トラッシュする。
const BLAZE: CardId = CardId(2);
/// 番に 1 回、山札を 1 枚引く特性。ワザは相手のポケモンを 1 匹選んでダメカンを 2 個のせる。
const SCOUT: CardId = CardId(3);
/// 相手のワザの効果を受けず、マヒにならない。ワザはこんらんにし、相手が選んで入れ替えさせる。
const WARD: CardId = CardId(4);
/// きぜつしたとき、相手のバトルポケモンにダメカンを 2 個のせる。とられるサイドは 1 枚少ない。
/// ワザはねむりにし、のぞむなら自分のダメカンを 3 個取り除く。
const MARTYR: CardId = CardId(5);
/// ポケモンチェックのたびに 10 回復し、自分の番の終わりに相手のバトルポケモンにダメカンを 1 個のせる。
/// ベンチに出したとき 1 回、山札の基本エネルギーを 1 枚このポケモンにつけられる。
const TENDER: CardId = CardId(6);
/// 相手のグッズ・サポートの効果を受けない。ワザはやけどにし、次の相手の番にダメージを受けたら
/// 相手にダメカンをのせるリスナーをかける。
const GUARD: CardId = CardId(7);
/// [`SCOUT`] から進化する。HP がまんたんならワザのダメージできぜつしない。ワザは 1 つを選ぶ。
const KEEPER: CardId = CardId(8);
/// このポケモンにエネルギーをつけるたび、相手のベンチに 1 匹ずつコインを投げ、オモテならダメカンを
/// 1 個。ワザはベンチにもダメージ。
const SPARK: CardId = CardId(9);
/// ワザを 2 回続けて使え、ベンチポケモンのワザも使える。バトル場に出たとき、山札を 1 枚引ける。ワザは
/// 相手のバトルポケモンのワザを使う。
const MIMIC: CardId = CardId(10);
/// ベンチにもどったとき、[`DIVER`] と入れ替えられる。ワザは自分を入れ替える。
const SWIMMER: CardId = CardId(11);
/// [`SWIMMER`] から進化するが、入れ替える効果でしか場に出せない。
const DIVER: CardId = CardId(12);
/// 最後の相手の番に受けたワザのダメージぶん、ダメージが増える。ワザは、相手のワザを 1 つ使えなくする。テラスタルに
/// きぜつさせられると、とられるサイドが 1 枚少ない。
const AVENGER: CardId = CardId(13);
/// [`EMBER`] から進化するテラスタル。対戦準備でバトル場に出してよい。
const STARTER: CardId = CardId(14);
/// いるかぎり、自分のポケモン全員は「ポケモンのどうぐ」を 2 枚までつけられる。ワザは自分を手札にもどす。
const HOARDER: CardId = CardId(15);
/// 相手がとるサイドを、ロストゾーンに置かせる。自分のロストゾーンに 4 枚以上あれば、ワザのエネルギーがいらない。
/// きぜつしたら手札にもどす。ワザは、相手のエネルギーを 1 枚ロストゾーンに置き、自分もロストゾーンに置く。
const DRIFTER: CardId = CardId(25);

const ENERGY: CardId = CardId(20);
const WATER_ENERGY: CardId = CardId(22);
const PSYCHIC_ENERGY: CardId = CardId(23);
const LIGHTNING_ENERGY: CardId = CardId(24);
/// デッキの残りを埋める基本エネルギー。どのポケモンのワザも使えるように、4 つのタイプを入れる。
const ENERGIES: [CardId; 4] = [ENERGY, WATER_ENERGY, PSYCHIC_ENERGY, LIGHTNING_ENERGY];
/// 【無】2 個ぶんの特殊エネルギー。
const DOUBLE: CardId = CardId(21);

/// 山札を 2 枚引く。
const DRAW_ITEM: CardId = CardId(30);
/// 自分の場のポケモンを 1 匹選び、30 回復する。
const HEAL_ITEM: CardId = CardId(31);
/// 山札のたねポケモンを 2 枚までベンチに出す。
const NEST_ITEM: CardId = CardId(32);
/// 相手のベンチポケモンを選び、バトルポケモンと入れ替える。
const GUST_ITEM: CardId = CardId(33);
/// 自分のポケモンのダメカンを 2 個、相手のバトルポケモンにのせ替える。
const MOVE_ITEM: CardId = CardId(34);
/// 手札を 1 枚トラッシュし、その後、山札を 3 枚引く。
const RESEARCH: CardId = CardId(35);
/// 自分のバトルポケモンをベンチポケモンと入れ替える。手札を 1 枚トラッシュしなければ使えない。
const SWITCH_SUPPORTER: CardId = CardId(36);
/// 山札の上から 4 枚を見て、基本エネルギーを 1 枚手札に加える。
const LOOK_ITEM: CardId = CardId(37);
/// 相手は、手札が 3 枚になるようにトラッシュする。
const HAND_LIMIT: CardId = CardId(38);
/// 相手は、手札のトレーナーズを 1 枚トラッシュする。相手の手札は見えないので、あるかは使うまで分からない。
const DISRUPT_ITEM: CardId = CardId(39);
/// 場のポケモン全員のにげるためのエネルギーが 1 個少なくなる。
pub(crate) const STADIUM: CardId = CardId(40);
/// おたがいのベンチは 3 匹まで。
const NARROW: CardId = CardId(42);
/// 場のポケモンを 1 匹退化させ、はがしたカードを手札にもどす。
const DEVOLVE_ITEM: CardId = CardId(43);
/// 自分のサイドを、山札のカードと入れ替える。
const PRIZE_ITEM: CardId = CardId(44);
/// たねポケモンをベンチに出すたび、ダメカンを 1 個のせる。
const THORNS: CardId = CardId(45);
/// おたがいのベンチは 8 匹まで。無作為なデッキには入れない。
pub(crate) const WIDE: CardId = CardId(46);
/// 最大 HP が 30 多くなり、どくでのせるダメカンが 1 個多くなる。
const TOOL: CardId = CardId(41);

/// 山札を 3 枚引き、番の終わりに、手札が 5 枚以上ならすべてトラッシュする。
const BINGE: CardId = CardId(47);
/// 2 枚同時に使い、自分のたねポケモンを、トラッシュのたねポケモンと入れ替える。
const PAIR_ITEM: CardId = CardId(48);
/// 相手の山札をトラッシュするワザと、相手の効果で山札からトラッシュされたときに働く特性を持つ。
const BURR: CardId = CardId(16);
/// 手札からトラッシュして、自分の山札の上のカードを見られる。ベンチに出したとき、相手の手札のエネルギーを
/// 相手のポケモンにつけられる。
const PEEPER: CardId = CardId(17);
/// ワザのコインを投げなおせるどうぐ。
const RETRY_TOOL: CardId = CardId(49);
/// 相手のサイドを 1 枚、自分だけが見る。
const PEEK_ITEM: CardId = CardId(50);
/// 相手のサイドを 1 枚オモテにし、相手の手札のカードと入れ替えてよい。
const MEDDLE_ITEM: CardId = CardId(51);
/// 2 枚を組み合わせて 1 枚として出すスタジアム。おたがいのベンチは 4 匹まで。
pub(crate) const HALVES: [CardId; 2] = [CardId(52), CardId(53)];
/// サイドをとったとき、手札に加える前にベンチに出し、コインがオモテなら、さらに 1 枚とる。
/// 相手のグッズ・サポートの効果で、トレーナーズを山札にもどせなくする。ワザは相手のコインをウラにする。
const LUCKY: CardId = CardId(18);
/// ベンチからもワザを使え、手札からの進化を止める。ねむりで投げるコインは 2 回。
const SNIPER: CardId = CardId(19);
/// 自分のサイドを見て、1 枚をこのカードと入れ替えて手札に加え、サイドを切る。
const PRIZE_BALL: CardId = CardId(54);

/// 手札のポケモンの名前だけを伝え、相手が HP を外せば 1 枚引く。
const QUIZ_ITEM: CardId = CardId(55);
/// 手札を 1 枚ロストゾーンに置いて使い、おたがいの山札の上から 1 枚ずつもロストゾーンに置く。
const LOSE_ITEM: CardId = CardId(56);
/// きぜつしたポケモンを、ロストゾーンに置く。
const LOST_STADIUM: CardId = CardId(57);

/// トラッシュにあるか、番のはじめに引いたとき、ベンチに出せる。ワザはジャンケンに勝つとダメカンを増やす。
const RISER: CardId = CardId(26);
/// 自分のポケモンのエネルギーを相手のグッズとサポートから守り、相手の手札のサポートを、引くだけの効果に変える。
const GAOLER: CardId = CardId(27);
/// 番のはじめに引いたら、山札を 1 枚引けるグッズ。
const GOLD_ITEM: CardId = CardId(58);
/// 山札を 1 枚引くサポート。トラッシュにあるなら、手札を 1 枚トラッシュして、手札に加えられる。
const MANTLE: CardId = CardId(59);
/// ジャンケンをし、勝ったなら 2 枚引く。
const DUEL_ITEM: CardId = CardId(60);
/// 相手の場のエネルギーを 1 個、トラッシュする。
const HAMMER_ITEM: CardId = CardId(61);

/// トラッシュのポケモンを、自分のいた場所に出す。
const CHANGER: CardId = CardId(28);
/// サイドからとったとき、山札のポケモンをベンチに出せるグッズ。
const DREAM_ITEM: CardId = CardId(62);
/// サイドからとったとき、自分のポケモンにつけられるエネルギー。
const TREASURE: CardId = CardId(63);

/// 手札から山札にもどして 1 枚引ける。サポートの効果を、持ち主と手札が受けない。ワザは、前の番に
/// にげたかバトル場に出た相手に、ダメカンを増やす。
pub(crate) const HIDER: CardId = CardId(29);
/// ワザは、このポケモンがバトル場にいるあいだ、相手のワザのエネルギーを増やし、にげられなくする。
const CLINGER: CardId = CardId(67);
/// ワザのコインにウラが出たら、番の終わりに 2 枚引くどうぐ。
const MISS_TOOL: CardId = CardId(68);
/// ワザのダメージできぜつしたら、相手がとるサイドを、トラッシュさせるどうぐ。
const SMOKE_TOOL: CardId = CardId(69);
/// 自分のサイドを 2 枚まで手札に加え、同じ枚数の手札をサイドに置く。
const PRIZE_SUPPORTER: CardId = CardId(64);
/// 1 枚なら 1 枚引き、2 枚同時に使ったら 3 枚引く。
const ONE_OR_TWO_ITEM: CardId = CardId(65);
/// 手札から、ほかの手札を 1 枚トラッシュしてつける特殊エネルギー。
const COSTLY: CardId = CardId(66);

/// 基本エネルギーをつけると、同じタイプの進化先へ山札から進化できる。手札からなら、どの 1 進化にも進化できる。
const SPROUT: CardId = CardId(70);
/// [`SPROUT`] から進化する水ポケモン。出したばかりでも進化でき、ワザは相手を退化させ、トラッシュから進化する。
const VINE: CardId = CardId(71);
/// 3 つのタイプとして働き、場からトラッシュされるときに手札にもどるエネルギー。
const RECYCLED: CardId = CardId(72);
/// 自分のサイドをすべて山札にもどして置き直し、相手のトラッシュと山札のカードを相手のサイドに置く。
const PILE_SUPPORTER: CardId = CardId(73);
/// [`SCOUT`] の BREAK進化。起動の特性とワザを引きつぐ。ワザは次の自分の番に使えない。
const BREAK_SCOUT: CardId = CardId(74);
/// [`BLAZE`] の BREAK進化。待ち受ける特性とワザを引きつぎ、ワザを 2 回続けて使える。
const BREAK_BLAZE: CardId = CardId(75);
/// 上下の向きを選んで出すスタジアム。上側のベンチは 3 匹までで、下側のポケモンのワザは弱い。
const SIDED: CardId = CardId(76);
/// [`BENT`] に進化する前に、相手にダメカンをのせられる。
const SPOON: CardId = CardId(77);
/// [`SPOON`] から進化する。ワザは、相手の場と手札とトラッシュの特性をなくす。
const BENT: CardId = CardId(78);
/// おたがいの、かかっているワザの効果をなくす。
const RANGER: CardId = CardId(79);

/// 回す対戦の材料にするポケモン、トレーナーズ、特殊エネルギー。
const POOL: [CardId; 74] = [
    EMBER,
    BLAZE,
    SCOUT,
    WARD,
    MARTYR,
    TENDER,
    GUARD,
    KEEPER,
    SPARK,
    MIMIC,
    SWIMMER,
    DIVER,
    DOUBLE,
    DRAW_ITEM,
    HEAL_ITEM,
    NEST_ITEM,
    GUST_ITEM,
    MOVE_ITEM,
    RESEARCH,
    SWITCH_SUPPORTER,
    LOOK_ITEM,
    HAND_LIMIT,
    DISRUPT_ITEM,
    STADIUM,
    TOOL,
    AVENGER,
    STARTER,
    NARROW,
    DEVOLVE_ITEM,
    PRIZE_ITEM,
    THORNS,
    BINGE,
    HOARDER,
    PAIR_ITEM,
    BURR,
    PEEPER,
    RETRY_TOOL,
    PEEK_ITEM,
    MEDDLE_ITEM,
    HALVES[0],
    HALVES[1],
    LUCKY,
    SNIPER,
    PRIZE_BALL,
    QUIZ_ITEM,
    DRIFTER,
    LOSE_ITEM,
    LOST_STADIUM,
    RISER,
    GAOLER,
    GOLD_ITEM,
    MANTLE,
    DUEL_ITEM,
    HAMMER_ITEM,
    CHANGER,
    DREAM_ITEM,
    TREASURE,
    HIDER,
    CLINGER,
    MISS_TOOL,
    SMOKE_TOOL,
    PRIZE_SUPPORTER,
    ONE_OR_TWO_ITEM,
    COSTLY,
    SPROUT,
    VINE,
    RECYCLED,
    PILE_SUPPORTER,
    BREAK_SCOUT,
    BREAK_BLAZE,
    SIDED,
    SPOON,
    BENT,
    RANGER,
];
const BASICS: [CardId; 21] = [
    EMBER, SCOUT, WARD, MARTYR, TENDER, GUARD, SPARK, MIMIC, SWIMMER, HOARDER, BURR, LUCKY, SNIPER,
    DRIFTER, RISER, GAOLER, CHANGER, HIDER, CLINGER, SPROUT, SPOON,
];

fn counters_on(target: Target, count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(count),
    }
}

fn opponent_active() -> Target {
    Target::Active(PlayerSpec::Opponent)
}

fn own(zone: CardZone) -> CardSource {
    CardSource::Zone {
        player: PlayerSpec::You,
        zone,
    }
}

fn discard_from_hand() -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Hand),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ])
}

fn draw(count: u16) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(count),
    }
}

fn pokemon() -> Vec<(CardId, TestPokemon)> {
    use EnergyType::{Colorless, Fire, Lightning, Psychic, Water};
    use SpecialCondition::{Asleep, Burned, Confused, Paralyzed, Poisoned};
    let mon = |energy_type, hp| TestPokemon::basic(energy_type, hp).retreat(1);
    let paralyze_on_heads = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V0,
        },
        Effect::when(
            Cond::heads(V0),
            Effect::apply_condition(opponent_active(), Paralyzed),
        ),
    ]);
    let strike_back = Trigger {
        when: TriggerWhen::Damaged,
        effect: counters_on(opponent_active(), 1),
    };
    vec![
        (
            EMBER,
            mon(Fire, 70)
                .weak_to(Water, 2)
                .attack(&[Fire], 20)
                .effect(paralyze_on_heads)
                .attack(&[Fire, Colorless], 30)
                .effect(Effect::apply_condition(opponent_active(), Poisoned)),
        ),
        (
            BLAZE,
            mon(Fire, 120)
                .evolves_from(Stage::Stage1, EMBER)
                .retreat(2)
                .trigger(strike_back.when, strike_back.effect.clone())
                .attack(&[Fire, Fire], 80)
                .effect(Effect::seq([
                    Effect::ChooseCards {
                        chooser: PlayerSpec::You,
                        from: CardSource::Attached(Target::This),
                        filter: CardFilter::Any,
                        selection: Selection::Exactly(Expr::Const(1)),
                        store: V0,
                    },
                    Effect::MoveCards {
                        cards: V0,
                        to: Destination::Discard,
                    },
                ])),
        ),
        (
            SCOUT,
            mon(Colorless, 80)
                .activated_ability("ドロー", AbilityLimit::OncePerTurn, UseEffect::new(draw(1)))
                .attack(&[Colorless], 10)
                .effect(Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::Opponent),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(Expr::Const(1)),
                        store: V0,
                    },
                    counters_on(Target::Chosen(V0), 2),
                ])),
        ),
        (
            WARD,
            mon(Psychic, 60)
                .resists(Fire, 30)
                .ability([
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoAttackEffects(DamageCondition::OpponentsPokemon),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoCondition(ConditionImmunity::Only(Paralyzed)),
                    ),
                ])
                .attack(&[Psychic], 10)
                .effect(Effect::seq([
                    Effect::apply_condition(opponent_active(), Confused),
                    Effect::switch_opponent_active(V1),
                ])),
        ),
        (
            MARTYR,
            mon(Water, 90)
                .weak_to(Lightning, 2)
                .ability([Passive::new(
                    Recipients::This,
                    ContinuousEffect::PrizesTaken {
                        amount: -1,
                        when: KnockOutCondition::Any,
                    },
                )])
                .trigger(
                    TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::Any,
                    },
                    counters_on(opponent_active(), 2),
                )
                .attack(&[Water], 20)
                .effect(Effect::seq([
                    Effect::ApplyCondition {
                        target: opponent_active(),
                        condition: Asleep,
                        counters: Some(2),
                    },
                    Effect::Optional {
                        chooser: PlayerSpec::You,
                        effect: Box::new(Effect::Heal {
                            target: Target::This,
                            amount: Expr::Const(30),
                        }),
                    },
                ])),
        ),
        (
            TENDER,
            mon(Water, 70)
                .trigger(
                    TriggerWhen::Checkup,
                    Effect::Heal {
                        target: Target::This,
                        amount: Expr::Const(10),
                    },
                )
                .trigger(
                    TriggerWhen::EndOfTurn(Whose::Own),
                    counters_on(opponent_active(), 1),
                )
                .declared(
                    DeclaredWhen::PlayedToBench,
                    Effect::seq([
                        Effect::ChooseCards {
                            chooser: PlayerSpec::You,
                            from: own(CardZone::Deck),
                            filter: CardFilter::BasicEnergy,
                            selection: Selection::UpTo(Expr::Const(1)),
                            store: V0,
                        },
                        Effect::AttachEnergy {
                            cards: V0,
                            to: Target::This,
                        },
                        Effect::ShuffleDeck {
                            player: PlayerSpec::You,
                        },
                    ]),
                )
                .attack(&[Colorless, Colorless], 40),
        ),
        (
            GUARD,
            mon(Fire, 100)
                .ability([
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoTrainerEffects(TrainerKind::Item),
                    ),
                    Passive::new(
                        Recipients::This,
                        ContinuousEffect::NoTrainerEffects(TrainerKind::Supporter),
                    ),
                ])
                .attack(&[Fire, Colorless], 30)
                .effect(Effect::seq([
                    Effect::apply_condition(opponent_active(), Burned),
                    Effect::Listen {
                        target: Target::This,
                        trigger: Box::new(Trigger {
                            when: TriggerWhen::Damaged,
                            effect: counters_on(opponent_active(), 2),
                        }),
                        duration: Duration::OpponentsNextTurn,
                    },
                ])),
        ),
        (
            KEEPER,
            mon(Colorless, 110)
                .evolves_from(Stage::Stage1, SCOUT)
                .ability([Passive::new(
                    Recipients::This,
                    ContinuousEffect::SurviveAttack {
                        full_hp: true,
                        when: DamageCondition::OpponentsPokemon,
                    },
                )])
                .attack(&[Colorless, Colorless], 50)
                .effect(Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        draw(2),
                        Effect::search_deck(
                            CardFilter::BasicPokemon,
                            Selection::UpTo(Expr::Const(1)),
                            Destination::Bench,
                            V0,
                        ),
                        Effect::flip_coin_for_each(
                            PlayerSpec::You,
                            PokemonGroup::Bench(PlayerSpec::Opponent),
                            V0,
                            V1,
                        )
                        .and_then(counters_on(Target::Chosen(V1), 1)),
                        discard_from_opponent(),
                    ],
                }),
        ),
        (
            SPARK,
            mon(Lightning, 60)
                .trigger(
                    TriggerWhen::EnergyAttached(TriggerPokemon::This),
                    Effect::seq([
                        Effect::flip_coin_for_each(
                            PlayerSpec::You,
                            PokemonGroup::Bench(PlayerSpec::Opponent),
                            V0,
                            V1,
                        ),
                        counters_on(Target::Chosen(V1), 1),
                    ]),
                )
                .attack(&[Lightning], 10)
                .damage([
                    crate::damage::DamageSpec::new(opponent_active(), Expr::Const(10)),
                    crate::damage::DamageSpec::new(
                        Target::Bench(PlayerSpec::Opponent),
                        Expr::Const(10),
                    ),
                ]),
        ),
    ]
}

fn change_basic() -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Discard),
            filter: CardFilter::BasicPokemon,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::OfStage(Stage::Basic),
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::ReplaceCard {
            card: V0,
            pokemon: Target::Chosen(V1),
        },
    ])
}

/// ほかのポケモンのワザを使う、2 回続けて使う、場の出入りで使える特性のポケモン。
fn moving_pokemon() -> [(CardId, TestPokemon); 3] {
    use EnergyType::{Colorless, Water};
    let mon = |energy_type, hp| TestPokemon::basic(energy_type, hp).retreat(1);
    let copy = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: V1,
        },
        Effect::UseAttack(V1),
    ]);
    let replace = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Deck),
            filter: CardFilter::SameName(DIVER),
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ReplaceCard {
            card: V0,
            pokemon: Target::This,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
    ]);
    let this = |effect| Passive::new(Recipients::This, effect);
    [
        (
            MIMIC,
            mon(Colorless, 80)
                .ability([
                    this(ContinuousEffect::AttackTwice { own_only: false }),
                    this(ContinuousEffect::UseAttacksOf(AttackLender::OwnBench)),
                ])
                .declared(DeclaredWhen::MovedToActive(MovedPokemon::This), draw(1))
                .attack_without_damage(&[Colorless])
                .effect(copy),
        ),
        (
            SWIMMER,
            mon(Water, 80)
                .declared(DeclaredWhen::MovedToBench, replace)
                .attack(&[Colorless], 10)
                .effect(Effect::switch_own_active(V0)),
        ),
        (
            DIVER,
            mon(Water, 150)
                .evolves_from(Stage::Stage1, SWIMMER)
                .enters_only_by_replacing()
                .attack(&[Water], 60),
        ),
    ]
}

/// 受けたダメージ、退化、対戦準備についての効果のポケモン。
fn later_pokemon() -> [(CardId, TestPokemon); 6] {
    use EnergyType::{Colorless, Fire};
    let forbid = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: V1,
        },
        Effect::ForbidAttack {
            target: opponent_active(),
            attack: V1,
            others: false,
            duration: Duration::OpponentsNextTurn,
        },
    ]);
    let damage = Expr::Mul(
        Box::new(Expr::AttackDamageTaken(Target::This)),
        Box::new(Expr::Const(10)),
    );
    let hit = Expr::Holds(Box::new(Cond::DamagedInActive(Target::This)));
    let more = Expr::Mul(Box::new(hit), Box::new(Expr::Const(10)));
    let damage = Expr::Add(Box::new(damage), Box::new(more));
    let fewer_prizes = Passive::new(
        Recipients::This,
        ContinuousEffect::PrizesTaken {
            amount: -1,
            when: KnockOutCondition::AttackDamageFromOpponentsWithTag(CardTag::Terastal),
        },
    );
    [
        (
            AVENGER,
            TestPokemon::basic(Colorless, 130)
                .retreat(1)
                .prizes(2)
                .ability([fewer_prizes])
                .attack(&[Colorless], 10)
                .effect(Effect::seq([
                    Effect::Damage(DamageSpec::new(opponent_active(), damage)),
                    forbid,
                ])),
        ),
        (
            STARTER,
            TestPokemon::basic(Fire, 120)
                .evolves_from(Stage::Stage1, EMBER)
                .tags([CardTag::Terastal])
                .active_in_setup()
                .attack(&[Colorless], 60),
        ),
        (
            PEEPER,
            TestPokemon::basic(Colorless, 60)
                .retreat(1)
                .activated_in_hand("のぞき見", look_at_own_top())
                .declared(DeclaredWhen::PlayedToBench, attach_from_opponents_hand())
                .attack(&[Colorless], 20),
        ),
        (
            HOARDER,
            TestPokemon::basic(Colorless, 70)
                .retreat(1)
                .ability([Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Own, Position::Any)),
                    ContinuousEffect::ToolCapacity(2),
                )])
                .attack(&[Colorless], 10)
                .effect(Effect::ReturnToHand {
                    target: Target::This,
                }),
        ),
        (
            BURR,
            TestPokemon::basic(Colorless, 90)
                .retreat(1)
                .trigger(TriggerWhen::DiscardedFromDeckByOpponent, mill(3))
                .attack(&[Colorless], 20)
                .effect(mill(2)),
        ),
        (DRIFTER, drifter()),
    ]
}

fn drifter() -> TestPokemon {
    let opponents = Recipients::Players(Whose::Opponent);
    let back = ContinuousEffect::KnockedOutToHand(KnockOutCondition::Any);
    let free = Passive::new(Recipients::This, ContinuousEffect::NoAttackCost);
    TestPokemon::basic(EnergyType::Psychic, 90)
        .retreat(1)
        .ability([Passive::new(opponents, ContinuousEffect::PrizesToLostZone)])
        .ability([Passive::new(Recipients::This, back)])
        .ability([free.only_while(PassiveCondition::OwnLostZoneAtLeast(4))])
        .attack(&[EnergyType::Psychic, EnergyType::Colorless], 60)
        .effect(Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(opponent_active()),
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::LostZone,
            },
            Effect::LosePokemon {
                target: Target::This,
                card_only: false,
            },
        ]))
}

/// このカードを `to` に移す。
fn this_to(to: Destination) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from: CardSource::ThisCard,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards { cards: V0, to },
    ])
}

/// ジャンケンをし、勝ったなら `then` を行う。
fn duel(then: Effect) -> Effect {
    let won = Cond::Compare(Expr::Count(V0), Cmp::Ge, Expr::Const(1));
    Effect::PlayRockPaperScissors { store: V0 }.and_then(Effect::when(won, then))
}

/// トラッシュのカード、引いたカード、相手のグッズとサポート、ジャンケンについてのポケモン（#294、#313）。
fn outside_pokemon() -> [(CardId, TestPokemon); 3] {
    use EnergyType::{Colorless, Lightning};
    let room = Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, Expr::Const(1));
    let rise = || UseEffect::new(this_to(Destination::Bench)).when(room.clone());
    let keeps = ContinuousEffect::KeepsEnergies {
        basic_only: false,
        returning: true,
    };
    let change = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Discard),
            filter: CardFilter::Pokemon,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::PutInPlaceOf {
            card: V0,
            pokemon: Target::This,
        },
    ]);
    let own = FieldFilter::new(Whose::Own, Position::Any);
    let only_draw = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::SupportersOnlyDraw(2),
    );
    [
        (
            RISER,
            TestPokemon::basic(Lightning, 70)
                .retreat(1)
                .activated_from("うかぶ", UseFrom::Discard, rise())
                .activated_from("出る", UseFrom::Drawn, rise())
                .attack(&[Colorless], 20)
                .effect(duel(counters_on(opponent_active(), 3))),
        ),
        (
            GAOLER,
            TestPokemon::basic(Colorless, 100)
                .retreat(1)
                .ability([Passive::new(Recipients::Field(own), keeps)])
                .ability([only_draw])
                .attack(&[Colorless, Colorless], 40),
        ),
        (
            CHANGER,
            TestPokemon::basic(Colorless, 80)
                .retreat(1)
                .activated_ability("へんげ", AbilityLimit::OncePerTurn, UseEffect::new(change))
                .attack(&[Colorless], 20),
        ),
    ]
}

/// 山札のポケモンを 1 枚、ベンチに出す。
fn dream() -> Effect {
    let one = Selection::Exactly(Expr::Const(1));
    Effect::search_deck(CardFilter::Pokemon, one, Destination::Bench, V0)
}

fn treasure() -> SpecialEnergyDef {
    SpecialEnergyDef {
        attachable_as_prize: true,
        ..SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1)
    }
}

/// 前の番の記録と、使ったポケモンがいるあいだの効果についてのポケモン（#314）。
fn recording_pokemon() -> [(CardId, TestPokemon); 2] {
    use EnergyType::{Colorless, Water};
    let shield = Passive::new(
        Recipients::Players(Whose::Own),
        ContinuousEffect::NoSupporterEffectsOnPlayer,
    );
    let back = this_to(Destination::DeckBottom).and_then(draw(1));
    let left = Cond::RetreatedLastTurn(Target::Bench(PlayerSpec::Opponent));
    let came = Cond::MovedFromBenchLastTurn(opponent_active());
    let while_here = |effect| Effect::ApplyContinuous {
        target: opponent_active(),
        effect,
        duration: Duration::WhileUserActive,
    };
    [
        (
            HIDER,
            TestPokemon::basic(Colorless, 80)
                .retreat(1)
                .ability([shield])
                .activated_in_hand_once("もどる", UseEffect::new(back))
                .attack(&[Colorless], 20)
                .effect(Effect::seq([
                    Effect::when(left, counters_on(opponent_active(), 2)),
                    Effect::when(came, counters_on(opponent_active(), 3)),
                ])),
        ),
        (
            CLINGER,
            TestPokemon::basic(Water, 120)
                .retreat(2)
                .attack(&[Colorless], 10)
                .effect(Effect::seq([
                    while_here(ContinuousEffect::AttackCost(1)),
                    while_here(ContinuousEffect::Cannot(PokemonAction::Retreat)),
                ])),
        ),
    ]
}

/// 進化のしかたを変えるポケモン（#344）。
fn growing_pokemon() -> [(CardId, TestPokemon); 2] {
    use EnergyType::{Colorless, Grass, Water};
    let evolve = |from, filter| {
        let evolve = Effect::seq([
            Effect::CollectPokemon {
                target: Target::This,
                store: V2,
            },
            Effect::Evolve {
                card: V1,
                pokemon: V2,
            },
        ]);
        let chosen = Cond::Compare(Expr::Count(V1), Cmp::Ge, Expr::Const(1));
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: own(from),
                filter,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V1,
            },
            Effect::when(chosen, evolve),
        ])
    };
    let next = CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime);
    let same_type = next.clone().and(CardFilter::PokemonOfTypeAmong(V0));
    let shuffle = Effect::ShuffleDeck {
        player: PlayerSpec::You,
    };
    let anything = Passive::new(
        Recipients::This,
        ContinuousEffect::EvolvesFromHandInto(Stage::Stage1),
    );
    let quick = Passive::new(Recipients::This, ContinuousEffect::EvolveOnEnteredTurnToAny);
    let peel = Effect::Devolve {
        target: opponent_active(),
        to: Destination::Hand,
    };
    let evolved = Cond::HasPreEvolution(opponent_active());
    [
        (
            SPROUT,
            TestPokemon::basic(Grass, 70)
                .retreat(1)
                .ability([anything])
                .declared(
                    DeclaredWhen::BasicEnergyAttached(V0),
                    Effect::seq([evolve(CardZone::Deck, same_type), shuffle]),
                )
                .attack(&[Colorless], 10)
                .effect(evolve(CardZone::Discard, next)),
        ),
        (
            VINE,
            TestPokemon::basic(Water, 110)
                .evolves_from(Stage::Stage1, SPROUT)
                .retreat(2)
                .ability([quick])
                .attack(&[Colorless, Colorless], 40)
                .effect(Effect::when(evolved, peel)),
        ),
    ]
}

/// BREAK進化ポケモン（#331）。
fn break_pokemon() -> [(CardId, TestPokemon); 2] {
    use EnergyType::{Colorless, Fire};
    let twice = ContinuousEffect::AttackTwice { own_only: true };
    let breaks = |from, hp| {
        TestPokemon::basic(Fire, hp)
            .evolves_from(Stage::Break, from)
            .tags([CardTag::Break, CardTag::RuleBox])
    };
    [
        (
            BREAK_SCOUT,
            breaks(SCOUT, 110)
                .attack(&[Colorless], 40)
                .effect(Effect::ApplyContinuous {
                    target: Target::This,
                    effect: ContinuousEffect::CannotUseAttack(AttackIndex(0)),
                    duration: Duration::OwnNextTurn,
                }),
        ),
        (
            BREAK_BLAZE,
            breaks(BLAZE, 160)
                .ability([Passive::new(Recipients::This, twice)])
                .attack(&[Fire], 20),
        ),
    ]
}

/// 進化する前に働く特性と、どこにあるポケモンの特性もなくすワザ（#346）。
fn bending_pokemon() -> [(CardId, TestPokemon); 2] {
    use EnergyType::{Colorless, Psychic};
    let negate = |recipients, effect| Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::Opponent,
        recipients,
        effect,
        duration: Duration::UntilEndOfOpponentsNextTurn,
        per: None,
    };
    let field = Recipients::Field(FieldFilter::new(Whose::Own, Position::Any));
    let outside = ContinuousEffect::NegateAbilitiesOutOfPlay(AbilityHolder::Any);
    [
        (
            SPOON,
            TestPokemon::basic(Psychic, 70)
                .retreat(1)
                .before_evolving("まげる", BENT, counters_on(opponent_active(), 3))
                .attack(&[Colorless], 10)
                .usable_asleep(),
        ),
        (
            BENT,
            TestPokemon::basic(Psychic, 120)
                .evolves_from(Stage::Stage1, SPOON)
                .retreat(1)
                .attack(&[Colorless, Colorless], 40)
                .effect(Effect::seq([
                    negate(field, ContinuousEffect::NegateAbilities),
                    negate(Recipients::Players(Whose::Own), outside),
                ])),
        ),
    ]
}

/// 自分のサイドを置き直し、相手のサイドを、相手のトラッシュと山札から 1 枚ずつ増やす。
fn pile_prizes() -> UseEffect {
    let (you, opponent) = (PlayerSpec::You, PlayerSpec::Opponent);
    UseEffect::new(Effect::seq([
        Effect::SetNumber {
            value: Expr::PrizesRemaining(you),
            store: V0,
        },
        Effect::CollectPrizes {
            player: you,
            store: V1,
        },
        Effect::MoveCards {
            cards: V1,
            to: Destination::DeckTop,
        },
        Effect::ShuffleDeck { player: you },
        Effect::PutDeckTopInPrizes {
            player: you,
            count: Expr::Count(V0),
        },
        Effect::ChooseCards {
            chooser: you,
            from: CardSource::Zone {
                player: opponent,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V2,
        },
        Effect::PutInPrizes { cards: V2 },
        Effect::PutDeckTopInPrizes {
            player: opponent,
            count: Expr::Const(1),
        },
    ]))
}

/// 自分のサイドを 2 枚まで手札に加え、同じ枚数の手札をサイドに置く。
fn exchange_prizes() -> UseEffect {
    UseEffect::new(Effect::seq([
        Effect::ChoosePrizes {
            up_to: 2,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Hand),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Count(V0)),
            store: V1,
        },
        Effect::PutInPrizes { cards: V1 },
    ]))
}

/// 相手の場のポケモンを 1 匹選び、そのエネルギーを 1 枚トラッシュする。
fn hammer() -> Effect {
    Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Attached(Target::Chosen(V0)),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::MoveCards {
            cards: V1,
            to: Destination::Discard,
        },
    ])
}

/// サイド、ベンチからのワザ、コインについての効果のポケモン。
fn prize_pokemon() -> [(CardId, TestPokemon); 2] {
    use EnergyType::{Colorless, Fire};
    let bench = this_to(Destination::Bench);
    let choose = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::You,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::ChoosesNextCoin,
        duration: Duration::ThisTurn,
        per: None,
    };
    let more = Effect::seq([
        choose,
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V1,
        },
        Effect::when(
            Cond::heads(V1),
            Effect::TakePrizes {
                player: PlayerSpec::You,
                count: 1,
            },
        ),
    ]);
    let room = Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Ge, Expr::Const(1));
    let bonus = UseEffect::new(bench.and_then(more)).when(room);
    let keeps = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::KeepsTrainersInDiscard,
    );
    let tails = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::Opponent,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::CoinsAreTails,
        duration: Duration::OpponentsNextTurn,
        per: None,
    };
    let sleeper = Passive::new(Recipients::This, ContinuousEffect::SleepCoins(2));
    [
        (
            LUCKY,
            TestPokemon::basic(Colorless, 110)
                .retreat(1)
                .ability([keeps])
                .activated_from("ボーナス", UseFrom::Prize, bonus)
                .attack(&[Colorless], 20)
                .effect(tails),
        ),
        (
            SNIPER,
            TestPokemon::basic(Fire, 90)
                .retreat(1)
                .ability([sleeper])
                .attack(&[Fire], 30)
                .usable_from_bench()
                .effect(Effect::ApplyContinuous {
                    target: opponent_active(),
                    effect: ContinuousEffect::CannotEvolveByHand,
                    duration: Duration::OpponentsNextTurn,
                }),
        ),
    ]
}

/// 自分のサイドを見て、1 枚まで選び、このカードと入れ替えて、サイドを切る。
fn swap_with_prize() -> UseEffect {
    let found = Cond::Compare(Expr::Count(V1), Cmp::Ge, Expr::Const(1));
    let swap = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Playing,
            filter: CardFilter::Any,
            store: V2,
        },
        Effect::Reveal { cards: V1 },
        Effect::SwapPrize {
            prize: V1,
            card: V2,
        },
    ]);
    UseEffect::new(Effect::seq([
        Effect::LookAtPrizes {
            player: PlayerSpec::You,
            store: V0,
        },
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Chosen(V0),
            filter: CardFilter::Any,
            selection: Selection::UpTo(Expr::Const(1)),
            store: V1,
        },
        Effect::when(found, swap),
        Effect::ShufflePrizes {
            player: PlayerSpec::You,
        },
    ]))
}

/// 相手の山札を上から `count` 枚トラッシュする。
fn mill(count: u16) -> Effect {
    Effect::DiscardDeckTop {
        player: PlayerSpec::Opponent,
        count: Expr::Const(count),
        store: V0,
    }
}

/// 相手の手札 1 枚（オモテを見ない）、相手のバトルポケモンのどうぐ、スタジアムをトラッシュし、
/// このポケモンの特殊状態を回復する。
fn discard_from_opponent() -> Effect {
    let collect = |from| Effect::CollectCards {
        from,
        filter: CardFilter::Any,
        store: V0,
    };
    let discard = || Effect::MoveCards {
        cards: V0,
        to: Destination::Discard,
    };
    Effect::seq([
        Effect::PickUnseen {
            player: PlayerSpec::Opponent,
            count: Expr::Const(1),
            store: V0,
        },
        discard(),
        collect(CardSource::Tools(opponent_active())),
        discard(),
        collect(CardSource::Stadium),
        discard(),
        Effect::RecoverConditions {
            target: Target::This,
        },
    ])
}

/// 相手が、相手自身の手札の `filter` のカードを `count` 枚トラッシュする。
fn opponent_discards(filter: CardFilter, count: Expr) -> UseEffect {
    UseEffect::new(Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::Opponent,
            from: CardSource::Zone {
                player: PlayerSpec::Opponent,
                zone: CardZone::Hand,
            },
            filter,
            selection: Selection::Exactly(count),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ]))
}

/// 番の終わりに、手札が 5 枚以上ならすべてトラッシュする。
fn lose_large_hand() -> Effect {
    let discard = Effect::seq([
        Effect::CollectCards {
            from: own(CardZone::Hand),
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ]);
    let hand = Expr::CardsIn {
        player: PlayerSpec::You,
        zone: CardZone::Hand,
    };
    Effect::ListenForYou {
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: Effect::when(Cond::Compare(hand, Cmp::Ge, Expr::Const(5)), discard),
        }),
        duration: Duration::ThisTurn,
    }
}

pub(crate) fn catalog() -> Arc<dyn CardCatalog> {
    test_cards(&[]).build()
}

/// `prism_stars` のカードを、◇（プリズムスター）にしたカード。
fn test_cards(prism_stars: &[CardId]) -> TestCatalog {
    let mut catalog = TestCatalog::new();
    let pokemon = pokemon().into_iter().chain(moving_pokemon());
    for (id, pokemon) in pokemon
        .chain(later_pokemon())
        .chain(prize_pokemon())
        .chain(outside_pokemon())
        .chain(recording_pokemon())
        .chain(growing_pokemon())
        .chain(break_pokemon())
        .chain(bending_pokemon())
    {
        let pokemon = if prism_stars.contains(&id) {
            pokemon.tags([CardTag::PrismStar])
        } else {
            pokemon
        };
        catalog = catalog.add_pokemon(id, pokemon);
    }
    for &card in prism_stars {
        catalog = catalog.tagged(card, [CardTag::PrismStar]);
    }
    let cost_one = UseCost::DiscardFromHand {
        filter: CardFilter::Any,
        count: 1,
    };
    let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
    catalog
        .add_energy(ENERGY, EnergyType::Fire)
        .add_energy(WATER_ENERGY, EnergyType::Water)
        .add_energy(PSYCHIC_ENERGY, EnergyType::Psychic)
        .add_energy(LIGHTNING_ENERGY, EnergyType::Lightning)
        .add_special_energy(DOUBLE, Provides::Type(EnergyType::Colorless), 2)
        .add_special_energy_def(TREASURE, treasure())
        .add_prize_item(DREAM_ITEM, UseEffect::new(dream()))
        .add_item(DRAW_ITEM, UseEffect::new(draw(2)))
        .add_item(
            HEAL_ITEM,
            UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::Heal {
                    target: Target::Chosen(V0),
                    amount: Expr::Const(30),
                },
            ])),
        )
        .add_item(
            NEST_ITEM,
            UseEffect::new(Effect::search_deck(
                CardFilter::BasicPokemon,
                Selection::UpTo(Expr::Const(2)),
                Destination::Bench,
                V0,
            )),
        )
        .add_item(GUST_ITEM, UseEffect::new(Effect::gust_opponent(V0)))
        .add_item(
            MOVE_ITEM,
            UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Damaged,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(V0),
                    count: Expr::Const(2),
                    store: V1,
                },
                Effect::PlaceDamageCounters {
                    target: opponent_active(),
                    count: Expr::Count(V1),
                },
            ])),
        )
        .add_supporter(
            RESEARCH,
            UseEffect::new(discard_from_hand().and_then(draw(3))),
        )
        .add_supporter(
            SWITCH_SUPPORTER,
            UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::Switch {
                    player: PlayerSpec::You,
                    with: V0,
                    receiver: crate::effect::SwitchReceiver::Benched,
                },
            ]))
            .cost(cost_one),
        )
        .add_item(
            LOOK_ITEM,
            UseEffect::new(Effect::look_and_take(
                Expr::Const(4),
                CardFilter::BasicEnergy,
                Selection::UpTo(Expr::Const(1)),
                Destination::Hand,
                V0,
                V1,
            )),
        )
        .add_supporter(
            HAND_LIMIT,
            opponent_discards(
                CardFilter::Any,
                Expr::Sub(
                    Box::new(Expr::CardsIn {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    }),
                    Box::new(Expr::Const(3)),
                ),
            ),
        )
        .add_item(
            DISRUPT_ITEM,
            opponent_discards(CardFilter::AnyTrainer, Expr::Const(1)),
        )
        .add_stadium(
            STADIUM,
            [Passive::new(everyone, ContinuousEffect::RetreatCost(-1))],
        )
        .add_stadium(
            NARROW,
            [Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::BenchCapacity(3),
            )],
        )
        .add_paired_stadium(
            HALVES,
            [Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::BenchCapacity(4),
            )],
        )
        .add_stadium(
            WIDE,
            [Passive::new(
                Recipients::Players(Whose::Both),
                ContinuousEffect::BenchCapacity(8),
            )],
        )
        .add_stadium_trigger(
            THORNS,
            TriggerWhen::BasicPutOnBench { except: None },
            counters_on(Target::EventPokemon, 1),
        )
        .add_item(
            DEVOLVE_ITEM,
            UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::BothFields,
                    filter: PokemonFilter::Evolved,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::Devolve {
                    target: Target::Chosen(V0),
                    to: Destination::Hand,
                },
            ])),
        )
        .add_item(
            PRIZE_ITEM,
            UseEffect::new(Effect::ReplacePrizes {
                player: PlayerSpec::You,
            }),
        )
        .add_item(
            LOSE_ITEM,
            UseEffect::new(Effect::seq([PlayerSpec::You, PlayerSpec::Opponent].map(
                |player| Effect::LoseDeckTop {
                    player,
                    count: Expr::Const(1),
                    store: V0,
                },
            )))
            .cost(UseCost::LoseFromHand { count: 1 }),
        )
        .add_stadium(
            LOST_STADIUM,
            [Passive::new(
                everyone,
                ContinuousEffect::KnockedOutToLostZone,
            )],
        )
        .add_item(BINGE, UseEffect::new(draw(3).and_then(lose_large_hand())))
        .add_item(PAIR_ITEM, UseEffect::new(change_basic()).played_together(2))
        .add_item(PRIZE_BALL, swap_with_prize())
        .add_item(PEEK_ITEM, UseEffect::new(show_prize(false)))
        .add_item(
            MEDDLE_ITEM,
            UseEffect::new(show_prize(true).and_then(Effect::seq([
                Effect::PickUnseen {
                    player: PlayerSpec::Opponent,
                    count: Expr::Const(1),
                    store: V1,
                },
                Effect::Reveal { cards: V1 },
                Effect::Optional {
                    chooser: PlayerSpec::You,
                    effect: Box::new(Effect::SwapPrize {
                        prize: V0,
                        card: V1,
                    }),
                },
            ]))),
        )
        .add_item(QUIZ_ITEM, UseEffect::new(quiz()))
        .add_drawn_item(GOLD_ITEM, UseEffect::new(draw(1)))
        .add_supporter(MANTLE, UseEffect::new(draw(1)))
        .used_from(
            MANTLE,
            UseFrom::Discard,
            UseEffect::new(this_to(Destination::Hand)).cost(UseCost::DiscardFromHand {
                filter: CardFilter::Not(Box::new(CardFilter::SameName(MANTLE))),
                count: 1,
            }),
        )
        .add_item(DUEL_ITEM, UseEffect::new(duel(draw(2))))
        .add_item(HAMMER_ITEM, UseEffect::new(hammer()))
        .add_supporter(PRIZE_SUPPORTER, exchange_prizes())
        .add_item(
            ONE_OR_TWO_ITEM,
            UseEffect::new(draw(1)).or_together(UseEffect::new(draw(3)).played_together(2)),
        )
        .add_special_energy_def(
            COSTLY,
            SpecialEnergyDef {
                hand_cost: 1,
                ..SpecialEnergyDef::new(Provides::AllTypes, 1)
            },
        )
        .add_special_energy_def(
            RECYCLED,
            SpecialEnergyDef {
                returned_when_discarded: true,
                ..SpecialEnergyDef::new(
                    Provides::OfAnyType([
                        Some(EnergyType::Fire),
                        Some(EnergyType::Water),
                        Some(EnergyType::Psychic),
                        None,
                    ]),
                    1,
                )
            },
        )
        .add_supporter(PILE_SUPPORTER, pile_prizes())
        .add_sided_stadium(
            SIDED,
            [
                Passive::new(
                    Recipients::Players(Whose::Own),
                    ContinuousEffect::BenchCapacity(3),
                ),
                Passive::new(
                    Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
                    ContinuousEffect::DamageDealt {
                        amount: -20,
                        when: DamageCondition::Always,
                    },
                ),
            ],
        )
        .add_item(
            RANGER,
            UseEffect::new(Effect::seq(
                [PlayerSpec::You, PlayerSpec::Opponent]
                    .map(|player| Effect::EndAttackEffects { player }),
            )),
        )
        .add_tool_trigger(
            MISS_TOOL,
            TriggerWhen::EndOfTurn(Whose::Own),
            Effect::when(Cond::AttackCoinTails(Target::This), draw(2)),
        )
        .add_tool(
            SMOKE_TOOL,
            [Passive::new(
                Recipients::This,
                ContinuousEffect::PrizesTakenDiscarded(KnockOutCondition::AttackDamage(
                    DamageCondition::OpponentsPokemon,
                )),
            )],
        )
        .add_tool(
            RETRY_TOOL,
            [Passive::new(
                Recipients::This,
                ContinuousEffect::ReflipAttackCoins {
                    limit: ReflipLimit::EachCard,
                    any_player: false,
                },
            )],
        )
        .add_tool(
            TOOL,
            [
                Passive::new(Recipients::This, ContinuousEffect::MaxHp(30)),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::ConditionCounters {
                        condition: CounterCondition::Poisoned,
                        change: CounterChange::More(1),
                    },
                ),
                Passive::new(
                    Recipients::This,
                    ContinuousEffect::Cannot(PokemonAction::Retreat),
                ),
            ],
        )
}

/// 手札のポケモンを 1 枚選んで名前だけを伝え、相手が HP を外せば 1 枚引く。
fn quiz() -> Effect {
    let at_least_one = |var| Cond::Compare(Expr::Count(var), Cmp::Ge, Expr::Const(1));
    let ask = Effect::seq([
        Effect::TellName { card: V0 },
        Effect::AnswerHp {
            chooser: PlayerSpec::Opponent,
            card: V0,
            store: V1,
        },
        Effect::Reveal { cards: V0 },
        Effect::If {
            cond: at_least_one(V1),
            then: Box::new(Effect::Seq(Vec::new())),
            otherwise: Some(Box::new(draw(1))),
        },
    ]);
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Hand),
            filter: CardFilter::Pokemon,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::when(at_least_one(V0), ask),
    ])
}

/// 自分の山札を上から 1 枚見る。
fn look_at_own_top() -> UseEffect {
    UseEffect::new(Effect::LookAtDeckTop {
        player: PlayerSpec::You,
        count: Expr::Const(1),
        store: V0,
    })
}

/// 相手の手札のエネルギーを 1 枚選び、相手のポケモンにつける。
fn attach_from_opponents_hand() -> Effect {
    let choose = Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: CardSource::Zone {
            player: PlayerSpec::Opponent,
            zone: CardZone::Hand,
        },
        filter: CardFilter::BasicEnergy,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    };
    let receiver = Effect::ChooseReceiver {
        energy: V0,
        from: PokemonGroup::Field(PlayerSpec::Opponent),
        filter: PokemonFilter::Any,
        store: V1,
    };
    let attach = Effect::AttachEnergy {
        cards: V0,
        to: Target::Chosen(V1),
    };
    let found = Cond::Compare(Expr::Count(V0), Cmp::Ge, Expr::Const(1));
    Effect::seq([choose, Effect::when(found, Effect::seq([receiver, attach]))])
}

/// 相手のウラのサイドを 1 枚選び、見るか、オモテにする。
fn show_prize(face_up: bool) -> Effect {
    Effect::seq([
        Effect::ChooseFaceDownPrize {
            player: PlayerSpec::Opponent,
            store: V0,
        },
        Effect::ShowPrize { prize: V0, face_up },
    ])
}

/// 60 枚のデッキ。たねポケモンを必ず入れ、ほかは材料から無作為に選び、残りを 4 つのタイプの
/// 基本エネルギーにする。
pub(crate) fn deck(rng: &mut ChaCha8Rng) -> Vec<CardId> {
    let below = |rng: &mut ChaCha8Rng, n: usize| {
        usize::try_from(rng.next_u64() % u64::try_from(n).unwrap()).unwrap()
    };
    let mut deck = vec![BASICS[below(rng, BASICS.len())]; 4];
    while deck.len() < 36 {
        let card = POOL[below(rng, POOL.len())];
        if deck.iter().filter(|&&c| c == card).count() < 4 {
            deck.push(card);
        }
    }
    let mut energies = ENERGIES.iter().cycle();
    while deck.len() < 60 {
        deck.extend(energies.next());
    }
    deck
}

/// 1 対戦の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Win(crate::ids::PlayerId),
    Draw,
}

/// `index` 番の対戦を、無作為な選択で終わりまで進める。判断のたびに不変条件を確かめ、ときどき状態を
/// 保存して読み込み直してから続ける。失敗なら理由を返す。
fn play(
    catalog: &Arc<dyn CardCatalog>,
    rules: RuleSet,
    seed: u64,
    index: u64,
) -> Result<(End, u32), String> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ index.rotate_left(17));
    let decks = [deck(&mut rng), deck(&mut rng)];
    let mut game_seed = [0; 32];
    rng.fill_bytes(&mut game_seed);
    let config = GameConfig {
        max_decisions: Some(20_000),
        rules,
        ..GameConfig::default()
    };
    let mut state = GameState::new(Arc::clone(catalog), decks, game_seed)
        .map_err(|e| format!("始められない {e:?}"))?
        .with_config(config);
    let mut decisions = 0_u32;
    loop {
        let result = state.step();
        let decision = match result {
            StepResult::Decision(decision) => decision,
            StepResult::Finished(Outcome::Win(player)) => return Ok((End::Win(player), decisions)),
            StepResult::Finished(Outcome::Draw) => return Ok((End::Draw, decisions)),
            StepResult::Finished(Outcome::Aborted(reason)) => {
                return Err(format!("打ち切り {reason:?}（判断 {decisions}）"));
            }
            StepResult::Chance(node) => return Err(format!("偶然の分岐 {node:?}")),
        };
        state
            .check_invariants()
            .map_err(|v| format!("不変条件の違反 {v:?}（判断 {decisions}）"))?;
        if decisions.is_multiple_of(37) {
            let saved = serde_json::to_value(&state).map_err(|e| format!("保存できない {e}"))?;
            state = GameState::restore(saved, Arc::clone(catalog))
                .map_err(|e| format!("読み込めない {e}（判断 {decisions}）"))?;
        }
        let choices = decision.choices();
        let picked = usize::try_from(rng.next_u64() % u64::try_from(choices.len()).unwrap())
            .map_err(|e| e.to_string())?;
        let choice = *choices.get(picked).ok_or("選択肢が空")?;
        state
            .apply(choice)
            .map_err(|e| format!("選択肢を拒まれた {e}（判断 {decisions}）"))?;
        decisions = decisions.saturating_add(1);
    }
}

/// `games` 回回し、勝ち・引き分けの数と、結果を混ぜた値（同じシードで同じになる）を返す。
/// 失敗した対戦があれば、その番号と理由で panic する。
fn run(rules: RuleSet, seed: u64, games: u64) -> ([u64; 3], u64) {
    run_with(&catalog(), rules, seed, games)
}

fn run_with(
    catalog: &Arc<dyn CardCatalog>,
    rules: RuleSet,
    seed: u64,
    games: u64,
) -> ([u64; 3], u64) {
    let mut counts = [0_u64; 3];
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for index in 0..games {
        let (end, decisions) = match play(catalog, rules, seed, index) {
            Ok(result) => result,
            Err(reason) => panic!("対戦 {index}：{reason}"),
        };
        let slot = match end {
            End::Win(crate::ids::PlayerId::P0) => 0,
            End::Win(crate::ids::PlayerId::P1) => 1,
            End::Draw => 2,
        };
        counts[slot] += 1;
        for value in [slot as u64, u64::from(decisions)] {
            hash = (hash ^ value).wrapping_mul(0x0100_0000_01b3);
        }
    }
    (counts, hash)
}

#[test]
fn random_games_with_effect_cards_finish_cleanly() {
    let (counts, hash) = run(RuleSet::Official, 1, 20);
    assert_eq!(counts.iter().sum::<u64>(), 20);
    assert_eq!(run(RuleSet::Official, 1, 20), (counts, hash));
}

/// ◇のカードが、どの効果でもトラッシュに残らない。残れば、不変条件の違反になる。
#[test]
fn random_games_with_prism_stars_finish_cleanly() {
    let prism_stars = [
        EMBER,
        BLAZE,
        SCOUT,
        MARTYR,
        TENDER,
        KEEPER,
        MIMIC,
        BURR,
        RISER,
        CHANGER,
        ENERGY,
        DOUBLE,
        TREASURE,
        DRAW_ITEM,
        RESEARCH,
        NARROW,
        TOOL,
        RETRY_TOOL,
        MANTLE,
        DREAM_ITEM,
        LOST_STADIUM,
    ];
    let catalog = test_cards(&prism_stars).build();
    for rules in [RuleSet::Official, RuleSet::CabtCompatible] {
        let (counts, _) = run_with(&catalog, rules, 1, 15);
        assert_eq!(counts.iter().sum::<u64>(), 15);
    }
}

#[test]
fn random_games_in_compat_mode_finish_cleanly() {
    let (counts, _) = run(RuleSet::CabtCompatible, 1, 20);
    assert_eq!(counts.iter().sum::<u64>(), 20);
}

#[test]
#[ignore = "大量に回すので、リリースビルドで明示して動かす"]
#[allow(
    clippy::print_stdout,
    reason = "回した結果の数を、明示して動かした人に見せる"
)]
fn many_random_games_with_effect_cards() {
    let games = std::env::var("PTCG_RANDOM_GAMES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(10_000);
    let (counts, hash) = run(RuleSet::Official, 1, games);
    println!(
        "対戦 {games}：プレイヤー 0 の勝ち {}、プレイヤー 1 の勝ち {}、引き分け {}、ハッシュ {hash:016x}",
        counts[0], counts[1], counts[2]
    );
}
