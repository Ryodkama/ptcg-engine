//! トリガーと順番を決める人のテスト。カードは架空のもの。

mod attaching;
mod entering;
mod from_hand;
mod moves;
mod returning;

use std::num::NonZeroU32;
use std::sync::Arc;

use super::*;
use crate::applied::{AppliedKind, Duration};
use crate::catalog::{
    CardCatalog, ContinuousEffect, DamageCondition, DeclaredWhen, DiscardTurn, EnergyType,
    FieldFilter, KnockOutCondition, Passive, PassiveCondition, Position, Provides, Recipients,
    SpecialEnergyDef, Stage, UseEffect,
};
use crate::damage::{DamageCounters, DamageSpec};
use crate::decision::{AbortReason, Choice, DecisionKind, NewActiveReason, Outcome, StepResult};
use crate::effect::{
    AttackSource, CardFilter, CardSource, CardZone, Cond, Destination, Expr, PlayerSpec,
    PokemonFilter, PokemonGroup, Recipient, Selection, Target, Var,
};
use crate::event::{Event, EventRecording};
use crate::ids::{AbilityIndex, CardId, CardIdx};
use crate::knockout::KnockOutFrame;
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::Zone;

/// 特性の無いたねポケモン。HP 100。
const PLAIN: CardId = CardId(1);
/// このポケモンにエネルギーをつけるたび、相手のバトルポケモンにダメカンを 1 個のせる。
const ON_ATTACH: CardId = CardId(2);
/// 自分のポケモンにエネルギーをつけるたび、相手のバトルポケモンにダメカンを 2 個のせる。
const ON_OWN_ATTACH: CardId = CardId(3);
/// 相手がポケモンにエネルギーをつけるたび、相手のバトルポケモンにダメカンを 3 個のせる。
const ON_OPPONENT_ATTACH: CardId = CardId(4);
/// このポケモンがワザのダメージを受けたとき、相手のバトルポケモンにダメカンを 1 個のせる。
const ON_DAMAGED: CardId = CardId(5);
/// [`ON_DAMAGED`] と同じで、ダメカンを 2 個のせる。
const ON_DAMAGED_TWO: CardId = CardId(6);
/// 自分の番の終わりに、相手のバトルポケモンにダメカンを 1 個のせる。
const END_OF_OWN_TURN: CardId = CardId(7);
/// 手札からベンチに出したとき、1 回使える：相手のバトルポケモンにダメカンを 1 個のせる。
const BENCH_DECLARED: CardId = CardId(8);
/// [`PLAIN`] から進化する 1 進化ポケモン。進化させたとき、1 回使える：
/// 相手のバトルポケモンにダメカンを 2 個のせる。
const EVOLVE_DECLARED: CardId = CardId(9);
/// このポケモンにエネルギーをつけるたび、山札の上のエネルギーをつけてから山札の上にもどす。
/// 判断を挟まずに、つけるたびの効果が終わらずに続く。
const ATTACH_LOOP: CardId = CardId(10);
const ENERGY: CardId = CardId(11);
/// 【無】2 個ぶんの特殊エネルギー。
const DOUBLE: CardId = CardId(12);
/// どうぐ：自分の番の終わりに、このカードをつけているポケモンにダメカンを 1 個のせる。
const END_TOOL: CardId = CardId(16);
/// スタジアム：おたがいの場のポケモンのどうぐの効果がなくなる。
const NO_TOOLS: CardId = CardId(17);
/// [`EVOLVE_DECLARED`] から進化する 2 進化ポケモン。進化させたとき、1 回使える：
/// 相手のバトルポケモンにダメカンを 3 個のせる。
const STAGE2_DECLARED: CardId = CardId(13);
/// 手札の 2 進化ポケモンを、場のたねポケモンにのせて 1 進化をとばして進化させるグッズ。
const SKIP_EVOLVE: CardId = CardId(14);
/// [`SKIP_EVOLVE`] と同じだが、選んだカードの進化元が場にいるときだけ進化させる。
const SKIP_EVOLVE_IF: CardId = CardId(15);
/// 手札のポケモンを選び、場のポケモンを選んでのせて進化させるグッズ。時期の制限を書いていない。
const EVOLVE_ANY: CardId = CardId(18);

fn counters_on_opponent(count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(count),
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp);
    TestCatalog::new()
        .add_pokemon(PLAIN, basic(100))
        .add_pokemon(
            ON_ATTACH,
            basic(100).trigger(
                TriggerWhen::EnergyAttached(TriggerPokemon::This),
                counters_on_opponent(1),
            ),
        )
        .add_pokemon(
            ON_OWN_ATTACH,
            basic(100).trigger(
                TriggerWhen::EnergyAttached(TriggerPokemon::Field(Whose::Own)),
                counters_on_opponent(2),
            ),
        )
        .add_pokemon(
            ON_OPPONENT_ATTACH,
            basic(100).trigger(
                TriggerWhen::EnergyAttached(TriggerPokemon::Field(Whose::Opponent)),
                counters_on_opponent(3),
            ),
        )
        .add_pokemon(
            ON_DAMAGED,
            basic(100).trigger(TriggerWhen::Damaged, counters_on_opponent(1)),
        )
        .add_pokemon(
            ON_DAMAGED_TWO,
            basic(100).trigger(TriggerWhen::Damaged, counters_on_opponent(2)),
        )
        .add_pokemon(
            END_OF_OWN_TURN,
            basic(100)
                .attack(&[], 10)
                .trigger(TriggerWhen::EndOfTurn(Whose::Own), counters_on_opponent(1)),
        )
        .add_pokemon(
            BENCH_DECLARED,
            basic(100).declared(DeclaredWhen::PlayedToBench, counters_on_opponent(1)),
        )
        .add_pokemon(
            EVOLVE_DECLARED,
            basic(130)
                .evolves_from(Stage::Stage1, PLAIN)
                .declared(DeclaredWhen::Evolved, counters_on_opponent(2)),
        )
        .add_pokemon(
            ATTACH_LOOP,
            basic(100).trigger(
                TriggerWhen::EnergyAttached(TriggerPokemon::This),
                Effect::seq([
                    Effect::LookAtDeckTop {
                        player: PlayerSpec::You,
                        count: Expr::Const(1),
                        store: Var(0),
                    },
                    Effect::AttachEnergy {
                        cards: Var(0),
                        to: Target::This,
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::DeckTop,
                    },
                ]),
            ),
        )
        .add_tool_trigger(
            END_TOOL,
            TriggerWhen::EndOfTurn(Whose::Own),
            Effect::PlaceDamageCounters {
                target: Target::This,
                count: Expr::Const(1),
            },
        )
        .add_stadium(
            NO_TOOLS,
            [Passive::new(
                Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
                ContinuousEffect::NegateTools,
            )],
        )
        .add_pokemon(
            STAGE2_DECLARED,
            basic(160)
                .evolves_from(Stage::Stage2, EVOLVE_DECLARED)
                .declared(DeclaredWhen::Evolved, counters_on_opponent(3)),
        )
        .add_item(SKIP_EVOLVE, UseEffect::new(skip_evolve(None)))
        .add_item(
            EVOLVE_ANY,
            UseEffect::new(Effect::seq([
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Zone {
                        player: PlayerSpec::You,
                        zone: CardZone::Hand,
                    },
                    filter: CardFilter::Pokemon,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: Var(0),
                },
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Field(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: Var(1),
                },
                Effect::Evolve {
                    card: Var(0),
                    pokemon: Var(1),
                },
            ])),
        )
        .add_item(
            SKIP_EVOLVE_IF,
            UseEffect::new(skip_evolve(Some(Cond::has_pokemon(
                PokemonGroup::Field(PlayerSpec::You),
                PokemonFilter::SkipsStage1Into(Var(0)),
            )))),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .add_special_energy(
            DOUBLE,
            crate::catalog::Provides::Type(EnergyType::Colorless),
            2,
        )
        .build()
}

/// 手札の 2 進化ポケモンを選び、場のたねポケモンを選んで、1 進化をとばして進化させる。
/// `cond` があれば、手札のカードを選んだあと、満たすときだけポケモンを選ぶ。
fn skip_evolve(cond: Option<Cond>) -> Effect {
    let evolve = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::SkipsStage1Into(Var(0)),
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(1),
        },
        Effect::Evolve {
            card: Var(0),
            pokemon: Var(1),
        },
    ]);
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::SkipsStage1,
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(0),
        },
        match cond {
            Some(cond) => Effect::when(cond, evolve),
            None => evolve,
        },
    ])
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards())
        .you(you.prizes([PLAIN]))
        .opponent(opponent.prizes([PLAIN]))
}

fn attach(game: &mut Game, to: CardIdx) {
    let energy = game.in_hand(YOU, ENERGY);
    game.apply(Choice::Attach { energy, to });
}

/// 効果でのせたダメカンの数を、のせた順に。
fn placed(game: &mut Game) -> Vec<u16> {
    game.state_mut()
        .take_events()
        .events()
        .filter_map(|event| {
            if let Event::DamageCountersPlaced { counters, .. } = event {
                Some(counters.0)
            } else {
                None
            }
        })
        .collect()
}

/// 番の中の行動を待っている間に、`events` を出して `timing` で照合する。
fn fire(game: &mut Game, timing: TriggerTiming, events: &[TriggerEvent]) {
    let state = game.state_mut();
    state.interrupt_with(std::iter::empty());
    for &event in events {
        state.push_trigger_event(event);
    }
    queue(state, timing);
}

fn damaged(game: &Game, pokemon: CardIdx, received: bool) -> TriggerEvent {
    let pokemon = game.state().pokemon_id(pokemon).unwrap();
    TriggerEvent::Damaged {
        pokemon,
        received,
        in_active_by_opponent: received,
        by_opponent: false,
        counters: DamageCounters::default(),
        heard_by: None,
    }
}

/// `pokemon` の特性を、この番のあいだなくす。
fn negate_abilities(game: &mut Game, pokemon: CardIdx) {
    let source = game.active(YOU).card();
    game.state_mut()
        .apply_owners_effect(
            pokemon,
            AppliedKind::Continuous(ContinuousEffect::NegateAbilities),
            Duration::ThisTurn,
            Origin::Attack(source),
        )
        .unwrap();
}

/// 順番を選ぶ判断を待っていることを確かめ、選べる出どころを返す。
fn order_decision(game: &mut Game, orderer: PlayerId, timing: TriggerTiming) -> Vec<Choice> {
    let decision = game.decision();
    assert_eq!(
        (decision.player(), decision.kind()),
        (orderer, DecisionKind::TriggerOrder { timing })
    );
    decision.choices().to_vec()
}

fn assert_main(game: &mut Game) {
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// 上級ガイド p.14、52、54、62（G45、R22）：順番を決める人は時期ごとに 1 人に決まっている。
/// ダメージを受けたときとポケモンチェックは番のプレイヤーの相手、ほかは番のプレイヤー。
/// docs/design.md 7 章「同時に起きたトリガーの順番を決める人」。
#[test]
fn the_orderer_is_fixed_for_each_timing() {
    for (number, current) in [(1, PlayerId::P0), (2, PlayerId::P1)] {
        let turn = TurnInfo::nth(NonZeroU32::new(number).unwrap(), PlayerId::P0);
        assert_eq!(turn.player(), current);
        let expected = [
            (TriggerTiming::OnDamaged, current.opponent()),
            (TriggerTiming::OnKnockOut, current),
            (TriggerTiming::OnAttachEnergy, current),
            (TriggerTiming::EndOfTurn, current),
            (TriggerTiming::Checkup, current.opponent()),
        ];
        for (timing, orderer) in expected {
            assert_eq!(timing.orderer(turn), orderer, "{timing:?}");
        }
    }
}

/// docs/design.md 7 章「同時に起きたトリガーの順番を決める人」：互換モードでは、番の中は公式と
/// 同じ人が決め、ポケモンチェックの間は時期によらず次の番を行うプレイヤーが決める。
#[test]
fn the_orderer_during_checkup_is_the_next_player_in_compat_mode() {
    let all = [
        TriggerTiming::OnDamaged,
        TriggerTiming::OnKnockOut,
        TriggerTiming::OnAttachEnergy,
        TriggerTiming::EndOfTurn,
        TriggerTiming::Checkup,
    ];
    let mut official = Scenario::new(cards()).build();
    let mut compat = Scenario::new(cards()).cabt_compatible().build();
    for timing in all {
        let expected = timing.orderer(official.state().turn().unwrap());
        assert_eq!(
            orderer(official.state(), timing),
            Some(expected),
            "{timing:?}"
        );
        assert_eq!(
            orderer(compat.state(), timing),
            Some(expected),
            "{timing:?}"
        );
    }
    for game in [&mut official, &mut compat] {
        let mut turn = game.state().turn().unwrap();
        turn.begin_checkup();
        game.state_mut().set_turn(turn);
    }
    // 番を行ったのは YOU なので、次の番を行うのは OPPONENT。
    for timing in all {
        let expected = timing.orderer(official.state().turn().unwrap());
        assert_eq!(
            orderer(official.state(), timing),
            Some(expected),
            "{timing:?}"
        );
        assert_eq!(
            orderer(compat.state(), timing),
            Some(OPPONENT),
            "{timing:?}"
        );
    }
}

/// 上級ガイド p.54：手札からエネルギーをつけると、「エネルギーをつけるたび」の効果が働く。
/// 効果のあとに番の中の行動を選ぶ。
#[test]
fn attaching_energy_from_hand_triggers_the_ability() {
    let mut game = scenario(
        Side::new().active(ON_ATTACH).hand([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    let active = game.active(YOU).card();
    attach(&mut game, active);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 上級ガイド p.29、54（G49）：1 枚で複数個ぶんのエネルギーをつけても、働くのは 1 回。
#[test]
fn a_multi_unit_energy_triggers_once() {
    let mut game = scenario(
        Side::new().active(ON_ATTACH).hand([DOUBLE]),
        Side::new().active(PLAIN),
    )
    .build();
    let active = game.active(YOU).card();
    let energy = game.in_hand(YOU, DOUBLE);
    game.apply(Choice::Attach { energy, to: active });
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// エネルギーをつけていないポケモンの「このポケモンにつけるたび」は働かない。
#[test]
fn attaching_to_another_pokemon_does_not_trigger_this_pokemon() {
    let mut game = scenario(
        Side::new().active(ON_ATTACH).bench(PLAIN).hand([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    let bench = game.bench(YOU, 0).card();
    attach(&mut game, bench);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 上級ガイド p.29、54（G49）：効果でつけたときも働き、つけた枚数ぶん働く。
/// 効果を解決し終えてから働く。
#[test]
fn attaching_energy_by_an_effect_triggers_once_per_card() {
    let mut game = scenario(
        Side::new().active(ON_ATTACH).deck([ENERGY, ENERGY, ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    game.resolve(Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(2),
            store: Var(0),
        },
        Effect::AttachEnergy {
            cards: Var(0),
            to: Target::This,
        },
    ]));
    assert_main(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 2);
    assert_eq!(placed(&mut game), [1, 1]);
}

/// 上級ガイド p.54（G45）：エネルギーをつけるたびの効果が 2 つ以上働くときは、番のプレイヤーが
/// 相手の効果も含めて順番を決める。残りから 1 つずつ選ぶ。
#[test]
fn the_turn_player_orders_attach_triggers_one_at_a_time() {
    let mut game = scenario(
        Side::new()
            .active(ON_ATTACH)
            .bench(ON_OWN_ATTACH)
            .hand([ENERGY]),
        Side::new().active(ON_OPPONENT_ATTACH),
    )
    .build();
    let active = game.active(YOU).card();
    let bench = game.bench(YOU, 0).card();
    let theirs = game.active(OPPONENT).card();
    attach(&mut game, active);
    let choices = order_decision(&mut game, YOU, TriggerTiming::OnAttachEnergy);
    assert_eq!(
        choices,
        [
            Choice::Card(active),
            Choice::Card(bench),
            Choice::Card(theirs)
        ]
    );
    game.choose(theirs);
    let choices = order_decision(&mut game, YOU, TriggerTiming::OnAttachEnergy);
    assert_eq!(choices, [Choice::Card(active), Choice::Card(bench)]);
    game.choose(bench);
    // 残りが 1 つなら、選ばずに行う。
    assert_main(&mut game);
    assert_eq!(placed(&mut game), [3, 2, 1]);
}

/// 上級ガイド p.52（G45）：ダメージを受けたときの効果の順番は、ワザを受けたポケモンの持ち主が決める。
/// ワザの手順の段階 6（#80）の代わりに、照合の出来事を直接出して確かめる。
#[test]
fn the_damaged_side_orders_on_damaged_triggers() {
    let mut game = scenario(
        Side::new().active(PLAIN),
        Side::new().active(ON_DAMAGED).bench(ON_DAMAGED_TWO),
    )
    .build();
    let active = game.active(OPPONENT).card();
    let bench = game.bench(OPPONENT, 0).card();
    let events = [damaged(&game, active, true), damaged(&game, bench, true)];
    fire(&mut game, TriggerTiming::OnDamaged, &events);
    let choices = order_decision(&mut game, OPPONENT, TriggerTiming::OnDamaged);
    assert_eq!(choices, [Choice::Card(active), Choice::Card(bench)]);
    game.choose(bench);
    assert_main(&mut game);
    // 「相手」は特性の持ち主から見るので、番のプレイヤーのバトルポケモンにのる。
    assert_eq!(placed(&mut game), [2, 1]);
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
}

/// 上級ガイド p.51：「ダメージを受けたとき」は、10 以上のダメージを受けたときだけ働く。
#[test]
fn on_damaged_needs_received_damage() {
    let mut game = scenario(Side::new().active(PLAIN), Side::new().active(ON_DAMAGED)).build();
    let active = game.active(OPPONENT).card();
    let events = [damaged(&game, active, false)];
    fire(&mut game, TriggerTiming::OnDamaged, &events);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// 上級ガイド p.62〜63（G48）：照合する時点の派生値で、特性が有効かを決める。ダメージを受けたあと、
/// 照合する前に特性がなくなったポケモンの「ダメージを受けたとき」は働かない。
#[test]
fn abilities_negated_before_matching_do_not_trigger() {
    let mut game = scenario(Side::new().active(PLAIN), Side::new().active(ON_DAMAGED)).build();
    let theirs = game.active(OPPONENT).card();
    let events = [damaged(&game, theirs, true)];
    let state = game.state_mut();
    state.interrupt_with(std::iter::empty());
    for event in events {
        state.push_trigger_event(event);
    }
    // 段階 5 の効果で特性がなくなった。
    negate_abilities(&mut game, theirs);
    queue(game.state_mut(), TriggerTiming::OnDamaged);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// 期限付きのリスナー：「次の相手の番、このポケモンがワザのダメージを受けたとき」は、次の相手の番
/// にだけ働き、その次の番には働かない。
#[test]
fn delayed_listeners_work_only_during_their_duration() {
    let mut game = scenario(
        Side::new().active(PLAIN).deck([PLAIN, PLAIN, PLAIN]),
        Side::new().active(PLAIN).deck([PLAIN, PLAIN, PLAIN]),
    )
    .build();
    let mine = game.active(YOU).card();
    game.resolve(Effect::Listen {
        target: Target::This,
        trigger: Box::new(Trigger {
            when: TriggerWhen::Damaged,
            effect: counters_on_opponent(1),
        }),
        duration: Duration::OpponentsNextTurn,
    });
    assert_main(&mut game);
    // この番は、まだ働かない。
    let events = [damaged(&game, mine, true)];
    fire(&mut game, TriggerTiming::OnDamaged, &events);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));

    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    fire(&mut game, TriggerTiming::OnDamaged, &events);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    // 「相手」はリスナーをかけた効果を使ったプレイヤーから見る。
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));

    game.end_turn();
    assert_main(&mut game);
    fire(&mut game, TriggerTiming::OnDamaged, &events);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 上級ガイド p.62：番の終わりの効果は、「この番」の効果が消える前に行うので、この番のあいだの
/// リスナーも働く。相手の「自分の番の終わり」は働かない。
#[test]
fn end_of_turn_triggers_include_listeners_for_this_turn() {
    let mut game = scenario(
        Side::new().active(END_OF_OWN_TURN).deck([PLAIN]),
        Side::new().active(END_OF_OWN_TURN).deck([PLAIN]),
    )
    .build();
    game.resolve(Effect::Listen {
        target: Target::This,
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: counters_on_opponent(2),
        }),
        duration: Duration::ThisTurn,
    });
    assert_main(&mut game);
    game.end_turn();
    // 特性と、ワザでかけたリスナーは出どころのカードが同じなので、1 つの選択肢にまとめ、
    // 特性、リスナーの順に行う。
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(placed(&mut game), [1, 2]);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// どうぐの「自分の番の終わりに」は、どうぐが付いているポケモンを「このポケモン」として働く。
/// 同じポケモンの特性とは出どころのカードが違うので、番のプレイヤーが順番を選ぶ（上級ガイド p.62）。
#[test]
fn tool_triggers_act_on_the_pokemon_they_are_attached_to() {
    let mut game = scenario(
        Side::new()
            .active(pokemon(END_OF_OWN_TURN).tools([END_TOOL]))
            .bench(pokemon(PLAIN).tools([END_TOOL]))
            .deck([PLAIN]),
        Side::new().active(PLAIN).deck([PLAIN]),
    )
    .build();
    let tool = game.active(YOU).tools()[0];
    game.end_turn();
    let decision = game.decision();
    assert_eq!(decision.player(), YOU);
    assert_eq!(
        decision.kind(),
        DecisionKind::TriggerOrder {
            timing: TriggerTiming::EndOfTurn
        }
    );
    assert_eq!(decision.choices().len(), 3);
    game.choose(tool);
    assert_eq!(game.decision().choices().len(), 2);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    let ability = game.active(YOU).card();
    game.choose(ability);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(1));
    // 相手の番の終わりには働かない。
    game.end_turn();
    assert_main(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
}

/// どうぐの効果がなくなっていれば、どうぐの「番の終わりに」も働かない（上級ガイド p.47）。
#[test]
fn negated_tools_do_not_trigger() {
    let mut game = scenario(
        Side::new()
            .active(pokemon(PLAIN).tools([END_TOOL]))
            .stadium(NO_TOOLS)
            .deck([PLAIN]),
        Side::new().active(PLAIN).deck([PLAIN]),
    )
    .build();
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// docs/design-decisions.md 10.5：出来事の列を作らない設定でも、トリガーは同じように働く。
#[test]
fn triggers_work_without_event_recording() {
    let mut game = scenario(
        Side::new().active(ON_ATTACH).hand([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    game.state_mut().set_event_recording(EventRecording::Off);
    let active = game.active(YOU).card();
    attach(&mut game, active);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    assert!(game.state_mut().take_events().is_empty());
}

/// 順番を選ぶ判断を待っている状態を保存して読み込むと、同じ判断になり、同じ選択で同じ結果になる。
#[test]
fn saving_while_ordering_triggers_gives_the_same_result() {
    let mut game = scenario(
        Side::new()
            .active(ON_ATTACH)
            .bench(ON_OWN_ATTACH)
            .hand([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    let active = game.active(YOU).card();
    attach(&mut game, active);
    let decision = game.decision();
    let saved = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    assert_eq!(restored.pending_decision(), Some(decision));
    let bench = game.bench(YOU, 0).card();
    game.choose(bench);
    restored.apply(Choice::Card(bench)).unwrap();
    assert_main(&mut game);
    restored.step();
    assert_eq!(&restored, game.state());
}

/// 照合の出来事は、その時期でだけ照合する。
#[test]
fn trigger_events_are_matched_only_at_their_timing() {
    let mut game = scenario(Side::new().active(PLAIN), Side::new().active(ON_DAMAGED)).build();
    let theirs = game.active(OPPONENT).card();
    let events = [damaged(&game, theirs, true)];
    fire(&mut game, TriggerTiming::OnAttachEnergy, &events);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
    fire(&mut game, TriggerTiming::OnDamaged, &[]);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
}

fn declared_choices_offered(game: &mut Game) -> Vec<Choice> {
    game.decision()
        .choices()
        .iter()
        .copied()
        .filter(|choice| matches!(choice, Choice::UseAbility { .. }))
        .collect()
}

/// 上級ガイド p.53〜54（G50）：「ベンチに出したとき、1 回使える」特性は、出した直後の行動として
/// 選べ、使うと効果を行う。使ったあとは、もう選べない。
#[test]
fn declared_ability_can_be_used_right_after_playing_to_bench() {
    let mut game = scenario(
        Side::new().active(PLAIN).hand([BENCH_DECLARED]),
        Side::new().active(PLAIN),
    )
    .build();
    assert!(declared_choices_offered(&mut game).is_empty());
    let card = game.in_hand(YOU, BENCH_DECLARED);
    game.apply(Choice::PlayBasic { card });
    let use_ability = Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    };
    assert_eq!(declared_choices_offered(&mut game), [use_ability]);
    game.apply(use_ability);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    assert!(declared_choices_offered(&mut game).is_empty());
}

/// 上級ガイド p.53〜54（G50）：ほかの行動を選ぶと、宣言して使う特性の機会は消える。
#[test]
fn declared_ability_is_lost_after_another_action() {
    let mut game = scenario(
        Side::new()
            .active(PLAIN)
            .bench(PLAIN)
            .hand([EVOLVE_DECLARED, ENERGY]),
        Side::new().active(PLAIN),
    )
    .turn(4)
    .build();
    let card = game.in_hand(YOU, EVOLVE_DECLARED);
    let target = game.bench(YOU, 0).card();
    game.apply(Choice::Evolve { card, target });
    assert_eq!(
        declared_choices_offered(&mut game),
        [Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(0),
        }]
    );
    let active = game.active(YOU).card();
    attach(&mut game, active);
    assert!(declared_choices_offered(&mut game).is_empty());
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 効果で手札からのせて進化させたときも、手札から出して進化させたことになり、「進化させたとき」の
/// 特性を使える（上級ガイド p.53）。
#[test]
fn declared_ability_is_offered_after_evolving_by_effect_from_hand() {
    let mut game = scenario(
        Side::new()
            .active(PLAIN)
            .hand([SKIP_EVOLVE, STAGE2_DECLARED]),
        Side::new().active(PLAIN),
    )
    .turn(4)
    .build();
    let card = game.in_hand(YOU, STAGE2_DECLARED);
    let target = game.active(YOU).card();
    game.play(SKIP_EVOLVE);
    game.choose(card);
    game.choose(target);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).card(), card);
    assert_eq!(
        declared_choices_offered(&mut game),
        [Choice::UseAbility {
            pokemon: card,
            ability: AbilityIndex(0),
        }]
    );
    game.apply(Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

/// 宣言して使う特性も、起動の特性と同じく使ったことを出来事で知らせる。
#[test]
fn using_a_declared_ability_is_reported_as_an_event() {
    let mut game = scenario(
        Side::new()
            .active(PLAIN)
            .hand([SKIP_EVOLVE, STAGE2_DECLARED]),
        Side::new().active(PLAIN),
    )
    .turn(4)
    .build();
    let card = game.in_hand(YOU, STAGE2_DECLARED);
    game.play(SKIP_EVOLVE);
    game.choose(card);
    game.choose(game.active(YOU).card());
    game.state_mut().take_events();
    game.apply(Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    });
    let pokemon = game.state().pokemon_ref(card).unwrap();
    let used: Vec<Event> = game
        .state_mut()
        .take_events()
        .events()
        .filter(|event| matches!(event, Event::AbilityUsed { .. }))
        .collect();
    assert_eq!(
        used,
        [Event::AbilityUsed {
            pokemon,
            ability: AbilityIndex(0),
            of: None,
        }]
    );
}

/// 時期の制限が書かれていない「のせて進化させる」効果は、おたがいの最初の番や、出したばかりの
/// ポケモンにも使える（上級ガイド p.31）。
#[test]
fn evolving_by_an_effect_without_a_restriction_works_on_new_pokemon() {
    for turn in [1, 2] {
        let mut game = scenario(
            Side::new()
                .active(PLAIN)
                .hand([EVOLVE_ANY, EVOLVE_DECLARED]),
            Side::new().active(PLAIN),
        )
        .turn(turn)
        .build();
        let card = game.in_hand(YOU, EVOLVE_DECLARED);
        let target = game.active(YOU).card();
        game.play(EVOLVE_ANY);
        game.choose(card);
        game.choose(target);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).card(), card, "{turn} 番");
    }
    let mut game = scenario(
        Side::new()
            .active(PLAIN)
            .hand([PLAIN, EVOLVE_ANY, EVOLVE_DECLARED]),
        Side::new().active(PLAIN),
    )
    .turn(4)
    .build();
    let benched = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card: benched });
    let card = game.in_hand(YOU, EVOLVE_DECLARED);
    game.play(EVOLVE_ANY);
    game.choose(card);
    game.choose(benched);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.bench(YOU, 0).card(), card);
}

/// 選んだカードで決まる条件は、使う前には分からないので、使えるほうに倒す。
#[test]
fn condition_on_the_chosen_evolution_does_not_block_playing() {
    let mut game = scenario(
        Side::new()
            .active(PLAIN)
            .hand([SKIP_EVOLVE_IF, STAGE2_DECLARED]),
        Side::new().active(PLAIN),
    )
    .turn(4)
    .build();
    let card = game.in_hand(YOU, STAGE2_DECLARED);
    game.play(SKIP_EVOLVE_IF);
    game.choose(card);
    game.choose(game.active(YOU).card());
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).card(), card);
}

/// 特性がなくなっているポケモンは、宣言して使う特性を使えない（上級ガイド p.47）。
#[test]
fn declared_ability_is_not_offered_while_negated() {
    let mut game = scenario(
        Side::new().active(PLAIN).hand([BENCH_DECLARED]),
        Side::new().active(PLAIN),
    )
    .build();
    let card = game.in_hand(YOU, BENCH_DECLARED);
    game.apply(Choice::PlayBasic { card });
    assert_eq!(declared_choices_offered(&mut game).len(), 1);
    negate_abilities(&mut game, card);
    assert!(declared_choices_offered(&mut game).is_empty());
}

/// 上級ガイド p.5、51〜52（G47）：「ダメージを受けたとき」の効果は、きぜつの確認の前に行う。
/// 残り HP がなくなったポケモンの効果も行ってから、きぜつする。
#[test]
fn on_damaged_triggers_resolve_before_the_knock_out_check() {
    let mut game = scenario(
        Side::new().active(PLAIN),
        Side::new()
            .active(pokemon(ON_DAMAGED).counters(10))
            .bench(ON_DAMAGED_TWO),
    )
    .build();
    let active = game.active(OPPONENT).card();
    let bench = game.bench(OPPONENT, 0).card();
    let events = [damaged(&game, active, true), damaged(&game, bench, true)];
    let state = game.state_mut();
    state.interrupt_with(std::iter::once(Frame::KnockOut(KnockOutFrame::Check)));
    for event in events {
        state.push_trigger_event(event);
    }
    queue(state, TriggerTiming::OnDamaged);
    // 残り HP がなくなったポケモンが場にいるまま、順番を選ぶ。
    order_decision(&mut game, OPPONENT, TriggerTiming::OnDamaged);
    game.choose(active);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
}

/// 効果でつけるのは基本エネルギーだけで、ほかのカードは飛ばす。受ける側はつける先のポケモン。
#[test]
fn attach_energy_skips_other_cards() {
    let mut game = scenario(
        Side::new().active(ON_ATTACH).deck([ENERGY, PLAIN]),
        Side::new().active(PLAIN),
    )
    .build();
    let attach = Effect::AttachEnergy {
        cards: Var(0),
        to: Target::This,
    };
    assert_eq!(attach.recipient(), Recipient::Pokemon(Target::This));
    game.resolve(Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(2),
            store: Var(0),
        },
        attach,
    ]));
    assert_main(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 1);
    assert_eq!(placed(&mut game), [1]);
}

/// 番の終わりの効果は、ワザを使って番を終えたときも働く（上級ガイド p.62）。
#[test]
fn end_of_turn_triggers_also_after_an_attack() {
    let mut game = scenario(
        Side::new().active(END_OF_OWN_TURN),
        Side::new().active(PLAIN).deck([PLAIN]),
    )
    .build();
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
}

/// 番の終わりの効果でバトル場が空いたら、次の番の前に新しいバトルポケモンを出させる。
#[test]
fn end_of_turn_triggers_that_empty_the_active_spot_fill_it() {
    let mut game = scenario(
        Side::new().active(PLAIN).bench(PLAIN),
        Side::new().active(PLAIN).deck([PLAIN]),
    )
    .build();
    let mine = game.active(YOU).card();
    game.resolve(Effect::Listen {
        target: Target::This,
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: Effect::seq([
                Effect::ChoosePokemon {
                    chooser: PlayerSpec::You,
                    from: PokemonGroup::Active(PlayerSpec::You),
                    filter: PokemonFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: Var(0),
                },
                Effect::MoveCards {
                    cards: Var(0),
                    to: Destination::Hand,
                },
            ]),
        }),
        duration: Duration::ThisTurn,
    });
    assert_main(&mut game);
    game.end_turn();
    game.choose(mine);
    assert_eq!(
        game.waiting(),
        (
            YOU,
            DecisionKind::NewActive {
                reason: NewActiveReason::KnockedOut
            }
        )
    );
}

/// 期限付きのリスナーの「このポケモン」は、かけた先のポケモン。
#[test]
fn a_listeners_this_pokemon_is_the_one_it_was_put_on() {
    let mut game = scenario(
        Side::new().active(PLAIN).deck([PLAIN]),
        Side::new().active(PLAIN).deck([PLAIN]),
    )
    .build();
    game.resolve(Effect::Listen {
        target: Target::Active(PlayerSpec::Opponent),
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Own),
            effect: Effect::PlaceDamageCounters {
                target: Target::This,
                count: Expr::Const(1),
            },
        }),
        duration: Duration::ThisTurn,
    });
    assert_main(&mut game);
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// 効果でつけるエネルギーは、持ち主の場のポケモンにだけつける。
#[test]
fn attach_energy_does_not_attach_to_the_opponents_pokemon() {
    let mut game = scenario(
        Side::new().active(PLAIN).deck([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    game.resolve(Effect::seq([
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(1),
            store: Var(0),
        },
        Effect::AttachEnergy {
            cards: Var(0),
            to: Target::Active(PlayerSpec::Opponent),
        },
    ]));
    assert_main(&mut game);
    assert!(game.active(OPPONENT).energies().is_empty());
}

/// リスナーをかけたら、「その後」の効果を行う（上級ガイド p.61）。
#[test]
fn listening_counts_as_performed_for_and_then() {
    let mut game = scenario(
        Side::new().active(PLAIN).deck([PLAIN]),
        Side::new().active(PLAIN),
    )
    .build();
    game.resolve(
        Effect::Listen {
            target: Target::This,
            trigger: Box::new(Trigger {
                when: TriggerWhen::Damaged,
                effect: counters_on_opponent(1),
            }),
            duration: Duration::OpponentsNextTurn,
        }
        .and_then(Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Const(1),
        }),
    );
    assert_main(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [PLAIN]);
}

/// 盤面の組み立てで付けたエネルギーは、「エネルギーをつけるたび」に照合しない。
#[test]
fn energy_placed_by_the_scenario_does_not_trigger() {
    let mut game = scenario(
        Side::new()
            .active(pokemon(ON_ATTACH).energies([ENERGY]))
            .hand([PLAIN]),
        Side::new().active(PLAIN),
    )
    .build();
    let card = game.in_hand(YOU, PLAIN);
    game.apply(Choice::PlayBasic { card });
    assert_main(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 保存データの機会が宣言して使う特性を指していなければ、一覧に出さない。
#[test]
fn opportunities_for_other_abilities_are_not_offered() {
    let mut game = scenario(
        Side::new().active(PLAIN).hand([BENCH_DECLARED]),
        Side::new().active(PLAIN),
    )
    .build();
    let card = game.in_hand(YOU, BENCH_DECLARED);
    game.apply(Choice::PlayBasic { card });
    assert_eq!(declared_choices_offered(&mut game).len(), 1);
    let mut saved = serde_json::to_value(game.state()).unwrap();
    saved["triggers"]["opportunities"][0]["ability"] = serde_json::json!(1);
    let mut restored = GameState::restore(saved, game.catalog()).unwrap();
    let StepResult::Decision(decision) = restored.step() else {
        panic!("判断待ちではない");
    };
    assert!(
        !decision
            .choices()
            .iter()
            .any(|choice| matches!(choice, Choice::UseAbility { .. }))
    );
}

/// 判断を挟まないトリガーの連鎖は終わらないので、上限で打ち切る（docs/design-runtime.md 3.2）。
/// 連鎖そのものはルールで禁じられていない。
#[test]
fn an_endless_trigger_chain_without_decisions_is_aborted() {
    let mut game = scenario(
        Side::new()
            .active(ATTACH_LOOP)
            .hand([ENERGY])
            .deck([ENERGY]),
        Side::new().active(PLAIN),
    )
    .build();
    let active = game.active(YOU).card();
    attach(&mut game, active);
    assert_eq!(game.outcome(), Outcome::Aborted(AbortReason::SpinLimit));
    // 打ち切るまでに、つけるたびの効果が何度も働いている。
    let attached = game
        .state_mut()
        .take_events()
        .events()
        .filter(|event| matches!(event, Event::EnergyAttached { .. }))
        .count();
    assert!(attached > 1000, "{attached}");
}

/// ワザを使うポケモン。HP 100。ワザはテストごとに決める。
const ATTACKER: CardId = CardId(30);
/// バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを 3 個のせる。
const RETALIATES: CardId = CardId(31);
/// [`ATTACKER`] から進化する。[`YOU`] の手札にある。
const EVOLVED_ATTACKER: CardId = CardId(32);
/// バトル場にいるかぎり、相手のバトルポケモンのどうぐの効果をなくすどうぐ。
const NO_OPPONENTS_TOOLS: CardId = CardId(33);
/// ダメージを受けたとき、ワザを使ったポケモンにダメカンを 3 個のせるどうぐ。
const HELMET: CardId = CardId(34);
/// ワザのダメージできぜつしたとき、相手のバトルポケモンにダメカンを 3 個のせるどうぐ。
const LAST_WORDS: CardId = CardId(35);

/// [`YOU`] の [`ATTACKER`] が、`damage` のダメージと、段階 5 の `effect` のワザを使い終えたところ。
fn retaliation(damage: DamageSpec, effect: Effect, target: Side) -> Game {
    let basic = || TestPokemon::basic(EnergyType::Colorless, 100);
    let retaliate = Effect::PlaceDamageCounters {
        target: Target::AttackUser,
        count: Expr::Const(3),
    };
    let cards = TestCatalog::new()
        .add_pokemon(PLAIN, basic())
        .add_pokemon(
            ATTACKER,
            basic()
                .attack(&[], 10)
                .damage([damage])
                .effect(effect)
                .trigger(TriggerWhen::DamagedInActiveByOpponent, retaliate.clone()),
        )
        .add_pokemon(
            RETALIATES,
            basic().trigger(TriggerWhen::DamagedInActiveByOpponent, retaliate),
        )
        .add_pokemon(
            EVOLVED_ATTACKER,
            basic().evolves_from(Stage::Stage1, ATTACKER),
        )
        .build();
    let mut game = Scenario::new(cards)
        .you(
            Side::new()
                .active(ATTACKER)
                .bench(PLAIN)
                .hand([EVOLVED_ATTACKER])
                .deck([PLAIN; 2])
                .prizes([PLAIN]),
        )
        .opponent(target.prizes([PLAIN]).deck([PLAIN; 2]))
        .build();
    game.use_attack(0);
    game
}

/// 公式 Q&A のフシデ「どくのトゲ」：ベンチで受けたダメージでは働かない。
#[test]
fn retaliation_needs_damage_in_the_active_spot() {
    let to = |target| DamageSpec::new(target, Expr::Const(10));
    let nothing = || Effect::seq([]);
    let active = to(Target::Active(PlayerSpec::Opponent));
    let mut game = retaliation(active, nothing(), Side::new().active(RETALIATES));
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));

    let bench = to(Target::Bench(PlayerSpec::Opponent));
    let side = Side::new().active(PLAIN).bench(RETALIATES);
    let mut game = retaliation(bench, nothing(), side);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));

    // 自分のワザで自分が受けたダメージは、相手のポケモンからではない。
    let mut game = retaliation(to(Target::This), nothing(), Side::new().active(PLAIN));
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
}

/// 「バトル場で」はダメージを受けた時点で見るので、ワザの効果でベンチにもどっていても働く
/// （公式 Q&A のバタフリー「ふきとばし」とロズレイド「どくのトゲ」）。
#[test]
fn retaliation_works_after_the_damaged_pokemon_is_switched_out() {
    let mut game = retaliation(
        DamageSpec::to_opponent_active(10),
        Effect::gust_opponent(Var(0)),
        Side::new().active(RETALIATES).bench(PLAIN),
    );
    let benched = game.bench(OPPONENT, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).card(), benched);
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
}

/// 特性は、ダメージを受ける前と、照合するときの両方で働いていなければ使えない（公式 Q&A のラッキーエネルギー、
/// ヨノワール「ゴーストブリーチ」、ディンルーex「じゅばくのだいち」と同じ考え）。
#[test]
fn an_ability_negated_before_the_damage_does_not_trigger() {
    let game = |compatible: bool| {
        let basic = || TestPokemon::basic(EnergyType::Colorless, 100);
        let active = FieldFilter::new(Whose::Opponent, Position::Active);
        let while_active = FieldFilter::new(Whose::Own, Position::Active);
        // バトル場にいるかぎり相手の特性をなくし、ワザのあとベンチにもどる。
        let negater = basic()
            .ability([
                Passive::new(Recipients::Field(active), ContinuousEffect::NegateAbilities)
                    .only_while(PassiveCondition::Holder(while_active)),
            ])
            .attack(&[], 10)
            .effect(Effect::switch_own_active(Var(0)));
        let retaliate = Effect::PlaceDamageCounters {
            target: Target::AttackUser,
            count: Expr::Const(3),
        };
        let cards = TestCatalog::new()
            .add_pokemon(PLAIN, basic())
            .add_pokemon(ATTACKER, negater)
            .add_pokemon(
                RETALIATES,
                basic().trigger(TriggerWhen::DamagedInActiveByOpponent, retaliate),
            )
            .build();
        let side = |side: Side| side.prizes([PLAIN]).deck([PLAIN; 2]);
        let scenario = Scenario::new(cards)
            .you(side(Side::new().active(ATTACKER).bench(PLAIN)))
            .opponent(side(Side::new().active(RETALIATES)));
        if compatible {
            scenario.cabt_compatible().build()
        } else {
            scenario.build()
        }
    };
    // 互換モードでは、照合するときだけで決める。
    for (compatible, placed) in [(false, 0), (true, 3)] {
        let mut game = game(compatible);
        game.use_attack(0);
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(placed));
    }
}

/// 重ならない特性は、2 匹いても、1 つのダメージでは 1 匹ぶんだけ働く。1 つのワザで 2 回ダメージを受けたら、それぞれで
/// 働く。重なる特性は、2 匹ぶん働く。
#[test]
fn an_ability_that_does_not_stack_triggers_once_per_damage() {
    let placed = |once: bool, hits: usize| {
        let basic = || TestPokemon::basic(EnergyType::Colorless, 100);
        let when = TriggerWhen::OwnDamagedInActiveByOpponent(EnergyType::Colorless);
        let retaliate = Effect::PlaceDamageCounters {
            target: Target::AttackUser,
            count: Expr::Const(3),
        };
        let guard = basic().trigger(when, retaliate);
        let guard = if once { guard.triggers_once() } else { guard };
        let attacker = basic()
            .attack(&[], 10)
            .damage(vec![DamageSpec::to_opponent_active(10); hits]);
        let cards = TestCatalog::new()
            .add_pokemon(PLAIN, basic())
            .add_pokemon(ATTACKER, attacker)
            .add_pokemon(RETALIATES, guard)
            .build();
        let side = |side: Side| side.prizes([PLAIN]).deck([PLAIN; 2]);
        let target = Side::new().active(PLAIN);
        let mut game = Scenario::new(cards)
            .you(side(Side::new().active(ATTACKER)))
            .opponent(side(target.bench(RETALIATES).bench(RETALIATES)))
            .build();
        game.use_attack(0);
        while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        game.damage_counters(YOU).0
    };
    assert_eq!(placed(false, 1), 6);
    assert_eq!(placed(true, 1), 3);
    assert_eq!(placed(true, 2), 6);
}

/// [`NO_OPPONENTS_TOOLS`] をつけた [`YOU`] の、`damage` と、ダメージの前後の効果のワザを、`tool` をつけた相手が
/// 受けたあとの、自分のバトルポケモンとベンチポケモンのダメカン。
fn against_a_tool(
    tool: CardId,
    damage: u16,
    before: Option<Effect>,
    after: Option<Effect>,
) -> [u16; 2] {
    let basic = || TestPokemon::basic(EnergyType::Colorless, 100);
    let count = |target| Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(3),
    };
    let mut attacker = basic().attack(&[], damage);
    attacker = before
        .into_iter()
        .fold(attacker, TestPokemon::before_damage);
    attacker = after.into_iter().fold(attacker, TestPokemon::effect);
    let theirs = FieldFilter::new(Whose::Opponent, Position::Active);
    let while_active = FieldFilter::new(Whose::Own, Position::Active);
    let knocked_out = TriggerWhen::KnockedOut {
        pokemon: TriggerPokemon::This,
        when: KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon),
    };
    let cards = TestCatalog::new()
        .add_pokemon(PLAIN, basic())
        .add_pokemon(ATTACKER, attacker)
        .add_tool(
            NO_OPPONENTS_TOOLS,
            [
                Passive::new(Recipients::Field(theirs), ContinuousEffect::NegateTools)
                    .only_while(PassiveCondition::Holder(while_active)),
            ],
        )
        .add_tool_trigger(
            HELMET,
            TriggerWhen::DamagedInActiveByOpponent,
            count(Target::AttackUser),
        )
        .add_tool_trigger(
            LAST_WORDS,
            knocked_out,
            count(Target::Active(PlayerSpec::Opponent)),
        )
        .build();
    let side = |side: Side| side.bench(PLAIN).prizes([PLAIN; 3]).deck([PLAIN; 3]);
    let mut game = Scenario::new(cards)
        .you(side(
            Side::new().active(pokemon(ATTACKER).tools([NO_OPPONENTS_TOOLS])),
        ))
        .opponent(side(Side::new().active(pokemon(PLAIN).tools([tool]))))
        .build();
    game.use_attack(0);
    while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    [game.active(YOU), game.bench(YOU, 0)].map(|pokemon| pokemon.damage_counters().0)
}

/// どうぐは、ダメージを受けるときに効果がなくなっていれば、そのあと働くようになっても働かない。ダメージを与える
/// 前に「ツールジャマー」をトラッシュしたなら働く（公式 Q&A のゴツゴツメット、ツールジャマー、れんげきウーラオスV
/// 「ひるがえす」と、マルマイン「ボムボムチェイン」）。
#[test]
fn a_tool_negated_before_the_damage_does_not_trigger() {
    let discard = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Tools(Target::This),
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::MoveCards {
            cards: Var(0),
            to: Destination::Discard,
        },
    ]);
    let switch = || Effect::switch_own_active(Var(0));
    assert_eq!(against_a_tool(HELMET, 10, None, None), [0, 0]);
    assert_eq!(against_a_tool(HELMET, 10, Some(discard), None), [3, 0]);
    assert_eq!(against_a_tool(HELMET, 10, None, Some(switch())), [0, 0]);
    // きぜつしたときの効果は、きぜつしたときの状態で決める（公式 Q&A のしあわせタマゴとれんげきウーラオスV
    // 「ひるがえす」）。
    assert_eq!(against_a_tool(LAST_WORDS, 100, None, None), [0, 0]);
    assert_eq!(
        against_a_tool(LAST_WORDS, 100, None, Some(switch())),
        [3, 0]
    );
}

/// 「ワザを使ったポケモン」は、ワザの効果でベンチにもどっていても同じポケモンを指す（公式 Q&A の
/// ヒラヒナ「チョロダッシュ」とノクタス「はんげきばり」、テツノワダチexと「リベンジパンチ」）。
#[test]
fn retaliation_follows_the_attacker_to_the_bench() {
    let mut game = retaliation(
        DamageSpec::to_opponent_active(10),
        Effect::switch_own_active(Var(0)),
        Side::new().active(RETALIATES),
    );
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), ATTACKER);
    assert_eq!(game.bench(YOU, 0).damage_counters(), DamageCounters(3));
}

/// ワザの効果で進化していれば、もう「ワザを使ったポケモン」ではない（公式 Q&A のゴツゴツメットと
/// ロケット団のサナギラス）。
#[test]
fn retaliation_does_not_reach_an_attacker_that_evolved() {
    let evolve = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Pokemon,
            store: Var(0),
        },
        Effect::CollectPokemon {
            target: Target::This,
            store: Var(1),
        },
        Effect::Evolve {
            card: Var(0),
            pokemon: Var(1),
        },
    ]);
    let mut game = retaliation(
        DamageSpec::to_opponent_active(10),
        evolve,
        Side::new().active(RETALIATES),
    );
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.id_of(game.active(YOU).card()), EVOLVED_ATTACKER);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// 前の番に使ったワザは、「ワザを使ったポケモン」を決めない。
#[test]
fn an_attack_from_an_earlier_turn_has_no_attack_user() {
    let mut game = retaliation(
        DamageSpec::to_opponent_active(10),
        Effect::seq([]),
        Side::new().active(PLAIN),
    );
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    game.resolve(Effect::PlaceDamageCounters {
        target: Target::AttackUser,
        count: Expr::Const(3),
    });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// つけているポケモンが使うワザの効果でトラッシュされたら、つけなおす特殊エネルギー。
const RETURNS: CardId = CardId(2);

/// `target` についているエネルギーを、すべてトラッシュする。
fn discard_energies(target: Target) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from: CardSource::Attached(target),
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::MoveCards {
            cards: Var(0),
            to: Destination::Discard,
        },
    ])
}

/// 効果 `effect` のワザ（0 番目）と、10 ダメージのワザを持つ [`PLAIN`] と、[`RETURNS`] の場面。
fn returning_energy(effect: Effect, you: Side, opponent: Side) -> Game {
    returning_energy_with(effect, you, opponent, |catalog| catalog)
}

/// [`returning_energy`] に、`add` でカードを足したもの。
fn returning_energy_with(
    effect: Effect,
    you: Side,
    opponent: Side,
    add: impl FnOnce(TestCatalog) -> TestCatalog,
) -> Game {
    let attach_again = Effect::seq([
        Effect::CollectCards {
            from: CardSource::ThisCard,
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::AttachEnergy {
            cards: Var(0),
            to: Target::This,
        },
    ]);
    let energy = SpecialEnergyDef {
        triggers: vec![Trigger {
            when: TriggerWhen::DiscardedByHoldersAttack(None),
            effect: attach_again,
        }],
        ..SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1)
    };
    let plain = TestPokemon::basic(EnergyType::Colorless, 100)
        .attack_without_damage(&[])
        .effect(effect)
        .attack(&[], 10);
    let catalog = TestCatalog::new()
        .add_pokemon(PLAIN, plain)
        .add_special_energy_def(RETURNS, energy);
    let catalog = add(catalog).build();
    let side = |side: Side| side.prizes([PLAIN; 6]).deck([PLAIN; 9]);
    Scenario::new(catalog)
        .turn(3)
        .you(side(you))
        .opponent(side(opponent))
        .build()
}

/// ワザを使ったポケモンについていたものだけを、つけなおす。ほかのポケモンについていたものは戻らない。
#[test]
fn only_the_energy_of_the_attacker_comes_back() {
    let everything = Effect::seq([
        discard_energies(Target::This),
        discard_energies(Target::Bench(PlayerSpec::You)),
    ]);
    let holder = || pokemon(PLAIN).energies([RETURNS]);
    let you = Side::new().active(holder()).bench(holder());
    let mut game = returning_energy(everything, you, Side::new().active(PLAIN));
    let [own, benched] = [game.active(YOU), game.bench(YOU, 0)].map(|p| p.energies().to_vec());
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).energies(), own);
    assert!(game.bench(YOU, 0).energies().is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard).len(), benched.len());
}

/// 相手のワザがかけておいた効果でトラッシュしても、つけなおさない。
#[test]
fn energy_discarded_by_a_listener_does_not_come_back() {
    let later = Effect::Listen {
        target: Target::Active(PlayerSpec::Opponent),
        trigger: Box::new(Trigger {
            when: TriggerWhen::EndOfTurn(Whose::Opponent),
            effect: discard_energies(Target::This),
        }),
        duration: Duration::OpponentsNextTurn,
    };
    let theirs = Side::new().active(pokemon(PLAIN).energies([RETURNS]));
    let mut game = returning_energy(later, Side::new().active(PLAIN), theirs);
    game.use_attack(0);
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [RETURNS]);
    // 記録が残っていて、次のワザのあとにつけなおすこともない。
    game.use_attack(1);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [RETURNS]);
}

/// ワザが失敗しても、それまでの効果でトラッシュしたものは、つけなおす。
#[test]
fn energy_comes_back_even_when_the_attack_fails() {
    let failing = Effect::seq([discard_energies(Target::This), Effect::FailAttack]);
    let you = Side::new().active(pokemon(PLAIN).energies([RETURNS]));
    let mut game = returning_energy(failing, you, Side::new().active(PLAIN));
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).energies().len(), 1);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
}

/// 選んだワザが使える条件を満たさず、何もしないときも、それまでにトラッシュしたものは、つけなおす。
#[test]
fn energy_comes_back_even_when_the_copied_attack_does_nothing() {
    const UNUSABLE: CardId = CardId(40);
    let copying = Effect::seq([
        discard_energies(Target::This),
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: Var(1),
        },
        Effect::UseAttack(Var(1)),
    ]);
    let you = Side::new().active(pokemon(PLAIN).energies([RETURNS]));
    let mut game = returning_energy_with(copying, you, Side::new().active(UNUSABLE), |catalog| {
        let unusable = TestPokemon::basic(EnergyType::Colorless, 100)
            .attack(&[], 10)
            .usable_when(Cond::Evolved(Target::This));
        catalog.add_pokemon(UNUSABLE, unusable)
    });
    game.use_attack(0);
    let copied = game.decision().choices()[0];
    game.apply(copied);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).energies().len(), 1);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 選ぶ条件が見ていなくても、手札からつけられない特殊エネルギーは、つける時点でつけない。
#[test]
fn special_energy_that_cannot_be_attached_stays_in_the_hand() {
    let attach = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::AttachEnergy {
            cards: Var(0),
            to: Target::This,
        },
    ]);
    let forbid = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::You,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::CannotAttachSpecialEnergy,
        duration: Duration::ThisTurn,
        per: None,
    };
    for forbidden in [false, true] {
        let you = Side::new().active(PLAIN).hand([RETURNS]);
        let nothing = Effect::seq([]);
        let mut game = returning_energy(nothing, you, Side::new().active(PLAIN));
        if forbidden {
            game.resolve(forbid.clone());
            game.decision();
        }
        game.resolve(attach.clone());
        game.decision();
        let attached = game.active(YOU).energies().len();
        assert_eq!(attached, usize::from(!forbidden));
        let hand = game.ids(YOU, Zone::Hand).len();
        assert_eq!(hand, usize::from(forbidden));
    }
}

/// 番の終わりにトラッシュしたエネルギーで残り HP がなくなったら、ポケモンチェックの前に、番の中のきぜつとして
/// 処理する。
#[test]
fn losing_the_energy_at_the_end_of_the_turn_can_knock_out() {
    const ENDS: CardId = CardId(3);
    let energy = SpecialEnergyDef {
        passives: vec![Passive::new(Recipients::This, ContinuousEffect::MaxHp(50))],
        discarded_at_end_of_turn: Some(DiscardTurn::Own),
        ..SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1)
    };
    let catalog = TestCatalog::new()
        .add_pokemon(PLAIN, TestPokemon::basic(EnergyType::Colorless, 100))
        .add_special_energy_def(ENDS, energy)
        .build();
    let side = |side: Side| side.prizes([PLAIN; 6]).deck([PLAIN; 9]);
    let holder = pokemon(PLAIN).energies([ENDS]).counters(12);
    let mut game = Scenario::new(catalog)
        .turn(3)
        .you(side(Side::new().active(holder).bench(PLAIN)))
        .opponent(side(Side::new().active(PLAIN)))
        .build();
    game.end_turn();
    let prize = DecisionKind::TakePrize { count: 1 };
    assert_eq!(game.waiting(), (OPPONENT, prize));
    // ポケモンチェックのきぜつなら、番の記録に入らない。
    let view = game.state().observe(OPPONENT);
    assert_eq!(view.player(YOU).knock_outs().len(), 1);
}
