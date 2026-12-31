//! 番の進行のテスト。根拠は上級ガイド p.13（勝敗）と「あそびかた」の対戦の進め方。
//! カードは架空のもの。

mod mega;

use super::*;
use crate::catalog::testing::{BASIC, sample};
use crate::catalog::{
    ContinuousEffect, EnergyType, FieldFilter, Passive, Position, Recipients, UseEffect, Whose,
};
use crate::config::{ChanceMode, GameConfig};
use crate::decision::{ChanceOutcome, ChoiceError, StepResult};
use crate::effect::{Effect, Expr, PlayerSpec};
use crate::ids::CardId;
use crate::testing::{Scenario, Side, TestCatalog, TestPokemon, pokemon};

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

/// 判断待ちの判断。対戦が終わっていたら（打ち切りを含めて）失敗にする。
fn decision(state: &mut GameState) -> PendingDecision {
    match state.step() {
        StepResult::Decision(decision) => decision,
        other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
            panic!("判断待ちではない：{other:?}")
        }
    }
}

/// 両者がたねポケモンをバトル場に 1 匹、サイドを 1 枚置き、残りが山札にある状態で、
/// `first` の最初の番を始める。デッキの枚数は、それぞれ `sizes` 枚（2 枚以上）。
fn in_turn(sizes: [usize; 2], first: PlayerId) -> GameState {
    let [a, b] = sizes;
    let decks = [vec![BASIC; a], vec![BASIC; b]];
    let mut state = GameState::with_decks(sample(), decks, [0; 32]).unwrap();
    for player in PlayerId::ALL {
        state
            .move_deck_top(player, Location::new(player, Zone::Active))
            .unwrap();
        state
            .move_deck_top(player, Location::new(player, Zone::Prizes))
            .unwrap();
    }
    state.start_first_turn(first);
    state
}

/// たねポケモンがバトル場に 1 匹、サイドが 1 枚、山札が `deck` 枚の盤面。
fn side(deck: usize) -> Side {
    Side::new()
        .active(BASIC)
        .prizes([BASIC])
        .deck(vec![BASIC; deck])
}

/// プレイヤー 0 が先攻で、最初の番を山札を引くところから始める。
fn first_turn(you: Side, opponent: Side) -> Scenario {
    Scenario::new(sample())
        .you(you)
        .opponent(opponent)
        .turn(1)
        .from_turn_start()
}

fn hand_len(state: &GameState, player: PlayerId) -> usize {
    state.zones(player).hand().len()
}

/// 準備を、先攻を選び、最初の選択肢を出し、ベンチに出さず、追加で引けるだけ引いて進める。
/// 準備の判断でなくなったところで止まり、その結果を返す。
fn finish_setup(state: &mut GameState) -> StepResult {
    loop {
        let pending = match state.step() {
            StepResult::Decision(pending) => pending,
            other @ (StepResult::Chance(_) | StepResult::Finished(_)) => return other,
        };
        let choices = pending.choices();
        let choice = match pending.kind() {
            DecisionKind::MainAction => return StepResult::Decision(pending),
            DecisionKind::SetupBench => Choice::Done,
            DecisionKind::MulliganExtraDraw { .. } => *choices.last().unwrap(),
            DecisionKind::ChooseTurnOrder
            | DecisionKind::Mulligan
            | DecisionKind::FirstTurnCard
            | DecisionKind::SetupActive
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
            | DecisionKind::EffectChoice { .. } => choices[0],
        };
        state.apply(choice).unwrap();
    }
}

fn new_game(seed: u8) -> GameState {
    GameState::new(sample(), [vec![BASIC; 20], vec![BASIC; 20]], [seed; 32]).unwrap()
}

#[test]
fn first_players_first_turn_starts_with_a_draw() {
    // 先攻の最初の番も、山札を 1 枚引いてから行動する。
    let mut state = in_turn([5, 5], P0);
    let pending = decision(&mut state);
    assert_eq!(pending.player(), P0);
    assert_eq!(pending.kind(), DecisionKind::MainAction);
    // 引いたたねポケモンを、ベンチに出せる。
    let drawn = state.zones(P0).hand()[0];
    assert_eq!(
        pending.choices(),
        [Choice::PlayBasic { card: drawn }, Choice::EndTurn]
    );
    assert_eq!((hand_len(&state, P0), hand_len(&state, P1)), (1, 0));
    assert_eq!(state.zones(P0).deck().len(), 2);

    let turn = state.turn().unwrap();
    assert_eq!(turn.number(), 1);
    assert_eq!(turn.player(), P0);
    assert_eq!(turn.first_player(), P0);
    assert!(turn.is_first_players_first_turn());
}

#[test]
fn ending_the_turn_passes_it_to_the_opponent() {
    let mut state = in_turn([5, 5], P1);
    assert_eq!(decision(&mut state).player(), P1);
    state.apply(Choice::EndTurn).unwrap();

    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P0, DecisionKind::MainAction)
    );
    assert_eq!((hand_len(&state, P0), hand_len(&state, P1)), (1, 1));
    let turn = state.turn().unwrap();
    assert_eq!(
        (turn.number(), turn.player(), turn.first_player()),
        (2, P0, P1)
    );
    assert!(!turn.is_first_players_first_turn());

    state.apply(Choice::EndTurn).unwrap();
    decision(&mut state);
    let turn = state.turn().unwrap();
    assert_eq!((turn.number(), turn.player()), (3, P1));
    assert!(!turn.is_first_players_first_turn());
}

#[test]
fn only_actions_offered_are_accepted_in_the_turn() {
    let mut state = in_turn([5, 5], P0);
    decision(&mut state);
    let snapshot = state.clone();
    for choice in [Choice::Done, Choice::Retreat, Choice::GoFirst] {
        assert_eq!(state.apply(choice), Err(ChoiceError::NotOffered(choice)));
    }
    assert_eq!(state, snapshot);
}

#[test]
fn player_who_cannot_draw_at_turn_start_loses() {
    // 上級ガイド p.13：山札が無く、番の最初に引けなかったプレイヤーは負け。
    let mut game = first_turn(side(0), side(3)).build();
    assert_eq!(game.outcome(), Outcome::Win(P1));

    // 相手の番の最初でも同じ。
    let mut game = first_turn(side(3), side(0)).build();
    game.end_turn();
    assert_eq!(game.outcome(), Outcome::Win(P0));
}

#[test]
fn empty_deck_loses_only_when_its_owner_must_draw() {
    // 山札切れの負けは、番の最初に引くときだけ（docs/design-effects.md 7.3）。
    let mut game = first_turn(side(3), side(0)).build();
    assert_eq!(game.waiting(), (P0, DecisionKind::MainAction));
}

#[test]
fn deck_out_together_with_the_opponents_empty_field_is_a_draw() {
    // 上級ガイド p.13：勝ちの条件と負けの条件が 1 つずつなので引き分け。
    let opponent = Side::new().prizes([BASIC]).deck([BASIC; 3]);
    let mut game = first_turn(side(0), opponent).build();
    assert_eq!(game.outcome(), Outcome::Draw);
}

#[test]
fn game_of_only_ending_turns_ends_when_the_first_player_runs_out() {
    // 20 枚から手札 7 枚とサイド 6 枚を引き、山札は 7 枚。先攻は番 1、3、…、13 で引き切り、
    // 番 15 の最初に引けない。後攻の山札は、番 14 で引き切ったところ。
    let mut state = new_game(7);
    let StepResult::Decision(pending) = finish_setup(&mut state) else {
        panic!("先攻の最初の番に来ない");
    };
    let first = pending.player();
    let outcome = loop {
        match state.step() {
            StepResult::Decision(pending) => {
                assert_eq!(pending.player(), state.turn().unwrap().player());
                state.apply(Choice::EndTurn).unwrap();
            }
            StepResult::Finished(outcome) => break outcome,
            StepResult::Chance(chance) => panic!("偶然の分岐 {chance:?}"),
        }
    };
    assert_eq!(outcome, Outcome::Win(first.opponent()));
    assert_eq!(state.turn().unwrap().number(), 15);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn turn_is_observed_by_both_players() {
    let mut state = new_game(0);
    decision(&mut state);
    for player in PlayerId::ALL {
        assert_eq!(state.observe(player).turn(), None);
    }
    finish_setup(&mut state);
    let turn = state.turn().unwrap();
    for player in PlayerId::ALL {
        assert_eq!(state.observe(player).turn(), Some(turn));
    }
    let json = serde_json::to_value(state.observe(P0)).unwrap();
    assert_eq!(json["turn"]["number"], serde_json::json!(1));
}

#[test]
fn turn_continues_the_same_after_save_and_restore() {
    let mut state = in_turn([6, 6], P0);
    decision(&mut state);
    state.apply(Choice::EndTurn).unwrap();
    decision(&mut state);
    let json = serde_json::to_string(&state).unwrap();
    let mut restored =
        GameState::restore(&mut serde_json::Deserializer::from_str(&json), sample()).unwrap();
    assert_eq!(restored, state);
    for game in [&mut state, &mut restored] {
        game.apply(Choice::EndTurn).unwrap();
    }
    assert_eq!(decision(&mut restored), decision(&mut state));
    assert_eq!(restored, state);
}

#[test]
fn restoring_inconsistent_turn_information_fails() {
    let restore = |value| GameState::restore(value, sample());

    // 番の中の行動を待っているのに、番の情報が無い。
    let mut state = in_turn([5, 5], P0);
    decision(&mut state);
    let mut value = serde_json::to_value(&state).unwrap();
    assert!(restore(value.clone()).is_ok());
    value["turn"] = serde_json::Value::Null;
    let error = restore(value).unwrap_err();
    assert!(error.to_string().contains("NoTurn"), "{error}");

    // 番の数は 1 から。
    let mut value = serde_json::to_value(&state).unwrap();
    value["turn"]["number"] = serde_json::json!(0);
    assert!(restore(value).is_err());

    // 準備の間なのに、番の情報がある。
    let mut state = new_game(0);
    decision(&mut state);
    let mut value = serde_json::to_value(&state).unwrap();
    value["turn"] = serde_json::to_value(TurnInfo::first_turn(P0)).unwrap();
    let error = restore(value).unwrap_err();
    assert!(error.to_string().contains("TurnDuringSetup"), "{error}");
}

#[test]
fn turn_frame_without_turn_information_aborts_instead_of_panicking() {
    let decks = [vec![CardId(1); 3], vec![CardId(1); 3]];
    let mut state = GameState::with_decks(sample(), decks, [0; 32]).unwrap();
    state.push_frame(Frame::Turn(TurnFrame::Draw));
    assert_eq!(
        state.step(),
        StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
            InternalError::NotInTurn
        )))
    );
}

#[test]
fn turn_number_overflow_aborts_instead_of_repeating_the_turn() {
    let decks = [vec![CardId(1); 3], vec![CardId(1); 3]];
    let mut state = GameState::with_decks(sample(), decks, [0; 32]).unwrap();
    // ポケモンチェックの最後で、バトル場が空いていると勝敗を判定するので、両者のバトル場に置く。
    for player in [P0, P0.opponent()] {
        let card = state.zones(player).deck()[0];
        state
            .move_card(
                card,
                Location::new(player, Zone::Deck),
                Location::new(player, Zone::Active),
            )
            .unwrap();
    }
    state.set_turn(TurnInfo {
        number: NonZeroU32::MAX,
        ..TurnInfo::first_turn(P0)
    });
    state.push_frame(Frame::Turn(TurnFrame::End));
    assert_eq!(
        state.step(),
        StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
            InternalError::TurnOverflow
        )))
    );
}

/// 手札のトレーナーズを使う前のコインを外から与えるときも、その所で止まり、保存して続けられる。待っている間、
/// 使おうとしたカードは、まだ手札にあり、相手にも見えている。
#[test]
fn playing_a_trainer_waits_for_its_coin() {
    const SHAKER: CardId = CardId(901);
    const RUNNER: CardId = CardId(902);
    const FIRE: CardId = CardId(903);
    const ITEM: CardId = CardId(904);
    let coin = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::TrainersNeedHeads,
    );
    let basic = || TestPokemon::basic(EnergyType::Fire, 100);
    let draw = Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(1),
    };
    let cards = TestCatalog::new()
        .add_pokemon(SHAKER, basic().ability([coin]))
        .add_pokemon(RUNNER, basic())
        .add_energy(FIRE, EnergyType::Fire)
        .add_item(ITEM, UseEffect::new(draw))
        .build();
    let you = Side::new().active(RUNNER).hand([ITEM, FIRE]);
    let mut game = Scenario::new(cards)
        .you(you.deck([FIRE; 3]).prizes([FIRE]))
        .opponent(Side::new().active(SHAKER).prizes([FIRE]))
        .config(GameConfig {
            chance: ChanceMode::External,
            ..GameConfig::default()
        })
        .build();
    let (card, other) = (game.in_hand(P0, ITEM), game.in_hand(P0, FIRE));
    game.apply(Choice::Play { card });
    assert!(matches!(game.step(), StepResult::Chance(_)));
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    assert_eq!(game.ids(P0, Zone::Hand).len(), 2);
    assert!(state.is_known(card, P1));
    assert!(!state.is_known(other, P1));
    let saved = serde_json::to_value(state).unwrap();
    let mut heads = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&heads, state);

    game.state_mut().apply_chance(ChanceOutcome::Tails).unwrap();
    assert_eq!(game.waiting(), (P0, DecisionKind::MainAction));
    assert_eq!(game.ids(P0, Zone::Discard), [ITEM]);
    assert_eq!(game.ids(P0, Zone::Hand), [FIRE]);

    heads.apply_chance(ChanceOutcome::Heads).unwrap();
    assert!(matches!(heads.step(), StepResult::Decision(_)));
    assert_eq!(heads.zones(P0).discard(), [card]);
    assert_eq!(heads.zones(P0).hand().len(), 2);
}

/// にげるときのコインを外から与えるときも、その所で止まり、保存して続けられる。ウラなら何も起きず、この番は
/// もうにげられない（公式 Q&A のヌメルゴン「ぬめぬめスリップ」）。
#[test]
fn a_retreat_waits_for_its_coin() {
    const SLIPPERY: CardId = CardId(901);
    const RUNNER: CardId = CardId(902);
    const FIRE: CardId = CardId(903);
    let active = FieldFilter::new(Whose::Opponent, Position::Active);
    let coin = Passive::new(
        Recipients::Field(active),
        ContinuousEffect::RetreatNeedsHeads,
    );
    let basic = || TestPokemon::basic(EnergyType::Fire, 100).retreat(1);
    let cards = TestCatalog::new()
        .add_pokemon(SLIPPERY, basic().ability([coin]))
        .add_pokemon(RUNNER, basic())
        .add_energy(FIRE, EnergyType::Fire)
        .build();
    let runner = pokemon(RUNNER).energies([FIRE]);
    let mut game = Scenario::new(cards)
        .you(Side::new().active(runner).bench(RUNNER).prizes([FIRE]))
        .opponent(Side::new().active(SLIPPERY).prizes([FIRE]))
        .config(GameConfig {
            chance: ChanceMode::External,
            ..GameConfig::default()
        })
        .build();
    let before = game.active(P0).id();
    game.apply(Choice::Retreat);
    assert!(matches!(game.step(), StepResult::Chance(_)));
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    let mut heads = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&heads, state);

    game.state_mut().apply_chance(ChanceOutcome::Tails).unwrap();
    assert_eq!(game.waiting(), (P0, DecisionKind::MainAction));
    assert!(!game.offers(Choice::Retreat));
    assert_eq!(game.active(P0).id(), before);
    assert_eq!(game.active(P0).energies().len(), 1);

    heads.apply_chance(ChanceOutcome::Heads).unwrap();
    assert!(matches!(heads.step(), StepResult::Decision(_)));
    assert_eq!(
        decision(&mut heads).kind(),
        DecisionKind::RetreatEnergy { cost: 1 }
    );
}
