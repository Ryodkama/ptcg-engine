//! 手札をオモテを見ずに選ぶ、どうぐとスタジアムをトラッシュする、特殊状態を回復する命令と、場のカードを
//! 数える式のテスト。

use super::*;
use crate::catalog::{CardLabel, ContinuousEffect, PokemonTag, Provides};
use crate::condition::SpecialCondition;
use crate::damage::DamageCounters;
use crate::ids::OwnerId;
use crate::testing::{OPPONENT, pokemon};

const TOOL: CardId = CardId(21);
const STADIUM: CardId = CardId(22);
/// すべてのタイプとして働く特殊エネルギー。
const RAINBOW: CardId = CardId(23);
/// 「ポケモンex」のたねポケモン。
const EX: CardId = CardId(24);

const OPP: PlayerSpec = PlayerSpec::Opponent;

/// 自分の盤面 `you` と相手の盤面 `opponent` で、`effect` を解決し始めた対戦。
fn resolving_against(you: Side, opponent: Side, effect: Effect) -> Game {
    let cards = catalog()
        .add_tool(TOOL, [])
        .add_stadium(STADIUM, [])
        .add_special_energy(RAINBOW, Provides::AllTypes, 1)
        .add_pokemon(
            EX,
            TestPokemon::basic(EnergyType::Water, 200).tags([PokemonTag::Ex, PokemonTag::RuleBox]),
        )
        .build();
    let mut game = Scenario::new(cards)
        .you(you.prizes([OTHER]))
        .opponent(opponent.prizes([OTHER]))
        .build();
    game.resolve(effect);
    game
}

fn discard(cards: Var) -> Effect {
    Effect::MoveCards {
        cards,
        to: Destination::Discard,
    }
}

fn collect(from: CardSource) -> Effect {
    Effect::CollectCards {
        from,
        filter: CardFilter::Any,
        store: V0,
    }
}

/// 式 `count` の値だけ、相手のバトルポケモンにダメカンをのせたときの数。
fn counted(you: Side, opponent: Side, count: Expr) -> u16 {
    let effect = Effect::PlaceDamageCounters {
        target: Target::Active(OPP),
        count,
    };
    let mut game = resolving_against(you, opponent, effect);
    assert_resolved(&mut game);
    game.damage_counters(OPPONENT).0
}

fn holds(you: Side, opponent: Side, cond: Cond) -> bool {
    match counted(you, opponent, Expr::Holds(Box::new(cond))) {
        0 => false,
        1 => true,
        other => panic!("条件の式が {other} になった"),
    }
}

/// 効果文「相手の手札からオモテを見ないで1枚選び、トラッシュする。」。選ばせず、選ぶ前に手札を見せない。
/// C++ 版（`randomSelect`）と同じく乱数で選ぶ。
#[test]
fn unseen_cards_are_picked_at_random_without_a_choice() {
    let hand = [MON, OTHER, EVOLVED, FILLER];
    let mut picked = Vec::new();
    for seed in 0..16 {
        let effect = Effect::seq([
            Effect::PickUnseen {
                player: OPP,
                count: Expr::Const(1),
                store: V0,
            },
            discard(V0),
        ]);
        let mut game = Scenario::new(cards())
            .you(Side::new().active(MON).prizes([OTHER]))
            .opponent(Side::new().active(MON).hand(hand).prizes([OTHER]))
            .seed([seed; 32])
            .build();
        game.resolve(effect);
        assert_resolved(&mut game);
        let discarded = game.ids(OPPONENT, Zone::Discard);
        assert_eq!(discarded.len(), 1);
        assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 3);
        // 残った手札は、選んだ側に見えないまま。
        for &card in game.state().zones(OPPONENT).hand() {
            assert!(!game.state().card(card).unwrap().is_known_by(YOU));
        }
        picked.extend(discarded);
    }
    picked.sort_unstable();
    picked.dedup();
    assert!(picked.len() > 1, "いつも同じカードを選んでいる");
}

/// 上級ガイド p.17：手札が足りなければ、あるだけ選ぶ。1 枚も無ければ「その後」を行わない（p.61）。
#[test]
fn unseen_cards_are_limited_by_the_hand() {
    let effect = || {
        Effect::seq([
            Effect::PickUnseen {
                player: OPP,
                count: Expr::Const(2),
                store: V0,
            },
            discard(V0),
        ])
        .and_then(counters_on_opponent(1))
    };
    let you = || Side::new().active(MON);
    let mut game = resolving_against(you(), Side::new().active(MON).hand([OTHER]), effect());
    assert_resolved(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [OTHER]);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));

    let mut game = resolving_against(you(), Side::new().active(MON), effect());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(0));
}

/// 効果文「場に出ているスタジアムをトラッシュする。」。どちらが出したものでも、持ち主のトラッシュへ移す。
/// 無ければ何も行わない。
#[test]
fn the_stadium_goes_to_its_owners_discard() {
    let effect = || {
        Effect::seq([collect(CardSource::Stadium), discard(V0)]).and_then(counters_on_opponent(1))
    };
    let side = || Side::new().active(MON);
    for (you, opponent, owner) in [
        (side().stadium(STADIUM), side(), Some(YOU)),
        (side(), side().stadium(STADIUM), Some(OPPONENT)),
        (side(), side(), None),
    ] {
        let mut game = resolving_against(you, opponent, effect());
        assert_resolved(&mut game);
        for player in [YOU, OPPONENT] {
            assert_eq!(game.state().zones(player).stadium(), None);
            let expected: &[CardId] = if owner == Some(player) {
                &[STADIUM]
            } else {
                &[]
            };
            assert_eq!(game.ids(player, Zone::Discard), expected);
        }
        let done = u16::from(owner.is_some());
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(done));
    }
}

/// 効果文「相手のバトルポケモンについている「ポケモンのどうぐ」をトラッシュする。」。エネルギーと、
/// ほかのポケモンのどうぐは残る。
#[test]
fn only_the_targets_tools_are_discarded() {
    let mut game = resolving_against(
        Side::new().active(pokemon(MON).tools([TOOL])),
        Side::new()
            .active(pokemon(MON).tools([TOOL]).energies([FIRE_ENERGY]))
            .bench(pokemon(OTHER).tools([TOOL])),
        Effect::seq([collect(CardSource::Tools(Target::Active(OPP))), discard(V0)]),
    );
    assert_resolved(&mut game);
    assert!(game.active(OPPONENT).tools().is_empty());
    assert_eq!(game.active(OPPONENT).energies().len(), 1);
    assert_eq!(game.bench(OPPONENT, 0).tools().len(), 1);
    assert_eq!(game.active(YOU).tools().len(), 1);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [TOOL]);
}

/// どうぐは、トラッシュのほかへも動かせる。
#[test]
fn tools_can_return_to_the_hand() {
    let mut game = resolving_against(
        Side::new().active(pokemon(MON).tools([TOOL])),
        Side::new().active(MON),
        Effect::seq([
            collect(CardSource::Tools(Target::This)),
            Effect::MoveCards {
                cards: V0,
                to: Destination::Hand,
            },
        ]),
    );
    assert_resolved(&mut game);
    assert!(game.active(YOU).tools().is_empty());
    assert_eq!(game.ids(YOU, Zone::Hand), [TOOL]);
}

/// 効果文「このポケモンの特殊状態を、すべて回復する。」。重なっている特殊状態もすべて回復する。
#[test]
fn recovering_removes_every_condition() {
    let sick = pokemon(MON)
        .condition(SpecialCondition::Poisoned)
        .condition(SpecialCondition::Burned)
        .condition(SpecialCondition::Confused);
    let mut game = resolving_against(
        Side::new().active(sick),
        Side::new().active(pokemon(MON).condition(SpecialCondition::Poisoned)),
        Effect::RecoverConditions {
            target: Target::This,
        }
        .and_then(counters_on_opponent(1)),
    );
    assert_resolved(&mut game);
    assert!(game.active(YOU).conditions().is_empty());
    assert!(!game.active(OPPONENT).conditions().is_empty());
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
    let recovered = events(&mut game, |event| {
        if let Event::ConditionRecovered { condition, .. } = event {
            Some(condition)
        } else {
            None
        }
    });
    assert_eq!(
        recovered,
        [
            SpecialCondition::Poisoned,
            SpecialCondition::Burned,
            SpecialCondition::Confused
        ]
    );
}

/// 付いているどうぐ、場のスタジアム、トラッシュのカードを数える。
#[test]
fn cards_in_a_source_are_counted() {
    let count = |from, filter| Expr::CardsMatching { from, filter };
    let you = || {
        Side::new()
            .active(pokemon(MON).tools([TOOL]))
            .bench(pokemon(OTHER).tools([TOOL]))
            .discard([MON, OTHER, FIRE_ENERGY, WATER_ENERGY])
    };
    let opponent = || Side::new().active(MON).stadium(STADIUM);
    let discard = |player| CardSource::Zone {
        player,
        zone: CardZone::Discard,
    };
    let cases = [
        (
            count(
                CardSource::Tools(Target::Field(PlayerSpec::You)),
                CardFilter::Any,
            ),
            2,
        ),
        (count(CardSource::Tools(Target::This), CardFilter::Any), 1),
        (
            count(CardSource::Tools(Target::Active(OPP)), CardFilter::Any),
            0,
        ),
        (count(CardSource::Stadium, CardFilter::Any), 1),
        (
            count(
                discard(PlayerSpec::You),
                CardFilter::PokemonOfType(EnergyType::Fire),
            ),
            1,
        ),
        (count(discard(PlayerSpec::You), CardFilter::BasicEnergy), 2),
        (count(discard(OPP), CardFilter::Any), 0),
    ];
    for (expr, expected) in cases {
        assert_eq!(
            counted(you(), opponent(), expr.clone()),
            expected,
            "{expr:?}"
        );
    }
}

/// 上級ガイド p.43：「炎エネルギー」には、すべてのタイプとして働くエネルギーも含む。
#[test]
fn typed_energy_includes_all_type_energies() {
    let you = || Side::new().active(pokemon(MON).energies([FIRE_ENERGY, WATER_ENERGY, RAINBOW]));
    let count = |filter| Expr::CardsMatching {
        from: CardSource::Attached(Target::This),
        filter,
    };
    for (filter, expected) in [
        (CardFilter::EnergyOf(EnergyType::Fire), 2),
        (CardFilter::EnergyOf(EnergyType::Grass), 1),
        (CardFilter::BasicEnergyOf(EnergyType::Fire), 1),
    ] {
        let found = counted(you(), Side::new().active(MON), count(filter.clone()));
        assert_eq!(found, expected, "{filter:?}");
    }
}

/// にげるためのエネルギーの数は、増減する効果を反映する（上級ガイド p.45〜47）。
#[test]
fn retreat_cost_reflects_effects() {
    let cost = || Effect::PlaceDamageCounters {
        target: Target::Active(OPP),
        count: Expr::RetreatCost(Target::This),
    };
    // MON のにげるためのエネルギーは 3 個。
    let mut game = resolving(Side::new().active(MON), cost());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));

    let reduced = Effect::seq([
        Effect::ApplyContinuous {
            target: Target::This,
            effect: ContinuousEffect::RetreatCost(-2),
            duration: crate::applied::Duration::ThisTurn,
        },
        cost(),
    ]);
    let mut game = resolving(Side::new().active(MON), reduced);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(1));
}

/// 効果文「相手のバトルポケモンが特殊状態なら」「どくなら」。
#[test]
fn special_condition_is_a_condition() {
    let opponent = || {
        Side::new()
            .active(pokemon(MON).condition(SpecialCondition::Poisoned))
            .bench(OTHER)
    };
    let you = || Side::new().active(MON);
    let is = |target, condition| Cond::InCondition(target, condition);
    for (cond, expected) in [
        (is(Target::Active(OPP), None), true),
        (
            is(Target::Active(OPP), Some(SpecialCondition::Poisoned)),
            true,
        ),
        (
            is(Target::Active(OPP), Some(SpecialCondition::Burned)),
            false,
        ),
        (is(Target::This, None), false),
    ] {
        assert_eq!(holds(you(), opponent(), cond.clone()), expected, "{cond:?}");
    }
    for condition in [
        SpecialCondition::Asleep,
        SpecialCondition::Burned,
        SpecialCondition::Confused,
        SpecialCondition::Paralyzed,
    ] {
        let opponent = Side::new().active(pokemon(MON).condition(condition));
        assert!(
            holds(you(), opponent, is(Target::Active(OPP), None)),
            "{condition:?}"
        );
    }
}

/// 「ポケモンex」「1進化ポケモン」「たねポケモン」は、いちばん上のカードで決める。
#[test]
fn tag_and_stage_filters_look_at_the_top_card() {
    let is = |filter| Cond::has_pokemon(PokemonGroup::Active(OPP), filter);
    for (active, ex, stage) in [
        (EX, true, Stage::Basic),
        (MON, false, Stage::Basic),
        (EVOLVED, false, Stage::Stage1),
    ] {
        let check = |filter| {
            holds(
                Side::new().active(MON),
                Side::new().active(active).bench(EX),
                is(filter),
            )
        };
        assert_eq!(
            check(PokemonFilter::WithTag(PokemonTag::Ex)),
            ex,
            "{active:?}"
        );
        for wanted in [Stage::Basic, Stage::Stage1, Stage::Stage2] {
            assert_eq!(
                check(PokemonFilter::OfStage(wanted)),
                wanted == stage,
                "{active:?}"
            );
        }
    }
}

/// 「ロケット団のポケモン」「「古代」のポケモン」を、山札、手札、トラッシュ、場のどこでも同じ区分で
/// 絞り込む。
#[test]
fn owner_and_label_filters_work_in_every_zone() {
    const ROCKET_MON: CardId = CardId(25);
    const ANCIENT_MON: CardId = CardId(26);
    const ROCKET: OwnerId = OwnerId(0);
    let count = |count: Expr| {
        let mon = || TestPokemon::basic(EnergyType::Water, 200);
        let ancient = mon().tags([PokemonTag::Ancient]).owned_by(OwnerId(1));
        let cards = catalog()
            .add_pokemon(ROCKET_MON, mon().owned_by(ROCKET))
            .add_pokemon(ANCIENT_MON, ancient)
            .add_tool(TOOL, [])
            .label(TOOL, CardLabel::Ancient)
            .build();
        let all = [ROCKET_MON, ANCIENT_MON, OTHER, WATER_ENERGY, TOOL];
        let you = Side::new()
            .active(ROCKET_MON)
            .bench(ANCIENT_MON)
            .bench(OTHER)
            .deck(all)
            .hand(all)
            .discard(all);
        let mut game = Scenario::new(cards)
            .you(you.prizes([OTHER]))
            .opponent(Side::new().active(MON).prizes([OTHER]))
            .build();
        game.resolve(Effect::PlaceDamageCounters {
            target: Target::Active(OPP),
            count,
        });
        assert_resolved(&mut game);
        game.damage_counters(OPPONENT).0
    };
    // 「「古代」のカード」はトレーナーズも含む
    for (label, expected) in [(CardLabel::Ancient, 2), (CardLabel::Future, 0)] {
        let cards = Expr::CardsMatching {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::WithLabel(label),
        };
        assert_eq!(count(cards), expected, "{label:?}");
    }
    for (tag, expected) in [
        (PokemonTag::OwnedBy(ROCKET), 1),
        (PokemonTag::OwnedBy(OwnerId(1)), 1),
        (PokemonTag::OwnedBy(OwnerId(2)), 0),
        (PokemonTag::Ancient, 1),
        (PokemonTag::Future, 0),
    ] {
        for zone in [CardZone::Deck, CardZone::Hand, CardZone::Discard] {
            let cards = Expr::CardsMatching {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone,
                },
                filter: CardFilter::PokemonWithTag(tag),
            };
            assert_eq!(count(cards), expected, "{tag:?} {zone:?}");
        }
        let field = Expr::PokemonMatching {
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::WithTag(tag),
        };
        assert_eq!(count(field), expected, "{tag:?}");
    }
}

/// 上級ガイド p.7：状況が何も変わらないトレーナーズと特性は使えない。
#[test]
fn new_instructions_change_nothing_without_a_target() {
    let changes = |you: Side, opponent: Side, effect: &Effect| {
        let game = Scenario::new(cards())
            .you(you.prizes([OTHER]))
            .opponent(opponent.prizes([OTHER]))
            .build();
        crate::effect::change::may_change(game.state(), effect, YOU, None, None, None)
    };
    let mon = || Side::new().active(MON);

    let discard_unseen = Effect::seq([
        Effect::PickUnseen {
            player: OPP,
            count: Expr::Const(1),
            store: V0,
        },
        discard(V0),
    ]);
    assert!(changes(mon(), mon().hand([OTHER]), &discard_unseen));
    assert!(!changes(mon(), mon(), &discard_unseen));

    let recover = Effect::RecoverConditions {
        target: Target::Active(PlayerSpec::You),
    };
    let asleep = Side::new().active(pokemon(MON).condition(SpecialCondition::Asleep));
    assert!(changes(asleep, mon(), &recover));
    assert!(!changes(mon(), mon(), &recover));
}
