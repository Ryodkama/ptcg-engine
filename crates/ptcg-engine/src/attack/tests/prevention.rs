//! 防ぐ効果のテスト（上級ガイド p.6、22、25〜28、34〜37、docs/design-effects.md 4 章）。

use super::*;
use crate::applied::{AppliedKind, Duration};
use crate::catalog::{
    AttackerKind, CardTag, ContinuousEffect, DamageCondition, Passive, Recipients,
};
use crate::damage::DamageSpec;
use crate::effect::{
    CardFilter, CardSource, CardZone, Destination, Expr, PlayerSpec, PokemonFilter, PokemonGroup,
    Selection, SwitchReceiver, Target, Var,
};
use crate::ids::OwnerId;
use crate::{GameConfig, RuleSet};

/// ワザを使う炎のポケモン。ワザはテストごとに決める。
const USER: CardId = CardId(1);
/// 相手のバトルポケモン。無色、HP 100。
const TARGET: CardId = CardId(2);
/// 相手のベンチポケモン。無色、HP 100。
const BENCHED: CardId = CardId(3);
/// 相手のポケモンからワザの効果を受けない特性を持つ、無色、HP 100 のポケモン。
const GUARDED: CardId = CardId(4);
const FILL: CardId = CardId(5);
const ENERGY: CardId = CardId(6);
const TOOL: CardId = CardId(7);

const V0: Var = Var(0);

const FROM_OPPONENT: DamageCondition = DamageCondition::OpponentsPokemon;

fn plain() -> TestPokemon {
    TestPokemon::basic(COLORLESS, 100)
}

/// ワザを使うポケモンが `user` で、相手の場が `opponent` の場面。
fn game_with(user: TestPokemon, opponent: Side) -> Game {
    let guard = Passive::new(
        Recipients::This,
        ContinuousEffect::NoAttackEffects(FROM_OPPONENT),
    );
    let cards = TestCatalog::new()
        .add_pokemon(USER, user)
        .add_pokemon(TARGET, plain())
        .add_pokemon(BENCHED, plain())
        .add_pokemon(GUARDED, plain().ability([guard]))
        .add_pokemon(FILL, plain().stage(Stage::Stage1))
        .add_energy(ENERGY, FIRE)
        .add_tool(TOOL, [])
        .build();
    Scenario::new(cards)
        .you(Side::new().active(USER).deck([FILL; 3]).prizes([FILL]))
        .opponent(opponent.deck([FILL; 3]).prizes([FILL]))
        .build()
}

/// ダメージの無いワザで、段階 5 に `effect` を行うポケモン。
fn using(effect: Effect) -> TestPokemon {
    TestPokemon::basic(FIRE, 100)
        .attack_without_damage(&[])
        .effect(effect)
}

/// 場のポケモン `pokemon` に、場にいるかぎり `effect` をかける。出どころは相手のバトルポケモンのワザ。
fn give(game: &mut Game, pokemon: CardIdx, effect: ContinuousEffect) {
    let owner = game.state().card(pokemon).unwrap().owner();
    let source = game.active(owner.opponent()).card();
    game.state_mut()
        .apply_owners_effect(
            pokemon,
            AppliedKind::Continuous(effect),
            Duration::WhileInPlay,
            Origin::Attack(source),
        )
        .unwrap();
}

fn counters_on(target: Target, count: u16) -> Effect {
    Effect::PlaceDamageCounters {
        target,
        count: Expr::Const(count),
    }
}

/// ワザを使い、相手の番の行動を待つところまで進める。
fn attack_and_pass(game: &mut Game) {
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

#[test]
fn a_guarded_pokemon_can_be_chosen_but_takes_no_counters() {
    // 上級ガイド p.22、28：ワザの効果を受けないポケモンも対象に選べるが、ダメカンはのらない。
    let effect = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        counters_on(Target::Chosen(V0), 3),
    ]);
    for (pick_guarded, counters) in [(true, 0), (false, 3)] {
        let mut game = game_with(
            using(effect.clone()),
            Side::new().active(GUARDED).bench(BENCHED),
        );
        game.use_attack(0);
        let guarded = game.active(OPPONENT).card();
        let benched = game.bench(OPPONENT, 0).card();
        assert!(game.decision().offers(Choice::Card(guarded)));
        let picked = if pick_guarded { guarded } else { benched };
        game.choose(picked);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let on = |card| {
            game.state()
                .zones(OPPONENT)
                .field()
                .find(|pokemon| pokemon.card() == card)
                .unwrap()
                .damage_counters()
        };
        assert_eq!(on(picked), DamageCounters(counters), "{pick_guarded}");
    }
}

#[test]
fn a_guarded_pokemon_keeps_its_energy_and_takes_no_counters() {
    // 上級ガイド p.34〜35：ワザの効果を受けないポケモンは、ダメカンをのせる、ついているカードを
    // トラッシュする、などの段階 5 の効果を受けない。受けないポケモンのぶんだけを行わない。
    let effect = Effect::seq([
        counters_on(Target::Active(PlayerSpec::Opponent), 2),
        counters_on(Target::Bench(PlayerSpec::Opponent), 1),
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Attached(Target::Active(PlayerSpec::Opponent)),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ]);
    let opponent = Side::new()
        .active(pokemon(GUARDED).energies([ENERGY]))
        .bench(BENCHED);
    let mut game = game_with(using(effect), opponent);
    game.use_attack(0);
    let energy = game.active(OPPONENT).energies()[0];
    game.choose(energy);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.active(OPPONENT).energies(), [energy]);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(1));
}

#[test]
fn switching_is_blocked_only_by_the_pokemon_receiving_it() {
    // 上級ガイド p.25〜26：相手のバトルポケモンをベンチと入れ替える効果はバトルポケモンが受け、
    // ベンチポケモンを選んで出す効果は選んだベンチポケモンが受ける。
    let cases = [
        // (効果, バトル場, ベンチ, 入れ替わるか)
        (Effect::switch_opponent_active(V0), GUARDED, BENCHED, false),
        (Effect::switch_opponent_active(V0), TARGET, GUARDED, true),
        (Effect::gust_opponent(V0), TARGET, GUARDED, false),
        (Effect::gust_opponent(V0), GUARDED, BENCHED, true),
    ];
    for (effect, active, bench, switched) in cases {
        let mut game = game_with(using(effect), Side::new().active(active).bench(bench));
        game.use_attack(0);
        let benched = game.bench(OPPONENT, 0).card();
        game.choose(benched);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let now = game.id_of(game.active(OPPONENT).card());
        assert_eq!(now == bench, switched, "{active:?} {bench:?}");
    }
}

#[test]
fn effects_on_the_player_are_not_blocked_by_pokemon_protection() {
    // 上級ガイド p.37：プレイヤーが受ける効果は、ポケモンの防ぐ効果では防げない。
    let effect = Effect::Draw {
        player: PlayerSpec::Opponent,
        count: Expr::Const(1),
    };
    let mut game = game_with(using(effect), Side::new().active(GUARDED));
    let defender = game.active(OPPONENT).card();
    give(
        &mut game,
        defender,
        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
    );
    attack_and_pass(&mut game);
    // 番の最初に 1 枚引き、ワザの効果で 1 枚引いている。
    assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 2);
}

#[test]
fn protection_from_the_opponent_does_not_block_ones_own_attack() {
    // 上級ガイド p.23：「相手のポケモンから」の条件の付いた効果は、自分のワザには働かない。
    let effect = Effect::Heal {
        target: Target::This,
        amount: Expr::Const(30),
    };
    let user = using(effect);
    let mut game = game_with(user, Side::new().active(TARGET));
    game.decision();
    let attacker = game.active(YOU).card();
    game.place_damage_counters(attacker, 3);
    give(
        &mut game,
        attacker,
        ContinuousEffect::NoAttackEffects(FROM_OPPONENT),
    );
    attack_and_pass(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

#[test]
fn damage_parts_still_hit_a_pokemon_guarded_from_effects() {
    // 上級ガイド p.17〜22、34：「ベンチにも」などはダメージ計算の一部なので、ワザの効果を受けない
    // ポケモンも受ける。p.6、34：ワザのダメージを受けないポケモンは手順 6 で 0 になり、同時に
    // ダメージを受けるほかのポケモンは受ける。
    let user = TestPokemon::basic(FIRE, 100).attack(&[], 30).damage([
        DamageSpec::to_opponent_active(30),
        DamageSpec::new(Target::Bench(PlayerSpec::Opponent), Expr::Const(10)),
    ]);
    let mut game = game_with(user, Side::new().active(TARGET).bench(GUARDED));
    let defender = game.active(OPPONENT).card();
    give(
        &mut game,
        defender,
        ContinuousEffect::NoAttackDamage(FROM_OPPONENT),
    );
    attack_and_pass(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(1));
}

#[test]
fn protection_gained_later_keeps_effects_already_received() {
    // 上級ガイド p.36：防ぐ効果を後から得ても、すでに受けている効果と特殊状態は残る。
    let mut game = game_with(using(Effect::seq([])), Side::new().active(TARGET));
    let defender = game.active(OPPONENT).card();
    give(
        &mut game,
        defender,
        ContinuousEffect::Cannot(PokemonAction::Retreat),
    );
    game.state_mut()
        .apply_condition(defender, crate::SpecialCondition::Poisoned, None)
        .unwrap();
    give(
        &mut game,
        defender,
        ContinuousEffect::NoAttackEffects(DamageCondition::Always),
    );
    let derived = game.state().derived();
    let values = derived.pokemon(defender).unwrap();
    assert!(!values.may(PokemonAction::Retreat, true));
    assert!(values.blocks_attack_effects(YOU, OPPONENT));
    assert!(
        game.active(OPPONENT)
            .conditions()
            .has(crate::SpecialCondition::Poisoned)
    );
}

/// 効果を受けないポケモンにつけようとした、手札（公式 Q&A のシンボラーとテラキオンEX「パンプスマッシュ」）、
/// 山札（同じくビクティニEX「エナジーターボ」）、トラッシュ（スイクンとメガライボルトEX「ターボボルト」）の
/// エネルギーは、トラッシュする。つけたことにならないので「その後」は行わない（アリアドス「トラップスレッド」と
/// 溶接工）。互換モードでは動かさず、行わない。
#[test]
fn energy_for_a_pokemon_that_does_not_receive_the_effect_is_discarded() {
    let always = ContinuousEffect::NoAttackEffects(DamageCondition::Always);
    for (zone, place) in [
        (CardZone::Hand, Zone::Hand),
        (CardZone::Deck, Zone::Deck),
        (CardZone::Discard, Zone::Discard),
    ] {
        let effect = Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone,
                },
                filter: CardFilter::BasicEnergy,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::AttachEnergy {
                cards: V0,
                to: Target::Bench(PlayerSpec::You),
            }
            .and_then(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(1),
            }),
        ]);
        let game = |rules| {
            let guard = Passive::new(Recipients::This, always);
            let cards = TestCatalog::new()
                .add_pokemon(USER, using(effect.clone()))
                .add_pokemon(GUARDED, plain().ability([guard]))
                .add_pokemon(FILL, plain().stage(Stage::Stage1))
                .add_energy(ENERGY, FIRE)
                .build();
            let you = Side::new().active(USER).bench(GUARDED).prizes([FILL]);
            let you = match zone {
                CardZone::Hand => you.hand([ENERGY]).deck([FILL; 2]),
                CardZone::Deck => you.deck([ENERGY, FILL, FILL]),
                CardZone::Discard => you.discard([ENERGY]).deck([FILL; 2]),
                CardZone::LostZone => you.lost_zone([ENERGY]).deck([FILL; 2]),
            };
            let mut game = Scenario::new(cards)
                .you(you)
                .opponent(Side::new().active(GUARDED).deck([FILL; 3]).prizes([FILL]))
                .config(GameConfig {
                    rules,
                    ..GameConfig::default()
                })
                .build();
            game.use_attack(0);
            let choices = game.decision().choices().to_vec();
            let mut cards = choices.into_iter();
            let energy = cards.find(|choice| matches!(choice, Choice::Card(_)));
            game.apply(energy.unwrap());
            game.decision();
            assert_eq!(game.bench(YOU, 0).energies(), []);
            assert_eq!(game.state().check_invariants(), Ok(()));
            game
        };
        let official = game(RuleSet::Official);
        assert_eq!(official.ids(YOU, Zone::Discard), [ENERGY], "{zone:?}");
        assert!(official.ids(YOU, Zone::Hand).is_empty(), "{zone:?}");
        let compatible = game(RuleSet::CabtCompatible);
        assert!(compatible.ids(YOU, place).contains(&ENERGY), "{zone:?}");
        let drawn = compatible.ids(YOU, Zone::Hand).contains(&FILL);
        assert!(!drawn, "{zone:?}");
    }
}

#[test]
fn only_the_pokemon_switched_in_decides_whether_switching_is_blocked() {
    // 上級ガイド p.25〜26：選んだベンチポケモンが受ける入れ替えは、バトル場に出る 1 匹で判定する。
    // ほかに選んだポケモンが効果を受けなくても、入れ替える。
    let effect = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(2)),
            store: V0,
        },
        Effect::Switch {
            player: PlayerSpec::Opponent,
            with: V0,
            receiver: SwitchReceiver::Benched,
        },
    ]);
    let opponent = Side::new().active(TARGET).bench(BENCHED).bench(GUARDED);
    let mut game = game_with(using(effect), opponent);
    game.use_attack(0);
    let benched = game.bench(OPPONENT, 0).card();
    let guarded = game.bench(OPPONENT, 1).card();
    game.choose(benched);
    game.choose(guarded);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.active(OPPONENT).card(), benched);
}

#[test]
fn moving_counters_onto_a_guarded_pokemon_removes_them_but_places_none() {
    // 上級ガイド p.28（G39、R12）：のせ替える先がワザの効果を受けないなら、元からは取り除き、
    // 先にはのせない。元のポケモンが受けないなら、のったままになる（公式 Q&A のソーナンスV
    // 「ふんばりがえし」）。
    let effect = Effect::seq([
        Effect::RemoveDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Const(2),
            store: V0,
        },
        Effect::PlaceDamageCounters {
            target: Target::Bench(PlayerSpec::Opponent),
            count: Expr::Count(V0),
        },
    ]);
    for (active, bench, left, placed) in [
        (TARGET, GUARDED, 1, 0),
        (TARGET, BENCHED, 1, 2),
        (GUARDED, BENCHED, 3, 0),
    ] {
        let mut game = game_with(
            using(effect.clone()),
            Side::new()
                .active(crate::testing::pokemon(active).counters(3))
                .bench(bench),
        );
        attack_and_pass(&mut game);
        assert_eq!(
            game.active(OPPONENT).damage_counters(),
            DamageCounters(left),
            "{active:?}"
        );
        assert_eq!(
            game.bench(OPPONENT, 0).damage_counters(),
            DamageCounters(placed),
            "{bench:?}"
        );
    }
}

/// 効果文「このポケモンはたねポケモンからワザのダメージを受けない。」「たねポケモン（無色ポケモンを
/// のぞく）から」「進化ポケモンから」。ダメージ計算の手順 6 で判定し（上級ガイド p.6、34）、効果は防がない。
#[test]
fn damage_can_be_blocked_by_the_kind_of_attacker() {
    let user = |energy_type, stage| {
        TestPokemon::basic(energy_type, 100)
            .stage(stage)
            .attack(&[], 30)
            .effect(Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(1),
            })
    };
    let cases = [
        (FIRE, Stage::Basic, [true, true, false]),
        (COLORLESS, Stage::Basic, [true, false, false]),
        (FIRE, Stage::Stage1, [false, false, true]),
        (FIRE, Stage::Stage2, [false, false, true]),
    ];
    let kinds = [
        AttackerKind::Basic,
        AttackerKind::BasicExceptColorless,
        AttackerKind::Evolved,
    ];
    for (energy_type, stage, blocked) in cases {
        for (kind, blocked) in kinds.into_iter().zip(blocked) {
            let mut game = game_with(user(energy_type, stage), Side::new().active(TARGET));
            let defender = game.active(OPPONENT).card();
            give(
                &mut game,
                defender,
                ContinuousEffect::NoAttackDamageFrom(kind),
            );
            game.use_attack(0);
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            assert_eq!(
                game.damage_counters(OPPONENT),
                DamageCounters(if blocked { 1 } else { 4 }),
                "{energy_type:?} {stage:?} {kind:?}"
            );
        }
    }
}

/// 「相手の「ポケモンex」から」「相手の炎ポケモンから」「相手の特性を持つポケモンから」。特性が
/// なくなっているポケモンは「特性を持つポケモン」ではない（上級ガイド p.47）。
#[test]
fn damage_can_be_blocked_by_the_tag_type_or_ability_of_attacker() {
    let harmless = Passive::new(Recipients::This, ContinuousEffect::NoWeakness);
    let fire = || TestPokemon::basic(FIRE, 100).attack(&[], 30);
    let ex = || fire().tags([CardTag::RuleBox, CardTag::Ex]);
    let with_ability = || fire().ability([harmless.clone()]);
    let water = || TestPokemon::basic(EnergyType::Water, 100).attack(&[], 30);
    let is_ex = AttackerKind::WithTag(CardTag::Ex);
    let is_fire = AttackerKind::OfType(FIRE);
    for (user, negated, kind, blocked) in [
        (ex(), false, is_ex, true),
        (fire(), false, is_ex, false),
        (fire(), false, is_fire, true),
        (water(), false, is_fire, false),
        (with_ability(), false, AttackerKind::WithAbility, true),
        (with_ability(), true, AttackerKind::WithAbility, false),
        (fire(), false, AttackerKind::WithAbility, false),
    ] {
        let mut game = game_with(user, Side::new().active(TARGET));
        let (attacker, defender) = (game.active(YOU).card(), game.active(OPPONENT).card());
        let block = ContinuousEffect::NoAttackDamageFromOpponents(kind);
        give(&mut game, defender, block);
        if negated {
            give(&mut game, attacker, ContinuousEffect::NegateAbilities);
        }
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let expected = DamageCounters(if blocked { 0 } else { 3 });
        assert_eq!(
            game.damage_counters(OPPONENT),
            expected,
            "{kind:?} {negated}"
        );
    }
}

/// 「相手の「ポケモンex・V」から」「「古代」のポケモンから」「「ロケット団のポケモン」から」。
#[test]
fn damage_can_be_blocked_by_the_group_of_attacker() {
    const ROCKET: OwnerId = OwnerId(0);
    let fire = || TestPokemon::basic(FIRE, 100).attack(&[], 30);
    let ex = || fire().tags([CardTag::RuleBox, CardTag::Ex]);
    let v = || fire().tags([CardTag::RuleBox, CardTag::V]);
    let other_rule = || fire().tags([CardTag::RuleBox]);
    let ancient = || fire().tags([CardTag::Ancient]);
    let future = || fire().tags([CardTag::Future]);
    let owned = |owner| fire().owned_by(owner);
    for (user, tag, blocked) in [
        (ex(), CardTag::ExOrV, true),
        (v(), CardTag::ExOrV, true),
        (other_rule(), CardTag::ExOrV, false),
        (v(), CardTag::V, true),
        (ex(), CardTag::V, false),
        (ancient(), CardTag::Ancient, true),
        (future(), CardTag::Ancient, false),
        (owned(ROCKET), CardTag::OwnedBy(ROCKET), true),
        (owned(OwnerId(1)), CardTag::OwnedBy(ROCKET), false),
        (fire(), CardTag::OwnedBy(ROCKET), false),
    ] {
        let mut game = game_with(user, Side::new().active(TARGET));
        let defender = game.active(OPPONENT).card();
        let kind = AttackerKind::WithTag(tag);
        let block = ContinuousEffect::NoAttackDamageFromOpponents(kind);
        give(&mut game, defender, block);
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let expected = DamageCounters(if blocked { 0 } else { 3 });
        assert_eq!(game.damage_counters(OPPONENT), expected, "{tag:?}");
    }
}

/// 「相手の」ポケモンだけを防ぐので、自分のワザで自分のポケモンに与えるダメージは受ける
/// （上級ガイド p.23）。
#[test]
fn blocking_opponents_attackers_does_not_block_ones_own_attack() {
    let user = TestPokemon::basic(FIRE, 100)
        .attack(&[], 30)
        .damage([DamageSpec::new(Target::This, Expr::Const(30))]);
    let mut game = game_with(user, Side::new().active(TARGET));
    let attacker = game.active(YOU).card();
    let block = ContinuousEffect::NoAttackDamageFromOpponents(AttackerKind::OfType(FIRE));
    give(&mut game, attacker, block);
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(YOU), DamageCounters(3));
}

/// 「かかっている効果を計算しない」ワザは、種類で防ぐ効果も無視する（上級ガイド p.20〜21）。
#[test]
fn ignoring_effects_also_ignores_the_kind_of_attacker() {
    let user = TestPokemon::basic(FIRE, 100)
        .attack(&[], 30)
        .damage([DamageSpec::to_opponent_active(30).ignoring_effects()]);
    let mut game = game_with(user, Side::new().active(TARGET));
    let defender = game.active(OPPONENT).card();
    give(
        &mut game,
        defender,
        ContinuousEffect::NoAttackDamageFrom(AttackerKind::Basic),
    );
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

/// ワザの効果を受けないポケモンは、どうぐをトラッシュされない（上級ガイド p.35「ついているカードの
/// トラッシュ」）。
#[test]
fn guarded_pokemon_keep_their_tools() {
    let effect = || {
        Effect::seq([
            Effect::CollectCards {
                from: CardSource::Tools(Target::Active(PlayerSpec::Opponent)),
                filter: CardFilter::Any,
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::Discard,
            },
        ])
    };
    for (defender, left) in [(TARGET, 0), (GUARDED, 1)] {
        let side = Side::new().active(pokemon(defender).tools([TOOL]));
        let mut game = game_with(using(effect()), side);
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.active(OPPONENT).tools().len(), left, "{defender:?}");
    }
}

/// 「それぞれに 1 枚ずつつける」と「全員に」では、ワザの効果を受けないポケモンのぶんだけを行わない。ほかの
/// ポケモンの順番はずれない（上級ガイド p.34〜35）。
#[test]
fn guarded_pokemon_are_skipped_among_several() {
    let zone = CardSource::Zone {
        player: PlayerSpec::You,
        zone: CardZone::Discard,
    };
    let attach = Effect::seq([
        Effect::CollectCards {
            from: zone,
            filter: CardFilter::BasicEnergy,
            store: V0,
        },
        Effect::CollectPokemonMatching {
            from: PokemonGroup::Bench(PlayerSpec::You),
            filter: PokemonFilter::Any,
            store: Var(1),
        },
        Effect::AttachEnergyToEach {
            cards: V0,
            to: Var(1),
        },
        Effect::CollectPokemonMatching {
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            store: Var(2),
        },
        counters_on(Target::Chosen(Var(2)), 2),
    ]);
    let guard = |when| Passive::new(Recipients::This, ContinuousEffect::NoAttackEffects(when));
    let cards = TestCatalog::new()
        .add_pokemon(USER, using(attach))
        .add_pokemon(BENCHED, plain())
        .add_pokemon(GUARDED, plain().ability([guard(DamageCondition::Always)]))
        .add_pokemon(FILL, plain().stage(Stage::Stage1))
        .add_energy(ENERGY, FIRE)
        .build();
    let mut game = Scenario::new(cards)
        .you(
            Side::new()
                .active(USER)
                .bench(BENCHED)
                .bench(GUARDED)
                .bench(BENCHED)
                .discard([ENERGY; 3])
                .deck([FILL; 3])
                .prizes([FILL]),
        )
        .opponent(
            Side::new()
                .active(GUARDED)
                .bench(BENCHED)
                .deck([FILL; 3])
                .prizes([FILL]),
        )
        .build();
    attack_and_pass(&mut game);
    let attached = [0, 1, 2].map(|i| game.bench(YOU, i).energies().len());
    assert_eq!(attached, [1, 0, 1]);
    assert_eq!(game.ids(YOU, Zone::Discard), [ENERGY]);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
    assert_eq!(game.bench(OPPONENT, 0).damage_counters(), DamageCounters(2));
}
