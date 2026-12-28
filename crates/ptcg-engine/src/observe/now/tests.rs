//! 今の様子の見え方のテスト。カードは架空のもの。

use std::sync::Arc;

use super::*;
use crate::applied::Duration;
use crate::catalog::{
    AbilityLimit, CardCatalog, ContinuousEffect, FieldFilter, Passive, Position, Recipients,
    UseEffect, WeaknessModifier, Whose,
};
use crate::decision::{Choice, StepResult};
use crate::effect::{
    CardFilter, CardSource, CardZone, Destination, Effect, Expr, PlayerSpec, PokemonFilter,
    PokemonGroup, Purpose, Selection, SwitchReceiver, Target, Var,
};
use crate::observe::{Observation, PokemonView};
use crate::testing::{Game, OPPONENT, Scenario, Side, TestCatalog, TestPokemon, YOU, pokemon};

/// ワザは 0 番目が、手札を 2 枚選んで山札の下にもどし、相手のポケモンを 1 匹選んでダメカンをのせる。
/// 1 番目は何も起きない。
const MON: CardId = CardId(1);
/// 番に 1 回、山札を 1 枚引く特性を持つ。
const DRAWER: CardId = CardId(2);
/// 相手のポケモンの特性をなくす。
const NEGATOR: CardId = CardId(3);
const ENERGY: CardId = CardId(10);
const TOOL: CardId = CardId(11);
const SUPPORTER: CardId = CardId(12);
const V0: Var = Var(0);
const V1: Var = Var(1);

fn cards() -> Arc<dyn CardCatalog> {
    let opponents = Recipients::Field(FieldFilter::new(Whose::Opponent, Position::Any));
    let draw = Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(1),
    };
    TestCatalog::new()
        .add_pokemon(
            MON,
            TestPokemon::basic(EnergyType::Fire, 100)
                .weak_to(EnergyType::Water, 2)
                .retreat(1)
                .attack(&[EnergyType::Fire, EnergyType::Colorless], 0)
                .effect(put_back_and_hit())
                .attack(&[], 10),
        )
        .add_pokemon(
            DRAWER,
            TestPokemon::basic(EnergyType::Water, 60)
                .activated_ability(
                    "ドロー",
                    AbilityLimit::OncePerTurn,
                    UseEffect::new(draw.clone()),
                )
                .attack(&[], 10),
        )
        .add_pokemon(
            NEGATOR,
            TestPokemon::basic(EnergyType::Psychic, 60)
                .ability([Passive::new(opponents, ContinuousEffect::NegateAbilities)]),
        )
        .add_energy(ENERGY, EnergyType::Fire)
        .add_tool(
            TOOL,
            [Passive::new(Recipients::This, ContinuousEffect::MaxHp(30))],
        )
        .add_supporter(SUPPORTER, UseEffect::new(draw))
        .build()
}

fn put_back_and_hit() -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(2)),
            store: V0,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(2)),
            store: V1,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckBottom,
        },
        Effect::PlaceDamageCounters {
            target: Target::Chosen(V1),
            count: Expr::Const(1),
        },
    ])
}

fn side() -> Side {
    Side::new().deck([ENERGY; 6]).prizes([ENERGY; 6])
}

fn game() -> Game {
    Scenario::new(cards())
        .you(
            side()
                .active(pokemon(MON).energies([ENERGY, ENERGY]).counters(2))
                .bench(DRAWER)
                .hand([ENERGY, TOOL, SUPPORTER]),
        )
        .opponent(side().active(MON).bench(MON).bench(MON))
        .build()
}

fn own_active(seen: &Observation) -> &PokemonView {
    seen.player(YOU).active().unwrap()
}

fn idx(cards: &[CardView]) -> Vec<CardIdx> {
    cards.iter().map(|card| card.idx()).collect()
}

fn pick(game: &mut Game, choice: usize) -> CardIdx {
    let choice = game.decision().choices()[choice];
    let Choice::Card(card) = choice else {
        panic!("カードを選ぶ判断ではない");
    };
    game.apply(choice);
    card
}

/// 使っているワザは両者に見える。手札から選んだカードは、選んだ人にだけ見え、相手には数だけが見える。
#[test]
fn the_attack_being_resolved_shows_without_the_hidden_picks() {
    let mut game = game();
    assert!(game.state().observe(YOU).resolving().is_empty());
    let attacker = game.active(YOU).card();
    game.use_attack(0);
    let first = pick(&mut game, 0);
    game.decision();
    for viewer in PlayerId::ALL {
        let seen = game.state().observe(viewer);
        let [attack] = seen.resolving() else {
            panic!("解決中の効果は 1 つ")
        };
        assert_eq!(attack.source(), Some(EffectSource::Attack(MON)));
        assert_eq!(attack.card().map(CardView::idx), Some(attacker));
        assert_eq!(attack.attack(), Some(AttackIndex(0)));
        assert_eq!(attack.user(), YOU);
        assert_eq!(attack.held(), []);
        let picked = seen.picked().unwrap();
        assert_eq!((picked.player(), picked.count()), (YOU, 1));
        let expected = if viewer == YOU {
            vec![first]
        } else {
            Vec::new()
        };
        assert_eq!(idx(picked.cards()), expected);
    }
    let second = pick(&mut game, 0);
    // 場のポケモンを選ぶ間は、選んだものも両者に見える。手札から選び終えた 2 枚は、まだ相手に見えない。
    let hit = pick(&mut game, 1);
    game.decision();
    for viewer in PlayerId::ALL {
        let seen = game.state().observe(viewer);
        assert_eq!(idx(seen.picked().unwrap().cards()), [hit]);
        let mut held = vec![first, second];
        held.sort_unstable();
        let expected = if viewer == YOU { held } else { Vec::new() };
        assert_eq!(idx(seen.resolving()[0].held()), expected);
    }
    pick(&mut game, 0);
    game.decision();
    let seen = game.state().observe(OPPONENT);
    assert!(seen.resolving().is_empty() && seen.picked().is_none());
}

#[test]
fn what_happened_this_turn_is_seen_by_both_players() {
    let mut game = game();
    let active = game.active(YOU).card();
    let drawer = game.bench(YOU, 0).card();
    game.decision();
    let nothing = own_active(&game.state().observe(OPPONENT)).this_turn();
    assert!(!nothing.healed() && !nothing.moved_from_bench());
    assert!(!nothing.tool_attached_from_hand());
    game.apply(Choice::AttachTool {
        tool: game.in_hand(YOU, TOOL),
        to: active,
    });
    game.decision();
    game.apply(Choice::UseAbility {
        pokemon: drawer,
        ability: AbilityIndex(0),
    });
    game.decision();
    game.resolve(Effect::seq([
        Effect::Heal {
            target: Target::This,
            amount: Expr::Const(10),
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
    ]));
    game.decision();
    for viewer in PlayerId::ALL {
        let seen = game.state().observe(viewer);
        let turn = own_active(&seen).this_turn();
        assert!(turn.healed() && turn.tool_attached_from_hand() && !turn.moved_from_bench());
        let [used] = seen.player(YOU).used_abilities() else {
            panic!("使った特性は 1 つ")
        };
        assert_eq!((used.card(), used.ability()), (DRAWER, AbilityIndex(0)));
        assert_eq!(used.pokemon(), Some(drawer));
        assert_eq!(seen.player(OPPONENT).used_abilities(), []);
        assert_eq!(seen.player(YOU).last_attack(), None);
    }
    pick(&mut game, 0);
    // 入れ替えて出たポケモンだけが、ベンチから出たことになる。
    game.resolve(Effect::seq([
        Effect::CollectPokemon {
            target: Target::Bench(PlayerSpec::You),
            store: V0,
        },
        Effect::Switch {
            player: PlayerSpec::You,
            with: V0,
            receiver: SwitchReceiver::Benched,
        },
    ]));
    game.decision();
    let seen = game.state().observe(OPPONENT);
    assert!(own_active(&seen).this_turn().moved_from_bench());
    let turn = game.state().turn().unwrap().number();
    game.use_attack(0);
    game.decision();
    let seen = game.state().observe(OPPONENT);
    let last = seen.player(YOU).last_attack().unwrap();
    assert_eq!((last.turn(), last.card()), (turn, DRAWER));
    assert_eq!(
        (last.attack(), last.pokemon()),
        (AttackIndex(0), Some(drawer))
    );
    // 次の番には消える。最後のワザは残る。
    assert_eq!(seen.player(YOU).used_abilities(), []);
    assert!(!own_active(&seen).this_turn().moved_from_bench());
}

#[test]
fn stats_reflect_the_effects_in_play() {
    let mut game = game();
    game.decision();
    let stats = |game: &Game| {
        let seen = game.state().observe(OPPONENT);
        own_active(&seen).stats().unwrap().clone()
    };
    let before = stats(&game);
    assert_eq!(before.max_hp(), Some(Hp(100)));
    assert_eq!(before.types(), [EnergyType::Fire]);
    let weakness = before.weakness().unwrap();
    assert_eq!(weakness.energy_type, EnergyType::Water);
    assert_eq!(weakness.modifier, WeaknessModifier::Times(2));
    assert_eq!(before.resistance(), None);
    assert_eq!(before.retreat_cost(), Some(RetreatCost(1)));
    assert_eq!(before.attack_costs(), [2, 0]);
    assert!(!before.abilities_active() && before.tools_active());

    game.apply(Choice::AttachTool {
        tool: game.in_hand(YOU, TOOL),
        to: game.active(YOU).card(),
    });
    let apply = |effect| Effect::ApplyContinuous {
        target: Target::This,
        effect,
        duration: Duration::ThisTurn,
    };
    game.decision();
    game.resolve(Effect::seq([
        apply(ContinuousEffect::AddType(EnergyType::Water)),
        apply(ContinuousEffect::NoWeakness),
        apply(ContinuousEffect::RetreatCost(2)),
        apply(ContinuousEffect::AttackCost(1)),
    ]));
    game.decision();
    let after = stats(&game);
    assert_eq!(after.max_hp(), Some(Hp(130)));
    assert_eq!(after.types(), [EnergyType::Fire, EnergyType::Water]);
    assert_eq!(after.weakness(), None);
    assert_eq!(after.retreat_cost(), Some(RetreatCost(3)));
    assert_eq!(after.attack_costs(), [3, 1]);

    // 減らす効果は【無】だけを減らし、なくす効果は 0 にする。どちらも、ワザを使うときの計算と同じ。
    for (effect, expected) in [
        (ContinuousEffect::AttackCost(-9), [1, 0]),
        (ContinuousEffect::NoAttackCost, [0, 0]),
    ] {
        game.resolve(apply(effect));
        game.decision();
        assert_eq!(stats(&game).attack_costs(), expected);
        let active = game.active(YOU).card();
        let derived = game.state().derived().pokemon(active).unwrap().clone();
        let printed = [EnergyType::Fire, EnergyType::Colorless];
        let cost = derived.attack_cost(
            Some(crate::ids::AttackIndex(0)),
            0,
            &printed,
            crate::derived::CostBasis::Printed,
        );
        let count = cost.typed.len() + usize::from(cost.colorless);
        assert_eq!(count, usize::from(expected[0]));
    }
}

#[test]
fn a_negated_ability_is_not_active() {
    for (rival, active) in [(MON, true), (NEGATOR, false)] {
        let mut game = Scenario::new(cards())
            .you(side().active(DRAWER))
            .opponent(side().active(rival))
            .build();
        game.decision();
        let seen = game.state().observe(YOU);
        assert_eq!(
            own_active(&seen).stats().unwrap().abilities_active(),
            active
        );
    }
}

/// 準備の間は、相手の裏向きのポケモンの特性が分からないように、値を出さない。
#[test]
fn there_are_no_stats_during_setup() {
    let deck = vec![NEGATOR; 60];
    let mut state = GameState::new(cards(), [deck.clone(), deck], [1; 32]).unwrap();
    let mut placed = 0;
    while let StepResult::Decision(decision) = state.step() {
        if !state.in_setup() {
            break;
        }
        for viewer in PlayerId::ALL {
            let seen = state.observe(viewer);
            for player in PlayerId::ALL {
                let active = seen.player(player).active();
                placed += active.into_iter().count();
                assert!(active.is_none_or(|pokemon| pokemon.stats().is_none()));
            }
        }
        state.apply(decision.choices()[0]).unwrap();
    }
    assert!(placed > 0);
}

/// 効果を使ったカードが山札にもどって切られると、何のカードかだけが分かり、どこにあるかは出さない。
#[test]
fn the_place_of_a_source_that_was_shuffled_away_is_not_told() {
    let mut game = game();
    game.decision();
    let back = Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckTop,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
        Effect::ChoosePokemon {
            chooser: PlayerSpec::Opponent,
            from: PokemonGroup::Bench(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
    ]);
    game.resolve(back);
    game.decision();
    for viewer in PlayerId::ALL {
        let seen = game.state().observe(viewer);
        let [effect] = seen.resolving() else {
            panic!("解決中の効果は 1 つ")
        };
        assert_eq!(effect.source(), Some(EffectSource::Attack(MON)));
        assert_eq!(effect.card(), None);
    }
    // 持ち主だけが場所を知ったときは、持ち主にだけ出す。
    let source = game.state().frames().find_map(|frame| {
        let Frame::Effect(effect) = frame else {
            return None;
        };
        Some(effect.origin().card())
    });
    let source = source.unwrap();
    game.state_mut().reveal(source, YOU).unwrap();
    let place = |viewer| {
        let seen = game.state().observe(viewer);
        seen.resolving()[0].card().map(CardView::idx)
    };
    assert_eq!((place(YOU), place(OPPONENT)), (Some(source), None));
}

/// 効果の途中に別の効果を解決するときは、内側の効果が先に並ぶ。
#[test]
fn the_innermost_effect_comes_first() {
    let mut game = game();
    game.use_attack(0);
    game.decision();
    // ワザの途中に、選ぶ効果を 2 回割り込ませる。
    for _ in 0..2 {
        game.resolve(Effect::Optional {
            chooser: PlayerSpec::Opponent,
            effect: Box::new(Effect::seq([])),
        });
        game.decision();
    }
    let seen = game.state().observe(YOU);
    let attacks: Vec<_> = seen.resolving().iter().map(ResolvingView::attack).collect();
    assert_eq!(attacks, [None, None, Some(AttackIndex(0))]);
}

/// 選ぶ人には、選んだものがどうなるかと、のせるダメカンの残りの数が見える。相手には、伏せて選んだものの
/// 使いみちを、行うまで知らせない。
#[test]
fn only_the_chooser_sees_what_a_choice_is_for() {
    let mut game = game();
    game.decision();
    assert_eq!(game.state().observe(YOU).purpose(), None);
    game.use_attack(0);
    let expected = [
        (Purpose::ToDeckBottom, None, None),
        (Purpose::ToDeckBottom, None, None),
        (Purpose::PlaceDamageCounters, Some(1), Some(2)),
        (Purpose::PlaceDamageCounters, Some(1), Some(1)),
    ];
    for (purpose, amount, remaining) in expected {
        game.decision();
        let seen = game.state().observe(YOU);
        let seen = seen.purpose().unwrap();
        let [used] = seen.uses() else {
            panic!("使いみちは 1 つ")
        };
        assert_eq!((used.purpose(), used.amount()), (purpose, amount));
        assert_eq!(seen.remaining(), remaining);
        assert_eq!(game.state().observe(OPPONENT).purpose(), None);
        pick(&mut game, 0);
    }
}

/// ワザの部分をまたいだ使いみちと、くり返しの中の残りの数、個数で選ぶエネルギーの残りの数。
#[test]
fn purposes_follow_the_later_parts_and_the_remaining_repeats() {
    let mut game = game();
    game.resolve(Effect::seq([
        Effect::distribute_damage_counters(
            PokemonGroup::Bench(PlayerSpec::Opponent),
            Expr::Const(3),
            V0,
        ),
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Attached(Target::Active(PlayerSpec::You)),
            filter: CardFilter::Any,
            selection: Selection::Units(Expr::Const(2)),
            store: V1,
        },
        Effect::AttachEnergy {
            cards: V1,
            to: Target::Bench(PlayerSpec::You),
        },
    ]));
    let expected = [
        (Purpose::PlaceDamageCounters, 3),
        (Purpose::PlaceDamageCounters, 2),
        (Purpose::PlaceDamageCounters, 1),
        (Purpose::MoveEnergy, 2),
        (Purpose::MoveEnergy, 1),
    ];
    for (purpose, remaining) in expected {
        game.decision();
        let seen = game.state().observe(YOU);
        let seen = seen.purpose().unwrap();
        assert_eq!(seen.uses()[0].purpose(), purpose);
        assert_eq!(seen.remaining(), Some(remaining));
        pick(&mut game, 0);
    }
}

/// ダメージの前に選んだ枚数で、あとの部分のダメージが決まることも分かる。
#[test]
fn the_damage_of_an_attack_counts_as_a_use() {
    let discard = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Attached(Target::This),
            filter: CardFilter::Any,
            selection: Selection::AnyNumber,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Discard,
        },
    ]);
    let mon = TestPokemon::basic(EnergyType::Fire, 100)
        .attack(&[], 0)
        .before_damage(discard)
        .damage([crate::damage::DamageSpec {
            base: Expr::Count(V0),
            ..crate::damage::DamageSpec::to_opponent_active(0)
        }]);
    let catalog = TestCatalog::new().add_pokemon(MON, mon);
    let catalog = catalog.add_energy(ENERGY, EnergyType::Fire).build();
    let own = side().active(pokemon(MON).energies([ENERGY]));
    let scenario = Scenario::new(catalog).you(own);
    let mut game = scenario.opponent(side().active(MON)).build();
    game.use_attack(0);
    game.decision();
    let seen = game.state().observe(YOU);
    let uses = seen.purpose().unwrap().uses().iter();
    let uses: Vec<Purpose> = uses.map(|used| used.purpose()).collect();
    assert_eq!(uses, [Purpose::Discard, Purpose::Amount]);
}
