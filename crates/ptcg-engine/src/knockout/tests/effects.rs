//! きぜつしたときの効果、とられるサイドの枚数を変える効果、置き換える効果の差し込み口のテスト
//! （上級ガイド p.12、52、docs/design-effects.md 5 章、7.2）。カードは架空のもの。

use std::sync::Arc;

use crate::applied::Phase;
use crate::catalog::{
    CardCatalog, ContinuousEffect, DamageCondition, DeclaredWhen, EnergyType, HandCondition,
    KnockOutCondition, Passive, PassiveCondition, Recipients, TriggerPokemon, TriggerWhen, Whose,
};
use crate::damage::DamageCounters;
use crate::decision::{Choice, DecisionKind, NewActiveReason};
use crate::derived::compute_derived;
use crate::effect::{Effect, Expr, PlayerSpec, Purpose, Target};
use crate::ids::{AbilityIndex, AttackIndex, CardId, CardIdx, PlayerId};
use crate::knockout::{
    AttackKnockOut, KnockOutFrame, KnockedOut, Owed, attack_damage_counters, check_after_attack,
};
use crate::state::GameState;
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};
use crate::trigger::TriggerTiming;
use crate::zones::Zone;

/// HP 200。ワザは 60 ダメージ。
const ATTACKER: CardId = CardId(1);
/// HP 20。ワザは 60 ダメージ。
const FRAIL: CardId = CardId(2);
/// HP 60。
const PLAIN: CardId = CardId(3);
/// HP 60。きぜつしたとき、相手のバトルポケモンにダメカンを 2 個のせる。
const ON_KO: CardId = CardId(4);
/// HP 60。きぜつしたとき、相手のバトルポケモンにダメカンを 3 個のせる。
const ON_KO_THREE: CardId = CardId(5);
/// HP 60。自分のポケモンがワザのダメージを受けてきぜつしたとき、相手のバトルポケモンにダメカンを 1 個のせる。
const ON_OWN_KO_BY_ATTACK: CardId = CardId(6);
/// HP 60 の ex。とられるサイドは 1 枚少なくなる。
const FEWER_PRIZES: CardId = CardId(7);
/// HP 60。相手のポケモンからワザのダメージを受けてきぜつしても、相手はサイドをとれない。
const NO_PRIZES: CardId = CardId(8);
/// HP 60。相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせず手札にもどす。
const TO_HAND: CardId = CardId(9);
/// HP 60。HP がまんたんで相手のポケモンからワザのダメージを受けてきぜつするとき、残り HP 10 で残る。
const STURDY: CardId = CardId(10);
/// HP 60。にげるためのエネルギーは 1 個で、トラッシュせず手札にもどす。
const LIGHT_FOOTED: CardId = CardId(11);
/// HP 60。ベンチに出したとき、1 回使える：相手のバトルポケモンにダメカンを 6 個のせる。
const DECLARED: CardId = CardId(12);
/// HP 200。ワザは 60 ダメージで、そのあと相手のバトルポケモンにダメカンを 1 個のせる。
const FINISHER: CardId = CardId(13);
/// [`STURDY`] の特性と [`TO_HAND`] の特性を持つ。
const STURDY_TO_HAND: CardId = CardId(14);
/// HP 200。ダメージを与える前に相手のバトルポケモンにダメカンを 6 個のせ、そのあと 60 ダメージ。
const OPENER: CardId = CardId(15);
/// HP 60。自分の手札が 2 枚なら、きぜつしても相手はサイドをとれない。きぜつしたとき、自分の山札を 1 枚引く。
const NO_PRIZES_BY_HAND: CardId = CardId(17);
/// 効果の無いどうぐ。
const PLAIN_TOOL: CardId = CardId(22);
/// つけているポケモンがきぜつしたとき、とられるサイドは 1 枚少なくなるどうぐ。
const FEWER_PRIZES_TOOL: CardId = CardId(23);
/// HP 60 の ex。
const EX: CardId = CardId(16);
const ENERGY: CardId = CardId(21);

fn counters_on_opponent(count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(count),
    }
}

fn this(effect: ContinuousEffect) -> Passive {
    Passive::new(Recipients::This, effect)
}

const BY_OPPONENTS_ATTACK: KnockOutCondition =
    KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp).attack(&[], 60);
    let on_ko = |count| {
        basic(60).trigger(
            TriggerWhen::KnockedOut {
                pokemon: TriggerPokemon::This,
                when: KnockOutCondition::Any,
            },
            counters_on_opponent(count),
        )
    };
    TestCatalog::new()
        .add_pokemon(ATTACKER, basic(200))
        .add_pokemon(FRAIL, basic(20))
        .add_pokemon(PLAIN, basic(60))
        .add_pokemon(ON_KO, on_ko(2))
        .add_pokemon(ON_KO_THREE, on_ko(3))
        .add_pokemon(
            ON_OWN_KO_BY_ATTACK,
            basic(60).trigger(
                TriggerWhen::KnockedOut {
                    pokemon: TriggerPokemon::Field(Whose::Own),
                    when: BY_OPPONENTS_ATTACK,
                },
                counters_on_opponent(1),
            ),
        )
        .add_pokemon(
            FEWER_PRIZES,
            basic(60)
                .prizes(2)
                .ability([this(ContinuousEffect::PrizesTaken {
                    amount: -1,
                    when: KnockOutCondition::Any,
                })]),
        )
        .add_pokemon(
            NO_PRIZES,
            basic(60).ability([this(ContinuousEffect::NoPrizesTaken(BY_OPPONENTS_ATTACK))]),
        )
        .add_pokemon(
            NO_PRIZES_BY_HAND,
            basic(60)
                .ability([
                    this(ContinuousEffect::NoPrizesTaken(KnockOutCondition::Any))
                        .only_while(PassiveCondition::Hand(HandCondition::OwnExactly(2))),
                ])
                .trigger(
                    TriggerWhen::KnockedOut {
                        pokemon: TriggerPokemon::This,
                        when: KnockOutCondition::Any,
                    },
                    Effect::Draw {
                        player: PlayerSpec::You,
                        count: Expr::Const(1),
                    },
                ),
        )
        .add_pokemon(
            TO_HAND,
            basic(60).ability([this(ContinuousEffect::KnockedOutToHand(
                BY_OPPONENTS_ATTACK,
            ))]),
        )
        .add_pokemon(
            STURDY,
            basic(60).ability([this(ContinuousEffect::SurviveAttack {
                full_hp: true,
                when: DamageCondition::OpponentsPokemon,
            })]),
        )
        .add_pokemon(
            LIGHT_FOOTED,
            basic(60)
                .retreat(1)
                .ability([this(ContinuousEffect::RetreatEnergyToHand)]),
        )
        .add_pokemon(
            DECLARED,
            basic(60).declared(DeclaredWhen::PlayedToBench, counters_on_opponent(6)),
        )
        .add_pokemon(OPENER, basic(200).before_damage(counters_on_opponent(6)))
        .add_pokemon(FINISHER, basic(200).effect(counters_on_opponent(1)))
        .add_pokemon(
            STURDY_TO_HAND,
            basic(60)
                .ability([this(ContinuousEffect::SurviveAttack {
                    full_hp: true,
                    when: DamageCondition::OpponentsPokemon,
                })])
                .ability([this(ContinuousEffect::KnockedOutToHand(
                    BY_OPPONENTS_ATTACK,
                ))]),
        )
        .add_pokemon(EX, basic(60).prizes(2))
        .add_tool(PLAIN_TOOL, [])
        .add_tool(
            FEWER_PRIZES_TOOL,
            [this(ContinuousEffect::PrizesTaken {
                amount: -1,
                when: KnockOutCondition::Any,
            })],
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .build()
}

/// プレイヤー 0 の番の行動を待つところから始める。サイドはどちらも 6 枚。
fn game(you: Side, opponent: Side) -> Game {
    Scenario::new(cards())
        .you(you.prizes([PLAIN; 6]).deck([PLAIN; 5]))
        .opponent(opponent.prizes([PLAIN; 6]).deck([PLAIN; 5]))
        .build()
}

const ATTACK: Choice = Choice::Attack {
    attack: AttackIndex(0),
};

const NEW_ACTIVE: DecisionKind = DecisionKind::NewActive {
    reason: NewActiveReason::KnockedOut,
};

fn take_prizes(game: &mut Game, player: PlayerId, count: u8) {
    for _ in 0..count {
        assert_eq!(game.waiting(), (player, DecisionKind::TakePrize { count }));
        game.take_prize(0);
    }
}

/// 番の中の行動を待っている間に、HP 60 の `target` にダメカンを 6 個のせ、ワザの最後のきぜつの
/// 確認を行う。`by_attack` なら、のせたダメカンはワザのダメージとする。
fn knock_out(game: &mut Game, target: CardIdx, by_attack: bool) {
    game.decision();
    game.place_damage_counters(target, 6);
    let user = game.state().turn().unwrap().player();
    let attack = AttackKnockOut {
        user,
        in_active: true,
        more_prizes: 0,
        more_if_still_active: 0,
        user_card: None,
        at_full_hp: false,
        lost_by: None,
    };
    let damaged: Vec<_> = by_attack
        .then(|| (game.state().pokemon_id(target).unwrap(), attack))
        .into_iter()
        .collect();
    let state = game.state_mut();
    state.interrupt_with(std::iter::empty());
    check_after_attack(state, &damaged).unwrap();
    game.decision();
}

/// ワザを使い、次の判断まで進める。
fn attack(game: &mut Game) {
    game.apply(ATTACK);
    game.decision();
}

/// 上級ガイド p.12 の 2.：きぜつしたときの効果は、トラッシュする前に行う。
#[test]
fn on_knock_out_effects_resolve_before_the_pokemon_is_discarded() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(ON_KO).bench(PLAIN),
    );
    let knocked_out = game.active(OPPONENT).card();
    attack(&mut game);
    // 効果を行ってから、トラッシュしてサイドをとる。
    assert_eq!(game.damage_counters(YOU), DamageCounters(2));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ON_KO]);
    assert!(game.state().find_pokemon(knocked_out).is_none());
    take_prizes(&mut game, YOU, 1);
    assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE));
}

/// 上級ガイド p.12、52（G60）：同時にきぜつしたときは、番を行っているプレイヤーが順番を決め、
/// すべての効果を行ってから同時にトラッシュする。
#[test]
fn simultaneous_on_knock_out_effects_are_ordered_by_the_turn_player_before_trashing() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(ON_KO).bench(ON_KO_THREE).bench(PLAIN),
    );
    let active = game.active(OPPONENT).card();
    let bench = game.bench(OPPONENT, 0).card();
    game.decision();
    game.place_damage_counters(bench, 6);
    attack(&mut game);
    let decision = game.decision();
    assert_eq!(
        (decision.player(), decision.kind()),
        (
            YOU,
            DecisionKind::TriggerOrder {
                timing: TriggerTiming::OnKnockOut
            }
        )
    );
    assert_eq!(
        decision.choices(),
        [Choice::Card(active), Choice::Card(bench)]
    );
    // どちらもまだ場にいる。
    assert!(game.state().find_pokemon(active).is_some());
    assert!(game.state().find_pokemon(bench).is_some());
    game.choose(bench);
    game.decision();
    assert_eq!(game.damage_counters(YOU), DamageCounters(5));
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ON_KO, ON_KO_THREE]);
    take_prizes(&mut game, YOU, 2);
    assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE));
}

/// きぜつしたときの効果で残り HP がなくなったポケモンも、続けてきぜつの処理をする。サイドは
/// まとめて、次の番を行うプレイヤーからとる（ガイドに記述なし）。
#[test]
fn a_pokemon_knocked_out_by_an_on_knock_out_effect_is_knocked_out_in_turn() {
    let mut game = game(
        Side::new().active(FRAIL).bench(PLAIN),
        Side::new().active(ON_KO).bench(PLAIN),
    );
    attack(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [FRAIL]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ON_KO]);
    take_prizes(&mut game, OPPONENT, 1);
    take_prizes(&mut game, YOU, 1);
    assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE));
}

/// 「ワザのダメージを受けてきぜつしたとき」の効果は、効果でのせたダメカンできぜつしたときは働かない。
#[test]
fn attack_damage_knock_out_effects_need_attack_damage() {
    for by_attack in [true, false] {
        let mut game = game(
            Side::new().active(ATTACKER),
            Side::new().active(PLAIN).bench(ON_OWN_KO_BY_ATTACK),
        );
        let active = game.active(OPPONENT).card();
        knock_out(&mut game, active, by_attack);
        take_prizes(&mut game, YOU, 1);
        let expected = DamageCounters(u16::from(by_attack));
        assert_eq!(
            game.damage_counters(YOU),
            expected,
            "by_attack: {by_attack}"
        );
    }
}

/// 上級ガイド p.12 の 4.（G44）：とられるサイドの枚数を変える効果は、サイドをとるときに使う。
#[test]
fn prize_count_effects_change_the_prizes_taken() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(FEWER_PRIZES).bench(PLAIN),
    );
    attack(&mut game);
    take_prizes(&mut game, YOU, 1);
    assert_eq!(game.state().zones(YOU).prizes().len(), 5);
    assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE));
}

/// 「サイドをとれない」は、条件を満たしたときだけ働く。とれなくても、空いたバトル場は埋める。
#[test]
fn no_prizes_are_taken_only_when_the_condition_holds() {
    for by_attack in [true, false] {
        let mut game = game(
            Side::new().active(ATTACKER),
            Side::new().active(NO_PRIZES).bench(PLAIN),
        );
        let active = game.active(OPPONENT).card();
        knock_out(&mut game, active, by_attack);
        if !by_attack {
            take_prizes(&mut game, YOU, 1);
        }
        let taken = 6 - game.state().zones(YOU).prizes().len();
        assert_eq!(taken, usize::from(!by_attack), "by_attack: {by_attack}");
        assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE));
    }
}

/// きぜつしたときの効果で条件を満たしても、サイドをとれない（公式 Q&A の「まやかし」と希望のアミュレット）。
/// きぜつしたときに満たしていれば、そのあと外れても、とれないまま（推測）。
#[test]
fn no_prizes_can_start_with_an_on_knock_out_effect() {
    for (hand, taken) in [(0, 1), (1, 0), (2, 0), (3, 1)] {
        let mut game = game(
            Side::new().active(ATTACKER),
            Side::new()
                .active(NO_PRIZES_BY_HAND)
                .bench(PLAIN)
                .hand(vec![ENERGY; hand])
                .deck([ENERGY; 3]),
        );
        attack(&mut game);
        if taken > 0 {
            take_prizes(&mut game, YOU, 1);
        }
        assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE), "{hand}");
        assert_eq!(6 - game.state().zones(YOU).prizes().len(), taken, "{hand}");
    }
}

/// きぜつしてトラッシュするときの差し込み口：ポケモンのカードは手札にもどし、ほかのカードは
/// トラッシュする。サイドはとられる。
#[test]
fn knocked_out_to_hand_returns_the_pokemon_and_discards_the_rest() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new()
            .active(pokemon(TO_HAND).energies([ENERGY]).tools([PLAIN_TOOL]))
            .bench(PLAIN),
    );
    let active = game.active(OPPONENT).card();
    knock_out(&mut game, active, true);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [TO_HAND]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ENERGY, PLAIN_TOOL]);
    take_prizes(&mut game, YOU, 1);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

/// ワザのダメージでないきぜつでは、手札にもどさない。
#[test]
fn knocked_out_to_hand_needs_attack_damage() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new()
            .active(pokemon(TO_HAND).energies([ENERGY]))
            .bench(PLAIN),
    );
    let active = game.active(OPPONENT).card();
    knock_out(&mut game, active, false);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [TO_HAND, ENERGY]);
}

/// きぜつするときの差し込み口（G42）：HP がまんたんで相手のワザのダメージを受けてきぜつするとき、
/// 残り HP が 10 になるところまでしかダメカンをのせない。
#[test]
fn survive_attack_leaves_ten_hp_only_from_full_hp() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(STURDY).bench(PLAIN),
    );
    game.decision();
    let target = game.active(OPPONENT).card();
    let counters = |game: &Game, count| {
        let derived = compute_derived(game.state(), Phase::Turn);
        attack_damage_counters(game.state(), &derived, target, DamageCounters(count)).unwrap()
    };
    assert_eq!(counters(&game, 10), DamageCounters(5));
    // きぜつしないなら、そのままのせる。
    assert_eq!(counters(&game, 3), DamageCounters(3));
    // まんたんでなければ働かない。
    game.place_damage_counters(target, 1);
    assert_eq!(counters(&game, 10), DamageCounters(10));
}

/// 「相手のポケモンから」の条件は、自分のワザのダメージには働かない。
#[test]
fn survive_attack_from_opponents_pokemon_ignores_own_attacks() {
    let mut game = game(Side::new().active(STURDY), Side::new().active(ATTACKER));
    game.decision();
    let target = game.active(YOU).card();
    let derived = compute_derived(game.state(), Phase::Turn);
    let counters =
        attack_damage_counters(game.state(), &derived, target, DamageCounters(10)).unwrap();
    assert_eq!(counters, DamageCounters(10));
}

/// にげるためのエネルギーを選ぶ判断の使いみち。
fn retreat_purpose(game: &Game) -> Purpose {
    let seen = game.state().observe(YOU);
    let [used] = seen.purpose().unwrap().uses() else {
        panic!("使いみちは 1 つ")
    };
    assert!(game.state().observe(OPPONENT).purpose().is_none());
    used.purpose()
}

/// にげるときの差し込み口：にげるためのエネルギーをトラッシュせず手札にもどす。
#[test]
fn retreat_energy_goes_to_hand_instead_of_discard() {
    let mut game = game(
        Side::new()
            .active(pokemon(LIGHT_FOOTED).energies([ENERGY]))
            .bench(PLAIN),
        Side::new().active(ATTACKER),
    );
    game.apply(Choice::Retreat);
    let energy = game.decision().choices()[0];
    assert_eq!(retreat_purpose(&game), Purpose::ToHand);
    game.apply(energy);
    let bench = game.bench(YOU, 0).card();
    game.choose(bench);
    assert_eq!(game.ids(YOU, Zone::Hand), [ENERGY]);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
    assert_eq!(game.active(YOU).card(), bench);
}

/// 上級ガイド p.12（G59）：特性でダメカンをのせて残り HP がなくなったときも、すぐにきぜつの処理をする。
#[test]
fn damage_counters_from_an_ability_knock_out_at_once() {
    let mut game = game(
        Side::new().active(ATTACKER).hand([DECLARED]),
        Side::new().active(PLAIN).bench(PLAIN),
    );
    let card = game.in_hand(YOU, DECLARED);
    game.apply(Choice::PlayBasic { card });
    game.apply(Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    });
    game.decision();
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [PLAIN]);
    take_prizes(&mut game, YOU, 1);
    let bench = game.bench(OPPONENT, 0).card();
    game.choose(bench);
    // 番の中の行動にもどる。
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
}

/// きぜつしたときの効果の順番を待つ間も、状態を保存して復元できる。
#[test]
fn waiting_for_on_knock_out_effects_survives_save_and_restore() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(ON_KO).bench(ON_KO_THREE).bench(PLAIN),
    );
    let bench = game.bench(OPPONENT, 0).card();
    game.decision();
    game.place_damage_counters(bench, 6);
    attack(&mut game);
    let value = serde_json::to_value(game.state()).unwrap();
    let mut restored = GameState::restore(value, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    restored.apply(Choice::Card(bench)).unwrap();
    restored.step();
    assert_eq!(
        restored.zones(YOU).active().unwrap().damage_counters(),
        DamageCounters(5)
    );
}

/// ワザの手順を通しても、きぜつするときの差し込み口が働く。残り HP 10 で残り、きぜつしない。
#[test]
fn survive_attack_works_through_the_attack_procedure() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new().active(STURDY).bench(PLAIN),
    );
    attack(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    assert!(game.ids(OPPONENT, Zone::Discard).is_empty());
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

/// ワザのダメージできぜつしたときは、「ワザのダメージを受けてきぜつしたとき」の効果が働く。
#[test]
fn attack_damage_knock_out_effects_work_through_the_attack_procedure() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new()
            .active(pokemon(TO_HAND).energies([ENERGY]))
            .bench(ON_OWN_KO_BY_ATTACK),
    );
    attack(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(1));
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [TO_HAND]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ENERGY]);
    take_prizes(&mut game, YOU, 1);
}

/// ワザのダメージでは残り HP が残り、同じワザの効果でのせたダメカンできぜつしたときは、
/// ワザのダメージを受けてきぜつしたことにならない。
#[test]
fn a_knock_out_by_the_attacks_effect_after_surviving_the_damage_is_not_by_attack_damage() {
    let mut game = game(
        Side::new().active(FINISHER),
        Side::new().active(STURDY_TO_HAND).bench(PLAIN),
    );
    attack(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [STURDY_TO_HAND]);
    assert!(game.ids(OPPONENT, Zone::Hand).is_empty());
    take_prizes(&mut game, YOU, 1);
}

/// 保存した、トラッシュを待つ段の一覧に同じポケモンが 2 度あれば、復元を拒む。
#[test]
fn a_saved_trash_frame_with_a_duplicated_pokemon_is_inconsistent() {
    let game = game(Side::new().active(ATTACKER), Side::new().active(PLAIN));
    let pokemon = game
        .state()
        .pokemon_id(game.active(OPPONENT).card())
        .unwrap();
    let ko = KnockedOut {
        pokemon,
        prizes: 1,
        to_hand: false,
        energies_to_hand: false,
        lost_by: None,
        all_lost_by: None,
        returned_first: Vec::new(),
        first: crate::knockout::FirstMove::default(),
        no_prizes: false,
        prizes_discarded: false,
        attach_to: None,
    };
    let frame = |knocked_out: Vec<KnockedOut>| KnockOutFrame::Trash {
        knocked_out,
        owed: Owed::default(),
    };
    assert!(frame(vec![ko.clone()]).is_consistent(game.state()));
    assert!(!frame(vec![ko.clone(), ko]).is_consistent(game.state()));
    assert!(!frame(Vec::new()).is_consistent(game.state()));
}

/// ダメージを与える前の効果で残り HP がなくなっていたときも、ワザのダメージによるきぜつではない。
#[test]
fn a_knock_out_before_the_damage_is_not_by_attack_damage() {
    let mut game = game(
        Side::new().active(OPENER),
        Side::new().active(TO_HAND).bench(PLAIN),
    );
    attack(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [TO_HAND]);
    assert!(game.ids(OPPONENT, Zone::Hand).is_empty());
}

/// どうぐの「とられるサイドは 1 枚少なくなる」も使う。
#[test]
fn a_tool_changes_the_prizes_taken() {
    let mut game = game(
        Side::new().active(ATTACKER),
        Side::new()
            .active(pokemon(EX).tools([FEWER_PRIZES_TOOL]))
            .bench(PLAIN),
    );
    attack(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [EX, FEWER_PRIZES_TOOL]);
    take_prizes(&mut game, YOU, 1);
    assert_eq!(game.waiting(), (OPPONENT, NEW_ACTIVE));
}
