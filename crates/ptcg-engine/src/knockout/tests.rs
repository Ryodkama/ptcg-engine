//! きぜつの処理のテスト。根拠は上級ガイド p.12「D きぜつ」と p.13 の勝ち負けの表。
//! カードは架空のもの。

use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::catalog::{
    Attack, CardCatalog, CardKind, Damage, EnergyType, Hp, PokemonStats, PrizeCount, RetreatCost,
    Stage,
};
use crate::config::GameConfig;
use crate::damage::DamageCounters;
use crate::decision::{NewActiveReason, StepResult};
use crate::event::Event;
use crate::ids::{AttackIndex, CardId, DefId, NameId};
use crate::setup::SetupReport;
use crate::state::InvariantViolation;

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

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

struct Def {
    stage: Stage,
    hp: u16,
    prizes: u8,
    attacks: Vec<Attack>,
}

struct TestCards {
    pokemon: BTreeMap<CardId, Def>,
}

impl CardCatalog for TestCards {
    fn kind(&self, id: CardId) -> Option<CardKind> {
        if id == FIRE_ENERGY {
            return Some(CardKind::BasicEnergy {
                energy_type: EnergyType::Fire,
            });
        }
        let def = self.pokemon.get(&id)?;
        Some(CardKind::Pokemon {
            stage: def.stage,
            retreat: RetreatCost(1),
        })
    }

    // 架空のカードは、どれも名前が違う。
    fn name_id(&self, id: CardId) -> Option<NameId> {
        self.kind(id).map(|_| NameId(id.0))
    }

    fn def_id(&self, id: CardId) -> Option<DefId> {
        self.kind(id).map(|_| DefId(id.0))
    }

    fn pokemon(&self, id: CardId) -> Option<PokemonStats<'_>> {
        let def = self.pokemon.get(&id)?;
        Some(PokemonStats {
            hp: Hp(def.hp),
            pokemon_type: EnergyType::Fire,
            weakness: None,
            resistance: None,
            attacks: &def.attacks,
            prizes: PrizeCount(def.prizes),
        })
    }

    fn can_evolve_from(&self, evolution: CardId, base: CardId) -> bool {
        (evolution, base) == (EVOLVED, PLAIN)
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp, prizes| Def {
        stage: Stage::Basic,
        hp,
        prizes,
        attacks: vec![Attack {
            name: "ひのこ".to_owned(),
            cost: vec![EnergyType::Fire],
            damage: Some(Damage {
                base: 60,
                mark: None,
            }),
        }],
    };
    Arc::new(TestCards {
        pokemon: BTreeMap::from([
            (ATTACKER, basic(200, 1)),
            (PLAIN, basic(60, 1)),
            (EX, basic(60, 2)),
            (MEGA_EX, basic(60, 3)),
            (BENCHED, basic(60, 1)),
            (
                FILLER,
                Def {
                    stage: Stage::Stage1,
                    ..basic(60, 1)
                },
            ),
            (
                EVOLVED,
                Def {
                    stage: Stage::Stage1,
                    ..basic(40, 1)
                },
            ),
        ]),
    })
}

/// 場の様子。両者のバトルポケモンには、炎のエネルギーが 1 つ付いている。
/// 先攻はプレイヤー 1 で、プレイヤー 0 の最初の番（番の数 2）から始める。
struct Board {
    /// プレイヤー 0 のバトルポケモン。
    active0: CardId,
    /// プレイヤー 0 の手札に加えておくカード。
    hand0: Vec<CardId>,
    /// プレイヤー 0 のベンチ。
    bench0: Vec<CardId>,
    /// プレイヤー 1 のバトルポケモン。
    defender: CardId,
    /// プレイヤー 1 のベンチ。
    bench1: Vec<CardId>,
    /// 両者のサイドの枚数。
    prizes: [usize; 2],
}

impl Default for Board {
    fn default() -> Self {
        Self {
            active0: ATTACKER,
            hand0: Vec::new(),
            bench0: Vec::new(),
            defender: PLAIN,
            bench1: vec![BENCHED],
            prizes: [6, 6],
        }
    }
}

fn take(state: &mut GameState, player: PlayerId, id: CardId, to: Location) -> CardIdx {
    let card = *state
        .zones(player)
        .deck()
        .iter()
        .rev()
        .find(|&&card| state.card(card).unwrap().id() == id)
        .unwrap();
    state
        .move_card(card, Location::new(player, Zone::Deck), to)
        .unwrap();
    card
}

fn start(board: Board) -> GameState {
    let loc = Location::new;
    // タイブレークで準備をやり直せるよう、手札とサイドを置ける枚数にする。
    let mut decks = [vec![FILLER; 12], vec![FILLER; 12]];
    decks[0].extend([board.active0, FIRE_ENERGY]);
    decks[0].extend(&board.bench0);
    decks[0].extend(&board.hand0);
    decks[1].extend([board.defender, FIRE_ENERGY]);
    decks[1].extend(&board.bench1);
    let mut state = GameState::with_decks(cards(), decks, [0; 32]).unwrap();
    for (player, active, bench) in [
        (P0, board.active0, &board.bench0),
        (P1, board.defender, &board.bench1),
    ] {
        let active = take(&mut state, player, active, loc(player, Zone::Active));
        let energy = take(&mut state, player, FIRE_ENERGY, loc(player, Zone::Hand));
        state
            .attach_energy(energy, loc(player, Zone::Hand), active)
            .unwrap();
        for &id in bench {
            take(&mut state, player, id, loc(player, Zone::Bench));
        }
    }
    for &id in &board.hand0 {
        take(&mut state, P0, id, loc(P0, Zone::Hand));
    }
    for (player, count) in PlayerId::ALL.into_iter().zip(board.prizes) {
        for _ in 0..count {
            state
                .move_deck_top(player, loc(player, Zone::Prizes))
                .unwrap();
        }
    }
    state.start_first_turn(P1);
    assert_eq!(decision(&mut state).player(), P1);
    state.apply(Choice::EndTurn).unwrap();
    assert_eq!(decision(&mut state).kind(), DecisionKind::MainAction);
    assert_eq!(state.check_invariants(), Ok(()));
    state
}

fn decision(state: &mut GameState) -> PendingDecision {
    match state.step() {
        StepResult::Decision(decision) => decision,
        other @ (StepResult::Chance(_) | StepResult::Finished(_)) => {
            panic!("判断待ちではない：{other:?}")
        }
    }
}

const ATTACK: Choice = Choice::Attack {
    attack: AttackIndex(0),
};

/// 今の判断の、答えるプレイヤーと種類。
fn waiting(state: &mut GameState) -> (PlayerId, DecisionKind) {
    let pending = decision(state);
    (pending.player(), pending.kind())
}

const fn take_prize(count: u8) -> DecisionKind {
    DecisionKind::TakePrize { count }
}

const NEW_ACTIVE: DecisionKind = DecisionKind::NewActive {
    reason: NewActiveReason::KnockedOut,
};

/// 判断を受けてから、`slot` の位置のサイドをとる。
fn pick(state: &mut GameState, slot: u8) {
    decision(state);
    state.apply(Choice::PrizeSlot(slot)).unwrap();
}

/// 場のポケモンに、残り HP がなくなるだけのダメカンをのせる。
/// M1 のワザは相手のバトルポケモンにしかダメージを与えないので、M2 の効果（自分にもダメカンを
/// のせるワザ、ベンチへのダメージ）で起きる場面を、先にのせて作る。
fn knock_out_in_advance(state: &mut GameState, pokemon: CardIdx) {
    state
        .place_damage_counters(pokemon, DamageCounters(20))
        .unwrap();
}

fn ids(state: &GameState, cards: &[CardIdx]) -> Vec<CardId> {
    cards.iter().map(|&c| state.card(c).unwrap().id()).collect()
}

#[test]
fn a_knocked_out_pokemon_is_discarded_with_its_cards_and_the_opponent_takes_a_prize() {
    // p.12 の 2.〜3.：ついているカードと共にトラッシュし、相手はサイドを 1 枚とる。
    let mut state = start(Board::default());
    state.apply(ATTACK).unwrap();
    assert_eq!(waiting(&mut state), (P0, take_prize(1)));
    assert_eq!(ids(&state, state.zones(P1).discard()), [PLAIN, FIRE_ENERGY]);
    assert!(state.zones(P1).active().is_none());
    // サイドは位置で選び、位置はまとめない。
    let choices: Vec<Choice> = (0..6).map(Choice::PrizeSlot).collect();
    assert_eq!(decision(&mut state).choices(), choices.as_slice());

    let prize = state.zones(P0).prizes()[2];
    let hand = state.zones(P0).hand().len();
    pick(&mut state, 2);
    assert_eq!(state.zones(P0).prizes().len(), 5);
    assert_eq!(state.zones(P0).hand().len(), hand + 1);
    assert_eq!(state.zones(P0).hand().last(), Some(&prize));

    // サイドをとり、勝敗が決まらなければ、きぜつした側が次のバトルポケモンを出す。
    assert_eq!(waiting(&mut state), (P1, NEW_ACTIVE));
    let bench = state.zones(P1).bench()[0].card();
    state.apply(Choice::Card(bench)).unwrap();
    assert_eq!(state.zones(P1).active().unwrap().card(), bench);
    // そのあと番が終わり、相手の番になる。
    assert_eq!(waiting(&mut state), (P1, DecisionKind::MainAction));
    assert_eq!(state.turn().unwrap().number(), 3);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn ex_gives_two_prizes_and_mega_ex_three_taken_one_by_one() {
    // docs/analysis/04-rules.md：ex は 2 枚、メガシンカ ex は 3 枚。1 枚ずつ選ぶ
    // （docs/design-decisions.md 3 章）。
    for (defender, count) in [(EX, 2), (MEGA_EX, 3)] {
        let mut state = start(Board {
            defender,
            ..Board::default()
        });
        state.apply(ATTACK).unwrap();
        for picked in 0..count {
            let pending = decision(&mut state);
            assert_eq!(pending.kind(), take_prize(count));
            assert_eq!(pending.picks().picked(), picked);
            assert!(!pending.offers(Choice::Done));
            pick(&mut state, 0);
        }
        assert_eq!(state.zones(P0).prizes().len(), usize::from(6 - count));
        assert_eq!(waiting(&mut state), (P1, NEW_ACTIVE));
    }
}

#[test]
fn only_the_remaining_prizes_are_taken_and_taking_the_last_one_wins() {
    // サイドの残りより多くはとれない。最後のサイドをとったら、次のバトルポケモンを出す前に勝つ
    // （p.13、docs/design-effects.md 7.2）。
    let mut state = start(Board {
        defender: MEGA_EX,
        prizes: [1, 6],
        ..Board::default()
    });
    state.apply(ATTACK).unwrap();
    assert_eq!(waiting(&mut state), (P0, take_prize(1)));
    pick(&mut state, 0);
    assert_eq!(state.step(), StepResult::Finished(Outcome::Win(P0)));
}

#[test]
fn knocking_out_the_last_pokemon_wins_after_taking_prizes() {
    // p.13：相手の場にポケモンがいなくなれば勝ち。サイドはとってから判定する。
    let mut state = start(Board {
        bench1: Vec::new(),
        ..Board::default()
    });
    state.apply(ATTACK).unwrap();
    assert_eq!(waiting(&mut state), (P0, take_prize(1)));
    pick(&mut state, 0);
    assert_eq!(state.zones(P0).prizes().len(), 5);
    assert_eq!(state.step(), StepResult::Finished(Outcome::Win(P0)));
}

#[test]
fn a_bench_pokemon_knocked_out_gives_a_prize_but_no_new_active() {
    // p.12 の 1.：おたがいの場のどこに残り HP の無いポケモンがいても、きぜつの処理をする。
    let mut state = start(Board {
        bench1: vec![BENCHED, BENCHED],
        ..Board::default()
    });
    let benched = state.zones(P1).bench()[1].card();
    knock_out_in_advance(&mut state, benched);
    state.apply(ATTACK).unwrap();
    // バトルポケモンとベンチの 1 匹が同時にきぜつし、2 枚とる。
    assert_eq!(waiting(&mut state), (P0, take_prize(2)));
    pick(&mut state, 0);
    pick(&mut state, 0);
    assert_eq!(waiting(&mut state), (P1, NEW_ACTIVE));
    let remaining = state.zones(P1).bench()[0].card();
    assert_eq!(decision(&mut state).choices(), [Choice::Card(remaining)]);
}

#[test]
fn a_damaged_pokemon_with_hp_left_stays() {
    let mut state = start(Board {
        defender: ATTACKER,
        ..Board::default()
    });
    state.apply(ATTACK).unwrap();
    assert_eq!(waiting(&mut state), (P1, DecisionKind::MainAction));
    let active = state.zones(P1).active().unwrap();
    assert_eq!(active.damage_counters(), DamageCounters(6));
    assert_eq!(state.zones(P0).prizes().len(), 6);
}

#[test]
fn simultaneous_knock_outs_follow_the_next_turn_player_first() {
    // 上級ガイド p.12：両者のポケモンが同時にきぜつしたら、おたがいにサイドをとり、
    // 次の番を行うプレイヤーからバトルポケモンを出す。サイドも次の番を行うプレイヤー、
    // 相手の順にとる（docs/design-decisions.md 11.2 の 4.）。
    let mut state = start(Board {
        bench0: vec![BENCHED],
        defender: EX,
        ..Board::default()
    });
    let attacker = state.zones(P0).active().unwrap().card();
    knock_out_in_advance(&mut state, attacker);
    state.apply(ATTACK).unwrap();
    // プレイヤー 0 の番なので、次の番を行うのはプレイヤー 1。
    assert_eq!(waiting(&mut state), (P1, take_prize(1)));
    pick(&mut state, 5);
    assert_eq!(waiting(&mut state), (P0, take_prize(2)));
    pick(&mut state, 0);
    pick(&mut state, 0);
    assert_eq!(state.zones(P0).prizes().len(), 4);
    assert_eq!(state.zones(P1).prizes().len(), 5);
    // 両者のきぜつしたポケモンは、それぞれのトラッシュにある。
    assert_eq!(
        ids(&state, state.zones(P0).discard()),
        [ATTACKER, FIRE_ENERGY]
    );
    assert_eq!(ids(&state, state.zones(P1).discard()), [EX, FIRE_ENERGY]);
    assert_eq!(waiting(&mut state), (P1, NEW_ACTIVE));
    let bench1 = state.zones(P1).bench()[0].card();
    state.apply(Choice::Card(bench1)).unwrap();
    assert_eq!(waiting(&mut state), (P0, NEW_ACTIVE));
    let bench0 = state.zones(P0).bench()[0].card();
    state.apply(Choice::Card(bench0)).unwrap();
    assert_eq!(waiting(&mut state), (P1, DecisionKind::MainAction));
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn simultaneous_knock_outs_of_the_last_pokemon_are_judged_by_the_table() {
    // p.13 の表：両者の場のポケモンがいなくなれば引き分け。最後のサイドもとっていれば、
    // 勝ち 2 つ負け 1 つで勝ち。
    let cases = [([6, 6], Outcome::Draw), ([2, 6], Outcome::Win(P0))];
    for (prizes, expected) in cases {
        let mut state = start(Board {
            defender: EX,
            bench1: Vec::new(),
            prizes,
            ..Board::default()
        });
        let attacker = state.zones(P0).active().unwrap().card();
        knock_out_in_advance(&mut state, attacker);
        state.apply(ATTACK).unwrap();
        pick(&mut state, 0);
        pick(&mut state, 0);
        pick(&mut state, 0);
        assert_eq!(state.step(), StepResult::Finished(expected), "{prizes:?}");
    }
}

#[test]
fn a_taken_prize_is_known_to_its_owner_only_and_the_discard_to_both() {
    // docs/design-decisions.md 7.1：手札に入ったカードは持ち主が知り、トラッシュは両者が知る。
    let mut state = start(Board::default());
    state.apply(ATTACK).unwrap();
    let prize = state.zones(P0).prizes()[0];
    pick(&mut state, 0);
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
    let mut state = start(Board {
        defender: EX,
        ..Board::default()
    });
    state.apply(ATTACK).unwrap();
    pick(&mut state, 0);
    assert_eq!(decision(&mut state).picks().picked(), 1);
    let value = serde_json::to_value(&state).unwrap();
    let mut restored = GameState::restore(value, cards()).unwrap();
    assert_eq!(restored, state);
    assert_eq!(waiting(&mut restored), (P0, take_prize(2)));
}

#[test]
fn a_saved_take_prizes_frame_that_needs_more_prizes_than_left_is_rejected() {
    let mut state = start(Board {
        prizes: [1, 6],
        ..Board::default()
    });
    state.push_frame(Frame::KnockOut(KnockOutFrame::TakePrizes {
        player: P0,
        count: 2,
        taken: 0,
    }));
    assert_eq!(
        state.check_invariants(),
        Err(vec![InvariantViolation::InconsistentFrame])
    );
}

#[test]
fn running_out_of_prizes_while_taking_aborts_instead_of_panicking() {
    // サイドの残りまでしかとらないので、とり切る前にサイドが尽きるのはルールの処理の不具合。
    let mut state = start(Board::default());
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
    let mut state = start(Board {
        active0: PLAIN,
        hand0: vec![EVOLVED],
        bench0: vec![BENCHED],
        ..Board::default()
    });
    let base = state.zones(P0).active().unwrap().card();
    state
        .place_damage_counters(base, DamageCounters(4))
        .unwrap();
    // 進化できるのは 3 番目以降の番なので、プレイヤー 0 の次の番（番の数 4）まで進める。
    state.apply(Choice::EndTurn).unwrap();
    decision(&mut state);
    state.apply(Choice::EndTurn).unwrap();
    let evolution = *state
        .zones(P0)
        .hand()
        .iter()
        .find(|&&card| state.card(card).unwrap().id() == EVOLVED)
        .unwrap();
    let evolve = Choice::Evolve {
        card: evolution,
        target: base,
    };
    assert!(decision(&mut state).offers(evolve));
    state.apply(evolve).unwrap();

    // 相手がサイドをとり、勝敗が決まらなければ次のバトルポケモンを出してから、番の行動にもどる。
    assert_eq!(waiting(&mut state), (P1, take_prize(1)));
    pick(&mut state, 0);
    assert_eq!(
        ids(&state, state.zones(P0).discard()),
        [EVOLVED, PLAIN, FIRE_ENERGY]
    );
    assert_eq!(waiting(&mut state), (P0, NEW_ACTIVE));
    let bench = state.zones(P0).bench()[0].card();
    state.apply(Choice::Card(bench)).unwrap();
    assert_eq!(waiting(&mut state), (P0, DecisionKind::MainAction));
    assert_eq!(state.turn().unwrap().number(), 4);
    assert_eq!(state.zones(P1).prizes().len(), 5);
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn evolving_with_hp_left_goes_on_without_knocking_out() {
    let mut state = start(Board {
        active0: PLAIN,
        hand0: vec![EVOLVED],
        ..Board::default()
    });
    let base = state.zones(P0).active().unwrap().card();
    state
        .place_damage_counters(base, DamageCounters(3))
        .unwrap();
    state.apply(Choice::EndTurn).unwrap();
    decision(&mut state);
    state.apply(Choice::EndTurn).unwrap();
    let evolution = *state.zones(P0).hand().first().unwrap();
    assert_eq!(state.card(evolution).unwrap().id(), EVOLVED);
    decision(&mut state);
    state
        .apply(Choice::Evolve {
            card: evolution,
            target: base,
        })
        .unwrap();
    assert_eq!(waiting(&mut state), (P0, DecisionKind::MainAction));
    assert_eq!(state.zones(P0).active().unwrap().card(), evolution);
}

#[test]
fn a_knocked_out_pokemon_left_in_play_while_waiting_is_detected() {
    // p.12 の 1.：残り HP がなくなったポケモンは、次の判断より前にきぜつの処理をする。
    let mut state = start(Board::default());
    let benched = state.zones(P1).bench()[0].card();
    knock_out_in_advance(&mut state, benched);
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
};

/// 最後のポケモンどうしが同時にきぜつする盤面で、ワザを使ってサイドをとり終える。
/// プレイヤー 1 のバトルポケモンは `defender`。
fn knock_out_both_last_pokemon(state: &mut GameState) {
    let attacker = state.zones(P0).active().unwrap().card();
    knock_out_in_advance(state, attacker);
    state.apply(ATTACK).unwrap();
    while let StepResult::Decision(pending) = state.step() {
        if !matches!(pending.kind(), DecisionKind::TakePrize { .. }) {
            break;
        }
        state.apply(pending.choices()[0]).unwrap();
    }
}

#[test]
fn a_draw_ends_the_game_unless_tiebreak_is_enabled() {
    // p.13：既定では引き分けで終える。
    let board = || Board {
        defender: EX,
        bench1: Vec::new(),
        ..Board::default()
    };
    let mut state = start(board());
    assert!(!state.config().tiebreak);
    knock_out_both_last_pokemon(&mut state);
    assert_eq!(state.step(), StepResult::Finished(Outcome::Draw));
    assert_eq!(state.tiebreaks(), 0);

    // 設定で有効なら、対戦をすべて最初からやり直す。先攻・後攻もコインから決め直す。
    let mut state = start(board()).with_config(TIEBREAK);
    knock_out_both_last_pokemon(&mut state);
    assert_eq!(waiting(&mut state).1, DecisionKind::ChooseTurnOrder);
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
        let pending = decision(&mut state);
        let choice = match pending.kind() {
            DecisionKind::MainAction => break,
            DecisionKind::SetupBench => Choice::Done,
            DecisionKind::ChooseTurnOrder
            | DecisionKind::SetupActive
            | DecisionKind::MulliganExtraDraw { .. }
            | DecisionKind::RetreatEnergy { .. }
            | DecisionKind::NewActive { .. }
            | DecisionKind::TakePrize { .. } => pending.choices()[0],
        };
        state.apply(choice).unwrap();
    }
    for player in PlayerId::ALL {
        assert_eq!(state.zones(player).prizes().len(), 6);
    }
    assert_eq!(state.turn().unwrap().number(), 1);
    assert_eq!(state.tiebreaks(), 1);
}

#[test]
fn in_a_tiebreak_taking_more_prizes_wins_at_once() {
    // p.13 の 3.：先に相手よりサイドが少なくなったプレイヤーの勝ち。サイドをとった直後に判定し、
    // 相手のベンチにポケモンが残っていても、次のバトルポケモンを出す前に終える。
    let mut state = start(Board::default()).with_config(TIEBREAK);
    state.stack_mut().count_tiebreak();
    state.apply(ATTACK).unwrap();
    pick(&mut state, 0);
    assert_eq!(state.step(), StepResult::Finished(Outcome::Win(P0)));
}

#[test]
fn in_a_tiebreak_taking_the_same_number_of_prizes_goes_on() {
    // 同時にきぜつして 1 枚ずつとると、サイドは同じなので続ける。
    let mut state = start(Board {
        bench0: vec![BENCHED],
        ..Board::default()
    })
    .with_config(TIEBREAK);
    state.stack_mut().count_tiebreak();
    let attacker = state.zones(P0).active().unwrap().card();
    knock_out_in_advance(&mut state, attacker);
    state.apply(ATTACK).unwrap();
    pick(&mut state, 0);
    pick(&mut state, 0);
    assert_eq!(state.zones(P0).prizes().len(), 5);
    assert_eq!(state.zones(P1).prizes().len(), 5);
    assert_eq!(waiting(&mut state), (P1, NEW_ACTIVE));
}

#[test]
fn a_draw_in_a_tiebreak_starts_another_tiebreak() {
    // タイブレークの引き分けは、もう一度タイブレークにする（docs/design-effects.md 7.3）。
    let mut state = start(Board {
        bench1: Vec::new(),
        ..Board::default()
    })
    .with_config(TIEBREAK);
    state.stack_mut().count_tiebreak();
    knock_out_both_last_pokemon(&mut state);
    assert_eq!(waiting(&mut state).1, DecisionKind::ChooseTurnOrder);
    assert_eq!(state.tiebreaks(), 2);
}

#[test]
fn a_tiebreak_survives_save_and_restore() {
    let mut state = start(Board::default()).with_config(TIEBREAK);
    state.stack_mut().count_tiebreak();
    let value = serde_json::to_value(&state).unwrap();
    let mut restored = GameState::restore(value, cards()).unwrap();
    assert_eq!(restored, state);
    assert_eq!(restored.tiebreaks(), 1);
    restored.apply(ATTACK).unwrap();
    pick(&mut restored, 0);
    assert_eq!(restored.step(), StepResult::Finished(Outcome::Win(P0)));
}
