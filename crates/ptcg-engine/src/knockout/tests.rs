//! きぜつの処理のテスト。根拠は上級ガイド p.12「D きぜつ」と p.13 の勝ち負けの表。
//! カードは架空のもの。

use std::sync::Arc;

use super::*;
use crate::catalog::{CardCatalog, EnergyType, Stage};
use crate::config::{ChanceMode, GameConfig, RuleSet};
use crate::decision::{NewActiveReason, StepResult};
use crate::event::Event;
use crate::ids::{AttackIndex, CardId};
use crate::setup::SetupReport;
use crate::state::InvariantViolation;
use crate::testing::{
    Game, OPPONENT, PokemonSpec, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon,
};

const P0: PlayerId = YOU;
const P1: PlayerId = OPPONENT;

/// HP 200 のたねポケモン。ワザは【炎】60 の 1 つだけ。
const ATTACKER: CardId = CardId(101);
/// HP 60 のたねポケモン。とられるサイドは 1 枚。
const PLAIN: CardId = CardId(102);
/// HP 60 のたねポケモン ex。とられるサイドは 2 枚。
const EX: CardId = CardId(103);
/// HP 60 のメガシンカ ex。とられるサイドは 3 枚。
const MEGA_EX: CardId = CardId(104);
/// HP 60 のたねポケモン。ベンチに置く。
const BENCHED: CardId = CardId(105);
/// 山札を埋める 1 進化ポケモン。
const FILLER: CardId = CardId(106);
/// [`PLAIN`] から進化する、HP 40 の 1 進化ポケモン。進化で最大 HP が下がる場面を作る。
const EVOLVED: CardId = CardId(107);
const FIRE_ENERGY: CardId = CardId(201);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Fire, hp).attack(&[EnergyType::Fire], 60);
    TestCatalog::new()
        .add_pokemon(ATTACKER, basic(200))
        .add_pokemon(PLAIN, basic(60))
        .add_pokemon(EX, basic(60).prizes(2))
        .add_pokemon(MEGA_EX, basic(60).prizes(3))
        .add_pokemon(BENCHED, basic(60))
        .add_pokemon(FILLER, basic(60).stage(Stage::Stage1))
        .add_pokemon(EVOLVED, basic(40).evolves_from(Stage::Stage1, PLAIN))
        .add_energy(FIRE_ENERGY, EnergyType::Fire)
        .build()
}

/// 炎のエネルギーが 1 つ付いた `id` のポケモン。
fn armed(id: CardId) -> PokemonSpec {
    pokemon(id).energies([FIRE_ENERGY])
}

/// バトルポケモンが `active` で、サイドが `prizes` 枚の盤面。山札は 10 枚。
fn side(active: CardId, prizes: usize) -> Side {
    Side::new()
        .active(armed(active))
        .deck([FILLER; 10])
        .prizes(vec![FILLER; prizes])
}

/// プレイヤー 0 の後攻の最初の番（番の数 2）の行動を待つところから始める。
fn game(you: Side, opponent: Side) -> Game {
    scenario(you, opponent).build()
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards()).you(you).opponent(opponent)
}

/// [`ATTACKER`] で、ベンチのある [`PLAIN`] にワザを使う場面。
fn default_game() -> Game {
    game(side(ATTACKER, 6), side(PLAIN, 6).bench(BENCHED))
}

const ATTACK: Choice = Choice::Attack {
    attack: AttackIndex(0),
};

const fn take_prize(count: u8) -> DecisionKind {
    DecisionKind::TakePrize { count }
}

const NEW_ACTIVE: DecisionKind = DecisionKind::NewActive {
    reason: NewActiveReason::KnockedOut,
};

/// 場のポケモンに、残り HP がなくなるだけのダメカンをのせる。
/// M1 のワザは相手のバトルポケモンにしかダメージを与えないので、M2 の効果（自分にもダメカンを
/// のせるワザ、ベンチへのダメージ）で起きる場面を、先にのせて作る。
fn knock_out_in_advance(game: &mut Game, pokemon: CardIdx) {
    game.decision();
    game.place_damage_counters(pokemon, 20);
}

#[test]
fn a_knocked_out_pokemon_is_discarded_with_its_cards_and_the_opponent_takes_a_prize() {
    // p.12 の 2.〜3.：ついているカードと共にトラッシュし、相手はサイドを 1 枚とる。
    let mut game = default_game();
    game.apply(ATTACK);
    assert_eq!(game.waiting(), (P0, take_prize(1)));
    assert_eq!(game.ids(P1, Zone::Discard), [PLAIN, FIRE_ENERGY]);
    assert!(game.state().zones(P1).active().is_none());
    // サイドは位置で選び、位置はまとめない。
    let choices: Vec<Choice> = (0..6).map(Choice::PrizeSlot).collect();
    assert_eq!(game.decision().choices(), choices.as_slice());

    let prize = game.state().zones(P0).prizes()[2];
    game.take_prize(2);
    assert_eq!(game.state().zones(P0).prizes().len(), 5);
    assert_eq!(game.state().zones(P0).hand(), [prize]);

    // サイドをとり、勝敗が決まらなければ、きぜつした側が次のバトルポケモンを出す。
    assert_eq!(game.waiting(), (P1, NEW_ACTIVE));
    let bench = game.bench(P1, 0).card();
    game.choose(bench);
    assert_eq!(game.active(P1).card(), bench);
    // そのあと番が終わり、相手の番になる。
    assert_eq!(game.waiting(), (P1, DecisionKind::MainAction));
    assert_eq!(game.state().turn().unwrap().number(), 3);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn ex_gives_two_prizes_and_mega_ex_three_taken_one_by_one() {
    // docs/analysis/04-rules.md：ex は 2 枚、メガシンカ ex は 3 枚。1 枚ずつ選ぶ
    // （docs/design-decisions.md 3 章）。
    for (defender, count) in [(EX, 2), (MEGA_EX, 3)] {
        let mut game = game(side(ATTACKER, 6), side(defender, 6).bench(BENCHED));
        game.apply(ATTACK);
        for picked in 0..count {
            let pending = game.decision();
            assert_eq!(pending.kind(), take_prize(count));
            assert_eq!(pending.picks().picked(), picked);
            assert!(!pending.offers(Choice::Done));
            game.take_prize(0);
        }
        assert_eq!(
            game.state().zones(P0).prizes().len(),
            usize::from(6 - count)
        );
        assert_eq!(game.waiting(), (P1, NEW_ACTIVE));
    }
}

#[test]
fn only_the_remaining_prizes_are_taken_and_taking_the_last_one_wins() {
    // サイドの残りより多くはとれない。最後のサイドをとったら、次のバトルポケモンを出す前に勝つ
    // （p.13、docs/design-effects.md 7.2）。
    let mut game = game(side(ATTACKER, 1), side(MEGA_EX, 6).bench(BENCHED));
    game.apply(ATTACK);
    assert_eq!(game.waiting(), (P0, take_prize(1)));
    game.take_prize(0);
    assert_eq!(game.outcome(), Outcome::Win(P0));
}

#[test]
fn knocking_out_the_last_pokemon_wins_after_taking_prizes() {
    // p.13：相手の場にポケモンがいなくなれば勝ち。サイドはとってから判定する。
    let mut game = game(side(ATTACKER, 6), side(PLAIN, 6));
    game.apply(ATTACK);
    assert_eq!(game.waiting(), (P0, take_prize(1)));
    game.take_prize(0);
    assert_eq!(game.state().zones(P0).prizes().len(), 5);
    assert_eq!(game.outcome(), Outcome::Win(P0));
}

#[test]
fn a_bench_pokemon_knocked_out_gives_a_prize_but_no_new_active() {
    // p.12 の 1.：おたがいの場のどこに残り HP の無いポケモンがいても、きぜつの処理をする。
    let opponent = side(PLAIN, 6).bench(BENCHED).bench(BENCHED);
    let mut game = game(side(ATTACKER, 6), opponent);
    let benched = game.bench(P1, 1).card();
    knock_out_in_advance(&mut game, benched);
    game.apply(ATTACK);
    // バトルポケモンとベンチの 1 匹が同時にきぜつし、2 枚とる。
    assert_eq!(game.waiting(), (P0, take_prize(2)));
    game.take_prize(0);
    game.take_prize(0);
    assert_eq!(game.waiting(), (P1, NEW_ACTIVE));
    let remaining = game.bench(P1, 0).card();
    assert_eq!(game.decision().choices(), [Choice::Card(remaining)]);
}

#[test]
fn a_damaged_pokemon_with_hp_left_stays() {
    let mut game = game(side(ATTACKER, 6), side(ATTACKER, 6));
    game.apply(ATTACK);
    assert_eq!(game.waiting(), (P1, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(P1), DamageCounters(6));
    assert_eq!(game.state().zones(P0).prizes().len(), 6);
}

#[test]
fn simultaneous_knock_outs_follow_the_next_turn_player_first() {
    // 上級ガイド p.12：両者のポケモンが同時にきぜつしたら、おたがいにサイドをとり、
    // 次の番を行うプレイヤーからバトルポケモンを出す。サイドも次の番を行うプレイヤー、
    // 相手の順にとる（docs/design-decisions.md 11.2 の 4.、docs/design.md 7 章「同時のきぜつのサイド」）。
    let mut game = game(side(ATTACKER, 6).bench(BENCHED), side(EX, 6).bench(BENCHED));
    let attacker = game.active(P0).card();
    knock_out_in_advance(&mut game, attacker);
    game.apply(ATTACK);
    // プレイヤー 0 の番なので、次の番を行うのはプレイヤー 1。
    assert_eq!(game.waiting(), (P1, take_prize(1)));
    game.take_prize(5);
    assert_eq!(game.waiting(), (P0, take_prize(2)));
    game.take_prize(0);
    game.take_prize(0);
    assert_eq!(game.state().zones(P0).prizes().len(), 4);
    assert_eq!(game.state().zones(P1).prizes().len(), 5);
    // 両者のきぜつしたポケモンは、それぞれのトラッシュにある。
    assert_eq!(game.ids(P0, Zone::Discard), [ATTACKER, FIRE_ENERGY]);
    assert_eq!(game.ids(P1, Zone::Discard), [EX, FIRE_ENERGY]);
    assert_eq!(game.waiting(), (P1, NEW_ACTIVE));
    game.choose(game.bench(P1, 0).card());
    assert_eq!(game.waiting(), (P0, NEW_ACTIVE));
    game.choose(game.bench(P0, 0).card());
    assert_eq!(game.waiting(), (P1, DecisionKind::MainAction));
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn simultaneous_knock_outs_let_the_second_player_take_prizes_first_in_compat_mode() {
    // docs/design.md 7 章「同時のきぜつのサイド」：C++ 版は、どちらの番でも後攻、先攻の順に
    // サイドをとる。バトルポケモンを出す順は公式と同じく、次の番を行うプレイヤーから。
    // 番の数 2 ならプレイヤー 0 が後攻、3 なら先攻。プレイヤー 0 は ex のぶん 2 枚、1 は 1 枚とる。
    for (turn, first_taker) in [(2, P0), (3, P1)] {
        let mut game = scenario(side(ATTACKER, 6).bench(BENCHED), side(EX, 6).bench(BENCHED))
            .turn(turn)
            .cabt_compatible()
            .build();
        let attacker = game.active(P0).card();
        knock_out_in_advance(&mut game, attacker);
        game.apply(ATTACK);
        for taker in [first_taker, first_taker.opponent()] {
            let count = if taker == P0 { 2 } else { 1 };
            assert_eq!(game.waiting(), (taker, take_prize(count)), "{turn}");
            for _ in 0..count {
                game.take_prize(0);
            }
        }
        assert_eq!(game.waiting(), (P1, NEW_ACTIVE), "{turn}");
    }
}

#[test]
fn simultaneous_knock_outs_of_the_last_pokemon_are_judged_by_the_table() {
    // p.13 の表：両者の場のポケモンがいなくなれば引き分け。最後のサイドもとっていれば、
    // 勝ち 2 つ負け 1 つで勝ち。
    let cases = [(6, Outcome::Draw), (2, Outcome::Win(P0))];
    for (prizes, expected) in cases {
        let mut game = game(side(ATTACKER, prizes), side(EX, 6));
        let attacker = game.active(P0).card();
        knock_out_in_advance(&mut game, attacker);
        game.apply(ATTACK);
        game.take_prize(0);
        game.take_prize(0);
        game.take_prize(0);
        assert_eq!(game.outcome(), expected, "{prizes}");
    }
}

#[test]
fn a_taken_prize_is_known_to_its_owner_only_and_the_discard_to_both() {
    // docs/design-decisions.md 7.1：手札に入ったカードは持ち主が知り、トラッシュは両者が知る。
    let mut game = default_game();
    game.apply(ATTACK);
    let prize = game.state().zones(P0).prizes()[0];
    game.take_prize(0);
    let state = game.state();
    let instance = state.card(prize).unwrap();
    assert!(instance.is_known_by(P0));
    assert!(!instance.is_known_by(P1));
    for &card in state.zones(P1).discard() {
        for viewer in PlayerId::ALL {
            assert!(state.card(card).unwrap().is_known_by(viewer));
        }
    }
    let theirs = state.observe(P1);
    assert!(
        !theirs
            .player(P0)
            .hand()
            .known()
            .iter()
            .any(|view| view.idx() == prize)
    );
}

#[test]
fn taking_prizes_survives_save_and_restore() {
    let mut game = game(side(ATTACKER, 6), side(EX, 6).bench(BENCHED));
    game.apply(ATTACK);
    game.take_prize(0);
    assert_eq!(game.decision().picks().picked(), 1);
    let value = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(value, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    let StepResult::Decision(pending) = restored.step() else {
        panic!("判断待ちではない");
    };
    assert_eq!(pending.kind(), take_prize(2));
}

#[test]
fn a_saved_take_prizes_frame_that_needs_more_prizes_than_left_is_rejected() {
    let mut game = game(side(ATTACKER, 1), side(PLAIN, 6));
    game.decision();
    let state = game.state_mut();
    state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
        player: P0,
        count: 2,
        taken: 0,
        discarded: 0,
        usable: Vec::new(),
        placing: Slots::default(),
    }));
    assert_eq!(
        state.check_invariants(),
        Err(vec![InvariantViolation::InconsistentFrame])
    );
}

#[test]
fn running_out_of_prizes_while_taking_aborts_instead_of_panicking() {
    // サイドの残りまでしかとらないので、とり切る前にサイドが尽きるのはルールの処理の不具合。
    let mut game = default_game();
    game.decision();
    let state = game.state_mut();
    let prizes: Vec<CardIdx> = state.zones(P0).prizes().to_vec();
    for card in prizes {
        state
            .move_card(
                card,
                Location::new(P0, Zone::Prizes),
                Location::new(P0, Zone::Hand),
            )
            .unwrap();
    }
    // 判断待ちをはずしてから、尽きたサイドをとる段を積む。
    state.apply(Choice::EndTurn).unwrap();
    state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
        player: P0,
        count: 1,
        taken: 0,
        discarded: 0,
        usable: Vec::new(),
        placing: Slots::default(),
    }));
    assert_eq!(
        state.step(),
        StepResult::Finished(Outcome::Aborted(AbortReason::NoChoices))
    );
}

#[test]
fn evolving_into_lower_hp_knocks_out_before_the_next_action() {
    // 上級ガイド p.12「上記以外で、ポケモンの残り HP がなくなったとき」、docs/design-effects.md 7.2：
    // HP 60 でダメカン 4 個のポケモンが HP 40 に進化すると残り HP がなくなり、すぐにきぜつする。
    // 進化できるのは 3 番目以降の番なので、プレイヤー 0 の番 4 から始める。
    let you = Side::new()
        .active(armed(PLAIN).counters(4))
        .bench(BENCHED)
        .hand([EVOLVED])
        .deck([FILLER; 10])
        .prizes([FILLER; 6]);
    let mut game = Scenario::new(cards())
        .you(you)
        .opponent(side(PLAIN, 6))
        .turn(4)
        .build();
    let base = game.active(P0).card();
    let evolve = Choice::Evolve {
        card: game.in_hand(P0, EVOLVED),
        target: base,
    };
    game.apply(evolve);

    // 相手がサイドをとり、勝敗が決まらなければ次のバトルポケモンを出してから、番の行動にもどる。
    assert_eq!(game.waiting(), (P1, take_prize(1)));
    game.take_prize(0);
    assert_eq!(game.ids(P0, Zone::Discard), [EVOLVED, PLAIN, FIRE_ENERGY]);
    assert_eq!(game.waiting(), (P0, NEW_ACTIVE));
    let bench = game.bench(P0, 0).card();
    game.choose(bench);
    assert_eq!(game.waiting(), (P0, DecisionKind::MainAction));
    assert_eq!(game.state().turn().unwrap().number(), 4);
    assert_eq!(game.state().zones(P1).prizes().len(), 5);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn evolving_with_hp_left_goes_on_without_knocking_out() {
    let you = side(PLAIN, 6).hand([EVOLVED]);
    let mut game = Scenario::new(cards())
        .you(you.active(armed(PLAIN).counters(3)))
        .opponent(side(PLAIN, 6))
        .turn(4)
        .build();
    let evolution = game.in_hand(P0, EVOLVED);
    let target = game.active(P0).card();
    game.apply(Choice::Evolve {
        card: evolution,
        target,
    });
    assert_eq!(game.waiting(), (P0, DecisionKind::MainAction));
    assert_eq!(game.active(P0).card(), evolution);
}

#[test]
fn a_knocked_out_pokemon_left_in_play_while_waiting_is_detected() {
    // p.12 の 1.：残り HP がなくなったポケモンは、次の判断より前にきぜつの処理をする。
    let mut game = default_game();
    let benched = game.bench(P1, 0).card();
    knock_out_in_advance(&mut game, benched);
    let state = game.state_mut();
    assert_eq!(
        state.check_invariants(),
        Err(vec![InvariantViolation::KnockedOutInPlay {
            pokemon: benched
        }])
    );
    // 判断待ちでなければ、きぜつの処理の前なので違反ではない。
    state.apply(Choice::EndTurn).unwrap();
    assert_eq!(state.check_invariants(), Ok(()));
}

/// 引き分けのときにタイブレークを始める設定。
const TIEBREAK: GameConfig = GameConfig {
    max_decisions: None,
    tiebreak: true,
    rules: RuleSet::Official,
    chance: ChanceMode::Internal,
};

/// タイブレークを有効にした対戦。`in_tiebreak` なら、もうタイブレークの中にいる。
fn tiebreak_game(you: Side, opponent: Side, in_tiebreak: bool) -> Game {
    let mut game = scenario(you, opponent).config(TIEBREAK).build();
    if in_tiebreak {
        game.state_mut().stack_mut().count_tiebreak();
    }
    game
}

/// 最後のポケモンどうしが同時にきぜつする盤面で、ワザを使ってサイドをとり終える。
fn knock_out_both_last_pokemon(game: &mut Game) {
    let attacker = game.active(P0).card();
    knock_out_in_advance(game, attacker);
    game.apply(ATTACK);
    while let StepResult::Decision(pending) = game.step() {
        if !matches!(pending.kind(), DecisionKind::TakePrize { .. }) {
            break;
        }
        game.apply(pending.choices()[0]);
    }
}

#[test]
fn a_draw_ends_the_game_unless_tiebreak_is_enabled() {
    // p.13：既定では引き分けで終える。
    let mut game = game(side(ATTACKER, 6), side(EX, 6));
    assert!(!game.state().config().tiebreak);
    knock_out_both_last_pokemon(&mut game);
    assert_eq!(game.outcome(), Outcome::Draw);
    assert_eq!(game.state().tiebreaks(), 0);

    // 設定で有効なら、対戦をすべて最初からやり直す。先攻・後攻もコインから決め直す。
    let mut game = tiebreak_game(side(ATTACKER, 6), side(EX, 6), false);
    knock_out_both_last_pokemon(&mut game);
    assert_eq!(game.waiting().1, DecisionKind::ChooseTurnOrder);
    let state = game.state_mut();
    assert_eq!(state.tiebreaks(), 1);
    // 対戦は終えず、タイブレークを始めたことを出してから、コインを投げ直す。
    let events: Vec<Event> = state.take_events().events().collect();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::GameEnded { .. }))
    );
    let started = events
        .iter()
        .position(|&event| event == Event::TiebreakStarted { number: 1 })
        .unwrap();
    assert!(matches!(
        events.get(started + 1),
        Some(Event::CoinFlipped { .. })
    ));
    // 勝ちの条件が変わるので、両者に見せる。
    for player in PlayerId::ALL {
        assert_eq!(state.observe(player).tiebreaks(), 1);
    }
    assert_eq!(state.turn(), None);
    for player in PlayerId::ALL {
        let zones = state.zones(player);
        let owned = state
            .cards()
            .iter()
            .filter(|card| card.owner() == player)
            .count();
        assert_eq!(zones.deck().len(), owned);
        assert!(zones.prizes().is_empty() && zones.hand().is_empty());
        assert!(zones.discard().is_empty() && zones.field().next().is_none());
        assert_eq!(state.setup_report(player), SetupReport::default());
    }
    assert!(state.cards().iter().all(|card| {
        PlayerId::ALL
            .iter()
            .all(|&player| !card.is_known_by(player))
    }));
    assert_eq!(state.check_invariants(), Ok(()));

    // 準備を終えると、両者がサイドを 6 枚置いて先攻の番が始まる（p.13 の 2.）。
    loop {
        let pending = game.decision();
        let choice = match pending.kind() {
            DecisionKind::MainAction => break,
            DecisionKind::SetupBench => Choice::Done,
            DecisionKind::ChooseTurnOrder
            | DecisionKind::SetupActive
            | DecisionKind::MulliganExtraDraw { .. }
            | DecisionKind::Mulligan
            | DecisionKind::FirstTurnCard
            | DecisionKind::RetreatEnergy { .. }
            | DecisionKind::UseCost { .. }
            | DecisionKind::NewActive { .. }
            | DecisionKind::TakePrize { .. }
            | DecisionKind::TrimBench { .. }
            | DecisionKind::TrimTools { .. }
            | DecisionKind::TriggerOrder { .. }
            | DecisionKind::CheckupBefore
            | DecisionKind::DeclaredAbility
            | DecisionKind::DrawnCard { .. }
            | DecisionKind::TakenPrizes
            | DecisionKind::SecondAttack
            | DecisionKind::EffectChoice { .. } => pending.choices()[0],
        };
        game.apply(choice);
    }
    for player in PlayerId::ALL {
        assert_eq!(game.state().zones(player).prizes().len(), 6);
    }
    assert_eq!(game.state().turn().unwrap().number(), 1);
    assert_eq!(game.state().tiebreaks(), 1);
}

#[test]
fn in_a_tiebreak_taking_more_prizes_wins_at_once() {
    // p.13 の 3.：先に相手よりサイドが少なくなったプレイヤーの勝ち。サイドをとった直後に判定し、
    // 相手のベンチにポケモンが残っていても、次のバトルポケモンを出す前に終える。
    let mut game = tiebreak_game(side(ATTACKER, 6), side(PLAIN, 6).bench(BENCHED), true);
    game.apply(ATTACK);
    game.take_prize(0);
    assert_eq!(game.outcome(), Outcome::Win(P0));
}

#[test]
fn in_a_tiebreak_taking_the_same_number_of_prizes_goes_on() {
    // 同時にきぜつして 1 枚ずつとると、サイドは同じなので続ける。
    let you = side(ATTACKER, 6).bench(BENCHED);
    let mut game = tiebreak_game(you, side(PLAIN, 6).bench(BENCHED), true);
    let attacker = game.active(P0).card();
    knock_out_in_advance(&mut game, attacker);
    game.apply(ATTACK);
    game.take_prize(0);
    game.take_prize(0);
    assert_eq!(game.state().zones(P0).prizes().len(), 5);
    assert_eq!(game.state().zones(P1).prizes().len(), 5);
    assert_eq!(game.waiting(), (P1, NEW_ACTIVE));
}

#[test]
fn a_draw_in_a_tiebreak_starts_another_tiebreak() {
    // タイブレークの引き分けは、もう一度タイブレークにする（docs/design-effects.md 7.3）。
    let mut game = tiebreak_game(side(ATTACKER, 6), side(PLAIN, 6), true);
    knock_out_both_last_pokemon(&mut game);
    assert_eq!(game.waiting().1, DecisionKind::ChooseTurnOrder);
    assert_eq!(game.state().tiebreaks(), 2);
}

#[test]
fn a_tiebreak_survives_save_and_restore() {
    let game = tiebreak_game(side(ATTACKER, 6), side(PLAIN, 6).bench(BENCHED), true);
    let value = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(value, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    assert_eq!(restored.tiebreaks(), 1);
    restored.step();
    restored.apply(ATTACK).unwrap();
    restored.step();
    restored.apply(Choice::PrizeSlot(0)).unwrap();
    assert_eq!(restored.step(), StepResult::Finished(Outcome::Win(P0)));
}

mod as_prize;
mod bench;
mod by_effect;
mod effects;

/// 残り HP 10 で残ったポケモンは、同じワザの間に最大 HP が下がっても残る（公式 Q&A のトドロクツキex
/// 「カラミティストーム」）。残ったあとにダメカンが増えていれば、きぜつする（公式の記述なし）。
#[test]
fn a_survivor_keeps_ten_hp_unless_more_counters_were_placed() {
    for (after, left) in [(0, 5), (1, 7)] {
        let mut game = Scenario::new(cards())
            .you(side(ATTACKER, 3))
            .opponent(side(PLAIN, 3))
            .build();
        let pokemon = game.active(OPPONENT).card();
        // 最大 HP が下がったあとの場面なので、HP 60 に 6 個のっている。
        game.place_damage_counters(pokemon, 6);
        let survivor = Survivor::new(game.state(), pokemon).unwrap();
        game.place_damage_counters(pokemon, after);
        keep_survivors(game.state_mut(), &[survivor]).unwrap();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(left));
    }
}

/// 残ったあとに進化したポケモンは、最大 HP が下がって残り HP がなくなれば、きぜつする（公式の記述なし）。
#[test]
fn a_survivor_that_evolved_is_not_kept() {
    let mut game = Scenario::new(cards())
        .you(side(ATTACKER, 3))
        .opponent(side(PLAIN, 3).hand([EVOLVED]))
        .build();
    let pokemon = game.active(OPPONENT).card();
    game.place_damage_counters(pokemon, 5);
    let survivor = Survivor::new(game.state(), pokemon).unwrap();
    let evolved = game.in_hand(OPPONENT, EVOLVED);
    let hand = Location::new(OPPONENT, Zone::Hand);
    game.state_mut().evolve(evolved, hand, pokemon).unwrap();
    keep_survivors(game.state_mut(), &[survivor]).unwrap();
    // HP 40 に 5 個のまま。
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
}
