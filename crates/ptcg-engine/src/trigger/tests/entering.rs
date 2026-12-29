//! ポケモンがベンチに出たか、もどったときと、手札からエネルギーをつけたときのトリガーのテスト。

use super::*;
use crate::card::CardInstance;
use crate::catalog::FieldState;
use crate::rng::GameRng;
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
/// 手札からベンチに出したとき、1 回使える：自分の手札から炎エネルギーを 2 枚まで選び、このポケモンにつける。
const CHARGES: CardId = CardId(43);
/// [`PLAIN`] から進化する。進化させたとき、[`CHARGES`] と同じ特性を使える。
const EVOLVED_CHARGES: CardId = CardId(44);
/// [`PLAIN`] から進化する。進化させたとき、[`BREAKS`] と同じ特性を使える。
const EVOLVED_BREAKS: CardId = CardId(45);
/// 相手が手札から進化させるたび、そのポケモンにダメカンを 1 個のせる。
const PUNISHES: CardId = CardId(46);
/// おたがいが手札から進化させるたび、そのポケモンにダメカンを 2 個のせるスタジアム。
const EVOLVED_RUINS: CardId = CardId(47);

fn on_event(count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::EventPokemon,
        count: Expr::Const(count),
    }
}

fn break_stadium() -> Effect {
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
    ])
}

fn charge() -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::EnergyOf(EnergyType::Fire),
            selection: Selection::UpTo(Expr::Const(2)),
            store: Var(0),
        },
        Effect::AttachEnergy {
            cards: Var(0),
            to: Target::This,
        },
    ])
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).retreat(0);
    let stage1 = || basic(100).evolves_from(Stage::Stage1, PLAIN);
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
            basic(100).declared(DeclaredWhen::PlayedToBench, break_stadium()),
        )
        .add_pokemon(
            CHARGES,
            basic(100).declared(DeclaredWhen::PlayedToBench, charge()),
        )
        .add_pokemon(
            EVOLVED_CHARGES,
            stage1().declared(DeclaredWhen::Evolved, charge()),
        )
        .add_pokemon(
            EVOLVED_BREAKS,
            stage1().declared(DeclaredWhen::Evolved, break_stadium()),
        )
        .add_pokemon(
            PUNISHES,
            basic(100).trigger(
                TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Opponent)),
                on_event(1),
            ),
        )
        .add_stadium_trigger(
            EVOLVED_RUINS,
            TriggerWhen::EvolvedFromHand(TriggerPokemon::Field(Whose::Both)),
            on_event(2),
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

/// 手札に炎エネルギーがある（`holds`）か無いかだけが違う場面で、[`CHARGES`] を出すか、進化させる。
fn charging(evolves: bool, holds: bool) -> Game {
    let (rest, bottom) = if holds {
        (ENERGY, PLAIN)
    } else {
        (PLAIN, ENERGY)
    };
    let id = if evolves { EVOLVED_CHARGES } else { CHARGES };
    let you = Side::new().active(PLAIN).stadium(RUINS).hand([id, rest]);
    let you = you.deck([PLAIN, ENERGY, bottom]);
    let against = if evolves { PUNISHES } else { LOCK };
    let mut game = game(you, Side::new().active(against));
    game.state_mut().set_event_recording(EventRecording::On);
    let (card, target) = (game.in_hand(YOU, id), game.active(YOU).card());
    game.apply(if evolves {
        Choice::Evolve { card, target }
    } else {
        Choice::PlayBasic { card }
    });
    game
}

/// 手札のカードで使えるかが決まる特性は、使えるカードが無くても聞く。聞かれたことから、相手に手札は分からない。
#[test]
fn being_asked_does_not_tell_the_hand() {
    for evolves in [false, true] {
        let seen = [true, false].map(|holds| {
            let mut game = charging(evolves, holds);
            assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
            assert_eq!(usable(&mut game).is_some(), holds);
            let mut seen = Vec::new();
            for choice in [Some(Choice::Done), None] {
                game.decision();
                let events = game.state_mut().take_events().view(OPPONENT);
                seen.push((game.waiting(), game.state().observe(OPPONENT), events));
                if let Some(choice) = choice {
                    game.apply(choice);
                }
            }
            seen
        });
        assert_eq!(seen[0], seen[1]);
        assert_eq!(seen[0][1].0, (YOU, DecisionKind::MainAction));
    }
}

/// 順番を聞かれている間に相手から作り直しても、手札によらず、同じ判断を待つ。
#[test]
fn the_question_remains_whatever_hand_the_opponent_assumes() {
    for (evolves, holds) in [(false, true), (false, false), (true, true), (true, false)] {
        let mut game = charging(evolves, holds);
        game.decision();
        let state = game.state();
        let own = state.cards().iter().filter(|card| card.owner() == YOU);
        let deck: Vec<CardId> = own.map(CardInstance::id).collect();
        let info = state.information_set(OPPONENT).unwrap();
        let mut offered = [0, 0];
        for seed in 0..40 {
            let mut rng = GameRng::from_seed([seed; 32]);
            let mut built = info.determinize(&deck, &mut rng).unwrap();
            let StepResult::Decision(decision) = built.step() else {
                panic!("判断待ちではない");
            };
            assert_eq!(decision.player(), YOU);
            assert_eq!(decision.kind(), DecisionKind::DeclaredAbility);
            assert!(decision.choices().contains(&Choice::Done));
            offered[decision.choices().len() - 1] += 1;
            built.apply(Choice::Done).unwrap();
            assert!(matches!(built.step(), StepResult::Decision(_)));
        }
        assert!(offered.iter().all(|&count| count > 0));
    }
}

/// もう場に無いスタジアムは、順番を選ぶものに数えない。
#[test]
fn a_stadium_that_is_gone_is_not_ordered() {
    for uses in [true, false] {
        let you = Side::new().active(PLAIN).stadium(EVOLVED_RUINS);
        let opponent = Side::new().active(PUNISHES).bench(PUNISHES);
        let mut game = game(you.hand([EVOLVED_BREAKS]), opponent);
        let card = game.in_hand(YOU, EVOLVED_BREAKS);
        let target = game.active(YOU).card();
        game.apply(Choice::Evolve { card, target });
        let choice = usable(&mut game).unwrap();
        game.apply(if uses { choice } else { Choice::Done });
        let (_, kind) = game.waiting();
        assert!(matches!(kind, DecisionKind::TriggerOrder { .. }));
        assert_eq!(game.decision().choices().len(), if uses { 2 } else { 3 });
        while let (_, DecisionKind::TriggerOrder { .. }) = game.waiting() {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.damage_counters(YOU).0, if uses { 2 } else { 4 });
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
