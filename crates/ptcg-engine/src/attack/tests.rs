//! ワザのテスト。根拠は上級ガイド p.4〜6（ワザを使う手順、ダメージ計算の手順）。
//! カードは架空のもの。

mod borrowed;
mod energy;
mod extra_cost;
mod from_bench;
mod granted;
mod gx;
mod incoming;
mod prevention;
mod procedure;
mod receivers;
mod terastal;
mod twice;
mod vstar;

use std::sync::Arc;

use super::*;
use crate::catalog::{CardCatalog, EnergyType, Provides, Stage};
use crate::damage::DamageCounters;
use crate::decision::{ChoiceError, DecisionKind, Outcome, StepResult};
use crate::derived::{Cost, EnergyUnit, EnergyUnits};
use crate::ids::{CardId, CardIdx, PlayerId};
use crate::state::InvariantViolation;
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::zones::{Location, Zone};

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

fn cards() -> Arc<dyn CardCatalog> {
    let basic = TestPokemon::basic;
    TestCatalog::new()
        .add_pokemon(
            ATTACKER,
            basic(FIRE, 100)
                .attack(&[FIRE], 30)
                .attack_marked(&[FIRE, COLORLESS, COLORLESS], 50, Some(DamageMark::Plus))
                .attack_marked(&[], 20, Some(DamageMark::Times))
                .attack_without_damage(&[COLORLESS]),
        )
        .add_pokemon(WEAK_TO_FIRE, basic(WATER, 70).weak_to(FIRE, 2))
        .add_pokemon(RESISTS_FIRE, basic(EnergyType::Grass, 60).resists(FIRE, 20))
        .add_pokemon(PLAIN, basic(COLORLESS, 70))
        .add_pokemon(FILLER, basic(COLORLESS, 50).stage(Stage::Stage1))
        .add_energy(FIRE_ENERGY, FIRE)
        .add_energy(WATER_ENERGY, WATER)
        .build()
}

/// エネルギーが `energies` の [`ATTACKER`] と、相手のバトルポケモン `defender` の場面。
/// 後攻の最初の番（番の数 2）の行動を待つところから始める。
fn scenario(energies: &[CardId], defender: CardId) -> Scenario {
    Scenario::new(cards())
        .you(
            Side::new()
                .active(pokemon(ATTACKER).energies(energies.iter().copied()))
                .deck([FILLER; 6])
                .prizes([FILLER]),
        )
        .opponent(
            Side::new()
                .active(defender)
                .deck([FILLER; 6])
                .prizes([FILLER]),
        )
}

/// 炎のエネルギーが 1 つの [`ATTACKER`] で、`defender` にワザを使う場面。
fn game(defender: CardId) -> Game {
    scenario(&[FIRE_ENERGY], defender).build()
}

fn use_attack(index: u8) -> Choice {
    Choice::Attack {
        attack: AttackIndex(index),
    }
}

/// 基本エネルギー `energies` が付いているポケモンが、`cost` を払えるか。
fn pays_cost(cost: &[EnergyType], energies: &[EnergyType]) -> bool {
    let units: EnergyUnits = (0..)
        .zip(energies)
        .map(|(i, &energy_type)| EnergyUnit {
            card: CardIdx(i),
            provides: Provides::Type(energy_type),
            count: 1,
        })
        .collect();
    units.pays(&Cost::printed(cost))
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
    let cases: [(&[CardId], &[u8]); 5] = [
        (&[FIRE_ENERGY], &[0, 3]),
        (&[WATER_ENERGY], &[3]),
        (&[WATER_ENERGY, FIRE_ENERGY, WATER_ENERGY], &[0, 1, 3]),
        (&[WATER_ENERGY; 3], &[3]),
        (&[], &[]),
    ];
    for (energies, offered) in cases {
        let mut game = scenario(energies, PLAIN).build();
        assert_eq!(game.offered_attacks(), offered, "{energies:?}");
    }
}

#[test]
fn attacks_that_need_the_effect_text_for_their_damage_are_not_offered() {
    // docs/design-decisions.md 2.10：「×」のワザは効果文が無いと素点が決まらないので M2 まで出さない。
    // コストの無いワザ 2 は、エネルギーが無くても「×」なので出ない。
    let mut game = scenario(&[FIRE_ENERGY; 3], PLAIN).build();
    assert_eq!(game.offered_attacks(), [0, 1, 3]);
    let choice = use_attack(2);
    assert_eq!(
        game.state_mut().apply(choice),
        Err(ChoiceError::NotOffered(choice))
    );
}

#[test]
fn attacks_come_before_retreat_and_end_turn() {
    // 並びは C++ 版の MainSelect に合わせる（docs/design-decisions.md 2.9）。
    let mut game = game(PLAIN);
    let choices = game.decision().choices().to_vec();
    let tail: Vec<Choice> = choices.iter().rev().take(3).rev().copied().collect();
    assert_eq!(tail, [use_attack(0), use_attack(3), Choice::EndTurn]);
}

#[test]
fn the_first_player_cannot_attack_on_the_first_turn() {
    // あそびかた、docs/design-decisions.md 2.8：先攻の最初の番はワザを使えない。後攻の最初の番は使える。
    let mut game = scenario(&[FIRE_ENERGY], PLAIN).turn(1).build();
    assert_eq!(game.offered_attacks(), Vec::<u8>::new());

    let mut game = scenario(&[FIRE_ENERGY], PLAIN).turn(2).build();
    assert_eq!(game.offered_attacks(), [0, 3]);
}

#[test]
fn an_attack_puts_damage_counters_and_ends_the_turn() {
    // 上級ガイド p.4〜6：ダメージを計算し、ダメカンをのせ、ワザを使い終えると番が終わる。
    let mut game = game(PLAIN);
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.state().turn().unwrap().number(), 3);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
    assert_eq!(game.state().check_invariants(), Ok(()));
}

#[test]
fn weakness_and_resistance_use_the_values_on_the_card() {
    // 上級ガイド p.6 の 3.〜4.：弱点は 30 × 2 = 60、抵抗力は 30 − 20 = 10。
    // C++ 版は抵抗力を −30 に固定で、0 になる（design.md 7 章「抵抗力」）。
    for (defender, counters) in [(WEAK_TO_FIRE, 6), (RESISTS_FIRE, 1)] {
        let mut game = game(defender);
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

#[test]
fn resistance_is_fixed_at_minus_30_in_compat_mode() {
    // docs/design.md 7 章「抵抗力」：C++ 版はカードの値によらず −30 で計算する。30 − 30 = 0。
    // 弱点はカードの値のまま。
    for (defender, counters) in [(WEAK_TO_FIRE, 6), (RESISTS_FIRE, 0)] {
        let mut game = scenario(&[FIRE_ENERGY], defender).cabt_compatible().build();
        game.use_attack(0);
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
    }
}

#[test]
fn plus_damage_uses_the_printed_number() {
    // docs/design-decisions.md 2.10：「＋」の追加は効果文が要るので、M1 は表記の数を素点にする。
    let mut game = scenario(&[FIRE_ENERGY; 3], PLAIN).build();
    game.use_attack(1);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
}

#[test]
fn an_attack_without_damage_still_ends_the_turn() {
    let mut game = game(PLAIN);
    game.use_attack(3);
    assert_eq!(game.waiting().0, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

#[test]
fn damage_counters_add_up_and_both_players_see_them() {
    let mut game = game(PLAIN);
    game.use_attack(0);
    game.end_turn();
    game.use_attack(0);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(6));
    for viewer in PlayerId::ALL {
        let observation = game.state().observe(viewer);
        let seen = observation
            .player(OPPONENT)
            .active()
            .unwrap()
            .damage_counters();
        assert_eq!(seen, DamageCounters(6));
    }
}

#[test]
fn damage_counters_survive_save_and_restore() {
    let mut game = game(PLAIN);
    game.use_attack(0);
    game.decision();
    let value = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(value, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    let active = restored.zones(OPPONENT).active().unwrap();
    assert_eq!(active.damage_counters(), DamageCounters(3));
}

/// `card` の `index` 番目のワザを、段階 2a から行うフレーム。
fn attack_frame(state: &GameState, card: CardIdx, index: u8) -> AttackFrame {
    let resolver = EffectFrame::new(state, Effect::seq([]), Origin::Attack(card)).unwrap();
    AttackFrame {
        attacker: state.pokemon_id(card).unwrap(),
        card,
        attack: AttackIndex(index),
        of: None,
        stage: AttackStage::FailCoin,
        ctx: AttackCtx {
            used: false,
            next_part: 0,
            resolver,
            fail_coins: 0,
        },
    }
}

#[test]
fn a_saved_attack_frame_that_the_attacker_cannot_use_is_rejected() {
    // 宣言したワザが、カードに無いか、定義が作れない（効果文の無い「×」）なら食い違い。
    for index in [2, 9] {
        let mut game = game(PLAIN);
        game.decision();
        let attacker = game.active(YOU).card();
        let state = game.state_mut();
        let frame = attack_frame(state, attacker, index);
        state.push_frame(Frame::Attack(frame));
        assert_eq!(
            state.check_invariants(),
            Err(vec![InvariantViolation::InconsistentFrame])
        );
    }
    // 相手のポケモンのワザとして宣言したものも食い違い。
    let mut game = game(PLAIN);
    game.decision();
    let defender = game.active(OPPONENT).card();
    let state = game.state_mut();
    let frame = attack_frame(state, defender, 0);
    state.push_frame(Frame::Attack(frame));
    assert_eq!(
        state.check_invariants(),
        Err(vec![InvariantViolation::InconsistentFrame])
    );
}

#[test]
fn a_missing_defender_takes_no_damage_and_the_empty_field_is_judged() {
    // 上級ガイド p.17：対象がいなければ、行える部分だけを行う。ダメージは与えず、きぜつの確認で
    // 場のポケモンがいなくなった相手の負けになる（p.13）。
    let mut game = game(PLAIN);
    game.use_attack(0);
    let defender = game.active(OPPONENT).card();
    let state = game.state_mut();
    state
        .move_card(
            defender,
            Location::new(OPPONENT, Zone::Active),
            Location::new(OPPONENT, Zone::Discard),
        )
        .unwrap();
    assert_eq!(state.step(), StepResult::Finished(Outcome::Win(YOU)));
}
