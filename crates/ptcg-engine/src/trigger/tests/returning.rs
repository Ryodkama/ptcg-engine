//! ベンチにもどったポケモンの特性と、同じときに働くほかの効果の順番のテスト（#318）。
//!
//! この組み合わせの公式 Q&A は無い。よく似た場面（メテノとマイナン、大口の沼とネオラントV など）では、特性の
//! 持ち主が順番を選ぶ。

use super::*;
use crate::card::CardInstance;
use crate::catalog::FieldState;
use crate::effect::SwitchReceiver;
use crate::rng::GameRng;
use crate::state::GameState;

/// HP 100。にげるためのエネルギーはいらない。ベンチにもどったとき、1 回使える：相手のバトルポケモンに
/// ダメカンを 1 個のせる。
const RETURNS: CardId = CardId(50);
/// [`RETURNS`] と同じで、HP 20。
const FRAIL: CardId = CardId(51);
/// ベンチにもどったとき、1 回使える：自分の手札から炎エネルギーを 2 枚まで選び、このポケモンにつける。
const RELOADS: CardId = CardId(52);
/// ベンチにもどったとき、1 回使える：場のスタジアムをトラッシュする。
const BREAKS: CardId = CardId(53);
/// 相手の番に、相手のバトルポケモンがベンチにもどるたび、そのポケモンにダメカンを 2 個のせる。
const PIT: CardId = CardId(54);
/// 相手の、ダメカンがのっているポケモンの特性をなくす。
const LOCK: CardId = CardId(55);
/// 自分の番に、自分のバトルポケモンがベンチにもどるたび、そのポケモンにダメカンを 2 個のせるスタジアム。
const TOWN: CardId = CardId(56);
/// 自分のバトルポケモンを入れ替える。その後、相手のバトルポケモンにダメカンを 3 個のせるグッズ。
const SWAP: CardId = CardId(57);
/// 自分の番の終わりに、自分のバトルポケモンを入れ替える。
const PUSHES: CardId = CardId(58);

fn switch() -> Effect {
    let player = PlayerSpec::You;
    Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(player),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(0),
        },
        Effect::Switch {
            player,
            with: Var(0),
            receiver: SwitchReceiver::Active,
        },
    ])
}

fn returning_cards() -> Arc<dyn CardCatalog> {
    let on_benched = Effect::PlaceDamageCounters {
        target: Target::EventPokemon,
        count: Expr::Const(2),
    };
    let reload = Effect::seq([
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
    ]);
    let break_stadium = Effect::seq([
        Effect::CollectCards {
            from: CardSource::Stadium,
            filter: CardFilter::Any,
            store: Var(0),
        },
        Effect::MoveCards {
            cards: Var(0),
            to: Destination::Discard,
        },
    ]);
    // どのポケモンも、10 ダメージを与えて自分を入れ替えるワザを使える。
    let basic = |hp| {
        TestPokemon::basic(EnergyType::Colorless, hp)
            .retreat(0)
            .attack(&[], 10)
            .effect(switch())
    };
    let returns = |hp, effect| basic(hp).declared(DeclaredWhen::MovedToBench, effect);
    let pit = TriggerWhen::OpponentsActiveBenched(Position::Any);
    let counted = FieldFilter::new(Whose::Opponent, Position::Any);
    let counted = counted.in_state(FieldState::CountersAtLeast(1));
    let swap = Effect::seq([switch(), counters_on_opponent(3)]);
    TestCatalog::new()
        .add_pokemon(PLAIN, basic(100))
        .add_pokemon(RETURNS, returns(100, counters_on_opponent(1)))
        .add_pokemon(FRAIL, returns(20, counters_on_opponent(1)))
        .add_pokemon(RELOADS, returns(100, reload))
        .add_pokemon(BREAKS, returns(100, break_stadium))
        .add_pokemon(PIT, basic(100).trigger(pit, on_benched.clone()))
        .add_pokemon(
            LOCK,
            basic(100).ability([Passive::new(
                Recipients::Field(counted),
                ContinuousEffect::NegateAbilities,
            )]),
        )
        .add_pokemon(
            PUSHES,
            basic(100).trigger(TriggerWhen::EndOfTurn(Whose::Own), switch()),
        )
        .add_stadium_trigger(TOWN, TriggerWhen::OwnActiveBenched, on_benched)
        .add_item(SWAP, UseEffect::new(swap))
        .add_energy(ENERGY, EnergyType::Fire)
        .build()
}

fn returning_game(you: Side, opponent: Side) -> Game {
    let fill = |side: Side| side.prizes([PLAIN; 3]);
    let scenario = Scenario::new(returning_cards()).turn(3).you(fill(you));
    scenario.opponent(fill(opponent).deck([PLAIN; 3])).build()
}

/// バトルポケモンが、ただ 1 匹のベンチポケモンと入れ替わる方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Retreat,
    Item,
    Attack,
    EndOfTurn,
}

/// `active` を、[`PIT`] と `against` がいる相手の前で、`by` の方法でベンチにもどす。
fn returned(active: CardId, against: CardId, by: By) -> Game {
    let bench = if by == By::EndOfTurn { PUSHES } else { PLAIN };
    let you = Side::new().active(active).bench(bench).hand([SWAP]);
    let you = you.deck([PLAIN; 3]);
    let mut game = returning_game(you, Side::new().active(against).bench(PIT));
    move_back(&mut game, by);
    game
}

fn move_back(game: &mut Game, by: By) {
    let benched = game.bench(YOU, 0).card();
    match by {
        By::Retreat => game.apply(Choice::Retreat),
        By::Item => game.play(SWAP),
        By::Attack => game.use_attack(0),
        By::EndOfTurn => game.apply(Choice::EndTurn),
    }
    if game.decision().choices().contains(&Choice::Card(benched)) {
        game.choose(benched);
    }
}

fn usable(game: &mut Game) -> Option<Choice> {
    let choices = game.decision().choices().to_vec();
    let is_ability = |choice: &Choice| matches!(choice, Choice::UseAbility { .. });
    choices.into_iter().find(is_ability)
}

fn bench_counters(game: &Game) -> Vec<u16> {
    let bench = game.state().zones(YOU).bench().iter();
    bench.map(|pokemon| pokemon.damage_counters().0).collect()
}

/// ダメカンがのると特性がなくなるなら、どの方法でもどっても、持ち主が順番を選ぶ。
#[test]
fn the_owner_orders_an_ability_that_the_opponent_would_take_away() {
    for by in [By::Retreat, By::Item, By::Attack, By::EndOfTurn] {
        for uses in [true, false] {
            let mut game = returned(RETURNS, LOCK, by);
            assert_eq!(
                game.waiting(),
                (YOU, DecisionKind::DeclaredAbility),
                "{by:?}"
            );
            assert_eq!(bench_counters(&game), [0]);
            let before = game.damage_counters(OPPONENT).0;
            let choice = usable(&mut game).unwrap();
            game.apply(if uses { choice } else { Choice::Done });
            let main = (game.waiting().0, DecisionKind::MainAction);
            assert_eq!(game.waiting(), main, "{by:?}");
            assert_eq!(usable(&mut game), None);
            assert_eq!(bench_counters(&game), [2]);
            let after = before + u16::from(uses);
            assert_eq!(game.damage_counters(OPPONENT).0, after);
        }
    }
}

/// ダメカンがのるときぜつするなら、先に特性を使える。
#[test]
fn an_ability_can_be_used_before_being_knocked_out_by_returning() {
    for by in [By::Retreat, By::Item, By::EndOfTurn] {
        for uses in [true, false] {
            let mut game = returned(FRAIL, PLAIN, by);
            assert_eq!(
                game.waiting(),
                (YOU, DecisionKind::DeclaredAbility),
                "{by:?}"
            );
            let before = game.damage_counters(OPPONENT).0;
            let choice = usable(&mut game).unwrap();
            game.apply(if uses { choice } else { Choice::Done });
            let take = DecisionKind::TakePrize { count: 1 };
            assert_eq!(game.waiting(), (OPPONENT, take));
            let after = before + u16::from(uses);
            assert_eq!(game.damage_counters(OPPONENT).0, after);
        }
    }
}

/// ワザの途中では、きぜつを確かめるのは特性を使ったあとなので、きぜつするだけでは順番を聞かない。
#[test]
fn a_knock_out_does_not_change_the_order_during_an_attack() {
    let mut game = returned(FRAIL, PLAIN, By::Attack);
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    assert_eq!(bench_counters(&game), [2]);
    let choice = usable(&mut game).unwrap();
    game.apply(choice);
    let take = DecisionKind::TakePrize { count: 1 };
    assert_eq!(game.waiting(), (OPPONENT, take));
    assert_eq!(game.damage_counters(OPPONENT).0, 2);
}

/// グッズの効果の残りは、特性と、相手の効果のどちらよりも先に行う（公式 Q&A のサーファーとブロスター、いれかえ
/// カートとスパイクタウン）。
#[test]
fn the_rest_of_an_item_comes_first() {
    let mut game = returned(RETURNS, LOCK, By::Item);
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    assert_eq!(game.damage_counters(OPPONENT).0, 3);
    assert_eq!(bench_counters(&game), [0]);
}

/// ベンチにもどったときに働くスタジアムとの順番も、同じように選ぶ。
#[test]
fn the_owner_orders_the_stadium_too() {
    let game = |active, against| {
        let you = Side::new().active(active).bench(PLAIN).stadium(TOWN);
        let mut game = returning_game(you, Side::new().active(against));
        move_back(&mut game, By::Retreat);
        game
    };
    for uses in [true, false] {
        let mut game = game(RETURNS, LOCK);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        let choice = usable(&mut game).unwrap();
        game.apply(if uses { choice } else { Choice::Done });
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_counters(&game), [2]);
        assert_eq!(game.damage_counters(OPPONENT).0, u16::from(uses));
    }
    // 特性でスタジアムをトラッシュすれば、もう働かない（公式の記述なし。C++ 版と同じ）。
    for uses in [true, false] {
        let mut game = game(BREAKS, PLAIN);
        assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
        let choice = usable(&mut game).unwrap();
        game.apply(if uses { choice } else { Choice::Done });
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        assert_eq!(bench_counters(&game), [if uses { 0 } else { 2 }]);
    }
    let mut same = game(RETURNS, PLAIN);
    assert_eq!(same.waiting(), (YOU, DecisionKind::MainAction));
}

/// 順番で結果が変わらないときは、聞かない。
#[test]
fn the_order_is_not_asked_when_it_changes_nothing() {
    for (active, against) in [(RETURNS, PLAIN), (PLAIN, LOCK)] {
        for by in [By::Retreat, By::Item] {
            let mut game = returned(active, against, by);
            assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
            assert_eq!(bench_counters(&game), [2]);
            assert_eq!(usable(&mut game).is_some(), active == RETURNS);
        }
    }
}

/// 手札に炎エネルギーがある（`holds`）か無いかだけが違う場面で、[`RELOADS`] をもどす。
fn reloading(against: CardId, pit: bool, by: By, holds: bool) -> Game {
    let (held, bottom) = if holds {
        (ENERGY, PLAIN)
    } else {
        (PLAIN, ENERGY)
    };
    let bench = if by == By::EndOfTurn { PUSHES } else { PLAIN };
    let you = Side::new().active(RELOADS).bench(bench).hand([held]);
    let you = you.deck([PLAIN, ENERGY, bottom]);
    let opponent = Side::new().active(against);
    let opponent = opponent.bench(if pit { PIT } else { PLAIN });
    let mut game = returning_game(you, opponent);
    game.state_mut().set_event_recording(EventRecording::On);
    move_back(&mut game, by);
    game
}

const RELOADING: [(CardId, bool, By); 5] = [
    (LOCK, true, By::Retreat),
    (LOCK, true, By::Attack),
    (LOCK, true, By::EndOfTurn),
    (PLAIN, false, By::Attack),
    (PLAIN, false, By::EndOfTurn),
];

/// 手札のカードで使えるかが決まる特性は、使えるカードが無くても聞く。聞かれたことから、相手に手札は分からない。
#[test]
fn being_asked_does_not_tell_the_hand() {
    for (against, pit, by) in RELOADING {
        let seen = [true, false].map(|holds| {
            let mut game = reloading(against, pit, by, holds);
            assert_eq!(
                game.waiting(),
                (YOU, DecisionKind::DeclaredAbility),
                "{by:?}"
            );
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
        assert_eq!(seen[0], seen[1], "{by:?}");
        assert_eq!(seen[0][1].0.1, DecisionKind::MainAction, "{by:?}");
    }
}

/// 聞かれている間に相手から作り直しても、手札によらず、同じ判断を待つ。
#[test]
fn the_question_remains_whatever_hand_the_opponent_assumes() {
    for ((against, pit, by), holds) in RELOADING
        .into_iter()
        .flat_map(|case| [(case, true), (case, false)])
    {
        let mut game = reloading(against, pit, by, holds);
        game.decision();
        let state = game.state();
        let own = state.cards().iter().filter(|card| card.owner() == YOU);
        let deck: Vec<CardId> = own.map(CardInstance::id).collect();
        let info = state.information_set(OPPONENT).unwrap();
        let mut offered = [0, 0];
        for seed in 0..40 {
            let mut rng = GameRng::from_seed([seed; 32]);
            let mut built: GameState = info.determinize(&deck, &mut rng).unwrap();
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
