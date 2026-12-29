//! ポケモンがベンチに出たか、もどったときと、手札からエネルギーをつけたときのトリガーのテスト。

use super::*;
use crate::catalog::FieldState;
use crate::zones::Location;

/// たねポケモンをベンチに出すたび、ダメカンを 2 個のせるスタジアム。悪ポケモンはのぞく。
const RUINS: CardId = CardId(30);
/// 相手のバトルポケモンが相手の番にベンチにもどるたび、そのポケモンにダメカンを 3 個のせる。
const WHIRL: CardId = CardId(31);
/// 相手が手札からエネルギーをつけるたび、そのポケモンにダメカンを 1 個のせる。
const TOLL: CardId = CardId(32);
const DARK: CardId = CardId(33);
const STAGE1: CardId = CardId(34);
/// 手札からベンチに出したとき、1 回使える：相手のバトルポケモンにダメカンを 1 個のせる。
const GREETS: CardId = CardId(35);
/// 山札のポケモンを、好きなだけベンチに出すグッズ。
const CALL: CardId = CardId(36);
/// [`PLAIN`] と同じポケモンで、にげるためのエネルギーはいらない。HP 20。
const SMALL: CardId = CardId(37);
/// バトル場にいるかぎり、相手が手札からエネルギーをつけるたび、そのポケモンにダメカンを 1 個のせる。
const ACTIVE_TOLL: CardId = CardId(38);
/// バトル場にいるかぎり、[`WHIRL`] と同じ。
const ACTIVE_WHIRL: CardId = CardId(39);
/// [`GREETS`] と同じ特性。HP 20。
const FRAIL: CardId = CardId(40);
/// 手札からベンチに出したとき、1 回使える：場のスタジアムをトラッシュする。
const BREAKS: CardId = CardId(41);
/// 相手の、ダメカンがのっているポケモンの特性をなくす。
const LOCK: CardId = CardId(42);

fn on_event(count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::EventPokemon,
        count: Expr::Const(count),
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).retreat(0);
    let ruins = TriggerWhen::BasicPutOnBench {
        except: Some(EnergyType::Darkness),
    };
    let toll = TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(Whose::Opponent));
    let call = Effect::search_deck(
        CardFilter::Pokemon,
        Selection::AnyNumber,
        Destination::Bench,
        Var(0),
    );
    TestCatalog::new()
        .add_pokemon(PLAIN, basic(100))
        .add_pokemon(SMALL, basic(20))
        .add_pokemon(DARK, TestPokemon::basic(EnergyType::Darkness, 100))
        .add_pokemon(STAGE1, basic(100).evolves_from(Stage::Stage1, PLAIN))
        .add_pokemon(
            WHIRL,
            basic(100).trigger(
                TriggerWhen::OpponentsActiveBenched(Position::Any),
                on_event(3),
            ),
        )
        .add_pokemon(
            ACTIVE_WHIRL,
            basic(100).trigger(
                TriggerWhen::OpponentsActiveBenched(Position::Active),
                on_event(3),
            ),
        )
        .add_pokemon(TOLL, basic(100).trigger(toll, on_event(1)))
        .add_pokemon(
            ACTIVE_TOLL,
            basic(100).trigger(
                toll,
                Effect::when(Cond::IsActive(Target::This), on_event(1)),
            ),
        )
        .add_pokemon(
            GREETS,
            basic(100).declared(DeclaredWhen::PlayedToBench, counters_on_opponent(1)),
        )
        .add_pokemon(
            FRAIL,
            basic(20).declared(DeclaredWhen::PlayedToBench, counters_on_opponent(1)),
        )
        .add_pokemon(
            BREAKS,
            basic(100).declared(
                DeclaredWhen::PlayedToBench,
                Effect::seq([
                    Effect::CollectCards {
                        from: CardSource::Stadium,
                        filter: CardFilter::Any,
                        store: Var(0),
                    },
                    Effect::MoveCards {
                        cards: Var(0),
                        to: Destination::Discard,
                    },
                ]),
            ),
        )
        .add_pokemon(
            LOCK,
            basic(100).ability([Passive::new(
                Recipients::Field(
                    FieldFilter::new(Whose::Opponent, Position::Any)
                        .in_state(FieldState::CountersAtLeast(1)),
                ),
                ContinuousEffect::NegateAbilities,
            )]),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .add_stadium_trigger(RUINS, ruins, on_event(2))
        .add_item(CALL, UseEffect::new(call))
        .build()
}

fn game(you: Side, opponent: Side) -> Game {
    let fill = |side: Side| side.prizes([PLAIN; 3]);
    let scenario = Scenario::new(cards()).turn(3).you(fill(you));
    scenario.opponent(fill(opponent).deck([PLAIN; 3])).build()
}

fn bench_counters(game: &Game, player: PlayerId) -> Vec<u16> {
    let bench = game.state().zones(player).bench().iter();
    bench.map(|pokemon| pokemon.damage_counters().0).collect()
}

/// 危ない廃墟：手札からでも山札からでも、おたがいの番に働く。のぞくタイプと、進化ポケモンには働かない。
#[test]
fn a_stadium_works_whenever_a_basic_pokemon_is_put_on_the_bench() {
    let you = Side::new().active(PLAIN).stadium(RUINS);
    let you = you.hand([PLAIN, DARK, CALL]).deck([PLAIN, STAGE1, DARK]);
    let mut game = game(you, Side::new().active(PLAIN).hand([PLAIN]));
    for id in [PLAIN, DARK] {
        let card = game.in_hand(YOU, id);
        game.apply(Choice::PlayBasic { card });
    }
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(bench_counters(&game, YOU), [2, 0]);
    game.play(CALL);
    for _ in 0..3 {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let bench = game.state().zones(YOU).bench().iter().skip(2);
    let mut entered: Vec<(CardId, u16)> = bench
        .map(|pokemon| (game.id_of(pokemon.card()), pokemon.damage_counters().0))
        .collect();
    entered.sort_unstable();
    assert_eq!(entered, [(PLAIN, 2), (DARK, 0), (STAGE1, 0)]);
    // 相手も、相手の番に出せばのる。
    game.end_turn();
    let card = game.in_hand(OPPONENT, PLAIN);
    game.apply(Choice::PlayBasic { card });
    game.decision();
    assert_eq!(bench_counters(&game, OPPONENT), [2]);
}

/// 残り HP がなくなれば、その場できぜつする。出したときに使える特性は、のせたあとに使える。
#[test]
fn a_pokemon_can_be_knocked_out_by_entering() {
    let you = Side::new()
        .active(PLAIN)
        .stadium(RUINS)
        .hand([SMALL, GREETS]);
    let mut game = game(you, Side::new().active(PLAIN));
    let card = game.in_hand(YOU, GREETS);
    game.apply(Choice::PlayBasic { card });
    let choices = game.decision().choices().to_vec();
    let usable = |choice: &Choice| matches!(choice, Choice::UseAbility { .. });
    assert!(choices.iter().any(usable));
    assert_eq!(bench_counters(&game, YOU), [2]);
    let card = game.in_hand(YOU, SMALL);
    game.apply(Choice::PlayBasic { card });
    let take = DecisionKind::TakePrize { count: 1 };
    assert_eq!(game.waiting(), (OPPONENT, take));
}

/// [`RUINS`] がある場に、手札から `card` を出す。
fn benched_into_ruins(card: CardId, against: CardId) -> Game {
    let you = Side::new().active(PLAIN).stadium(RUINS).hand([card]);
    let mut game = game(you, Side::new().active(against));
    let card = game.in_hand(YOU, card);
    game.apply(Choice::PlayBasic { card });
    game
}

fn usable(game: &mut Game) -> Option<Choice> {
    let choices = game.decision().choices().to_vec();
    let is_ability = |choice: &Choice| matches!(choice, Choice::UseAbility { .. });
    choices.into_iter().find(is_ability)
}

/// ダメカンがのると特性がなくなるなら、どちらを先にするかを持ち主が選ぶ。先にのせれば、特性は使えない
/// （公式 Q&A の大口の沼、ネオラントV「ルミナスサイン」、ディンルーex「じゅばくのだいち」）。
#[test]
fn the_owner_orders_an_ability_that_the_stadium_would_take_away() {
    for uses in [true, false] {
        let mut game = benched_into_ruins(GREETS, LOCK);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        // 保存して読み直しても、同じ判断になる。
        let choices = game.decision().choices().to_vec();
        let saved = serde_json::to_value(game.state()).unwrap();
        let mut restored = GameState::restore(saved, game.catalog()).unwrap();
        let StepResult::Decision(again) = restored.step() else {
            panic!("判断待ちではない");
        };
        assert_eq!(again.choices(), choices);
        let choice = usable(&mut game).unwrap();
        game.apply(if uses { choice } else { Choice::Done });
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(usable(&mut game), None);
        assert_eq!(bench_counters(&game, YOU), [2]);
        assert_eq!(game.damage_counters(OPPONENT).0, u16::from(uses));
    }
}

/// ダメカンがのるときぜつするなら、先に特性を使える。使っても、そのあとできぜつする。
#[test]
fn an_ability_can_be_used_before_being_knocked_out_by_entering() {
    for uses in [true, false] {
        let mut game = benched_into_ruins(FRAIL, PLAIN);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        let choice = usable(&mut game).unwrap();
        game.apply(if uses { choice } else { Choice::Done });
        let take = DecisionKind::TakePrize { count: 1 };
        assert_eq!(game.waiting(), (OPPONENT, take));
        assert_eq!(game.damage_counters(OPPONENT).0, u16::from(uses));
    }
}

/// 特性でスタジアムをトラッシュすれば、もう無いスタジアムの効果は働かない（公式の記述なし。C++ 版と同じ）。
#[test]
fn a_stadium_discarded_first_does_not_work() {
    for uses in [true, false] {
        let mut game = benched_into_ruins(BREAKS, PLAIN);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        let choice = usable(&mut game).unwrap();
        game.apply(if uses { choice } else { Choice::Done });
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        // 先に使わなかった特性は、のせたあとに使える。
        assert_eq!(usable(&mut game).is_some(), !uses);
        assert_eq!(bench_counters(&game, YOU), [if uses { 0 } else { 2 }]);
    }
}

/// 順番で結果が変わらないときと、特性かスタジアムの効果のどちらかが無いときは、聞かない。
#[test]
fn the_order_is_not_asked_when_it_changes_nothing() {
    for (card, against) in [(GREETS, PLAIN), (PLAIN, LOCK), (DARK, LOCK)] {
        let mut game = benched_into_ruins(card, against);
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    }
    let you = Side::new().active(PLAIN).hand([GREETS]);
    let mut game = game(you, Side::new().active(LOCK));
    let card = game.in_hand(YOU, GREETS);
    game.apply(Choice::PlayBasic { card });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// うずまくことだま：にげても入れ替えても働く。自分の番の入れ替えと、自分のポケモンには働かない。
#[test]
fn returning_to_the_bench_can_be_punished() {
    let you = Side::new().active(PLAIN).bench(DARK);
    let mut game = game(you, Side::new().active(WHIRL).bench(PLAIN));
    game.apply(Choice::Retreat);
    game.decision();
    let first = game.decision().choices()[0];
    if first != Choice::EndTurn && matches!(first, Choice::Card(_)) {
        game.apply(first);
    }
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(bench_counters(&game, YOU), [3]);
    // 自分の番に、相手（WHIRL の持ち主）のポケモンがもどっても働かない。
    let benched = game.bench(OPPONENT, 0).card();
    game.state_mut().switch_active(OPPONENT, benched).unwrap();
    game.resolve(Effect::seq([]));
    game.decision();
    assert_eq!(bench_counters(&game, OPPONENT), [0]);
    assert_eq!(game.active(YOU).damage_counters().0, 0);
}

/// 「バトル場にいるかぎり」は、相手のポケモンがベンチにもどったときの場所で決まる（公式 Q&A のムウマージex と、
/// パルキア「ワームホール」、ロケット団のサカキ、プライムキャッチャー）。
#[test]
fn the_active_spot_is_checked_when_the_opponent_returns_to_the_bench() {
    for (starts_active, order, counters) in [
        (true, [YOU, OPPONENT], 3),
        (false, [YOU, OPPONENT], 0),
        (false, [OPPONENT, YOU], 3),
        (true, [OPPONENT, YOU], 0),
    ] {
        let (active, benched) = if starts_active {
            (ACTIVE_WHIRL, PLAIN)
        } else {
            (PLAIN, ACTIVE_WHIRL)
        };
        let you = Side::new().active(PLAIN).bench(DARK);
        let mut game = game(you, Side::new().active(active).bench(benched));
        for player in order {
            let benched = game.bench(player, 0).card();
            game.state_mut().switch_active(player, benched).unwrap();
        }
        game.resolve(Effect::seq([]));
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_counters(&game, YOU), [counters]);
    }
}

/// 相手が手札からつけたエネルギーだけに働く。
#[test]
fn attaching_from_the_opponents_hand_can_be_punished() {
    let you = Side::new().active(PLAIN).bench(TOLL).hand([ENERGY]);
    let you = you.deck([ENERGY; 2]);
    let mut game = game(you, Side::new().active(TOLL));
    let energy = game.in_hand(YOU, ENERGY);
    let to = game.active(YOU).card();
    game.apply(Choice::Attach { energy, to });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU).0, 1);
    let deck = Location::new(YOU, Zone::Deck);
    let energy = game.state().zones(YOU).deck()[0];
    game.state_mut().attach_energy(energy, deck, to).unwrap();
    game.resolve(Effect::seq([]));
    game.decision();
    assert_eq!(game.damage_counters(YOU).0, 1);
}

/// 「バトル場にいるかぎり」の特性は、ベンチでは働かないので、順番を選ぶものに数えない。
#[test]
fn a_benched_pokemon_does_not_order_an_ability_for_the_active_spot() {
    for (active, benched, ordered, counters) in [
        (TOLL, ACTIVE_TOLL, false, 1),
        (ACTIVE_TOLL, TOLL, true, 2),
        (PLAIN, ACTIVE_TOLL, false, 0),
    ] {
        let you = Side::new().active(PLAIN).hand([ENERGY]);
        let mut game = game(you, Side::new().active(active).bench(benched));
        let energy = game.in_hand(YOU, ENERGY);
        let to = game.active(YOU).card();
        game.apply(Choice::Attach { energy, to });
        let (_, waiting) = game.waiting();
        let asked = matches!(waiting, DecisionKind::TriggerOrder { .. });
        assert_eq!(asked, ordered);
        if ordered {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(YOU).0, counters);
    }
}

/// 「次の相手の番、このポケモンに、相手が手札からエネルギーをつけたなら、相手の番は終わる」。ワザの効果でも、
/// 働くのは相手の番なので終わる。
#[test]
fn attaching_from_the_hand_can_end_the_turn() {
    let listen = Effect::Listen {
        target: Target::Active(PlayerSpec::Opponent),
        trigger: Box::new(Trigger {
            when: TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::This),
            effect: Effect::EndTurn,
        }),
        duration: Duration::OpponentsNextTurn,
    };
    for (to_active, ends) in [(true, true), (false, false)] {
        let side = || Side::new().active(PLAIN).bench(DARK).deck([PLAIN; 3]);
        let mut game = game(side(), side().hand([ENERGY]));
        game.resolve(listen.clone());
        game.end_turn();
        let energy = game.in_hand(OPPONENT, ENERGY);
        let to = if to_active {
            game.active(OPPONENT).card()
        } else {
            game.bench(OPPONENT, 0).card()
        };
        game.apply(Choice::Attach { energy, to });
        let player = if ends { YOU } else { OPPONENT };
        assert_eq!(game.waiting(), (player, DecisionKind::MainAction));
    }
}
