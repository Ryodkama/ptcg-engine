//! 前の番の記録、使ったポケモンがいるあいだの効果、手札のコスト、サイドと手札の交換のテスト（#314）。

use super::prizes::assert_hides;
use super::*;
use crate::applied::Duration;
use crate::catalog::{ContinuousEffect, PokemonAction, Provides, SpecialEnergyDef, UseEffect};
use crate::testing::{OPPONENT, pokemon};

/// にげるためのエネルギーが 0 個のたねポケモン。
const RUNNER: CardId = CardId(60);
/// [`RUNNER`] から進化する。にげるためのエネルギーは 0 個。
const GROWN: CardId = CardId(61);
/// [`exchange`] をするグッズ。
const EXCHANGE: CardId = CardId(62);
/// 手札を 1 枚トラッシュしてつける特殊エネルギー。
const COSTLY: CardId = CardId(63);

fn records() -> Arc<dyn CardCatalog> {
    let basic = TestPokemon::basic;
    let costly = SpecialEnergyDef {
        hand_cost: 1,
        ..SpecialEnergyDef::new(Provides::AllTypes, 1)
    };
    catalog()
        .add_pokemon(RUNNER, basic(EnergyType::Water, 60).retreat(0))
        .add_pokemon(
            GROWN,
            basic(EnergyType::Water, 90)
                .retreat(0)
                .evolves_from(Stage::Stage1, RUNNER),
        )
        .add_item(EXCHANGE, UseEffect::new(exchange()))
        .add_special_energy_def(COSTLY, costly)
        .build()
}

fn place(you: Side, opponent: Side) -> Game {
    let you = you.deck([MON; 5]);
    let opponent = opponent.prizes([OTHER; 2]).deck([MON; 5]);
    let scene = Scenario::new(records()).you(you).opponent(opponent);
    scene.turn(4).build()
}

/// 相手が 1 番を終え、`you` の盤面の自分が、[`GROWN`] を [`RUNNER`] と入れ替えたか、にがしたあとの、相手の番。
fn left(by_retreat: bool) -> Game {
    let you = Side::new().active(pokemon(GROWN)).bench(RUNNER);
    let mut game = place(you.prizes([OTHER]), Side::new().active(MON));
    if by_retreat {
        game.apply(Choice::Retreat);
    } else {
        game.resolve(Effect::switch_own_active(V1));
    }
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_resolved(&mut game);
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game
}

/// 相手の番に、自分のベンチのポケモンがにげていたか、バトルポケモンがベンチから出ていたか。
fn seen(game: &mut Game) -> [bool; 2] {
    let before = game.damage_counters(OPPONENT).0;
    game.resolve(Effect::seq([
        Effect::when(
            Cond::RetreatedLastTurn(Target::Bench(PlayerSpec::You)),
            counters_on_opponent(1),
        ),
        Effect::when(
            Cond::MovedFromBenchLastTurn(Target::Active(PlayerSpec::You)),
            counters_on_opponent(2),
        ),
    ]));
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    let added = game.damage_counters(OPPONENT).0 - before;
    [added & 1 == 1, added & 2 == 2]
}

/// 効果で入れ替わったポケモンは、にげたことにならない（公式 Q&A のスカタンクV とポケモンいれかえ）。
#[test]
fn only_a_retreat_counts_as_retreating() {
    assert_eq!(seen(&mut left(true)), [true, true]);
    assert_eq!(seen(&mut left(false)), [false, true]);
}

/// 退化したポケモンには数えない（公式 Q&A のスカタンクV）。
#[test]
fn a_devolved_pokemon_did_not_retreat() {
    let you = Side::new().active(RUNNER).bench(RUNNER).hand([GROWN]);
    let mut game = place(you.prizes([OTHER]), Side::new().active(MON));
    let card = game.in_hand(YOU, GROWN);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    game.decision();
    game.apply(Choice::Retreat);
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_resolved(&mut game);
    game.end_turn();
    game.decision();
    let mut devolved = game.clone();
    assert_eq!(seen(&mut game), [true, true]);
    devolved.resolve(Effect::Devolve {
        target: Target::Bench(PlayerSpec::You),
        to: Destination::Hand,
    });
    devolved.decision();
    assert_eq!(seen(&mut devolved), [false, true]);
}

/// 次の相手の番には数えない。
#[test]
fn a_retreat_two_turns_ago_is_forgotten() {
    let mut game = left(true);
    game.end_turn();
    game.decision();
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(seen(&mut game), [false, false]);
}

/// ポケモンチェックできぜつして出たポケモンは、前の番に出たことにならない。
#[test]
fn a_pokemon_promoted_in_the_checkup_did_not_move_in_the_turn() {
    let active = pokemon(RUNNER)
        .counters(5)
        .condition(crate::condition::SpecialCondition::Poisoned);
    let you = Side::new().active(active).bench(GROWN);
    let mut game = place(you.prizes([OTHER; 2]), Side::new().active(MON));
    game.end_turn();
    while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    assert_eq!(game.id_of(game.active(YOU).card()), GROWN);
    assert_eq!(seen(&mut game), [false, false]);
}

fn hold() -> Effect {
    Effect::ApplyContinuous {
        target: Target::Active(PlayerSpec::Opponent),
        effect: ContinuousEffect::Cannot(PokemonAction::Retreat),
        duration: Duration::WhileUserActive,
    }
}

/// 自分のバトルポケモンの効果で、相手のバトルポケモンがにげられないか。
fn held(game: &Game) -> bool {
    let seen = game.state().observe(YOU);
    let active = seen.player(OPPONENT).active().unwrap();
    active.effects().iter().any(|view| {
        assert!(view.while_user_active());
        true
    })
}

/// 使ったポケモンがバトル場をはなれたときに消え、もどってきても働かない。
#[test]
fn an_effect_ends_when_its_user_leaves_the_active_spot() {
    let you = || Side::new().active(MON).bench(RUNNER).prizes([OTHER]);
    let mut game = place(you(), Side::new().active(RUNNER).bench(MON));
    game.resolve(hold());
    assert_resolved(&mut game);
    assert!(held(&game));
    for viewer in [YOU, OPPONENT] {
        assert_hides(&mut game, viewer);
    }
    for back in [false, true] {
        game.resolve(Effect::switch_own_active(V1));
        let benched = game.bench(YOU, 0).card();
        game.choose(benched);
        assert_resolved(&mut game);
        assert!(!held(&game), "{back}");
    }

    // 番が変わっても続く。
    let mut long = place(you(), Side::new().active(RUNNER).bench(MON));
    long.resolve(hold());
    for _ in 0..3 {
        long.decision();
        long.end_turn();
    }
    assert_eq!(long.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(held(&long));
    assert!(!long.offers(Choice::Retreat));
}

/// 手札から [`COSTLY`] を選んで、自分のバトルポケモンにつける。
fn attach() -> Effect {
    let one = Selection::Exactly(Expr::Const(1));
    Effect::seq([
        choose_from_hand(CardFilter::Any, one, V0),
        Effect::AttachEnergy {
            cards: V0,
            to: Target::Active(PlayerSpec::You),
        },
    ])
}

/// 効果でつけるときも、払うカードを選ぶ判断で止まり、保存して続けられる。
#[test]
fn an_effect_waits_for_the_cost_of_the_energy() {
    let you = Side::new().active(MON).hand([COSTLY, OTHER, FILLER]);
    let mut game = place(you.prizes([OTHER]), Side::new().active(MON));
    game.resolve(attach());
    let energy = card_in(&game, YOU, Zone::Hand, COSTLY);
    game.choose(energy);
    assert_eq!(
        game.decision().kind(),
        DecisionKind::UseCost {
            source: energy,
            count: 1
        }
    );
    assert!(!game.offers(Choice::Card(energy)));
    assert_hides(&mut game, YOU);
    let paid = card_in(&game, YOU, Zone::Hand, OTHER);
    game.choose(paid);
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies(), [energy]);
    assert_eq!(game.ids(YOU, Zone::Hand), [FILLER]);
    assert_eq!(game.ids(YOU, Zone::Discard), [OTHER]);
}

/// 自分のサイドを 2 枚まで手札に加え、同じ枚数の手札をサイドに置く。
fn exchange() -> Effect {
    let same = Selection::Exactly(Expr::Count(V0));
    Effect::seq([
        Effect::ChoosePrizes {
            up_to: 2,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
        choose_from_hand(CardFilter::Any, same, V1),
        Effect::PutInPrizes { cards: V1 },
    ])
}

/// 相手には、どのカードが入れ替わったかが見えない。持ち主は、置いたカードを位置まで知っている。
#[test]
fn exchanged_prizes_stay_hidden_from_the_opponent() {
    let you = Side::new().active(MON).hand([EXCHANGE, MON, FILLER]);
    let prizes = [OTHER, FIRE_ENERGY, WATER_ENERGY];
    let mut game = place(you.prizes(prizes), Side::new().active(MON));
    game.play(EXCHANGE);
    while game.waiting().1 != DecisionKind::MainAction {
        assert_hides(&mut game, YOU);
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    for viewer in [YOU, OPPONENT] {
        assert_hides(&mut game, viewer);
    }
    assert_eq!(game.ids(YOU, Zone::Prizes).len(), 3);
    let known = |viewer| {
        let seen = game.state().observe(viewer);
        seen.player(YOU).prizes().positions().len()
    };
    assert_eq!([known(YOU), known(OPPONENT)], [2, 0]);
}
