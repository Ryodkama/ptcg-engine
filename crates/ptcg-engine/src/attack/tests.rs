//! ワザのテスト。根拠は上級ガイド p.4〜6（ワザを使う手順、ダメージ計算の手順）。
//! カードは架空のもの。

use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::catalog::{
    CardCatalog, Damage, Hp, PrizeCount, Resistance, RetreatCost, Stage, Weakness, WeaknessModifier,
};
use crate::damage::DamageCounters;
use crate::decision::{AbortReason, DecisionKind, Outcome, PendingDecision, StepResult};
use crate::ids::{CardId, DefId, NameId};
use crate::state::InvariantViolation;
use crate::zones::{Location, Zone};

const P0: PlayerId = PlayerId::P0;
const P1: PlayerId = PlayerId::P1;

/// 炎のたねポケモン。HP 100。ワザは並び順に次の 4 つ。
/// - 0：【炎】30
/// - 1：【炎】【無】【無】50＋
/// - 2：なし、20×
/// - 3：【無】、ダメージなし
const ATTACKER: CardId = CardId(101);
/// 水のたねポケモン。HP 70、弱点は炎 ×2。ワザは無い。弱点で 60 のせても、きぜつしない。
const WEAK_TO_FIRE: CardId = CardId(102);
/// 草のたねポケモン。HP 60、抵抗力は炎 −20。
const RESISTS_FIRE: CardId = CardId(103);
/// 無色のたねポケモン。HP 70、弱点と抵抗力は無い。30 を 2 回受けても、きぜつしない。
const PLAIN: CardId = CardId(104);
/// 山札を埋める 1 進化ポケモン。番の最初に引くのはこれ。
const FILLER: CardId = CardId(105);
const FIRE_ENERGY: CardId = CardId(201);
const WATER_ENERGY: CardId = CardId(202);

const FIRE: EnergyType = EnergyType::Fire;
const WATER: EnergyType = EnergyType::Water;
const COLORLESS: EnergyType = EnergyType::Colorless;

struct PokemonDef {
    stage: Stage,
    hp: Hp,
    pokemon_type: EnergyType,
    weakness: Option<Weakness>,
    resistance: Option<Resistance>,
    attacks: Vec<Attack>,
}

struct TestCards {
    pokemon: BTreeMap<CardId, PokemonDef>,
    energies: BTreeMap<CardId, EnergyType>,
}

impl CardCatalog for TestCards {
    fn kind(&self, id: CardId) -> Option<CardKind> {
        if let Some(def) = self.pokemon.get(&id) {
            return Some(CardKind::Pokemon {
                stage: def.stage,
                retreat: RetreatCost(1),
            });
        }
        let &energy_type = self.energies.get(&id)?;
        Some(CardKind::BasicEnergy { energy_type })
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
            hp: def.hp,
            pokemon_type: def.pokemon_type,
            weakness: def.weakness,
            resistance: def.resistance,
            attacks: &def.attacks,
            prizes: PrizeCount(1),
        })
    }

    // 進化しないテストなので、どれも進化元にならない。
    fn can_evolve_from(&self, _evolution: CardId, _base: CardId) -> bool {
        false
    }
}

fn attack(cost: &[EnergyType], damage: Option<(u16, Option<DamageMark>)>) -> Attack {
    Attack {
        name: "ワザ".to_owned(),
        cost: cost.to_vec(),
        damage: damage.map(|(base, mark)| Damage { base, mark }),
    }
}

fn basic(pokemon_type: EnergyType, hp: u16) -> PokemonDef {
    PokemonDef {
        stage: Stage::Basic,
        hp: Hp(hp),
        pokemon_type,
        weakness: None,
        resistance: None,
        attacks: Vec::new(),
    }
}

fn cards() -> Arc<dyn CardCatalog> {
    let attacker = PokemonDef {
        attacks: vec![
            attack(&[FIRE], Some((30, None))),
            attack(
                &[FIRE, COLORLESS, COLORLESS],
                Some((50, Some(DamageMark::Plus))),
            ),
            attack(&[], Some((20, Some(DamageMark::Times)))),
            attack(&[COLORLESS], None),
        ],
        ..basic(FIRE, 100)
    };
    let weak = PokemonDef {
        weakness: Some(Weakness {
            energy_type: FIRE,
            modifier: WeaknessModifier::Times(2),
        }),
        ..basic(WATER, 70)
    };
    let resists = PokemonDef {
        resistance: Some(Resistance {
            energy_type: FIRE,
            minus: 20,
        }),
        ..basic(EnergyType::Grass, 60)
    };
    let filler = PokemonDef {
        stage: Stage::Stage1,
        ..basic(COLORLESS, 50)
    };
    Arc::new(TestCards {
        pokemon: BTreeMap::from([
            (ATTACKER, attacker),
            (WEAK_TO_FIRE, weak),
            (RESISTS_FIRE, resists),
            (PLAIN, basic(COLORLESS, 70)),
            (FILLER, filler),
        ]),
        energies: BTreeMap::from([(FIRE_ENERGY, FIRE), (WATER_ENERGY, WATER)]),
    })
}

/// 場の様子。プレイヤー 0 のバトルポケモンは [`ATTACKER`]。
struct Board {
    /// プレイヤー 0 のバトルポケモンに付けておくエネルギー。
    energies: Vec<CardId>,
    /// プレイヤー 1 のバトルポケモン。
    defender: CardId,
    /// 先攻のプレイヤー。
    first: PlayerId,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            energies: vec![FIRE_ENERGY],
            defender: PLAIN,
            first: P1,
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

/// `board` の場で、プレイヤー 0 の番の行動を待つ状態。先攻がプレイヤー 1 なら、
/// プレイヤー 1 が最初の番を終えたあとの、プレイヤー 0 の最初の番（番の数 2）。
fn start(board: Board) -> GameState {
    let mut deck0 = vec![FILLER; 6];
    deck0.push(ATTACKER);
    deck0.extend(&board.energies);
    let mut deck1 = vec![FILLER; 6];
    deck1.push(board.defender);
    let mut state = GameState::with_decks(cards(), [deck0, deck1], [0; 32]).unwrap();
    let loc = Location::new;
    let attacker = take(&mut state, P0, ATTACKER, loc(P0, Zone::Active));
    for &id in &board.energies {
        let energy = take(&mut state, P0, id, loc(P0, Zone::Hand));
        state
            .attach_energy(energy, loc(P0, Zone::Hand), attacker)
            .unwrap();
    }
    take(&mut state, P1, board.defender, loc(P1, Zone::Active));
    for player in PlayerId::ALL {
        state
            .move_deck_top(player, loc(player, Zone::Prizes))
            .unwrap();
    }
    state.start_first_turn(board.first);
    if board.first == P1 {
        assert_eq!(decision(&mut state).player(), P1);
        state.apply(Choice::EndTurn).unwrap();
    }
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P0, DecisionKind::MainAction)
    );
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

fn offered_attacks(state: &mut GameState) -> Vec<u8> {
    decision(state)
        .choices()
        .iter()
        .filter_map(|choice| {
            if let Choice::Attack { attack } = choice {
                Some(attack.0)
            } else {
                None
            }
        })
        .collect()
}

fn use_attack(index: u8) -> Choice {
    Choice::Attack {
        attack: AttackIndex(index),
    }
}

fn counters(state: &GameState, player: PlayerId) -> DamageCounters {
    state.zones(player).active().unwrap().damage_counters()
}

#[test]
fn typed_cost_needs_the_same_type_and_colorless_takes_any() {
    // 上級ガイド p.4：必要なエネルギーと同じタイプのエネルギーが、同じ数以上ついている。
    assert!(pays_cost(&[], &[]));
    assert!(pays_cost(&[FIRE], &[FIRE]));
    assert!(!pays_cost(&[FIRE], &[WATER]));
    assert!(pays_cost(&[COLORLESS], &[WATER]));
    assert!(!pays_cost(&[COLORLESS], &[]));
    assert!(pays_cost(&[FIRE, COLORLESS], &[WATER, FIRE]));
    assert!(pays_cost(&[FIRE, COLORLESS], &[FIRE, FIRE]));
    assert!(!pays_cost(&[FIRE, COLORLESS], &[FIRE]));
    // 【無】が先に書かれていても、炎のエネルギーは炎の指定に使う。
    assert!(pays_cost(&[COLORLESS, FIRE], &[FIRE, WATER]));
    assert!(!pays_cost(&[FIRE, FIRE], &[FIRE, WATER]));
    assert!(pays_cost(&[FIRE], &[FIRE, WATER, WATER]));
}

#[test]
fn only_attacks_whose_cost_is_paid_are_offered() {
    // 上級ガイド p.4 の 1.：エネルギーが足りないワザは宣言できない。
    let mut state = start(Board::default());
    assert_eq!(offered_attacks(&mut state), [0, 3]);

    let mut state = start(Board {
        energies: vec![WATER_ENERGY],
        ..Board::default()
    });
    assert_eq!(offered_attacks(&mut state), [3]);

    let mut state = start(Board {
        energies: vec![WATER_ENERGY, FIRE_ENERGY, WATER_ENERGY],
        ..Board::default()
    });
    assert_eq!(offered_attacks(&mut state), [0, 1, 3]);

    let mut state = start(Board {
        energies: vec![WATER_ENERGY; 3],
        ..Board::default()
    });
    assert_eq!(offered_attacks(&mut state), [3]);

    let mut state = start(Board {
        energies: Vec::new(),
        ..Board::default()
    });
    assert_eq!(offered_attacks(&mut state), Vec::<u8>::new());
    assert!(!decision(&mut state).offers(use_attack(0)));
}

#[test]
fn attacks_that_need_the_effect_text_for_their_damage_are_not_offered() {
    // docs/design-decisions.md 2.10：「×」のワザは効果文が無いと素点が決まらないので M2 まで出さない。
    // コストの無いワザ 2 は、エネルギーが無くても「×」なので出ない。
    let mut state = start(Board {
        energies: vec![FIRE_ENERGY; 3],
        ..Board::default()
    });
    assert_eq!(offered_attacks(&mut state), [0, 1, 3]);
    let choice = use_attack(2);
    assert_eq!(
        state.apply(choice),
        Err(crate::decision::ChoiceError::NotOffered(choice))
    );
}

#[test]
fn attacks_come_before_retreat_and_end_turn() {
    // 並びは C++ 版の MainSelect に合わせる（docs/design-decisions.md 2.9）。
    let mut state = start(Board::default());
    let choices = decision(&mut state).choices().to_vec();
    let tail: Vec<Choice> = choices.iter().rev().take(3).rev().copied().collect();
    assert_eq!(tail, [use_attack(0), use_attack(3), Choice::EndTurn]);
}

#[test]
fn the_first_player_cannot_attack_on_the_first_turn() {
    // あそびかた、docs/design-decisions.md 2.8：先攻の最初の番はワザを使えない。後攻の最初の番は使える。
    let mut state = start(Board {
        first: P0,
        ..Board::default()
    });
    assert_eq!(state.turn().unwrap().number(), 1);
    assert_eq!(offered_attacks(&mut state), Vec::<u8>::new());

    let mut state = start(Board::default());
    assert_eq!(state.turn().unwrap().number(), 2);
    assert_eq!(offered_attacks(&mut state), [0, 3]);
}

#[test]
fn an_attack_puts_damage_counters_and_ends_the_turn() {
    // 上級ガイド p.4〜6：ダメージを計算し、ダメカンをのせ、ワザを使い終えると番が終わる。
    let mut state = start(Board::default());
    state.apply(use_attack(0)).unwrap();
    let pending = decision(&mut state);
    assert_eq!(
        (pending.player(), pending.kind()),
        (P1, DecisionKind::MainAction)
    );
    assert_eq!(state.turn().unwrap().number(), 3);
    assert_eq!(counters(&state, P1), DamageCounters(3));
    assert_eq!(counters(&state, P0), DamageCounters(0));
    assert_eq!(state.check_invariants(), Ok(()));
}

#[test]
fn weakness_doubles_the_damage_by_the_value_on_the_card() {
    // 上級ガイド p.6 の 3.：30 × 2 = 60。
    let mut state = start(Board {
        defender: WEAK_TO_FIRE,
        ..Board::default()
    });
    state.apply(use_attack(0)).unwrap();
    decision(&mut state);
    assert_eq!(counters(&state, P1), DamageCounters(6));
}

#[test]
fn resistance_reduces_the_damage_by_the_value_on_the_card() {
    // 上級ガイド p.6 の 4.：30 − 20 = 10。C++ 版は −30 に固定で、0 になる（design.md 7 章）。
    let mut state = start(Board {
        defender: RESISTS_FIRE,
        ..Board::default()
    });
    state.apply(use_attack(0)).unwrap();
    decision(&mut state);
    assert_eq!(counters(&state, P1), DamageCounters(1));
}

#[test]
fn plus_damage_uses_the_printed_number() {
    // docs/design-decisions.md 2.10：「＋」の追加は効果文が要るので、M1 は表記の数を素点にする。
    let mut state = start(Board {
        energies: vec![FIRE_ENERGY; 3],
        ..Board::default()
    });
    state.apply(use_attack(1)).unwrap();
    decision(&mut state);
    assert_eq!(counters(&state, P1), DamageCounters(5));
}

#[test]
fn an_attack_without_damage_still_ends_the_turn() {
    let mut state = start(Board::default());
    state.apply(use_attack(3)).unwrap();
    assert_eq!(decision(&mut state).player(), P1);
    assert_eq!(counters(&state, P1), DamageCounters(0));
}

#[test]
fn damage_counters_add_up_and_both_players_see_them() {
    let mut state = start(Board::default());
    state.apply(use_attack(0)).unwrap();
    decision(&mut state);
    state.apply(Choice::EndTurn).unwrap();
    decision(&mut state);
    state.apply(use_attack(0)).unwrap();
    decision(&mut state);
    assert_eq!(counters(&state, P1), DamageCounters(6));
    for viewer in PlayerId::ALL {
        let observation = state.observe(viewer);
        let seen = observation.player(P1).active().unwrap().damage_counters();
        assert_eq!(seen, DamageCounters(6));
    }
}

#[test]
fn damage_counters_survive_save_and_restore() {
    let mut state = start(Board::default());
    state.apply(use_attack(0)).unwrap();
    decision(&mut state);
    let value = serde_json::to_value(&state).unwrap();
    let restored = GameState::restore(value, cards()).unwrap();
    assert_eq!(restored, state);
    assert_eq!(counters(&restored, P1), DamageCounters(3));
}

#[test]
fn a_saved_attack_frame_that_the_attacker_cannot_use_is_rejected() {
    // 宣言したワザが、バトルポケモンに無いか、M1 で扱えないものなら食い違い。
    for index in [2, 9] {
        let mut state = start(Board::default());
        state.push_frame(Frame::Attack(AttackFrame {
            attack: AttackIndex(index),
            stage: AttackStage::Damage,
        }));
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::InconsistentFrame])
        );
    }
}

#[test]
fn a_missing_defender_aborts_instead_of_panicking() {
    // docs/design-decisions.md 2.5：ルールの処理の中の食い違いは打ち切る。
    let mut state = start(Board::default());
    state.apply(use_attack(0)).unwrap();
    let defender = state.zones(P1).active().unwrap().card();
    state
        .move_card(
            defender,
            Location::new(P1, Zone::Active),
            Location::new(P1, Zone::Discard),
        )
        .unwrap();
    assert_eq!(
        state.step(),
        StepResult::Finished(Outcome::Aborted(AbortReason::Internal(
            InternalError::NoActive(P1)
        )))
    );
}
