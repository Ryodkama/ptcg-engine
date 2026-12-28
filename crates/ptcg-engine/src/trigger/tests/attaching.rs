//! エネルギーをつけたときの効果と、つけたときに使える特性の順番のテスト（#217）。

use super::*;
use crate::effect::EvolveTiming;

/// エネルギーをつけたとき、1 回使える：山札の [`GROWN`] に進化する。
const SPROUT: CardId = CardId(70);
const GROWN: CardId = CardId(71);
/// 手札からつけたとき、そのポケモンのダメカンを 3 個とり、山札を 1 枚引く特殊エネルギー。
const HEALING: CardId = CardId(72);
/// 相手が手札からエネルギーをつけるたび、そのポケモンにダメカンを 1 個のせる。
const TOLL: CardId = CardId(73);
/// 自分の手札からエネルギーをつけるたび、そのポケモンにダメカンを 2 個のせる。
const OWN_TOLL: CardId = CardId(74);
/// おたがいのプレイヤーが手札からエネルギーをつけるたび、そのポケモンにダメカンを 1 個のせるスタジアム。
const TOLL_FIELD: CardId = CardId(76);
/// 手札のエネルギーを、自分のベンチポケモンにつけるワザを持つ。
const CHEER: CardId = CardId(75);

fn evolve_from_deck() -> Effect {
    let deck = CardSource::Zone {
        player: PlayerSpec::You,
        zone: CardZone::Deck,
    };
    Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: Var(0),
        },
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: deck,
            filter: CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime),
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(1),
        },
        Effect::Evolve {
            card: Var(1),
            pokemon: Var(0),
        },
    ])
}

fn game(you: Side, opponent: Side) -> Game {
    let basic = || TestPokemon::basic(EnergyType::Colorless, 100);
    let on_event = |count| Effect::PlaceDamageCounters {
        target: Target::EventPokemon,
        count: Expr::Const(count),
    };
    let toll = |whose| TriggerWhen::EnergyAttachedFromHand(TriggerPokemon::Field(whose));
    let mut healing = SpecialEnergyDef::new(Provides::Type(EnergyType::Colorless), 1);
    healing.triggers.push(Trigger {
        when: TriggerWhen::AttachedFromHand(AttachedTo::Any),
        effect: Effect::seq([
            Effect::Heal {
                target: Target::This,
                amount: Expr::Const(30),
            },
            Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(1),
            },
        ]),
    });
    let hand = CardSource::Zone {
        player: PlayerSpec::You,
        zone: CardZone::Hand,
    };
    let cheer = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: hand,
            filter: CardFilter::BasicEnergy,
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(0),
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: Var(1),
        },
        Effect::AttachEnergy {
            cards: Var(0),
            to: Target::Chosen(Var(1)),
        },
    ]);
    let cards = TestCatalog::new()
        .add_pokemon(PLAIN, basic())
        .add_pokemon(
            SPROUT,
            basic().declared(DeclaredWhen::EnergyAttached, evolve_from_deck()),
        )
        .add_pokemon(GROWN, basic().evolves_from(Stage::Stage1, SPROUT))
        .add_pokemon(TOLL, basic().trigger(toll(Whose::Opponent), on_event(1)))
        .add_pokemon(OWN_TOLL, basic().trigger(toll(Whose::Own), on_event(2)))
        .add_pokemon(CHEER, basic().attack(&[], 0).effect(cheer))
        .add_energy(ENERGY, EnergyType::Fire)
        .add_special_energy_def(HEALING, healing)
        .add_stadium_trigger(TOLL_FIELD, toll(Whose::Both), on_event(1))
        .build();
    let fill = |side: Side| side.prizes([PLAIN; 3]).deck([PLAIN, GROWN, PLAIN]);
    let scenario = Scenario::new(cards).turn(3).you(fill(you));
    scenario.opponent(fill(opponent)).build()
}

fn attach_to_active(game: &mut Game, id: CardId) -> CardIdx {
    let energy = game.in_hand(YOU, id);
    let to = game.active(YOU).card();
    game.apply(Choice::Attach { energy, to });
    energy
}

/// つけたポケモンの特性を使う行動。
fn ability(game: &Game) -> Choice {
    Choice::UseAbility {
        pokemon: game.active(YOU).card(),
        ability: AbilityIndex(0),
    }
}

const TIMING: TriggerTiming = TriggerTiming::OnAttachEnergy;

/// 先に特性で進化させると、そのポケモンへの効果は何もしない（公式 Q&A のポポッコ「ソーラーしんか」と
/// メディカルエネルギー）。ポケモンに関係しない効果は行う（同じくキャプチャーエネルギーは、できないと書かれて
/// いない）。
#[test]
fn the_ability_and_the_energy_are_used_in_either_order() {
    for ability_first in [true, false] {
        let you = Side::new().active(pokemon(SPROUT).counters(4));
        let mut game = game(you.hand([HEALING]), Side::new().active(PLAIN));
        let energy = attach_to_active(&mut game, HEALING);
        let used = ability(&game);
        assert_eq!(
            order_decision(&mut game, YOU, TIMING),
            [Choice::Card(energy), used]
        );
        if ability_first {
            game.apply(used);
            let grown = game.decision().choices()[0];
            game.apply(grown);
        } else {
            game.apply(Choice::Card(energy));
            assert_main(&mut game);
            assert_eq!(game.damage_counters(YOU), DamageCounters(1));
            // エネルギーの効果のあとでも使える。
            assert_eq!(declared_choices_offered(&mut game), [used]);
            game.apply(used);
            let grown = game.decision().choices()[0];
            game.apply(grown);
        }
        assert_main(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), GROWN);
        let left = if ability_first { 4 } else { 1 };
        assert_eq!(game.damage_counters(YOU), DamageCounters(left));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 1);
    }
}

/// 相手の特性とも順番を選べる（公式 Q&A のパッチルドン「かじかむうず」とポポッコ、ゲンガー「むしばむのろい」と
/// イーブイ）。効果が 2 つ以上なら、その間でも使える。
#[test]
fn the_ability_is_used_between_two_effects() {
    for used_after in 0..=2 {
        let you = Side::new().active(SPROUT).bench(OWN_TOLL).hand([ENERGY]);
        let mut game = game(you, Side::new().active(TOLL));
        attach_to_active(&mut game, ENERGY);
        let used = ability(&game);
        for _ in 0..used_after {
            let first = game.decision().choices()[0];
            assert!(matches!(first, Choice::Card(_)));
            game.apply(first);
        }
        assert!(game.decision().choices().contains(&used));
        game.apply(used);
        let grown = game.decision().choices()[0];
        game.apply(grown);
        while game.waiting().1 == (DecisionKind::TriggerOrder { timing: TIMING }) {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_main(&mut game);
        // 並びは、番のプレイヤーのものが先。
        let left = [0, 2, 3][used_after];
        assert_eq!(game.damage_counters(YOU), DamageCounters(left));
    }
}

/// 順番を待つ間に保存しても、同じように続く。
#[test]
fn saving_after_evolving_keeps_the_lost_pokemon_lost() {
    let you = Side::new().active(SPROUT).bench(OWN_TOLL).hand([ENERGY]);
    let mut game = game(you, Side::new().active(TOLL));
    attach_to_active(&mut game, ENERGY);
    let used = ability(&game);
    game.apply(used);
    let grown = game.decision().choices()[0];
    game.apply(grown);
    assert_eq!(order_decision(&mut game, YOU, TIMING).len(), 2);
    let saved = serde_json::to_value(game.state()).unwrap();
    *game.state_mut() = GameState::restore(saved, game.catalog()).unwrap();
    let first = game.decision().choices()[0];
    game.apply(first);
    assert_main(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
}

/// ワザの効果で手札からつけたときも使える（公式 Q&A のイーブイ「おうえん」とメテノ「ぶっとびメテオ」）。
#[test]
fn an_attack_that_attaches_from_the_hand_lets_the_ability_be_used() {
    let you = Side::new().active(CHEER).bench(SPROUT).hand([ENERGY]);
    let mut game = game(you, Side::new().active(PLAIN));
    game.use_attack(0);
    while matches!(game.waiting().1, DecisionKind::EffectChoice { .. }) {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(game.waiting(), (YOU, DecisionKind::DeclaredAbility));
    let used = declared_choices_offered(&mut game)[0];
    game.apply(used);
    let grown = game.decision().choices()[0];
    game.apply(grown);
    game.decision();
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), GROWN);
}

/// スタジアムの「手札からエネルギーをつけるたび」は、どちらのプレイヤーがつけても、効果でつけても、1 枚ごとに
/// 働く。
#[test]
fn a_stadium_reacts_to_energy_from_either_hand() {
    let you = Side::new().active(PLAIN).hand([ENERGY]).stadium(TOLL_FIELD);
    let mut manual = game(you, Side::new().active(PLAIN).hand([ENERGY]));
    attach_to_active(&mut manual, ENERGY);
    manual.decision();
    assert_eq!(manual.damage_counters(YOU).0, 1);
    manual.end_turn();
    let to = manual.active(OPPONENT).card();
    manual.decision();
    let energy = manual.in_hand(OPPONENT, ENERGY);
    manual.apply(Choice::Attach { energy, to });
    manual.decision();
    assert_eq!(manual.damage_counters(OPPONENT).0, 1);
    assert_eq!(manual.damage_counters(YOU).0, 1);

    let you = Side::new().active(CHEER).bench(PLAIN).hand([ENERGY]);
    let you = you.stadium(TOLL_FIELD);
    let mut by_effect = game(you, Side::new().active(PLAIN));
    let energy = by_effect.in_hand(YOU, ENERGY);
    let benched = by_effect.bench(YOU, 0).card();
    by_effect.use_attack(0);
    by_effect.choose(energy);
    by_effect.choose(benched);
    by_effect.decision();
    assert_eq!(by_effect.bench(YOU, 0).damage_counters().0, 1);
}
