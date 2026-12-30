//! トレーナーズと起動の特性を使うテスト。根拠は上級ガイド p.7、9〜11、29〜31、37、56〜58、
//! 61、66 と docs/design-effects.md 2.1。カードは架空のもの。

use std::sync::Arc;

use crate::applied::Duration;
use crate::catalog::{
    AbilityLimit, CardCatalog, CardTag, ConditionImmunity, ContinuousEffect, EnergyType,
    FieldFilter, Passive, PokemonAction, Position, Provides, Recipients, TrainerKind, Trigger,
    TriggerWhen, UseCost, UseEffect, Whose,
};
use crate::condition::SpecialCondition;
use crate::decision::{Choice, DecisionKind};
use crate::effect::{
    CardFilter, CardSource, CardZone, Cmp, Cond, Destination, Effect, Expr, Flips, PlayerSpec,
    PokemonFilter, PokemonGroup, Selection, Target, Var,
};
use crate::ids::{AbilityIndex, CardId, CardIdx};
use crate::state::{GameState, InvariantViolation, ZoneError};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::{Location, Zone};

/// 炎のたねポケモン。HP 100、にげるためのエネルギーは 2 個。
const MON: CardId = CardId(1);
/// 水のたねポケモン。HP 60。
const OTHER: CardId = CardId(2);
/// 番に 1 回、山札を 1 枚引く特性「ドロー」を持つ。
const DRAWER: CardId = CardId(3);
/// 「同じ名前の特性は番に 1 回」の特性「ネーム」を持つ。山札を 1 枚引く。
const NAMED: CardId = CardId(4);
/// [`NAMED`] と別のカードで、同じ名前の特性「ネーム」を持つ。
const NAMED_TOO: CardId = CardId(5);
/// 相手はグッズを使えなくなる特性を持つ。
const LOCKER: CardId = CardId(6);
/// 相手の特性をなくす特性を持つ。
const NEGATOR: CardId = CardId(7);
/// 手札の基本エネルギーを 1 枚、バトルポケモンにつける特性を、何回でも使える。
const ATTACHER: CardId = CardId(8);
/// 相手が手札から出したグッズとサポートの効果を受けない特性を持つ。
const GUARDED: CardId = CardId(9);
/// 何回でも使える特性：手札を 1 枚トラッシュし、その後、山札を 2 枚引く。
const AND_THEN_ABILITY: CardId = CardId(10);

const ENERGY: CardId = CardId(11);
/// 【無】2 個ぶんの特殊エネルギー。
const DOUBLE: CardId = CardId(12);
/// [`MON`] にだけつけられる特殊エネルギー。
const PICKY: CardId = CardId(13);

/// 山札を 1 枚引くグッズ。
const DRAW_ITEM: CardId = CardId(21);
/// 山札を 2 枚引くサポート。
const SUPPORTER: CardId = CardId(22);
/// 自分のバトルポケモンを 30 回復するグッズ。
const HEAL_ITEM: CardId = CardId(23);
/// 自分のトラッシュのたねポケモンを 1 枚ベンチに出すグッズ。
const REVIVE_ITEM: CardId = CardId(24);
/// 手札を 1 枚トラッシュし、その後、山札を 2 枚引くグッズ。
const AND_THEN_ITEM: CardId = CardId(25);
/// コストとして手札を 2 枚トラッシュし、山札を 1 枚引くグッズ。
const COST_ITEM: CardId = CardId(26);
/// 自分の山札が 3 枚以下のときだけ使える、山札を 1 枚引くグッズ。
const LOW_DECK_ITEM: CardId = CardId(27);
/// 自分のベンチポケモンを 1 匹、手札にもどすグッズ。
const BOUNCE_ITEM: CardId = CardId(28);
/// バトルポケモンのエネルギーを 1 枚、ベンチポケモンにつけ替えるグッズ。
const MOVE_ITEM: CardId = CardId(29);
/// 手札を 1 枚選んでトラッシュするサポート。
const DISCARD_SUPPORTER: CardId = CardId(30);
/// 自分の場のポケモンを 1 匹選び、30 回復するグッズ。
const CHOSEN_HEAL_ITEM: CardId = CardId(34);
/// 自分の場のポケモン全員に 1 回ずつコインを投げ、オモテのポケモンを 30 回復するグッズ。
const COIN_HEAL_ITEM: CardId = CardId(35);
/// 相手と自分のバトルポケモンにダメカンを 1 個ずつのせ、山札を 1 枚引くグッズ。
const PING_ITEM: CardId = CardId(36);
/// 手札を 2 枚までトラッシュするグッズ。
const UP_TO_ITEM: CardId = CardId(37);
/// 相手のバトルポケモンをマヒにするグッズ。
const PARALYZE_ITEM: CardId = CardId(38);
/// 自分のバトルポケモンのダメカンを 2 個、相手のバトルポケモンにのせ替えるグッズ。
const MOVE_COUNTERS_ITEM: CardId = CardId(39);
/// 3 回くり返す：V1 の数だけ引き、V0 の数だけコインを投げて V1 に入れ、コインを 1 回投げて V0 に入れる。
/// 引けるのは 3 回目だけ。
const LATE_DRAW_ITEM: CardId = CardId(15);
/// 自分のポケモンを 1 匹選び、そのダメカンを 1 個、相手のバトルポケモンにのせ替える。選んだ
/// ポケモンと取り除いた数を同じ変数に入れる。
const CHOSEN_MOVE_ITEM: CardId = CardId(16);
/// コインを 1 回投げるか、バトルポケモンのダメカンを 1 個取り除くかを選び、どちらも V0 に入れ、
/// V0 の数だけ山札を引く。
const EITHER_DRAW_ITEM: CardId = CardId(17);
/// トラッシュの基本エネルギーをすべて山札にもどすグッズ。
const RECYCLE_ITEM: CardId = CardId(40);
/// 相手の手札の基本エネルギーをすべてトラッシュするグッズ。
const HAND_DISCARD_ITEM: CardId = CardId(41);
/// マヒにならない特性を持つ。
const UNPARALYZABLE: CardId = CardId(14);
const STADIUM: CardId = CardId(31);
const OTHER_STADIUM: CardId = CardId(32);
const TOOL: CardId = CardId(33);
/// 2 枚を組み合わせて 1 枚として出すスタジアムの、左と右。
const LEFT: CardId = CardId(91);
const RIGHT: CardId = CardId(92);
/// 2 枚同時に使い、山札を 1 枚引くグッズ。
const PAIR_ITEM: CardId = CardId(93);

/// 自分のベンチポケモンを 1 匹選び、選ばずに集め直して手札にもどすグッズ。
const BENCH_TO_HAND_ITEM: CardId = CardId(42);
/// 山札を 1 枚引く。その後、手札の基本エネルギーを 2 枚までトラッシュするグッズ。
const DRAW_THEN_DISCARD_ITEM: CardId = CardId(43);
/// 手札の基本エネルギーを 1 枚トラッシュし、（トラッシュしなくても）山札を 1 枚引くグッズ。
const DISCARD_AND_DRAW_ITEM: CardId = CardId(44);
/// 相手が、相手の手札の基本エネルギーを 2 枚まで選んでトラッシュするグッズ。
const OPPONENT_DISCARD_ITEM: CardId = CardId(45);
/// 手札が 3 枚になるように、山札を引くグッズ。
const DRAW_UP_TO_THREE_ITEM: CardId = CardId(46);
/// 手札をすべてウラにして切り、山札の下にもどす。その後、山札を 1 枚引くグッズ。
const HAND_TO_BOTTOM_ITEM: CardId = CardId(47);
/// 手札の基本エネルギーを 2 枚までトラッシュし、その枚数×3 枚、山札を引くグッズ。
const DISCARD_FOR_CARDS_ITEM: CardId = CardId(48);
/// トラッシュの基本エネルギーを 2 枚まで山札にもどして切るグッズ。もどさなければ切らない。
const RETURN_UP_TO_ITEM: CardId = CardId(49);
/// コストとして手札の基本エネルギーを 1 枚トラッシュし、山札を 1 枚引くグッズ。
const ENERGY_COST_ITEM: CardId = CardId(50);
/// [`ENERGY_COST_ITEM`] と同じコストで、手札が 3 枚になるように、山札を引くグッズ。
const ENERGY_COST_REFILL_ITEM: CardId = CardId(51);
/// 1 枚なら 1 枚引き、2 枚同時に使ったら 3 枚引くグッズ。
const ONE_OR_TWO_ITEM: CardId = CardId(69);
const V0: Var = Var(0);

fn draw(count: u16) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(count),
    }
}

/// 手札が 3 枚になるように、山札を引く。
fn draw_up_to_three() -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Sub(
            Box::new(Expr::Const(3)),
            Box::new(Expr::CardsIn {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            }),
        ),
    }
}

fn energy_cost() -> UseCost {
    UseCost::DiscardFromHand {
        filter: CardFilter::BasicEnergy,
        count: 1,
    }
}

fn choose(from: CardSource, filter: CardFilter) -> Effect {
    Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from,
        filter,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    }
}

/// 自分の `zone` から、基本エネルギーを 2 枚まで選ぶ。
fn up_to_two(zone: CardZone) -> Effect {
    Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: own(zone),
        filter: CardFilter::BasicEnergy,
        selection: Selection::UpTo(Expr::Const(2)),
        store: V0,
    }
}

fn own(zone: CardZone) -> CardSource {
    CardSource::Zone {
        player: PlayerSpec::You,
        zone,
    }
}

fn move_to(to: Destination) -> Effect {
    Effect::MoveCards { cards: V0, to }
}

fn catalog() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Fire, hp).retreat(2);
    let draw_ability =
        |name: &str, limit| basic(100).activated_ability(name, limit, UseEffect::new(draw(1)));
    let lock = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::CannotPlay(TrainerKind::Item),
    );
    let negate = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any)),
        ContinuousEffect::NegateAbilities,
    );
    let attach = Effect::Seq(vec![
        choose(own(CardZone::Hand), CardFilter::BasicEnergy),
        Effect::AttachEnergy {
            cards: V0,
            to: Target::Active(PlayerSpec::You),
        },
    ]);
    let guard = |kind| Passive::new(Recipients::This, ContinuousEffect::NoTrainerEffects(kind));
    let discard_then_draw = || Effect::AndThen {
        first: Box::new(Effect::Seq(vec![
            choose(own(CardZone::Hand), CardFilter::Any),
            move_to(Destination::Discard),
        ])),
        then: Box::new(draw(2)),
    };
    let counters_on = |player| Effect::PlaceDamageCounters {
        target: Target::Active(player),
        count: Expr::Const(1),
    };
    TestCatalog::new()
        .add_pokemon(MON, basic(100))
        .add_pokemon(
            GUARDED,
            basic(100).ability([guard(TrainerKind::Item), guard(TrainerKind::Supporter)]),
        )
        .add_pokemon(
            AND_THEN_ABILITY,
            basic(100).activated_ability(
                "その後",
                AbilityLimit::Unlimited,
                UseEffect::new(discard_then_draw()),
            ),
        )
        .add_item(
            PING_ITEM,
            UseEffect::new(Effect::seq([
                counters_on(PlayerSpec::Opponent),
                counters_on(PlayerSpec::You),
                draw(1),
            ])),
        )
        .add_pokemon(
            UNPARALYZABLE,
            basic(100).ability([Passive::new(
                Recipients::This,
                ContinuousEffect::NoCondition(ConditionImmunity::Only(SpecialCondition::Paralyzed)),
            )]),
        )
        .add_item(
            LATE_DRAW_ITEM,
            UseEffect::new(Effect::Repeat {
                times: Expr::Const(3),
                body: Box::new(Effect::seq([
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: Expr::Count(Var(1)),
                    },
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(Expr::Count(V0)),
                        store: Var(1),
                    },
                    Effect::FlipCoins {
                        player: PlayerSpec::You,
                        flips: Flips::Times(Expr::Const(1)),
                        store: V0,
                    },
                ])),
            }),
        )
        .add_item(
            CHOSEN_MOVE_ITEM,
            UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::RemoveDamageCounters {
                    target: Target::Chosen(V0),
                    count: Expr::Const(1),
                    store: V0,
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(V0),
                },
            ])),
        )
        .add_item(
            EITHER_DRAW_ITEM,
            UseEffect::new(Effect::seq([
                Effect::ChooseOne {
                    chooser: PlayerSpec::You,
                    options: vec![
                        Effect::FlipCoins {
                            player: PlayerSpec::You,
                            flips: Flips::Times(Expr::Const(1)),
                            store: V0,
                        },
                        Effect::RemoveDamageCounters {
                            target: Target::Active(PlayerSpec::You),
                            count: Expr::Const(1),
                            store: V0,
                        },
                    ],
                },
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Count(V0),
                },
            ])),
        )
        .add_item(
            PARALYZE_ITEM,
            UseEffect::new(Effect::apply_condition(
                Target::Active(PlayerSpec::Opponent),
                SpecialCondition::Paralyzed,
            )),
        )
        .add_item(
            MOVE_COUNTERS_ITEM,
            UseEffect::new(Effect::seq([
                Effect::RemoveDamageCounters {
                    target: Target::Active(PlayerSpec::You),
                    count: Expr::Const(2),
                    store: V0,
                },
                Effect::PlaceDamageCounters {
                    target: Target::Active(PlayerSpec::Opponent),
                    count: Expr::Count(V0),
                },
            ])),
        )
        .add_item(
            UP_TO_ITEM,
            UseEffect::new(Effect::Seq(vec![
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: own(CardZone::Hand),
                    filter: CardFilter::Any,
                    selection: Selection::UpTo(Expr::Const(2)),
                    store: V0,
                },
                move_to(Destination::Discard),
            ])),
        )
        .add_item(
            DRAW_THEN_DISCARD_ITEM,
            UseEffect::new(draw(1).and_then(Effect::Seq(vec![
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: own(CardZone::Hand),
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::UpTo(Expr::Const(2)),
                    store: V0,
                },
                move_to(Destination::Discard),
            ]))),
        )
        .add_item(
            OPPONENT_DISCARD_ITEM,
            UseEffect::new(Effect::Seq(vec![
                Effect::ChooseCards {
                    chooser: PlayerSpec::Opponent,
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergy,
                    selection: Selection::UpTo(Expr::Const(2)),
                    store: V0,
                },
                move_to(Destination::Discard),
            ])),
        )
        .add_item(
            DISCARD_AND_DRAW_ITEM,
            UseEffect::new(Effect::Seq(vec![
                choose(own(CardZone::Hand), CardFilter::BasicEnergy),
                move_to(Destination::Discard),
                draw(1),
            ])),
        )
        .add_pokemon(OTHER, TestPokemon::basic(EnergyType::Water, 60))
        .add_pokemon(DRAWER, draw_ability("ドロー", AbilityLimit::OncePerTurn))
        .add_pokemon(
            NAMED,
            draw_ability("ネーム", AbilityLimit::OncePerTurnByName),
        )
        .add_pokemon(
            NAMED_TOO,
            draw_ability("ネーム", AbilityLimit::OncePerTurnByName),
        )
        .add_pokemon(LOCKER, basic(100).ability([lock]))
        .add_pokemon(NEGATOR, basic(100).ability([negate]))
        .add_pokemon(
            ATTACHER,
            basic(100).activated_ability("つける", AbilityLimit::Unlimited, UseEffect::new(attach)),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .add_special_energy(DOUBLE, Provides::Type(EnergyType::Colorless), 2)
        .add_special_energy(PICKY, Provides::AllTypes, 1)
        .attach_only_to(PICKY, [MON])
        .add_item(DRAW_UP_TO_THREE_ITEM, UseEffect::new(draw_up_to_three()))
        .add_item(
            DISCARD_FOR_CARDS_ITEM,
            UseEffect::new(Effect::seq([
                up_to_two(CardZone::Hand),
                move_to(Destination::Discard),
                Effect::Draw {
                    player: PlayerSpec::You,
                    count: Expr::Mul(Box::new(Expr::Count(V0)), Box::new(Expr::Const(3))),
                },
            ])),
        )
        .add_item(
            RETURN_UP_TO_ITEM,
            UseEffect::new(Effect::seq([
                up_to_two(CardZone::Discard),
                move_to(Destination::DeckTop),
                Effect::when(
                    Cond::Compare(Expr::Count(V0), Cmp::Ge, Expr::Const(1)),
                    Effect::ShuffleDeck {
                        player: PlayerSpec::You,
                    },
                ),
            ])),
        )
        .add_item(
            HAND_TO_BOTTOM_ITEM,
            UseEffect::new(
                Effect::seq([
                    Effect::CollectCards {
                        from: own(CardZone::Hand),
                        filter: CardFilter::Any,
                        store: V0,
                    },
                    Effect::ShuffleToDeckBottom { cards: V0 },
                ])
                .and_then(draw(1)),
            ),
        )
        .add_item(DRAW_ITEM, UseEffect::new(draw(1)))
        .add_supporter(SUPPORTER, UseEffect::new(draw(2)))
        .add_item(
            HEAL_ITEM,
            UseEffect::new(Effect::Heal {
                target: Target::Active(PlayerSpec::You),
                amount: Expr::Const(30),
            }),
        )
        .add_item(
            REVIVE_ITEM,
            UseEffect::new(Effect::Seq(vec![
                choose(own(CardZone::Discard), CardFilter::BasicPokemon),
                move_to(Destination::Bench),
            ])),
        )
        .add_item(
            RECYCLE_ITEM,
            UseEffect::new(Effect::Seq(vec![
                Effect::CollectCards {
                    from: own(CardZone::Discard),
                    filter: CardFilter::BasicEnergy,
                    store: V0,
                },
                move_to(Destination::DeckTop),
            ])),
        )
        .add_item(
            HAND_DISCARD_ITEM,
            UseEffect::new(Effect::Seq(vec![
                Effect::CollectCards {
                    from: CardSource::Zone {
                        player: PlayerSpec::Opponent,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::BasicEnergy,
                    store: V0,
                },
                move_to(Destination::Discard),
            ])),
        )
        .add_item(
            BENCH_TO_HAND_ITEM,
            UseEffect::new(Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::CollectPokemon {
                    target: Target::Chosen(V0),
                    store: Var(1),
                },
                Effect::MoveCards {
                    cards: Var(1),
                    to: Destination::Hand,
                },
            ])),
        )
        .add_item(AND_THEN_ITEM, UseEffect::new(discard_then_draw()))
        .add_item(
            COST_ITEM,
            UseEffect::new(draw(1)).cost(UseCost::DiscardFromHand {
                filter: CardFilter::Any,
                count: 2,
            }),
        )
        .add_item(
            ENERGY_COST_ITEM,
            UseEffect::new(draw(1)).cost(energy_cost()),
        )
        .add_item(
            ENERGY_COST_REFILL_ITEM,
            UseEffect::new(draw_up_to_three()).cost(energy_cost()),
        )
        .add_item(
            LOW_DECK_ITEM,
            UseEffect::new(draw(1)).when(Cond::Compare(
                Expr::CardsIn {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                Cmp::Le,
                Expr::Const(3),
            )),
        )
        .add_item(
            BOUNCE_ITEM,
            UseEffect::new(Effect::Seq(vec![
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Bench(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                move_to(Destination::Hand),
            ])),
        )
        .add_item(
            MOVE_ITEM,
            UseEffect::new(Effect::Seq(vec![
                choose(
                    CardSource::Attached(Target::Active(PlayerSpec::You)),
                    CardFilter::Any,
                ),
                Effect::AttachEnergy {
                    cards: V0,
                    to: Target::Bench(PlayerSpec::You),
                },
            ])),
        )
        .add_supporter(
            DISCARD_SUPPORTER,
            UseEffect::new(Effect::Seq(vec![
                choose(own(CardZone::Hand), CardFilter::Any),
                move_to(Destination::Discard),
            ])),
        )
        .add_item(
            COIN_HEAL_ITEM,
            UseEffect::new(Effect::seq([
                Effect::flip_coin_for_each(
                    PlayerSpec::You,
                    PokemonGroup::Field(PlayerSpec::You),
                    V0,
                    Var(1),
                ),
                Effect::Heal {
                    target: Target::Chosen(Var(1)),
                    amount: Expr::Const(30),
                },
            ])),
        )
        .add_item(
            CHOSEN_HEAL_ITEM,
            UseEffect::new(Effect::Seq(vec![
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V0,
                },
                Effect::Heal {
                    target: Target::Chosen(V0),
                    amount: Expr::Const(30),
                },
            ])),
        )
        .add_stadium(STADIUM, [])
        .add_stadium(OTHER_STADIUM, [])
        .add_paired_stadium([LEFT, RIGHT], [])
        .add_item(PAIR_ITEM, UseEffect::new(draw(1)).played_together(2))
        .add_item(
            ONE_OR_TWO_ITEM,
            UseEffect::new(draw(1)).or_together(UseEffect::new(draw(3)).played_together(2)),
        )
        .add_tool(TOOL, [])
        .build()
}

/// 相手のバトルポケモンが [`OTHER`] で、サイドが 1 枚ずつ、山札が 5 枚ずつの場面に、
/// 自分の盤面 `you` を置いたもの。自分の後攻の最初の番から始まる。
fn scenario(you: Side) -> Scenario {
    Scenario::new(catalog())
        .you(you.prizes([ENERGY]).deck([ENERGY; 5]))
        .opponent(Side::new().active(OTHER).prizes([ENERGY]).deck([ENERGY; 5]))
}

fn game(you: Side) -> Game {
    scenario(you).build()
}

fn play_offered(game: &mut Game, id: CardId) -> bool {
    let card = game.in_hand(YOU, id);
    game.offers(Choice::Play { card })
}

fn ability(game: &Game, bench: Option<usize>) -> Choice {
    let pokemon = match bench {
        None => game.active(YOU).card(),
        Some(index) => game.bench(YOU, index).card(),
    };
    Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    }
}

fn hand_len(game: &Game) -> usize {
    game.state().zones(YOU).hand().len()
}

mod in_hand;
mod limits;
mod outside;
mod union;

#[test]
fn items_can_be_played_many_times_and_go_to_the_discard() {
    // 上級ガイド p.10：グッズは番に何枚でも使える。使ったグッズはトラッシュする。
    let mut game = game(Side::new().active(MON).hand([DRAW_ITEM, DRAW_ITEM]));
    game.play(DRAW_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    game.play(DRAW_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Discard), [DRAW_ITEM, DRAW_ITEM]);
    assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY, ENERGY]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn supporters_are_once_per_turn() {
    // 上級ガイド p.10：サポートは自分の番に 1 枚だけ。
    let mut game = game(Side::new().active(MON).hand([SUPPORTER, SUPPORTER]));
    game.play(SUPPORTER);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Discard), [SUPPORTER]);
    assert!(!play_offered(&mut game, SUPPORTER));
    // 次の自分の番には、また使える。
    game.end_turn();
    game.end_turn();
    assert!(play_offered(&mut game, SUPPORTER));
}

#[test]
fn the_first_player_cannot_play_a_supporter_on_the_first_turn() {
    // 上級ガイド p.10：先攻の最初の番はサポートを使えない。グッズとスタジアムは使える。
    let mut game = scenario(
        Side::new()
            .active(MON)
            .hand([SUPPORTER, DRAW_ITEM, STADIUM]),
    )
    .turn(1)
    .build();
    assert!(!play_offered(&mut game, SUPPORTER));
    assert!(play_offered(&mut game, DRAW_ITEM));
    assert!(play_offered(&mut game, STADIUM));
}

#[test]
fn the_card_being_played_waits_in_the_playing_zone() {
    // 使っている途中のサポートは手札にもトラッシュにも無い。効果で選ぶ手札にも入らない。
    let mut game = game(Side::new().active(MON).hand([DISCARD_SUPPORTER, ENERGY]));
    game.play(DISCARD_SUPPORTER);
    let decision = game.decision();
    assert!(matches!(decision.kind(), DecisionKind::EffectChoice { .. }));
    assert_eq!(game.ids(YOU, Zone::Playing), [DISCARD_SUPPORTER]);
    assert_eq!(decision.choices().len(), 1);
    assert_eq!(game.state().check_invariants(), Ok(()));

    // 途中で保存して読み直しても、同じ状態にもどる。
    let value = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(value, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());

    let energy = game.in_hand(YOU, ENERGY);
    game.choose(energy);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(game.ids(YOU, Zone::Playing).is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard), [ENERGY, DISCARD_SUPPORTER]);
}

#[test]
fn stadiums_are_once_per_turn_and_not_with_the_same_name() {
    // 上級ガイド p.10：スタジアムは番に 1 枚。場と同じ名前のスタジアムは出せない。
    let mut game = game(Side::new().active(MON).hand([STADIUM, OTHER_STADIUM]));
    game.play(STADIUM);
    assert_eq!(game.ids(YOU, Zone::Stadium), [STADIUM]);
    assert!(!play_offered(&mut game, OTHER_STADIUM));

    let mut game = game_with_opponent_stadium(Side::new().active(MON).hand([STADIUM]));
    assert!(!play_offered(&mut game, STADIUM));
}

fn game_with_opponent_stadium(you: Side) -> Game {
    Scenario::new(catalog())
        .you(you.prizes([ENERGY]).deck([ENERGY; 5]))
        .opponent(
            Side::new()
                .active(OTHER)
                .prizes([ENERGY])
                .deck([ENERGY; 5])
                .stadium(STADIUM),
        )
        .build()
}

#[test]
fn a_new_stadium_sends_the_old_one_to_its_owners_discard() {
    // 上級ガイド p.10：別の名前のスタジアムを出すと、場のスタジアムはトラッシュする。
    let mut game = game_with_opponent_stadium(Side::new().active(MON).hand([OTHER_STADIUM]));
    game.play(OTHER_STADIUM);
    assert_eq!(game.ids(YOU, Zone::Stadium), [OTHER_STADIUM]);
    assert!(game.ids(OPPONENT, Zone::Stadium).is_empty());
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [STADIUM]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn a_paired_stadium_needs_both_halves_from_the_hand() {
    // 公式 Q&A（伝説の溶岩洞）：1 枚だけでは出せず、「右」と「左」を組み合わせる。「右」2 枚では出せない。
    for hand in [vec![LEFT], vec![RIGHT], vec![RIGHT, RIGHT]] {
        let mut game = game(Side::new().active(MON).hand(hand.clone()));
        assert!(!play_offered(&mut game, hand[0]), "{hand:?}");
    }
    // トラッシュの 1 枚とは組み合わせられない。
    let mut game = game(Side::new().active(MON).hand([LEFT]).discard([RIGHT]));
    assert!(!play_offered(&mut game, LEFT));
}

#[test]
fn a_paired_stadium_enters_as_one_stadium_from_either_half() {
    let hand = [RIGHT, STADIUM, LEFT, LEFT];
    let boards = [LEFT, RIGHT].map(|half| {
        let mut game = game(Side::new().active(MON).hand(hand));
        assert!(play_offered(&mut game, half));
        game.play(half);
        assert_eq!(game.ids(YOU, Zone::Stadium), [LEFT, RIGHT]);
        assert_eq!(game.ids(YOU, Zone::Hand), [STADIUM, LEFT]);
        assert_eq!(game.state().check_invariants(), Ok(()));
        // 番に 1 枚のスタジアムとして数える。
        assert!(!play_offered(&mut game, STADIUM));
        let view = game.state().observe(OPPONENT);
        let seen = view.player(YOU);
        assert_eq!(seen.stadium().unwrap().id(), LEFT);
        assert_eq!(seen.stadium_partner().unwrap().id(), RIGHT);
        let saved = serde_json::to_value(game.state()).unwrap();
        let restored = GameState::restore(saved, game.catalog()).unwrap();
        assert_eq!(&restored, game.state());
        game.ids(YOU, Zone::Stadium)
    });
    assert_eq!(boards[0], boards[1]);
}

/// 自分の手札にある `id` のカードのうち、`nth` 番目を相手に見せたことにし、そのカードを返す。
fn shown(game: &mut Game, id: CardId, nth: usize) -> CardIdx {
    let hand = game.state().zones(YOU).hand().to_vec();
    let mut same = hand.into_iter().filter(|&card| game.id_of(card) == id);
    let card = same.nth(nth).unwrap();
    let (cards, _) = game.state_mut().cards_and_zones_mut();
    cards[card.as_usize()].set_known(OPPONENT, true);
    card
}

#[test]
fn either_half_moves_the_cards_the_opponent_knows() {
    // docs/design-decisions.md 5 章：同じカードは、相手が知っている 1 枚から使う。知らない方が動くと、見せた 1 枚が
    // まだ手札にあると伝わる。
    let hand = [RIGHT, RIGHT, LEFT, LEFT];
    let [left, right] = [LEFT, RIGHT].map(|half| {
        let mut game = game(Side::new().active(MON).hand(hand));
        let known = [LEFT, RIGHT].map(|id| shown(&mut game, id, 1));
        let card = known[usize::from(half == RIGHT)];
        assert!(game.offers(Choice::Play { card }));
        game.apply(Choice::Play { card });
        game.decision();
        let zones = game.state().zones(YOU);
        let moved = [zones.stadium(), zones.stadium_partner()];
        assert_eq!(moved, known.map(Some), "{half:?}");
        game
    });
    for viewer in [YOU, OPPONENT] {
        let seen = left.state().observe(viewer);
        assert_eq!(seen, right.state().observe(viewer), "{viewer:?}");
    }
}

#[test]
fn copies_played_together_are_the_ones_the_opponent_knows() {
    // 選択肢と同じく、相手が知っている 1 枚から使う（docs/design-decisions.md 5 章）。
    let mut game = game(Side::new().active(MON).hand([PAIR_ITEM; 3]));
    let known = [1, 2].map(|nth| shown(&mut game, PAIR_ITEM, nth));
    let [card, _] = known;
    assert!(game.offers(Choice::Play { card }));
    game.apply(Choice::Play { card });
    game.decision();
    let used = game.state().zones(YOU).discard();
    assert_eq!(used, known);
}

/// 1 枚でも何枚か同時にも使えるカードは、どちらの使い方でも、相手が知っているカードから使う。
#[test]
fn one_copy_or_several_are_played() {
    let hand = [ONE_OR_TWO_ITEM; 3];
    for (together, drawn) in [(false, 1), (true, 3)] {
        let mut game = game(Side::new().active(MON).hand(hand));
        let known = [1, 2].map(|nth| shown(&mut game, ONE_OR_TWO_ITEM, nth));
        let card = known[0];
        let choices = [Choice::Play { card }, Choice::PlayTogether { card }];
        assert!(choices.into_iter().all(|choice| game.offers(choice)));
        game.apply(choices[usize::from(together)]);
        game.decision();
        let used = game.state().zones(YOU).discard();
        assert_eq!(used, &known[..=usize::from(together)]);
        assert_eq!(hand_len(&game), 3 - used.len() + drawn);
    }
    let mut last = game(Side::new().active(MON).hand([ONE_OR_TWO_ITEM]));
    let card = last.in_hand(YOU, ONE_OR_TWO_ITEM);
    assert!(last.offers(Choice::Play { card }));
    assert!(!last.offers(Choice::PlayTogether { card }));
}

#[test]
fn both_halves_leave_play_together() {
    // 公式 Q&A（伝説の溶岩洞）：別のスタジアムが出たら、2 枚ともトラッシュする。
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([LEFT, RIGHT, STADIUM])
                .prizes([ENERGY])
                .deck([ENERGY; 5]),
        )
        .opponent(
            Side::new()
                .active(OTHER)
                .prizes([ENERGY])
                .deck([ENERGY; 5])
                .stadium(RIGHT),
        )
        .build();
    assert_eq!(game.ids(OPPONENT, Zone::Stadium), [LEFT, RIGHT]);
    // 同じ名前のスタジアムは出せない。
    assert!(!play_offered(&mut game, LEFT));
    assert!(!play_offered(&mut game, RIGHT));
    game.play(STADIUM);
    assert!(game.ids(OPPONENT, Zone::Stadium).is_empty());
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [LEFT, RIGHT]);
    assert_eq!(game.ids(YOU, Zone::Stadium), [STADIUM]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn half_of_a_paired_stadium_is_not_a_valid_board() {
    let mut game = game(Side::new().active(MON).hand([LEFT, STADIUM]).stadium(LEFT));
    let hand = Location::new(YOU, Zone::Hand);
    let stadium = Location::new(YOU, Zone::Stadium);
    // そろっている所には、もう置けない。
    let extra = game.in_hand(YOU, LEFT);
    let refused = Err(ZoneError::LocationFull(stadium));
    assert_eq!(game.state_mut().move_card(extra, hand, stadium), refused);

    let discard = Location::new(YOU, Zone::Discard);
    let top = game.state().zones(YOU).stadium().unwrap();
    game.state_mut().move_card(top, stadium, discard).unwrap();
    assert_eq!(game.ids(YOU, Zone::Discard), [LEFT, RIGHT]);
    game.state_mut().move_card(extra, hand, stadium).unwrap();
    let other = game.in_hand(YOU, STADIUM);
    assert_eq!(game.state_mut().move_card(other, hand, stadium), refused);
    let player = YOU;
    let half = InvariantViolation::WrongStadiumPartner {
        player,
        partner: None,
    };
    assert!(game.state().check_invariants().unwrap_err().contains(&half));
}

#[test]
fn a_pokemon_holds_one_tool() {
    // 上級ガイド p.11：どうぐはポケモン 1 匹に 1 枚だけつけられる。
    let mut game = game(Side::new().active(MON).bench(OTHER).hand([TOOL, TOOL]));
    let tool = game.in_hand(YOU, TOOL);
    let active = game.active(YOU).card();
    let bench = game.bench(YOU, 0).card();
    game.apply(Choice::AttachTool { tool, to: active });
    assert_eq!(game.active(YOU).tools(), [tool]);
    let tool = game.in_hand(YOU, TOOL);
    assert!(!game.offers(Choice::AttachTool { tool, to: active }));
    // ほかのポケモンにはつけられる。どうぐは番に何枚でも使える。
    game.apply(Choice::AttachTool { tool, to: bench });
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn trainers_that_would_change_nothing_cannot_be_played() {
    // 上級ガイド p.7、9：使っても何も変わらないトレーナーズは使えない。
    // 山札が無ければ、引くグッズは使えない（p.9）。
    let mut game = Scenario::new(catalog())
        .you(Side::new().active(MON).hand([DRAW_ITEM]).prizes([ENERGY]))
        .opponent(Side::new().active(OTHER).prizes([ENERGY]))
        .build();
    assert!(!play_offered(&mut game, DRAW_ITEM));

    // ダメカンがのっていなければ、回復するグッズは使えない（p.66）。
    let mut game = self::game(Side::new().active(MON).hand([HEAL_ITEM]));
    assert!(!play_offered(&mut game, HEAL_ITEM));
    let mut game = self::game(
        Side::new()
            .active(pokemon(MON).counters(1))
            .hand([HEAL_ITEM]),
    );
    assert!(play_offered(&mut game, HEAL_ITEM));
    game.play(HEAL_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).damage_counters().0, 0);
}

#[test]
fn a_full_bench_blocks_trainers_that_only_bench_pokemon() {
    // 上級ガイド p.31：ベンチに空きが無ければ、ベンチに出すだけのトレーナーズは使えない。
    let full = (0..5).fold(Side::new().active(MON), |side, _| side.bench(OTHER));
    let mut game = game(full.hand([REVIVE_ITEM]).discard([OTHER]));
    assert!(!play_offered(&mut game, REVIVE_ITEM));
    // トラッシュにたねポケモンが無くても使えない。
    let mut game = self::game(Side::new().active(MON).hand([REVIVE_ITEM]));
    assert!(!play_offered(&mut game, REVIVE_ITEM));
    let mut game = self::game(Side::new().active(MON).hand([REVIVE_ITEM]).discard([OTHER]));
    game.play(REVIVE_ITEM);
    let other = game.state().zones(YOU).discard()[0];
    game.choose(other);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.state().zones(YOU).bench().len(), 1);
}

#[test]
fn and_then_needs_the_first_sentence() {
    // 上級ガイド p.61：「その後」の前の文を行えなければ、使えない。
    let mut game = game(Side::new().active(MON).hand([AND_THEN_ITEM]));
    assert!(!play_offered(&mut game, AND_THEN_ITEM));
    let mut game = self::game(Side::new().active(MON).hand([AND_THEN_ITEM, OTHER]));
    game.play(AND_THEN_ITEM);
    let other = game.in_hand(YOU, OTHER);
    game.choose(other);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY, ENERGY]);
}

#[test]
fn a_condition_must_hold_to_play() {
    // 上級ガイド p.9：使うための条件を満たさなければ使えない。
    let mut game = game(Side::new().active(MON).hand([LOW_DECK_ITEM]));
    assert!(!play_offered(&mut game, LOW_DECK_ITEM));
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([LOW_DECK_ITEM])
                .prizes([ENERGY])
                .deck([ENERGY; 3]),
        )
        .opponent(Side::new().active(OTHER).prizes([ENERGY]))
        .build();
    assert!(play_offered(&mut game, LOW_DECK_ITEM));
}

#[test]
fn a_cost_is_paid_from_the_other_cards_in_hand() {
    // 上級ガイド p.9：コストを払えなければ使えない。使うカード自身はコストにならない。
    let mut game = game(Side::new().active(MON).hand([COST_ITEM, COST_ITEM]));
    assert!(!play_offered(&mut game, COST_ITEM));

    let mut game = self::game(Side::new().active(MON).hand([COST_ITEM, OTHER, ENERGY]));
    game.play(COST_ITEM);
    let decision = game.decision();
    let source = game.state().zones(YOU).playing()[0];
    assert_eq!(decision.kind(), DecisionKind::UseCost { source, count: 2 });
    let other = game.in_hand(YOU, OTHER);
    game.choose(other);
    let energy = game.in_hand(YOU, ENERGY);
    game.choose(energy);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Discard), [OTHER, ENERGY, COST_ITEM]);
    assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY]);
}

#[test]
fn compat_mode_allows_a_draw_from_an_empty_deck_after_a_limited_cost() {
    // docs/design.md 7 章「C++ 版との互換モード」：C++ 版は、トラッシュするカードを決めたコストのあとに
    // 決まった枚数を引く効果だけ、山札があるかを使う前に確かめない。
    let scenario = |id| {
        let you = Side::new().active(MON).hand([id, ENERGY, OTHER, OTHER]);
        Scenario::new(catalog())
            .you(you.prizes([ENERGY]))
            .opponent(Side::new().active(OTHER).prizes([ENERGY]).deck([ENERGY; 5]))
    };
    for (id, compat) in [
        (ENERGY_COST_ITEM, true),
        (ENERGY_COST_REFILL_ITEM, false),
        (COST_ITEM, false),
    ] {
        let mut official = scenario(id).build();
        assert!(!play_offered(&mut official, id), "{id:?}");
        let mut game = scenario(id).cabt_compatible().build();
        assert_eq!(play_offered(&mut game, id), compat, "{id:?}");
    }
    let mut game = scenario(ENERGY_COST_ITEM).cabt_compatible().build();
    game.play(ENERGY_COST_ITEM);
    let energy = game.in_hand(YOU, ENERGY);
    game.choose(energy);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER, OTHER]);
    // コストが払えなければ、互換モードでも使えない。
    let you = Side::new().active(MON).hand([ENERGY_COST_ITEM, OTHER]);
    let mut game = self::scenario(you).cabt_compatible().build();
    assert!(!play_offered(&mut game, ENERGY_COST_ITEM));
}

#[test]
fn a_lock_on_the_player_stops_items() {
    // 上級ガイド p.37：「手札からグッズを出して使えない」はプレイヤーが受ける。
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([DRAW_ITEM, SUPPORTER])
                .prizes([ENERGY])
                .deck([ENERGY; 5]),
        )
        .opponent(Side::new().active(LOCKER).prizes([ENERGY]))
        .build();
    assert!(!play_offered(&mut game, DRAW_ITEM));
    assert!(play_offered(&mut game, SUPPORTER));
}

/// 「相手は手札から「ACE SPEC」のカードを出して使えない。」番の中でつける「ACE SPEC」のエネルギーも出せない。
/// 効果でつけるときも同じ（公式 Q&A のゲノセクト「エースキャンセラー」とレガシーエネルギー）だが、まだ止めない。
#[test]
fn a_lock_on_a_tag_stops_cards_of_every_kind() {
    const ACE_ENERGY: CardId = CardId(90);
    const ACE_TOOL: CardId = CardId(91);
    const TAG_LOCKER: CardId = CardId(92);
    let lock = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::CannotPlayWithTag(CardTag::AceSpec),
    );
    let mon = || TestPokemon::basic(EnergyType::Fire, 100);
    let catalog = TestCatalog::new()
        .add_pokemon(MON, mon())
        .add_pokemon(TAG_LOCKER, mon().ability([lock]))
        .add_energy(ENERGY, EnergyType::Fire)
        .add_item(DRAW_ITEM, UseEffect::new(draw(1)))
        .add_tool(TOOL, [])
        .add_tool(ACE_TOOL, [])
        .add_special_energy(ACE_ENERGY, Provides::AllTypes, 1)
        .tagged(ACE_TOOL, [CardTag::AceSpec])
        .tagged(ACE_ENERGY, [CardTag::AceSpec])
        .build();
    let all = [DRAW_ITEM, TOOL, ENERGY, ACE_TOOL, ACE_ENERGY];
    for (you, opponent, expected) in [
        (MON, TAG_LOCKER, &all[..3]),
        (TAG_LOCKER, MON, &all[..]),
        (MON, MON, &all[..]),
    ] {
        let side = |active| {
            let side = Side::new().active(active).hand(all).deck([ENERGY; 5]);
            side.prizes([ENERGY])
        };
        let mut game = Scenario::new(Arc::clone(&catalog))
            .you(side(you))
            .opponent(side(opponent))
            .build();
        let active = game.active(YOU).card();
        for id in all {
            let card = game.in_hand(YOU, id);
            let choice = match id {
                DRAW_ITEM => Choice::Play { card },
                TOOL | ACE_TOOL => Choice::AttachTool {
                    tool: card,
                    to: active,
                },
                _ => Choice::Attach {
                    energy: card,
                    to: active,
                },
            };
            assert_eq!(game.offers(choice), expected.contains(&id), "{id:?}");
        }
    }
}

#[test]
fn a_lock_on_the_player_stays_after_the_pokemon_is_switched() {
    // docs/design-effects.md 9.3（G81）：場にいるかぎり働く効果は毎回求めるので、プレイヤーに
    // かかる効果は、出どころのポケモンがバトル場からベンチに移っても消えない。
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([DRAW_ITEM])
                .prizes([ENERGY])
                .deck([ENERGY; 5]),
        )
        .opponent(Side::new().active(LOCKER).bench(OTHER).prizes([ENERGY]))
        .build();
    let benched = game.bench(OPPONENT, 0).card();
    game.resolve(Effect::Seq(vec![
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::Switch {
            player: PlayerSpec::Opponent,
            with: V0,
            receiver: crate::effect::SwitchReceiver::Benched,
        },
    ]));
    game.choose(benched);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).card(), benched);
    assert!(!play_offered(&mut game, DRAW_ITEM));
}

#[test]
fn an_ability_is_once_per_turn_for_each_pokemon() {
    // 上級ガイド p.56：「番に 1 回」の特性は、ポケモン 1 匹ごとに 1 回使える。
    let mut game = game(Side::new().active(DRAWER).bench(DRAWER));
    let active = ability(&game, None);
    let bench = ability(&game, Some(0));
    game.apply(active);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(hand_len(&game), 1);
    assert!(!game.offers(active));
    game.apply(bench);
    assert!(!game.offers(bench));
    // 次の自分の番には、また使える。
    game.end_turn();
    game.end_turn();
    assert!(game.offers(active));
}

#[test]
fn a_pokemon_that_returns_to_play_can_use_its_ability_again() {
    // 上級ガイド p.56、60：場を離れて出直したポケモンは、別のポケモンとして数える。
    let mut game = game(Side::new().active(MON).bench(DRAWER).hand([BOUNCE_ITEM]));
    game.apply(ability(&game, Some(0)));
    game.play(BOUNCE_ITEM);
    let bench = game.bench(YOU, 0).card();
    game.choose(bench);
    game.apply(Choice::PlayBasic { card: bench });
    assert!(game.offers(ability(&game, Some(0))));
}

#[test]
fn same_name_abilities_are_once_per_turn_even_after_leaving_play() {
    // 上級ガイド p.57〜58：同じ名前の特性は、別のポケモンでも番に 1 回。使ったポケモンが
    // 場を離れても数える。
    let mut game = game(
        Side::new()
            .active(NAMED_TOO)
            .bench(NAMED)
            .hand([BOUNCE_ITEM]),
    );
    let active = ability(&game, None);
    assert!(game.offers(active));
    game.apply(ability(&game, Some(0)));
    assert!(!game.offers(active));
    game.play(BOUNCE_ITEM);
    let bench = game.bench(YOU, 0).card();
    game.choose(bench);
    assert!(!game.offers(active));
}

#[test]
fn negated_abilities_cannot_be_used() {
    // 上級ガイド p.46〜47：特性がなくなっているポケモンは、特性を使えない。
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(DRAWER)
                .prizes([ENERGY])
                .deck([ENERGY; 5]),
        )
        .opponent(Side::new().active(NEGATOR).prizes([ENERGY]))
        .build();
    assert!(!game.offers(ability(&game, None)));
}

#[test]
fn abilities_that_would_change_nothing_cannot_be_used() {
    // 上級ガイド p.7：使っても何も変わらない特性は使えない。
    let mut game = Scenario::new(catalog())
        .you(Side::new().active(DRAWER).prizes([ENERGY]))
        .opponent(Side::new().active(OTHER).prizes([ENERGY]))
        .build();
    assert!(!game.offers(ability(&game, None)));
}

#[test]
fn attaching_by_an_effect_is_counted_apart_from_the_hand_attach() {
    // 上級ガイド p.29：効果でつけても、番に 1 回の手札からつける行動は残る。
    let mut game = game(Side::new().active(ATTACHER).hand([ENERGY, ENERGY]));
    game.apply(ability(&game, None));
    let energy = game.in_hand(YOU, ENERGY);
    game.choose(energy);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).energies().len(), 1);
    let energy = game.in_hand(YOU, ENERGY);
    let to = game.active(YOU).card();
    game.apply(Choice::Attach { energy, to });
    assert_eq!(game.active(YOU).energies().len(), 2);
}

#[test]
fn special_energy_moved_where_it_cannot_be_attached_is_discarded() {
    // 上級ガイド p.30：つけられないポケモンへつけ替える特殊エネルギーは、トラッシュする。
    let mut game = game(
        Side::new()
            .active(pokemon(MON).energies([PICKY, ENERGY]))
            .bench(OTHER)
            .hand([MOVE_ITEM, MOVE_ITEM]),
    );
    let [picky, energy] = [0, 1].map(|i| game.active(YOU).energies()[i]);
    game.play(MOVE_ITEM);
    game.choose(energy);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.bench(YOU, 0).energies(), [energy]);
    game.play(MOVE_ITEM);
    game.choose(picky);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(game.active(YOU).energies().is_empty());
    assert_eq!(game.bench(YOU, 0).energies(), [energy]);
    assert_eq!(game.ids(YOU, Zone::Discard), [MOVE_ITEM, PICKY, MOVE_ITEM]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn special_energy_cannot_be_attached_from_hand_where_it_is_not_allowed() {
    // 上級ガイド p.30：つけられるポケモンが決まっている特殊エネルギー。
    let mut game = game(Side::new().active(MON).bench(OTHER).hand([PICKY]));
    let energy = game.in_hand(YOU, PICKY);
    let mon = game.active(YOU).card();
    let other = game.bench(YOU, 0).card();
    assert!(game.offers(Choice::Attach { energy, to: mon }));
    assert!(!game.offers(Choice::Attach { energy, to: other }));
}

/// にげるために選ぶエネルギー。2 個ぶんの 1 枚は、2 個ぶんとしても、1 個ぶんとしても選べる（上級ガイド p.24、30、
/// 公式 Q&A のダッシュポーチとダブル無色エネルギー）。互換モードでは、必要な個数に届いたところで終える。
#[test]
fn retreat_counts_energy_in_units() {
    // 同じカードはまとめる。
    let all: &[usize] = &[0, 1];
    // 互換モードか、選ぶ順と選べる位置。`None` は、選び終える。
    let cases: [(bool, &[Pick]); 5] = [
        (false, &[(Some(1), all), (None, &[0, 2])]),
        (false, &[(Some(1), all), (Some(2), &[0, 2])]),
        (false, &[(Some(0), all), (Some(1), &[1])]),
        (true, &[(Some(1), all)]),
        (true, &[(Some(0), all), (Some(1), &[1])]),
    ];
    for (compatible, picks) in cases {
        let active = pokemon(MON).energies([ENERGY, DOUBLE, DOUBLE]);
        let mut scenario = scenario(Side::new().active(active).bench(OTHER));
        if compatible {
            scenario = scenario.cabt_compatible();
        }
        let mut game = scenario.build();
        let energies = game.active(YOU).energies().to_vec();
        game.apply(Choice::Retreat);
        for &(pick, offered) in picks {
            let decision = game.decision();
            assert_eq!(decision.kind(), DecisionKind::RetreatEnergy { cost: 2 });
            let mut expected: Vec<Choice> =
                offered.iter().map(|&i| Choice::Card(energies[i])).collect();
            if pick.is_none() || pick == Some(2) {
                expected.push(Choice::Done);
            }
            assert_eq!(decision.choices(), expected, "{picks:?}");
            match pick {
                Some(i) => game.choose(energies[i]),
                None => game.done(),
            }
        }
        let bench = game.bench(YOU, 0).card();
        game.choose(bench);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let chosen = picks.iter().filter(|(pick, _)| pick.is_some()).count();
        assert_eq!(game.ids(YOU, Zone::Discard).len(), chosen);
    }
}

/// 選ぶエネルギー（付いている並びの位置。`None` なら「やめる」）と、そのとき選べる位置。
type Pick = (Option<usize>, &'static [usize]);

/// 効果で「エネルギーを{n}個選び」も、にげるときと同じ数え方。2 個のとき、2 個ぶんの 1 枚だけでも、2 個ぶんと
/// ほかの 1 枚でも選べる（公式 Q&A のフライゴン「デザートウインド」とメガニウム、シザリガー「ダブルニッパー」、
/// パルデアケンタロス「かちあげホーン」とネオアッパーエネルギー）。
#[test]
fn effects_choose_energy_in_units() {
    let (one, two) = ([ENERGY, ENERGY], [ENERGY, DOUBLE, ENERGY]);
    let doubles = [DOUBLE, DOUBLE];
    let (exactly, up_to) = (Selection::Units, Selection::UpToUnits);
    let kind = |selection: fn(Expr) -> Selection, n| selection(Expr::Const(n));
    // 互換モードか、付いているエネルギー、選ぶ個数、選ぶ順。
    let cases: [(bool, &[CardId], Selection, &[Pick]); 15] = [
        // 2 個ぶんの 1 枚だけで済む。
        (
            false,
            &two,
            kind(exactly, 2),
            &[(Some(1), &[0, 1, 2]), (None, &[0, 2])],
        ),
        (
            false,
            &two,
            kind(exactly, 2),
            &[(Some(1), &[0, 1, 2]), (Some(0), &[0, 2])],
        ),
        (
            false,
            &two,
            kind(exactly, 2),
            &[(Some(0), &[0, 1, 2]), (Some(1), &[1, 2])],
        ),
        (
            false,
            &doubles,
            kind(exactly, 2),
            &[(Some(0), &[0, 1]), (Some(1), &[1])],
        ),
        // 1 個なら、2 個ぶんの 1 枚を選んでも、もう 1 枚は選べない。
        (false, &two, kind(exactly, 1), &[(Some(1), &[0, 1, 2])]),
        // 3 個なら、1 個ぶんとして 3 枚まで。
        (
            false,
            &two,
            kind(exactly, 3),
            &[(Some(0), &[0, 1, 2]), (Some(1), &[1, 2]), (None, &[2])],
        ),
        (
            false,
            &two,
            kind(exactly, 3),
            &[(Some(0), &[0, 1, 2]), (Some(2), &[1, 2]), (Some(1), &[1])],
        ),
        // 足りなければ、すべてを選ぶ。
        (
            false,
            &one,
            kind(exactly, 3),
            &[(Some(1), &[0, 1]), (Some(0), &[0])],
        ),
        // 「まで」は途中でやめてよい。
        (false, &two, kind(up_to, 2), &[(None, &[0, 1, 2])]),
        (
            false,
            &two,
            kind(up_to, 2),
            &[(Some(0), &[0, 1, 2]), (None, &[1, 2])],
        ),
        (
            false,
            &two,
            kind(up_to, 2),
            &[(Some(1), &[0, 1, 2]), (Some(0), &[0, 2])],
        ),
        // 互換モードでは、必要な個数に届いたところで終える。
        (true, &two, kind(exactly, 2), &[(Some(1), &[0, 1, 2])]),
        (
            true,
            &two,
            kind(exactly, 2),
            &[(Some(0), &[0, 1, 2]), (Some(1), &[1, 2])],
        ),
        (true, &two, kind(up_to, 2), &[(Some(1), &[0, 1, 2])]),
        (
            true,
            &two,
            kind(up_to, 3),
            &[(Some(1), &[0, 1, 2]), (None, &[0, 2])],
        ),
    ];
    for (compatible, attached, selection, picks) in cases {
        let you = Side::new().active(pokemon(MON).energies(attached.iter().copied()));
        let mut scenario = scenario(you);
        if compatible {
            scenario = scenario.cabt_compatible();
        }
        let mut game = scenario.build();
        let energies = game.active(YOU).energies().to_vec();
        let (Selection::Units(Expr::Const(count)) | Selection::UpToUnits(Expr::Const(count))) =
            selection
        else {
            panic!("{selection:?}");
        };
        let any_time = matches!(selection, Selection::UpToUnits(_));
        let discard = Effect::discard_energy(Target::This, selection, V0);
        game.resolve(Effect::seq([discard, draw(0)]));
        let mut units = 0;
        for &(pick, offered) in picks {
            let mut expected: Vec<Choice> =
                offered.iter().map(|&i| Choice::Card(energies[i])).collect();
            if any_time || units >= count {
                expected.push(Choice::Done);
            }
            assert_eq!(game.decision().choices(), expected, "{count} {picks:?}");
            match pick {
                Some(i) => {
                    units += if attached[i] == DOUBLE { 2 } else { 1 };
                    game.choose(energies[i]);
                }
                None => game.done(),
            }
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction), "{picks:?}");
        let gone: Vec<usize> = picks.iter().filter_map(|&(pick, _)| pick).collect();
        let left: Vec<_> = (0..energies.len())
            .filter(|i| !gone.contains(i))
            .map(|i| energies[i])
            .collect();
        assert_eq!(game.active(YOU).energies(), left, "{picks:?}");
    }
}

/// タイプごとに 1 個ずつ選び、できるだけ多くのタイプのぶんを選ぶ（公式 Q&A のルギア「エレメンタルブラスト」と
/// プリズムエネルギー、レインボーエネルギー）。
#[test]
fn one_energy_is_chosen_for_each_type() {
    use EnergyType::{Fire, Grass, Lightning, Water};
    const F: CardId = CardId(101);
    const W: CardId = CardId(102);
    const G: CardId = CardId(103);
    const ANY: CardId = CardId(104);
    const ANY_TWO: CardId = CardId(105);
    let cards = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Colorless, 100))
        .add_energy(F, Fire)
        .add_energy(W, Water)
        .add_energy(G, Grass)
        .add_special_energy(ANY, Provides::AllTypes, 1)
        .add_special_energy(ANY_TWO, Provides::AllTypes, 2)
        .build();
    let effect = || {
        let each = Selection::OneOfEach(vec![Fire, Water, Lightning]);
        Effect::discard_energy(Target::This, each, V0)
    };
    // 付いているエネルギーと、選ぶ順。
    let cases: [(&[CardId], &[Pick]); 8] = [
        // プリズムエネルギーを炎のぶんにして、2 枚で終えることはできない。
        (
            &[F, W, ANY, G],
            &[(Some(2), &[0, 1, 2]), (Some(0), &[0, 1]), (Some(1), &[1])],
        ),
        (
            &[ANY, ANY, ANY],
            &[(Some(0), &[0, 1, 2]), (Some(1), &[1, 2]), (Some(2), &[2])],
        ),
        // 同じタイプは 1 個だけ。
        (&[F, F, W], &[(Some(1), &[0, 1, 2]), (Some(2), &[2])]),
        (&[F, F, G], &[(Some(0), &[0, 1])]),
        // 2 個ぶんの 1 枚は、2 つのタイプのぶんとしても、1 つのぶんとしても選べる。
        (&[ANY_TWO, F], &[(Some(0), &[0, 1]), (Some(1), &[1])]),
        (
            &[ANY_TWO, ANY_TWO, ANY],
            &[(Some(0), &[0, 1, 2]), (Some(2), &[1, 2]), (None, &[1])],
        ),
        (
            &[ANY_TWO, ANY_TWO, ANY],
            &[(Some(0), &[0, 1, 2]), (Some(2), &[1, 2]), (Some(1), &[1])],
        ),
        (&[G], &[]),
    ];
    for (attached, picks) in cases {
        let you = Side::new().active(pokemon(MON).energies(attached.iter().copied()));
        let opponent = Side::new().active(MON);
        let mut game = Scenario::new(cards.clone())
            .turn(3)
            .you(you)
            .opponent(opponent)
            .build();
        let energies = game.active(YOU).energies().to_vec();
        game.resolve(effect());
        for (at, &(pick, offered)) in picks.iter().enumerate() {
            let mut offered: Vec<Choice> =
                offered.iter().map(|&i| Choice::Card(energies[i])).collect();
            if at == 2 && attached == [ANY_TWO, ANY_TWO, ANY] {
                offered.push(Choice::Done);
            }
            assert_eq!(game.decision().choices(), offered, "{attached:?}");
            match pick {
                Some(i) => game.choose(energies[i]),
                None => game.done(),
            }
        }
        assert_eq!(
            game.waiting(),
            (YOU, DecisionKind::MainAction),
            "{attached:?}"
        );
        let chosen = picks.iter().filter(|(pick, _)| pick.is_some()).count();
        let left = attached.len() - chosen;
        assert_eq!(game.active(YOU).energies().len(), left, "{attached:?}");
    }
}

#[test]
fn healing_a_chosen_pokemon_needs_a_damaged_one() {
    // 上級ガイド p.27：選んだポケモンを回復するときも、ダメカンののったポケモンがいなければ使えない。
    let mut game = game(
        Side::new()
            .active(MON)
            .bench(OTHER)
            .hand([CHOSEN_HEAL_ITEM]),
    );
    assert!(!play_offered(&mut game, CHOSEN_HEAL_ITEM));
    let mut game = self::game(
        Side::new()
            .active(MON)
            .bench(pokemon(OTHER).counters(1))
            .hand([CHOSEN_HEAL_ITEM]),
    );
    assert!(play_offered(&mut game, CHOSEN_HEAL_ITEM));
}

#[test]
fn healing_the_pokemon_that_get_heads_needs_a_damaged_one() {
    // 上級ガイド p.27：コインでオモテが出たポケモンを回復するときも、回復しうるポケモンに
    // ダメカンがのっていなければ使えない。
    let mut game = game(Side::new().active(MON).bench(OTHER).hand([COIN_HEAL_ITEM]));
    assert!(!play_offered(&mut game, COIN_HEAL_ITEM));
    let mut game = self::game(
        Side::new()
            .active(MON)
            .bench(pokemon(OTHER).counters(1))
            .hand([COIN_HEAL_ITEM]),
    );
    assert!(play_offered(&mut game, COIN_HEAL_ITEM));
}

#[test]
fn a_saved_cost_must_match_the_card_and_the_player() {
    // 支払いの途中の保存データで、払うプレイヤーや枚数を書き換えても復元できない。
    let mut game = game(Side::new().active(MON).hand([COST_ITEM, OTHER, ENERGY]));
    game.play(COST_ITEM);
    game.decision();
    let value = serde_json::to_value(game.state()).unwrap();
    assert!(GameState::restore(value.clone(), game.catalog()).is_ok());
    for (key, tampered) in [
        ("player", serde_json::json!("P1")),
        ("count", serde_json::json!(1)),
    ] {
        let mut broken = value.clone();
        broken["stack"]["progress"]["Waiting"]["Play"]["PayCost"][key] = tampered;
        let error = GameState::restore(broken, game.catalog()).unwrap_err();
        assert!(error.to_string().contains("InconsistentFrame"), "{error}");
    }
}

#[test]
fn and_then_needs_the_first_sentence_for_abilities_too() {
    // 上級ガイド p.61、66：特性も、「その後」の前の文を行えなければ使えない。
    let mut game = game(Side::new().active(AND_THEN_ABILITY));
    assert!(!game.offers(ability(&game, None)));
    let mut game = self::game(Side::new().active(AND_THEN_ABILITY).hand([OTHER]));
    game.apply(ability(&game, None));
    let other = game.in_hand(YOU, OTHER);
    game.choose(other);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY, ENERGY]);
}

#[test]
fn up_to_needs_something_to_choose_for_trainers() {
    // 上級ガイド p.40〜41：「●●まで」のトレーナーズは、0 枚で何も変わらないなら使えない。
    // 選べるカードがあれば使える。
    let mut game = game(Side::new().active(MON).hand([UP_TO_ITEM]));
    assert!(!play_offered(&mut game, UP_TO_ITEM));
    let mut game = self::game(Side::new().active(MON).hand([UP_TO_ITEM, OTHER]));
    game.play(UP_TO_ITEM);
    // 選べるものがあれば、1 枚以上を選ぶ。
    assert!(!game.offers(Choice::Done));
}

#[test]
fn a_pokemon_guarded_from_trainers_does_not_stop_the_card() {
    // 上級ガイド p.65〜66：相手が手札から出したグッズ・サポートの効果を受けないポケモンがいても、
    // そのカードは使え、ほかの部分は行う。
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([PING_ITEM])
                .prizes([ENERGY])
                .deck([ENERGY; 5]),
        )
        .opponent(
            Side::new()
                .active(GUARDED)
                .prizes([ENERGY])
                .deck([ENERGY; 5]),
        )
        .build();
    assert!(play_offered(&mut game, PING_ITEM));
    game.play(PING_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).damage_counters().0, 0);
    assert_eq!(game.active(YOU).damage_counters().0, 1);
    assert_eq!(hand_len(&game), 1);

    // 自分のグッズの効果は受ける。
    let mut game = self::game(Side::new().active(GUARDED).hand([PING_ITEM]));
    game.play(PING_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).damage_counters().0, 1);
}

#[test]
fn trainers_that_would_change_nothing_by_new_effects_cannot_be_played() {
    // 上級ガイド p.7、9：のせ替えるダメカンが無いときは、使っても何も変わらないので使えない。
    let mut game = game(Side::new().active(MON).hand([MOVE_COUNTERS_ITEM]));
    assert!(!play_offered(&mut game, MOVE_COUNTERS_ITEM));
    let mut game = self::game(
        Side::new()
            .active(pokemon(MON).counters(1))
            .hand([MOVE_COUNTERS_ITEM]),
    );
    assert!(play_offered(&mut game, MOVE_COUNTERS_ITEM));
    // 対象を決めてから、取り除いた数を同じ変数に入れる。
    let mut game = self::game(Side::new().active(MON).hand([CHOSEN_MOVE_ITEM]));
    assert!(!play_offered(&mut game, CHOSEN_MOVE_ITEM));
    // 取り除けない道があっても、ほかの道で引けるなら使える。
    let mut game = self::game(Side::new().active(MON).hand([EITHER_DRAW_ITEM]));
    assert!(play_offered(&mut game, EITHER_DRAW_ITEM));

    let mut game = self::game(Side::new().active(MON).hand([PARALYZE_ITEM]));
    assert!(play_offered(&mut game, PARALYZE_ITEM));
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([PARALYZE_ITEM])
                .prizes([ENERGY]),
        )
        .opponent(Side::new().active(UNPARALYZABLE).prizes([ENERGY]))
        .build();
    // その特殊状態にならないポケモンにも使え、何も起きない（公式 Q&A のデンジャラス光線と
    // お祭り会場）。
    assert!(play_offered(&mut game, PARALYZE_ITEM));
    game.play(PARALYZE_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(game.active(OPPONENT).conditions().is_empty());
}

#[test]
fn collected_chosen_pokemon_keeps_the_candidates() {
    // 選んだポケモンを集め直して動かすときも、選べるポケモンがいれば使える。
    let mut game = game(Side::new().active(MON).hand([BENCH_TO_HAND_ITEM]));
    assert!(!play_offered(&mut game, BENCH_TO_HAND_ITEM));
    let mut game = self::game(
        Side::new()
            .active(MON)
            .bench(OTHER)
            .hand([BENCH_TO_HAND_ITEM]),
    );
    assert!(play_offered(&mut game, BENCH_TO_HAND_ITEM));
}

#[test]
fn collecting_nothing_cannot_be_played() {
    // 上級ガイド p.7、9：集めるカードが無ければ、もどすものが無いので使えない。
    let mut game = game(
        Side::new()
            .active(MON)
            .hand([RECYCLE_ITEM])
            .discard([OTHER]),
    );
    assert!(!play_offered(&mut game, RECYCLE_ITEM));
    let mut game = self::game(
        Side::new()
            .active(MON)
            .hand([RECYCLE_ITEM])
            .discard([ENERGY]),
    );
    game.play(RECYCLE_ITEM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Discard), [RECYCLE_ITEM]);

    // 相手の手札は見えないので、基本エネルギーが無くても、手札があれば使える。
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([HAND_DISCARD_ITEM])
                .prizes([ENERGY]),
        )
        .opponent(Side::new().active(OTHER).hand([OTHER]).prizes([ENERGY]))
        .build();
    assert!(play_offered(&mut game, HAND_DISCARD_ITEM));
    let mut game = Scenario::new(catalog())
        .you(
            Side::new()
                .active(MON)
                .hand([HAND_DISCARD_ITEM])
                .prizes([ENERGY]),
        )
        .opponent(Side::new().active(OTHER).prizes([ENERGY]))
        .build();
    assert!(!play_offered(&mut game, HAND_DISCARD_ITEM));
}

#[test]
fn a_repeat_that_changes_only_in_a_later_round_can_be_played() {
    // 変わるかを、くり返しの 2 回ぶんだけで決めつけない。3 回目に山札を引ける。
    let mut game = game(Side::new().active(MON).hand([LATE_DRAW_ITEM]));
    assert!(play_offered(&mut game, LATE_DRAW_ITEM));
}

/// 場のスタジアムの「自分の番ごとに1回」の効果（#124）。2 枚は名前の違うスタジアムで、どちらも
/// 使ったプレイヤーが山札を 1 枚引く。
fn stadium_effect_game() -> Game {
    const STADIUM_A: CardId = CardId(90);
    const STADIUM_B: CardId = CardId(91);
    let catalog = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
        .add_energy(ENERGY, EnergyType::Fire)
        .add_stadium_effect(STADIUM_A, UseEffect::new(draw(1)))
        .add_stadium_effect(STADIUM_B, UseEffect::new(draw(1)))
        .build();
    Scenario::new(catalog)
        .you(
            Side::new()
                .active(MON)
                .hand([STADIUM_B])
                .deck([ENERGY; 5])
                .prizes([ENERGY; 2]),
        )
        .opponent(
            Side::new()
                .active(MON)
                .stadium(STADIUM_A)
                .deck([ENERGY; 5])
                .prizes([ENERGY; 2]),
        )
        .build()
}

#[test]
fn stadium_effect_is_used_by_the_turn_player_once_per_stadium_name() {
    let mut game = stadium_effect_game();
    // 相手が出したスタジアムでも使え、「自分」は使うプレイヤー。
    game.apply(Choice::UseStadium);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 2);
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 0);
    assert!(!game.offers(Choice::UseStadium));
    // 回数は効果文ごとなので、名前の違うスタジアムに替えれば、その効果も使える。
    game.play(CardId(91));
    assert!(game.offers(Choice::UseStadium));
    game.apply(Choice::UseStadium);
    assert!(!game.offers(Choice::UseStadium));
    // 相手も、自分の番に使える。
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(game.offers(Choice::UseStadium));
}

/// 相手が出したスタジアムの効果でも、期間と待ち受けの「自分」は、使ったプレイヤーから数える。
#[test]
fn a_stadium_effect_counts_turns_from_its_user() {
    const STADIUM: CardId = CardId(90);
    let your_active = Target::Active(PlayerSpec::You);
    let usage = UseEffect::new(Effect::seq([
        Effect::ApplyContinuous {
            target: your_active,
            effect: ContinuousEffect::Cannot(PokemonAction::Retreat),
            duration: Duration::OwnNextTurn,
        },
        Effect::ApplyContinuousToPlayer {
            player: PlayerSpec::Opponent,
            recipients: Recipients::Players(Whose::Own),
            effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
            duration: Duration::OpponentsNextTurn,
            per: None,
        },
        Effect::Listen {
            target: your_active,
            trigger: Box::new(Trigger {
                when: TriggerWhen::EndOfTurn(Whose::Own),
                effect: draw(1),
            }),
            duration: Duration::ThisTurn,
        },
    ]));
    let catalog = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
        .add_energy(ENERGY, EnergyType::Fire)
        .add_item(DRAW_ITEM, UseEffect::new(draw(1)))
        .add_stadium_effect(STADIUM, usage)
        .build();
    let side = || {
        let active = pokemon(MON).energies([ENERGY; 2]);
        Side::new()
            .active(active)
            .bench(MON)
            .hand([DRAW_ITEM])
            .deck([ENERGY; 5])
            .prizes([ENERGY; 2])
    };
    let mut game = Scenario::new(catalog)
        .you(side())
        .opponent(side().stadium(STADIUM))
        .build();
    game.apply(Choice::UseStadium);
    assert!(game.offers(Choice::Retreat), "今の番には働かない");
    let hand = game.ids(YOU, Zone::Hand).len();
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand).len(), hand + 1);
    let item = game.in_hand(OPPONENT, DRAW_ITEM);
    assert!(!game.offers(Choice::Play { card: item }));
    assert!(game.offers(Choice::Retreat));
    game.end_turn();

    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(play_offered(&mut game, DRAW_ITEM));
    assert!(!game.offers(Choice::Retreat));
}

/// 山札をトラッシュされない効果は、相手が使ったスタジアムの効果は防がない。
#[test]
fn a_kept_deck_is_still_discarded_by_a_stadium() {
    const STADIUM: CardId = CardId(90);
    const MILL_ITEM: CardId = CardId(91);
    const KEEPER: CardId = CardId(92);
    let mill = || {
        UseEffect::new(Effect::DiscardDeckTop {
            player: PlayerSpec::Opponent,
            count: Expr::Const(1),
            store: Var(0),
        })
    };
    let keeps = Passive::new(Recipients::Players(Whose::Own), ContinuousEffect::KeepsDeck);
    let keeper = TestPokemon::basic(EnergyType::Fire, 100).ability([keeps]);
    let catalog = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
        .add_pokemon(KEEPER, keeper)
        .add_energy(ENERGY, EnergyType::Fire)
        .add_item(MILL_ITEM, mill())
        .add_stadium_effect(STADIUM, mill())
        .build();
    let you = Side::new().active(MON).hand([MILL_ITEM]).stadium(STADIUM);
    let opponent = Side::new().active(KEEPER).deck([ENERGY; 3]);
    let mut game = Scenario::new(catalog).you(you).opponent(opponent).build();
    let discarded = |game: &Game| game.ids(OPPONENT, Zone::Discard).len();
    game.play(MILL_ITEM);
    game.decision();
    assert_eq!(discarded(&game), 0);
    game.apply(Choice::UseStadium);
    game.decision();
    assert_eq!(discarded(&game), 1);
}

/// 山札をトラッシュされない効果は、相手が自分で選んだときだけ働かず、選んだあとの効果にはまた働く。
#[test]
fn a_kept_deck_is_discarded_when_its_owner_chooses_to() {
    const MILL_ITEM: CardId = CardId(91);
    const KEEPER: CardId = CardId(92);
    let mill = || Effect::DiscardDeckTop {
        player: PlayerSpec::Opponent,
        count: Expr::Const(1),
        store: Var(0),
    };
    let choose = |chooser| Effect::ChooseOne {
        chooser,
        options: vec![Effect::seq([mill(), mill()]), draw(1)],
    };
    for (chooser, player, kept) in [
        (PlayerSpec::Opponent, OPPONENT, 2),
        (PlayerSpec::You, YOU, 0),
    ] {
        let item = Effect::seq([choose(chooser), Effect::seq([mill(), mill()])]);
        let keeps = Passive::new(Recipients::Players(Whose::Own), ContinuousEffect::KeepsDeck);
        let keeper = TestPokemon::basic(EnergyType::Fire, 100).ability([keeps]);
        let catalog = TestCatalog::new()
            .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
            .add_pokemon(KEEPER, keeper)
            .add_energy(ENERGY, EnergyType::Fire)
            .add_item(MILL_ITEM, UseEffect::new(item))
            .build();
        let you = Side::new().active(MON).hand([MILL_ITEM]);
        let opponent = Side::new().active(KEEPER).deck([ENERGY; 6]);
        let mut game = Scenario::new(catalog).you(you).opponent(opponent).build();
        game.play(MILL_ITEM);
        assert_eq!(game.decision().player(), player);
        game.choose_option(0);
        game.decision();
        assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), kept);
    }
}

/// 山札を見て、選んだカードをトラッシュし、切る効果が防がれるときは、見ることも切ることもしない。ほかの部分は行う
/// （公式 Q&A のビーダルと、ミルホッグ「しなさだめ」、アローラ ベトベトン、ベロベルト「ベロベロらんぶ」）。
/// トラッシュしない効果（ドローンロトム）、スタジアムの効果、山札の持ち主が選んだ効果では、見て切る。
#[test]
fn a_kept_deck_is_neither_seen_nor_shuffled() {
    const USED: CardId = CardId(91);
    const KEEPER: CardId = CardId(92);
    let zone = CardSource::Zone {
        player: PlayerSpec::Opponent,
        zone: CardZone::Deck,
    };
    let look = || Effect::LookAtDeckTop {
        player: PlayerSpec::Opponent,
        count: Expr::Const(3),
        store: Var(0),
    };
    let look_at_bottom = Effect::LookAtDeckBottom {
        player: PlayerSpec::Opponent,
        count: Expr::Const(3),
        store: Var(0),
    };
    let choose = |from| Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from,
        filter: CardFilter::Any,
        selection: Selection::Exactly(Expr::Const(1)),
        store: Var(1),
    };
    let discard = || Effect::MoveCards {
        cards: Var(1),
        to: Destination::Discard,
    };
    let shuffle = || Effect::ShuffleDeck {
        player: PlayerSpec::Opponent,
    };
    let looked = CardSource::Looked(Var(0));
    let mill = || Effect::seq([look(), choose(looked), discard(), shuffle()]);
    let optional = Effect::Optional {
        chooser: PlayerSpec::You,
        effect: Box::new(discard()),
    };
    let chosen = |chooser| Effect::ChooseOne {
        chooser,
        options: vec![mill(), draw(1)],
    };
    let cases = [
        (mill(), false, true),
        (
            Effect::seq([look_at_bottom, choose(looked), discard(), shuffle()]),
            false,
            true,
        ),
        (
            Effect::seq([look(), choose(looked), optional, shuffle()]),
            false,
            true,
        ),
        (
            Effect::seq([choose(zone), discard(), shuffle()]),
            false,
            true,
        ),
        (chosen(PlayerSpec::You), false, true),
        (chosen(PlayerSpec::Opponent), false, false),
        (mill(), true, false),
        (Effect::seq([look(), shuffle()]), false, false),
    ];
    for (case, (effect, stadium, kept)) in cases.into_iter().enumerate() {
        let usage = UseEffect::new(Effect::seq([effect, draw(2)]));
        let keeps = Passive::new(Recipients::Players(Whose::Own), ContinuousEffect::KeepsDeck);
        let keeper = TestPokemon::basic(EnergyType::Fire, 100).ability([keeps]);
        let catalog = TestCatalog::new()
            .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
            .add_pokemon(KEEPER, keeper)
            .add_energy(ENERGY, EnergyType::Fire);
        let you = Side::new().active(MON).deck([ENERGY; 6]);
        let (catalog, you) = if stadium {
            (catalog.add_stadium_effect(USED, usage), you.stadium(USED))
        } else {
            (catalog.add_item(USED, usage), you.hand([USED]))
        };
        let opponent = Side::new().active(KEEPER).deck([ENERGY; 20]);
        let scenario = Scenario::new(catalog.build()).you(you).opponent(opponent);
        let mut game = scenario.build();
        game.decision();
        let before = game.state().zones(OPPONENT).deck().to_vec();
        let hand = game.ids(YOU, Zone::Hand).len();
        if stadium {
            game.apply(Choice::UseStadium);
        } else {
            game.play(USED);
        }
        while game.decision().kind() != DecisionKind::MainAction {
            let seen = before.iter().any(|&card| game.state().is_known(card, YOU));
            assert!(!kept || !seen, "{case}");
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        let after = game.state().zones(OPPONENT).deck();
        let seen = before.iter().any(|&card| game.state().is_known(card, YOU));
        assert_eq!(after == before, kept, "{case}");
        assert!(!kept || !seen, "{case}");
        let used = usize::from(!stadium);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), hand - used + 2, "{case}");
        game.state().check_invariants().unwrap();
    }
}

/// 防がれたあとに、同じ効果のほかの部分で山札にカードをもどしたら、切る。
#[test]
fn a_kept_deck_is_shuffled_when_cards_return_to_it() {
    const ITEM: CardId = CardId(91);
    const KEEPER: CardId = CardId(92);
    let shuffle = || Effect::ShuffleDeck {
        player: PlayerSpec::Opponent,
    };
    let effect = Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::Opponent,
            count: Expr::Const(3),
            store: Var(0),
        },
        Effect::MoveCards {
            cards: Var(0),
            to: Destination::Discard,
        },
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::Opponent,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Any,
            store: Var(1),
        },
        Effect::MoveCards {
            cards: Var(1),
            to: Destination::DeckTop,
        },
        shuffle(),
    ]);
    let keeps = Passive::new(Recipients::Players(Whose::Own), ContinuousEffect::KeepsDeck);
    let keeper = TestPokemon::basic(EnergyType::Fire, 100).ability([keeps]);
    let catalog = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
        .add_pokemon(KEEPER, keeper)
        .add_energy(ENERGY, EnergyType::Fire)
        .add_item(ITEM, UseEffect::new(effect))
        .build();
    let you = Side::new().active(MON).hand([ITEM]);
    let opponent = Side::new().active(KEEPER);
    let opponent = opponent.deck([ENERGY; 20]).discard([ENERGY]);
    let mut game = Scenario::new(catalog).you(you).opponent(opponent).build();
    game.decision();
    let before = game.state().zones(OPPONENT).deck().to_vec();
    game.play(ITEM);
    game.decision();
    let after = game.state().zones(OPPONENT).deck();
    assert_eq!(after.len(), 21);
    assert_ne!(after[..20], before);
}

/// スタジアムの効果がかけたリスナーは、スタジアムが替わったあとや、相手の番に働いても、使った人が選ぶ。
#[test]
fn a_listener_from_a_stadium_asks_its_user() {
    const STADIUM: CardId = CardId(90);
    const OTHER_STADIUM: CardId = CardId(91);
    let start = |whose, duration| {
        let usage = UseEffect::new(Effect::Listen {
            target: Target::Active(PlayerSpec::You),
            trigger: Box::new(Trigger {
                when: TriggerWhen::EndOfTurn(whose),
                effect: Effect::Optional {
                    chooser: PlayerSpec::You,
                    effect: Box::new(draw(1)),
                },
            }),
            duration,
        });
        let catalog = TestCatalog::new()
            .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
            .add_energy(ENERGY, EnergyType::Fire)
            .add_stadium_effect(STADIUM, usage)
            .add_stadium(OTHER_STADIUM, [])
            .build();
        let side = || {
            Side::new()
                .active(MON)
                .deck([ENERGY; 5])
                .prizes([ENERGY; 2])
        };
        let mut game = Scenario::new(catalog)
            .you(side().hand([OTHER_STADIUM]))
            .opponent(side().stadium(STADIUM))
            .build();
        game.apply(Choice::UseStadium);
        game
    };
    let answer = |game: &mut Game| {
        let decision = game.decision();
        assert_eq!(decision.player(), YOU);
        game.state().check_invariants().unwrap();
        let hand = game.ids(YOU, Zone::Hand).len();
        game.yes();
        let _ = game.waiting();
        hand
    };

    let mut game = start(Whose::Own, Duration::ThisTurn);
    game.play(OTHER_STADIUM);
    game.end_turn();
    let hand = answer(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), hand + 1);

    let mut game = start(Whose::Opponent, Duration::OpponentsNextTurn);
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.end_turn();
    // 相手の番の終わりに 1 枚、続く自分の番の始めに 1 枚。
    let hand = answer(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), hand + 2);
}

#[test]
fn recorded_stadium_effect_must_be_a_stadium() {
    let mut game = stadium_effect_game();
    let active = game.active(YOU).card();
    game.state_mut().mark_stadium_effect_used(active).unwrap();
    assert!(
        game.state()
            .check_invariants()
            .unwrap_err()
            .contains(&crate::state::InvariantViolation::NotStadium(active))
    );
}

/// 上級ガイド p.40〜41：トレーナーズと特性は、1 枚も選ばないことで何も変わらないと分かっている
/// 使い方ができない。公式 Q&A（カメックス「みずびたし」）でも、手札から 1 枚以上を選ぶとされている。
#[test]
fn choosing_none_is_not_offered_when_it_would_change_nothing() {
    // 「2 枚まで」は、1 枚か 2 枚。
    let mut game = Scenario::new(catalog())
        .you(Side::new().active(MON).hand([UP_TO_ITEM, ENERGY, OTHER]))
        .opponent(Side::new().active(MON))
        .build();
    game.play(UP_TO_ITEM);
    let decision = game.decision();
    assert_eq!((decision.picks().min(), decision.picks().max()), (1, 2));
    assert!(!decision.offers(Choice::Done));
    let energy = game.in_hand(YOU, ENERGY);
    game.choose(energy);
    game.done();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);

    // 手札から条件つきで選ぶ特性も同じ。
    let mut game = Scenario::new(catalog())
        .you(Side::new().active(ATTACHER).hand([ENERGY]))
        .opponent(Side::new().active(MON))
        .build();
    let attacher = game.active(YOU).card();
    game.apply(Choice::UseAbility {
        pokemon: attacher,
        ability: AbilityIndex(0),
    });
    assert!(!game.offers(Choice::Done));
}

/// 上級ガイド p.68：手札から条件つきで選ぶときは、1 枚も選ばなくてもよい。先に山札を引いたか、
/// 選ばなくても続く効果で状況が変わるなら、選ばないことができる。
#[test]
fn choosing_none_is_offered_when_something_else_changes() {
    for item in [DRAW_THEN_DISCARD_ITEM, DISCARD_AND_DRAW_ITEM] {
        let mut game = Scenario::new(catalog())
            .you(
                Side::new()
                    .active(MON)
                    .hand([item, ENERGY])
                    .deck([OTHER, OTHER]),
            )
            .opponent(Side::new().active(MON))
            .build();
        game.play(item);
        assert!(game.offers(Choice::Done), "{item:?}");
        game.done();
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY, OTHER], "{item:?}");
    }
}

/// [`DRAW_ITEM`] が、山札を 1 枚引いたあとに `then` を行うグッズなら、続く選択を待つ場面。
fn after_drawing(then: Effect, you: Side) -> Game {
    let usage = UseEffect::new(Effect::seq([draw(1), then]));
    let you = you.hand([DRAW_ITEM]).bench(OTHER);
    let mut game = game_with(usage, you, Side::new().active(MON));
    game.play(DRAW_ITEM);
    game
}

fn may_choose_none(game: &mut Game) -> bool {
    game.offers(Choice::Done)
}

/// 上級ガイド p.41：トレーナーズと特性の「●●まで」は、1 から ●● までの数。先に何かを行っていても同じ。
#[test]
fn up_to_from_a_visible_place_is_at_least_one_after_other_effects() {
    let discard = || Side::new().discard([ENERGY; 3]);
    let mut game = after_drawing(up_to_two(CardZone::Discard), discard());
    let picks = game.decision().picks();
    assert_eq!((picks.min(), picks.max()), (1, 2));

    let pokemon = Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::You),
        filter: PokemonFilter::Any,
        selection: Selection::UpTo(Expr::Const(2)),
        store: V0,
    };
    let mut game = after_drawing(pokemon, Side::new());
    let picks = game.decision().picks();
    assert_eq!((picks.min(), picks.max()), (1, 2));

    // 見えない領域から種類を決めて選ぶときは、0 枚でもよい（p.16、68）。
    for zone in [CardZone::Deck, CardZone::Hand] {
        let mut game = after_drawing(up_to_two(zone), Side::new());
        assert!(may_choose_none(&mut game), "{zone:?}");
    }
    // 「好きなだけ」も 0 枚でよい。
    let any_number = Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: own(CardZone::Discard),
        filter: CardFilter::BasicEnergy,
        selection: Selection::AnyNumber,
        store: V0,
    };
    assert!(may_choose_none(&mut after_drawing(any_number, discard())));
}

/// どうぐの効果の「●●まで」も、1 から ●● までの数（上級ガイド p.41）。
#[test]
fn up_to_in_a_tool_effect_is_at_least_one() {
    let recover = Effect::seq([up_to_two(CardZone::Discard), move_to(Destination::Hand)]);
    let cards = TestCatalog::new()
        .add_pokemon(MON, TestPokemon::basic(EnergyType::Fire, 100))
        .add_energy(ENERGY, EnergyType::Fire)
        .add_tool_trigger(DRAW_ITEM, TriggerWhen::EndOfTurn(Whose::Own), recover)
        .build();
    let side = || Side::new().deck([ENERGY; 5]).prizes([ENERGY]);
    let holder = pokemon(MON).tools([DRAW_ITEM]);
    let mut game = Scenario::new(cards)
        .you(side().active(holder).discard([ENERGY]))
        .opponent(side().active(MON))
        .build();
    game.end_turn();
    let picks = game.decision().picks();
    assert_eq!((picks.min(), picks.max()), (1, 1));
}

/// 「それぞれ●枚まで」は、合わせて 1 枚以上（公式 Q&A のゴウカザル「かえんぶとう」）。
#[test]
fn up_to_some_of_each_is_at_least_one_in_all() {
    let choose = |filter, store| Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: own(CardZone::Discard),
        filter,
        selection: Selection::UpTo(Expr::Const(1)),
        store,
    };
    let each = || {
        Effect::seq([
            choose(CardFilter::BasicEnergy, V0),
            choose(CardFilter::Pokemon, Var(1)),
        ])
    };
    let both = || Side::new().discard([ENERGY, OTHER]);

    let mut game = after_drawing(each(), both());
    assert!(may_choose_none(&mut game));
    game.done();
    assert!(!may_choose_none(&mut game));

    let mut game = after_drawing(each(), both());
    let first = game.decision().choices()[0];
    game.apply(first);
    assert!(may_choose_none(&mut game));

    // 後の種類が無ければ、前の種類から選ぶ。
    let mut game = after_drawing(each(), Side::new().discard([ENERGY]));
    assert!(!may_choose_none(&mut game));
}

/// 何も変わらない使い方ができないのは、使う人の制限（上級ガイド p.40〜41）。相手が自分の手札から選ぶ
/// ときは、条件に合うカードを持っていても 0 枚を選べる（p.68）。
#[test]
fn the_opponent_may_choose_none_from_their_hand() {
    let mut game = Scenario::new(catalog())
        .you(Side::new().active(MON).hand([OPPONENT_DISCARD_ITEM]))
        .opponent(Side::new().active(MON).hand([ENERGY]))
        .build();
    game.play(OPPONENT_DISCARD_ITEM);
    assert_eq!(game.waiting().0, OPPONENT);
    assert!(game.offers(Choice::Done));
}

/// 引く枚数が 0 と分かっていれば使えない（上級ガイド p.7、9〜11）。使うカード自身は、使うと手札を
/// 離れるので数えない。
#[test]
fn drawing_up_to_a_number_needs_a_smaller_hand() {
    for (others, usable) in [(2, true), (3, false), (4, false)] {
        let mut hand = vec![ENERGY; others];
        hand.push(DRAW_UP_TO_THREE_ITEM);
        let mut game = game(Side::new().active(MON).hand(hand));
        assert_eq!(
            play_offered(&mut game, DRAW_UP_TO_THREE_ITEM),
            usable,
            "{others}"
        );
        if usable {
            game.play(DRAW_UP_TO_THREE_ITEM);
            assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
            assert_eq!(hand_len(&game), 3);
        }
    }
}

/// 公式 Q&A のナンジャモ：もどす手札が無ければ使えない。
#[test]
fn hiding_the_hand_needs_another_card_in_it() {
    let mut alone = game(Side::new().active(MON).hand([HAND_TO_BOTTOM_ITEM]));
    assert!(!play_offered(&mut alone, HAND_TO_BOTTOM_ITEM));
    let mut game = game(Side::new().active(MON).hand([HAND_TO_BOTTOM_ITEM, ENERGY]));
    assert!(play_offered(&mut game, HAND_TO_BOTTOM_ITEM));
}

/// 選んだ枚数で決まる効果は、選べるカードが無ければ何も変わらないので使えない。使えるときも、
/// 1 枚も選ばなければ何も変わらないので、1 枚以上を選ぶ（上級ガイド p.40〜41）。
#[test]
fn effects_counting_the_chosen_cards_need_at_least_one() {
    let hand = |cards: &[CardId]| Side::new().active(MON).hand(cards.iter().copied());
    let discard =
        |cards: &[CardId]| hand(&[RETURN_UP_TO_ITEM, OTHER]).discard(cards.iter().copied());
    for (item, without, with) in [
        (
            DISCARD_FOR_CARDS_ITEM,
            hand(&[DISCARD_FOR_CARDS_ITEM, OTHER]),
            hand(&[DISCARD_FOR_CARDS_ITEM, ENERGY, ENERGY]),
        ),
        (RETURN_UP_TO_ITEM, discard(&[OTHER]), discard(&[ENERGY; 2])),
    ] {
        assert!(!play_offered(&mut game(without), item), "{item:?}");
        let mut game = game(with);
        assert!(play_offered(&mut game, item), "{item:?}");
        game.play(item);
        assert!(!game.offers(Choice::Done), "{item:?}");
        let first = game.decision().choices()[0];
        game.apply(first);
        assert!(game.offers(Choice::Done), "{item:?}");
    }
}

/// 効果が `usage` のグッズ [`DRAW_ITEM`] だけを足したカードの場面。
fn game_with(usage: UseEffect, you: Side, opponent: Side) -> Game {
    let basic = || TestPokemon::basic(EnergyType::Fire, 100);
    let cards = TestCatalog::new()
        .add_pokemon(MON, basic())
        .add_pokemon(OTHER, basic())
        .add_energy(ENERGY, EnergyType::Fire)
        .add_item(DRAW_ITEM, usage)
        .build();
    Scenario::new(cards)
        .you(you.active(MON).deck([ENERGY; 5]).prizes([ENERGY]))
        .opponent(opponent.prizes([ENERGY]))
        .build()
}

/// `hand` と [`DRAW_ITEM`] を手札に、`discard` をトラッシュに持って、`usage` のグッズを使えるか。
fn usable(usage: UseEffect, hand: &[CardId], discard: &[CardId]) -> bool {
    let hand = hand.iter().copied().chain([DRAW_ITEM]);
    let you = Side::new().hand(hand).discard(discard.iter().copied());
    play_offered(
        &mut game_with(usage, you, Side::new().active(MON)),
        DRAW_ITEM,
    )
}

fn cards_matching(zone: CardZone, filter: CardFilter) -> Expr {
    Expr::CardsMatching {
        from: own(zone),
        filter,
    }
}

/// 使えるかは、コストを払ったあとの枚数で決まる（公式 Q&A のアイリスの闘志：使うカードを含めて
/// 手札が 8 枚なら使えない）。
#[test]
fn the_hand_is_counted_after_paying_the_cost() {
    let until_six = || Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Sub(
            Box::new(Expr::Const(6)),
            Box::new(Expr::CardsIn {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            }),
        ),
    };
    for (others, usable) in [(6, true), (7, false), (8, false)] {
        let usage = UseEffect::new(until_six()).cost(UseCost::DiscardFromHand {
            filter: CardFilter::Any,
            count: 1,
        });
        assert_eq!(self::usable(usage, &vec![ENERGY; others], &[]), usable);
    }
}

/// コストで払うカードの種類が決まれば、手札とトラッシュの種類ごとの枚数も決まる。払うカードで
/// 枚数が変わるなら、使えるほうに倒す。
#[test]
fn cards_of_a_kind_are_counted_after_paying_the_cost() {
    let energies = |zone| cards_matching(zone, CardFilter::BasicEnergy);
    let all = |zone| cards_matching(zone, CardFilter::Any);
    let (hand, discard) = (CardZone::Hand, CardZone::Discard);
    let (any, energy) = (CardFilter::Any, CardFilter::BasicEnergy);
    // コスト、数える枚数、要る枚数、手札、トラッシュ、使えるか。
    type Case<'a> = (&'a CardFilter, Expr, u16, &'a [CardId], &'a [CardId], bool);
    let cases: [Case; 9] = [
        // コストのエネルギーは、手札からトラッシュへ移る。
        (&energy, energies(hand), 1, &[ENERGY], &[], false),
        (&energy, energies(hand), 1, &[ENERGY; 2], &[], true),
        (&energy, energies(discard), 1, &[ENERGY], &[], true),
        (&energy, energies(discard), 3, &[ENERGY], &[ENERGY], false),
        (&energy, all(discard), 2, &[ENERGY, OTHER], &[OTHER], true),
        (&energy, all(discard), 3, &[ENERGY, OTHER], &[OTHER], false),
        // 何を払っても、エネルギーはトラッシュに入らない。
        (&any, energies(discard), 1, &[OTHER; 2], &[], false),
        // 払うカードを選べるので、どちらにもなる。
        (&any, energies(discard), 1, &[ENERGY, OTHER], &[], true),
        (&any, energies(hand), 1, &[ENERGY, OTHER], &[], true),
    ];
    for (index, (paid, count, least, hand, discard, usable)) in cases.into_iter().enumerate() {
        let enough = Cond::Compare(count, Cmp::Ge, Expr::Const(least));
        let usage = UseEffect::new(Effect::when(enough, draw(1))).cost(UseCost::DiscardFromHand {
            filter: paid.clone(),
            count: 1,
        });
        assert_eq!(self::usable(usage, hand, discard), usable, "{index}");
    }
}

/// 見たカードの変数に中身があるかもしれなければ、その中から選べる数は分からない。
#[test]
fn choosing_from_a_filled_variable_may_change_something() {
    let usage = || {
        UseEffect::new(Effect::seq([
            Effect::CollectCards {
                from: own(CardZone::Discard),
                filter: CardFilter::BasicEnergy,
                store: V0,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Looked(V0),
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: Var(1),
            },
            Effect::MoveCards {
                cards: Var(1),
                to: Destination::Hand,
            },
        ]))
    };
    assert!(usable(usage(), &[], &[ENERGY]));
    assert!(!usable(usage(), &[], &[OTHER]));
}

/// 0 と分かった変数も、別のものを入れ直せば 0 とは限らない。
#[test]
fn a_refilled_variable_is_not_known_to_be_empty() {
    let remove = || Effect::RemoveDamageCounters {
        target: Target::Active(PlayerSpec::You),
        count: Expr::Const(1),
        store: V0,
    };
    let then_draw = |refill: Vec<Effect>| {
        let draw = Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Count(V0),
        };
        UseEffect::new(Effect::Seq([vec![remove()], refill, vec![draw]].concat()))
    };
    assert!(!usable(then_draw(vec![]), &[], &[ENERGY]));
    let this = |store| Effect::CollectPokemon {
        target: Target::Active(PlayerSpec::You),
        store,
    };
    let refills = [
        vec![Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: V0,
        }],
        vec![Effect::CollectCards {
            from: own(CardZone::Discard),
            filter: CardFilter::Any,
            store: V0,
        }],
        vec![this(V0)],
        vec![
            this(Var(1)),
            Effect::FlipCoinForEach {
                pokemon: Var(1),
                heads: V0,
            },
        ],
    ];
    for refill in refills {
        let usage = then_draw(refill.clone());
        assert!(usable(usage, &[], &[ENERGY]), "{refill:?}");
    }
}

/// 好きなカードを「●●枚まで」山札から選ぶときは、1 枚以上を選ぶ（公式 Q&A のカシオペア、ハッサク）。
/// 種類を決めていれば見つからなくてもよい（上級ガイド p.16、68〜69）。「好きなだけ」は 0 枚でもよい。
#[test]
fn up_to_any_cards_from_the_deck_is_at_least_one() {
    let up_to = || Selection::UpTo(Expr::Const(2));
    let (deck, looked) = (own(CardZone::Deck), CardSource::Looked(Var(1)));
    for (from, filter, selection, may_choose_none) in [
        (deck, CardFilter::Any, up_to(), false),
        (looked, CardFilter::Any, up_to(), false),
        (deck, CardFilter::BasicEnergy, up_to(), true),
        (looked, CardFilter::BasicEnergy, up_to(), true),
        (looked, CardFilter::Any, Selection::AnyNumber, true),
    ] {
        let usage = UseEffect::new(Effect::seq([
            Effect::LookAtDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(3),
                store: Var(1),
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from,
                filter: filter.clone(),
                selection: selection.clone(),
                store: V0,
            },
            move_to(Destination::Hand),
        ]));
        let you = Side::new().hand([DRAW_ITEM]);
        let mut game = game_with(usage, you, Side::new().active(MON));
        game.play(DRAW_ITEM);
        let offered = game.offers(Choice::Done);
        assert_eq!(
            offered, may_choose_none,
            "{from:?} {filter:?} {selection:?}"
        );
    }
}

/// すでに同じ特殊状態なら、何も変わらない（公式 Q&A のデンジャラス光線）。のせるダメカンの数が
/// 違うどくは、新しいどくになるので変わる（公式 Q&A のドオーex「どくのぬまち」）。
#[test]
fn a_condition_the_target_already_has_is_not_a_change() {
    use SpecialCondition::{Asleep, Burned, Confused, Poisoned};
    let opponents = Target::Active(PlayerSpec::Opponent);
    let burn_and_confuse = Effect::seq([
        Effect::apply_condition(opponents, Burned),
        Effect::apply_condition(opponents, Confused),
    ]);
    let poison = |counters| Effect::ApplyCondition {
        target: opponents,
        condition: Poisoned,
        counters,
    };
    let cases: [(Effect, &[SpecialCondition], bool); 7] = [
        (burn_and_confuse.clone(), &[Burned, Confused], false),
        (burn_and_confuse.clone(), &[Burned], true),
        (burn_and_confuse.clone(), &[Confused], true),
        (burn_and_confuse.clone(), &[Burned, Asleep], true),
        (burn_and_confuse, &[], true),
        (poison(None), &[Poisoned], false),
        (poison(Some(3)), &[Poisoned], true),
    ];
    for (effect, conditions, usable) in cases {
        let active = conditions
            .iter()
            .fold(pokemon(MON), |mon, &condition| mon.condition(condition));
        let you = Side::new().hand([DRAW_ITEM]);
        let mut game = game_with(UseEffect::new(effect), you, Side::new().active(active));
        assert_eq!(play_offered(&mut game, DRAW_ITEM), usable, "{conditions:?}");
    }
}

/// 条件が分からなければ使えるほうに倒し、分かれば「または」「かつ」もそのとおりに判定する。
#[test]
fn combined_conditions_are_judged_after_paying_the_cost() {
    let energies = |zone, least| {
        let count = cards_matching(zone, CardFilter::BasicEnergy);
        Cond::Compare(count, Cmp::Ge, Expr::Const(least))
    };
    let (hand, discard) = (CardZone::Hand, CardZone::Discard);
    let deck = |least| {
        let count = cards_matching(CardZone::Deck, CardFilter::Any);
        Cond::Compare(count, Cmp::Ge, Expr::Const(least))
    };
    let no = || deck(99);
    let yes = || deck(1);
    // 手札がエネルギー 1 枚とほか 1 枚なら、何を払うかで変わる。
    let unknown = || energies(hand, 1);
    for (index, (cond, usable)) in [
        (Cond::Or(vec![no(), yes()]), true),
        (Cond::Or(vec![no(), no()]), false),
        (Cond::Or(vec![no(), unknown()]), true),
        (Cond::And(vec![yes(), no()]), false),
        (Cond::And(vec![unknown(), no()]), false),
        (Cond::And(vec![yes(), unknown()]), true),
        // 分からない条件を否定しても、分からないまま。
        (Cond::Not(Box::new(unknown())), true),
        (Cond::Not(Box::new(Cond::And(vec![yes(), unknown()]))), true),
        (Cond::Not(Box::new(energies(discard, 9))), true),
        // 山札の中身は、使うまで分からない。
        (energies(CardZone::Deck, 60), true),
    ]
    .into_iter()
    .enumerate()
    {
        let usage = UseEffect::new(Effect::when(cond, draw(1))).cost(UseCost::DiscardFromHand {
            filter: CardFilter::Any,
            count: 1,
        });
        assert_eq!(
            self::usable(usage, &[ENERGY, OTHER], &[]),
            usable,
            "{index}"
        );
    }
}

/// コストを払うのは自分なので、相手の手札の枚数は変わらない。
#[test]
fn a_cost_does_not_change_the_opponents_hand() {
    let one = Cond::Compare(
        Expr::CardsIn {
            player: PlayerSpec::Opponent,
            zone: CardZone::Hand,
        },
        Cmp::Ge,
        Expr::Const(1),
    );
    let usage = UseEffect::new(Effect::when(one, draw(1))).cost(UseCost::DiscardFromHand {
        filter: CardFilter::Any,
        count: 1,
    });
    let you = Side::new().hand([DRAW_ITEM, OTHER]);
    let opponent = Side::new().active(MON).hand([ENERGY]);
    assert!(play_offered(
        &mut game_with(usage, you, opponent),
        DRAW_ITEM
    ));
}
