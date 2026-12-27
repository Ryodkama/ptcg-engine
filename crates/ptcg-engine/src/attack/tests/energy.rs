//! ワザを使うポケモンのエネルギーで防ぐ効果のテスト。ダメージのあとにトラッシュしても、ダメージを計算した
//! ときのエネルギーで判定する（公式 Q&A のトリデプス「たいこのぼうへき」とメガリザードンXex
//! 「インフェルノX」、アバゴーラ「マイティシェル」とレシラムex「ブレイズバースト」）。

use super::*;
use crate::catalog::{AttackerKind, ContinuousEffect, Passive, Recipients};
use crate::effect::{
    AttackSource, CardFilter, CardSource, Destination, Expr, PlayerSpec, PokemonFilter,
    PokemonGroup, Selection, Target, Var,
};

/// ワザは、エネルギーを 1 枚選び、30 ダメージを与えてからトラッシュし、ダメカンを 1 個のせる。
const SPENDER: CardId = CardId(1);
/// [`SPENDER`] と同じワザを、2 回連続で使える。
const TWICE: CardId = CardId(2);
/// 相手のバトルポケモンのワザを使う。
const COPIER: CardId = CardId(3);
/// エネルギーが 2 個以下の相手のポケモンから、ワザのダメージや効果を受けない。[`SPENDER`] のワザを持つ。
const FEW: CardId = CardId(4);
/// 特殊エネルギーがついている相手のポケモンから、ワザのダメージや効果を受けない。[`SPENDER`] のワザを持つ。
const SPECIAL: CardId = CardId(5);
const SPECIAL_ENERGY: CardId = CardId(6);
/// [`SPENDER`] のワザのトラッシュを、ダメージを与える前に行う。
const EARLY: CardId = CardId(7);

const V0: Var = Var(0);
const V1: Var = Var(1);

const HIT: DamageCounters = DamageCounters(4);
const NONE: DamageCounters = DamageCounters(0);

/// 1 枚選ぶことと、選んだエネルギーをトラッシュすること。
fn choose_and_discard() -> [Effect; 2] {
    [
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Attached(Target::This),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ]
}

fn a_counter() -> Effect {
    Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count: Expr::Const(1),
    }
}

fn spending(pokemon: TestPokemon) -> TestPokemon {
    let [choose, discard] = choose_and_discard();
    pokemon
        .attack(&[], 30)
        .before_damage(choose)
        .effect(Effect::seq([discard, a_counter()]))
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(COLORLESS, 200);
    let this = |effect| Passive::new(Recipients::This, effect);
    let blocks = |kind| {
        [
            this(ContinuousEffect::NoAttackDamageFromOpponents(kind)),
            this(ContinuousEffect::NoAttackEffectsFromOpponents(kind)),
        ]
    };
    let copy = Effect::seq([
        Effect::ChooseAttack {
            chooser: PlayerSpec::You,
            from: AttackSource::Pokemon(
                PokemonGroup::Active(PlayerSpec::Opponent),
                PokemonFilter::Any,
            ),
            optional: false,
            store: V1,
        },
        Effect::UseAttack(V1),
    ]);
    let twice = this(ContinuousEffect::AttackTwice { own_only: true });
    let [choose, discard] = choose_and_discard();
    let early = basic()
        .attack(&[], 30)
        .before_damage(Effect::seq([choose, discard]))
        .effect(a_counter());
    TestCatalog::new()
        .add_pokemon(EARLY, early)
        .add_pokemon(SPENDER, spending(basic()))
        .add_pokemon(TWICE, spending(basic()).ability([twice]))
        .add_pokemon(COPIER, basic().attack_without_damage(&[]).effect(copy))
        .add_pokemon(
            FEW,
            spending(basic()).ability(blocks(AttackerKind::EnergiesAtMost(2))),
        )
        .add_pokemon(
            SPECIAL,
            spending(basic()).ability(blocks(AttackerKind::WithSpecialEnergy)),
        )
        .add_energy(FIRE_ENERGY, FIRE)
        .add_special_energy(SPECIAL_ENERGY, Provides::AllTypes, 1)
        .build()
}

fn game(attacker: CardId, energies: &[CardId], defender: CardId) -> Game {
    let you = Side::new().active(pokemon(attacker).energies(energies.iter().copied()));
    Scenario::new(cards())
        .turn(3)
        .you(you.prizes([SPENDER; 3]).deck([SPENDER; 4]))
        .opponent(
            Side::new()
                .active(defender)
                .prizes([SPENDER; 3])
                .deck([SPENDER; 4]),
        )
        .build()
}

/// 今の状態を保存し、復元したものに置き換える。
fn reload(game: &mut Game) {
    let saved = serde_json::to_string(game.state()).unwrap();
    let mut json = serde_json::Deserializer::from_str(&saved);
    let restored = GameState::restore(&mut json, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    *game.state_mut() = restored;
}

/// 判断を待っているところから、`id` のエネルギーをトラッシュする。待っている間に保存して復元する。
fn spend(game: &mut Game, id: CardId) {
    game.decision();
    reload(game);
    let energies = game.active(YOU).energies().to_vec();
    let energy = energies.into_iter().find(|&card| game.id_of(card) == id);
    game.choose(energy.unwrap());
    game.decision();
}

const FIRES: [CardId; 3] = [FIRE_ENERGY; 3];
const MIXED: [CardId; 3] = [FIRE_ENERGY, FIRE_ENERGY, SPECIAL_ENERGY];

const CASES: [(CardId, &[CardId], CardId, DamageCounters); 5] = [
    (FEW, &FIRES, FIRE_ENERGY, HIT),
    (FEW, &[FIRE_ENERGY; 2], FIRE_ENERGY, NONE),
    (SPECIAL, &MIXED, SPECIAL_ENERGY, NONE),
    (SPECIAL, &MIXED, FIRE_ENERGY, NONE),
    (SPECIAL, &FIRES, FIRE_ENERGY, HIT),
];

#[test]
fn the_energy_is_judged_when_the_damage_is_calculated() {
    for (defender, energies, spent, taken) in CASES {
        let mut game = game(SPENDER, energies, defender);
        game.use_attack(0);
        spend(&mut game, spent);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let label = format!("{defender:?} {energies:?} {spent:?}");
        assert_eq!(game.damage_counters(OPPONENT), taken, "{label}");
    }
}

/// 「ダメージを与える前に」変わったエネルギーは、変わったあとで判定する（公式 Q&A のバリヤード
/// 「ものまねバリア」とサクラビス「クレシェンドウェーブ」）。
#[test]
fn a_change_before_the_damage_counts() {
    for (defender, energies, spent, taken) in [
        (FEW, FIRES, FIRE_ENERGY, NONE),
        (SPECIAL, MIXED, SPECIAL_ENERGY, HIT),
    ] {
        let mut game = game(EARLY, &energies, defender);
        game.use_attack(0);
        spend(&mut game, spent);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), taken, "{defender:?}");
    }
}

/// 写したワザでも、写したワザのダメージを計算するときのエネルギーで判定する。
#[test]
fn a_copied_attack_judges_the_energy_in_the_same_way() {
    for (defender, energies, spent, taken) in CASES {
        let mut game = game(COPIER, energies, defender);
        game.use_attack(0);
        let copied = game.decision().choices()[0];
        reload(&mut game);
        game.apply(copied);
        spend(&mut game, spent);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let label = format!("{defender:?} {energies:?} {spent:?}");
        assert_eq!(game.damage_counters(OPPONENT), taken, "{label}");
    }
}

/// 2 回目のワザは、1 回目でトラッシュしたあとのエネルギーで判定する。
#[test]
fn the_second_attack_uses_the_energy_left_by_the_first() {
    for (defender, energies, spent, first, second) in [
        (FEW, FIRES, FIRE_ENERGY, HIT, HIT),
        (SPECIAL, MIXED, SPECIAL_ENERGY, NONE, HIT),
    ] {
        let mut game = game(TWICE, &energies, defender);
        game.use_attack(0);
        spend(&mut game, spent);
        assert_eq!(game.waiting(), (YOU, DecisionKind::SecondAttack));
        assert_eq!(game.damage_counters(OPPONENT), first, "{defender:?}");
        reload(&mut game);
        game.use_attack(0);
        spend(&mut game, FIRE_ENERGY);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.damage_counters(OPPONENT), second, "{defender:?}");
    }
}
