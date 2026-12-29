//! 手札をオモテを見ずに選ぶ、どうぐとスタジアムをトラッシュする、特殊状態を回復する命令と、場のカードを
//! 数える式のテスト。

use std::collections::BTreeSet;

use super::*;
use crate::catalog::{CardTag, ContinuousEffect, Provides, RetreatCost, UseEffect};
use crate::condition::SpecialCondition;
use crate::damage::DamageCounters;
use crate::ids::{NamePartId, OwnerId};
use crate::testing::{OPPONENT, pokemon};

const TOOL: CardId = CardId(21);
const STADIUM: CardId = CardId(22);
/// すべてのタイプとして働く特殊エネルギー。
const RAINBOW: CardId = CardId(23);
/// 「ポケモンex」のたねポケモン。
const EX: CardId = CardId(24);

const OPP: PlayerSpec = PlayerSpec::Opponent;

fn ex() -> TestPokemon {
    TestPokemon::basic(EnergyType::Water, 200).tags([CardTag::Ex, CardTag::RuleBox])
}

/// 自分の盤面 `you` と相手の盤面 `opponent` で、`effect` を解決し始めた対戦。
fn resolving_against(you: Side, opponent: Side, effect: Effect) -> Game {
    let cards = catalog()
        .add_tool(TOOL, [])
        .add_stadium(STADIUM, [])
        .add_special_energy(RAINBOW, Provides::AllTypes, 1)
        .add_pokemon(EX, ex())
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

/// 効果文「相手の手札からオモテを見ないで1枚選び、オモテを見る。」。前から知っている手札が選ばれても、
/// どれが選ばれたかが分かる。
#[test]
fn a_known_card_is_announced_when_shown_again() {
    let hand = [MON, OTHER, EVOLVED];
    let pick_and_show = Effect::seq([
        Effect::PickUnseen {
            player: OPP,
            count: Expr::Const(1),
            store: V0,
        },
        Effect::Reveal { cards: V0 },
    ]);
    // 相手の手札を、すべて知っているか、1 枚も知らない。
    for known in [hand.len(), 0] {
        let mut chosen = BTreeSet::new();
        for seed in 0..16 {
            let mut game = Scenario::new(cards())
                .you(Side::new().active(MON).prizes([OTHER]))
                .opponent(Side::new().active(MON).hand(hand).prizes([OTHER]))
                .seed([seed; 32])
                .build();
            let cards = game.state().zones(OPPONENT).hand().to_vec();
            for &card in cards.iter().take(known) {
                game.state_mut().reveal(card, YOU).unwrap();
            }
            game.state_mut().take_events();
            game.resolve(pick_and_show.clone());
            assert_resolved(&mut game);
            let log = game.state_mut().take_events();
            // 持ち主には、見せた相手が分かるだけで、自分に見せたことにはならない。
            for viewer in [YOU, OPPONENT] {
                let events = log.view(viewer);
                let [Event::CardRevealed { card, owner, to }] = events[..] else {
                    panic!("見せたカードは 1 枚：{events:?}");
                };
                assert_eq!((owner, to), (OPPONENT, YOU));
                chosen.insert(card.idx());
            }
            // 見せていない手札は、知らないまま。
            let seen = cards
                .iter()
                .filter(|&&card| game.state().is_known(card, YOU));
            assert_eq!(seen.count(), known.max(1));
        }
        assert!(chosen.len() > 1, "いつも同じカードを選んでいる");
    }
}

/// 効果文「相手の山札を上から2枚オモテにする。」。見てからオモテにしても、見たことは 1 枚につき 1 回だけ伝える。
#[test]
fn cards_just_looked_at_are_not_announced_twice() {
    let mut game = Scenario::new(cards())
        .you(Side::new().active(MON).prizes([OTHER]))
        .opponent(
            Side::new()
                .active(MON)
                .deck([MON, OTHER, EVOLVED])
                .prizes([OTHER]),
        )
        .build();
    game.state_mut().take_events();
    game.resolve(Effect::seq([
        Effect::LookAtDeckTop {
            player: OPP,
            count: Expr::Const(2),
            store: V0,
        },
        Effect::Reveal { cards: V0 },
    ]));
    assert_resolved(&mut game);
    let deck = game.state().zones(OPPONENT).deck();
    let shown: Vec<_> = deck.iter().rev().take(2).copied().collect();
    let log = game.state_mut().take_events();
    for viewer in PlayerId::ALL {
        let events = log.view(viewer);
        for &shown in &shown {
            assert!(game.state().is_known(shown, viewer));
            let told = events.iter().filter(|event| {
                matches!(event, Event::CardRevealed { card, to, .. }
                    if card.idx() == shown && *to == viewer)
            });
            assert_eq!(told.count(), 1, "{viewer:?}：{events:?}");
        }
    }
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
        assert_eq!(check(PokemonFilter::WithTag(CardTag::Ex)), ex, "{active:?}");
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
        let ancient = mon().tags([CardTag::Ancient]).owned_by(OwnerId(1));
        let cards = catalog()
            .add_pokemon(ROCKET_MON, mon().owned_by(ROCKET))
            .add_pokemon(ANCIENT_MON, ancient)
            .add_tool(TOOL, [])
            .tagged(TOOL, [CardTag::Ancient])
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
    for (tag, expected) in [(CardTag::Ancient, 2), (CardTag::Future, 0)] {
        let cards = Expr::CardsMatching {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::WithTag(tag),
        };
        assert_eq!(count(cards), expected, "{tag:?}");
    }
    for (tag, expected) in [
        (CardTag::OwnedBy(ROCKET), 1),
        (CardTag::OwnedBy(OwnerId(1)), 1),
        (CardTag::OwnedBy(OwnerId(2)), 0),
        (CardTag::Ancient, 1),
        (CardTag::Future, 0),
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

/// 印刷された区分ごとに、その区分のカードだけが数えられる。比べる相手は、その区分とそれを含む区分のほかの
/// 区分をすべて持つカード。
#[test]
fn every_printed_group_filters_pokemon_trainers_and_energies() {
    const IN_GROUP: CardId = CardId(25);
    const NOT_IN_GROUP: CardId = CardId(26);
    const SPECIAL: CardId = CardId(27);
    const PLAIN_SPECIAL: CardId = CardId(28);
    let containing = |tag: CardTag| {
        let mut tags = vec![tag];
        while let Some(&(_, wider)) = CardTag::IMPLIES
            .iter()
            .find(|(narrow, wider)| tags.contains(narrow) && !tags.contains(wider))
        {
            tags.push(wider);
        }
        tags
    };
    for tag in CardTag::PRINTED {
        let own = containing(tag);
        let others = CardTag::PRINTED
            .into_iter()
            .filter(|&other| !containing(other).contains(&tag));
        let mon = || TestPokemon::basic(EnergyType::Water, 200);
        // カードの種類に付かない区分は、付けずに確かめる
        let of_pokemon = others.clone().filter(|tag| tag.fits_pokemon());
        let mut cards = catalog()
            .add_pokemon(NOT_IN_GROUP, mon().tags(of_pokemon))
            .add_tool(TOOL, [])
            .add_special_energy(SPECIAL, Provides::AllTypes, 1)
            .add_special_energy(PLAIN_SPECIAL, Provides::AllTypes, 1)
            .tagged(PLAIN_SPECIAL, others);
        let pokemon = tag.fits_pokemon();
        cards = cards.add_pokemon(
            IN_GROUP,
            if pokemon {
                mon().tags(own.clone())
            } else {
                mon()
            },
        );
        let trainer = tag.fits_trainers();
        if trainer {
            cards = cards.tagged(TOOL, own.clone());
        }
        let energy = tag.fits_energies();
        if energy {
            cards = cards.tagged(SPECIAL, own);
        }
        let all = [IN_GROUP, NOT_IN_GROUP, OTHER, TOOL, SPECIAL, PLAIN_SPECIAL];
        let you = Side::new()
            .active(IN_GROUP)
            .bench(NOT_IN_GROUP)
            .bench(OTHER)
            .hand(all);
        let mut game = Scenario::new(cards.build())
            .you(you.prizes([OTHER]))
            .opponent(Side::new().active(MON).prizes([OTHER]))
            .build();
        // ◇のカードはトラッシュに置けないので、手札で数える。
        let hand = |filter| Expr::CardsMatching {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            },
            filter,
        };
        let field = Expr::PokemonMatching {
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::WithTag(tag),
        };
        let kinds = u16::from(pokemon) + u16::from(trainer) + u16::from(energy);
        let mut before = 0;
        for (count, expected) in [
            (field, u16::from(pokemon)),
            (hand(CardFilter::PokemonWithTag(tag)), u16::from(pokemon)),
            (hand(CardFilter::WithTag(tag)), kinds),
        ] {
            game.resolve(Effect::PlaceDamageCounters {
                target: Target::Active(OPP),
                count,
            });
            assert_resolved(&mut game);
            let after = game.damage_counters(OPPONENT).0;
            assert_eq!(after - before, expected, "{tag:?}");
            before = after;
        }
    }
}

/// 「名前に「●●」とつくカード」「名前に「●●」とつくポケモン」。
#[test]
fn cards_and_pokemon_can_be_counted_by_a_part_of_the_name() {
    const PART: NamePartId = NamePartId(3);
    let cards = catalog()
        .add_tool(TOOL, [])
        .name_part(TOOL, PART)
        .name_part(MON, PART)
        .name_part(OTHER, NamePartId(4))
        .build();
    let named = Expr::CardsMatching {
        from: CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Discard,
        },
        filter: CardFilter::NameContains(PART),
    };
    let in_play = Expr::PokemonMatching {
        from: PokemonGroup::Field(PlayerSpec::You),
        filter: PokemonFilter::NameContains(PART),
    };
    for (count, expected) in [(named, 2), (in_play, 1)] {
        let you = Side::new().active(MON).bench(OTHER);
        let mut game = Scenario::new(Arc::clone(&cards))
            .you(you.discard([TOOL, MON, OTHER]).prizes([OTHER]))
            .opponent(Side::new().active(EVOLVED).prizes([OTHER]))
            .build();
        game.resolve(Effect::PlaceDamageCounters {
            target: Target::Active(OPP),
            count,
        });
        assert_resolved(&mut game);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(expected));
    }
}

/// 「相手の「ポケモンex」全員に」。選ばせず、条件に合うポケモンだけを対象にする。
#[test]
fn matching_pokemon_are_collected_without_a_choice() {
    let collect = |store| Effect::CollectPokemonMatching {
        from: PokemonGroup::Field(OPP),
        filter: PokemonFilter::WithTag(CardTag::Ex),
        store,
    };
    let effect = Effect::seq([
        collect(V0),
        Effect::PlaceDamageCounters {
            target: Target::Chosen(V0),
            count: Expr::Const(2),
        },
    ]);
    let you = || Side::new().active(MON);
    let opponent = || Side::new().active(EX).bench(MON).bench(EX);
    let mut game = resolving_against(you(), opponent(), effect.clone());
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    let bench = |i| game.bench(OPPONENT, i).damage_counters();
    assert_eq!([bench(0), bench(1)], [DamageCounters(0), DamageCounters(2)]);

    // 条件に合うポケモンがいなければ何も変わらないので、トレーナーズと特性は使えない（上級ガイド p.7）
    let changes = |opponent: Side| {
        let game = Scenario::new(catalog().add_pokemon(EX, ex()).build())
            .you(you().prizes([OTHER]))
            .opponent(opponent.prizes([OTHER]))
            .build();
        crate::effect::change::may_change(game.state(), &effect, YOU, None, None, None)
    };
    assert!(changes(opponent()));
    assert!(!changes(Side::new().active(MON)));
}

/// 選んだ順に、1 匹に 1 枚ずつつける。余ったエネルギーはつけない。
#[test]
fn energy_is_attached_one_to_each_in_order() {
    let attach = |energies: u16| {
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergy,
                selection: Selection::Exactly(Expr::Const(energies)),
                store: V0,
            },
            Effect::CollectPokemonMatching {
                from: PokemonGroup::Bench(PlayerSpec::You),
                filter: PokemonFilter::Any,
                store: V1,
            },
            Effect::AttachEnergyToEach { cards: V0, to: V1 },
        ])
    };
    for energies in [2, 3] {
        let you = Side::new().active(MON).bench(MON).bench(OTHER).discard([
            FIRE_ENERGY,
            WATER_ENERGY,
            FIRE_ENERGY,
        ]);
        let mut game = resolving(you, attach(energies));
        for id in [WATER_ENERGY, FIRE_ENERGY] {
            let card = card_in(&game, YOU, Zone::Discard, id);
            game.choose(card);
        }
        if energies == 3 {
            // 同じカードは 1 つの選択肢にまとまるので、残った 1 枚が選択肢になる
            let last = *game.state().zones(YOU).discard().last().unwrap();
            game.choose(last);
        }
        assert_resolved(&mut game);
        let attached = |i| -> Vec<CardId> {
            let energies = game.bench(YOU, i).energies();
            energies.iter().map(|&card| game.id_of(card)).collect()
        };
        assert_eq!(attached(0), [WATER_ENERGY]);
        assert_eq!(attached(1), [FIRE_ENERGY]);
        assert!(game.active(YOU).energies().is_empty());
    }
}

/// 「「ポケモンex」を2匹まで」の 2 匹目。1 匹目と、条件に合わないポケモンは選べない。
#[test]
fn another_pokemon_can_be_chosen_by_tag() {
    let choose = |filter, store| Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::You),
        filter,
        selection: Selection::Exactly(Expr::Const(1)),
        store,
    };
    let effect = Effect::seq([
        choose(PokemonFilter::WithTag(CardTag::Ex), V0),
        choose(PokemonFilter::OtherWithTag(V0, CardTag::Ex), V1),
        Effect::PlaceDamageCounters {
            target: Target::Chosen(V1),
            count: Expr::Const(1),
        },
    ]);
    let you = Side::new().active(EX).bench(MON).bench(EX);
    let mut game = resolving_against(you, Side::new().active(MON), effect);
    let first = game.active(YOU).card();
    game.choose(first);
    let (benched, second) = (game.bench(YOU, 0).card(), game.bench(YOU, 1).card());
    assert!(!game.offers(Choice::Card(first)) && !game.offers(Choice::Card(benched)));
    game.choose(second);
    assert_resolved(&mut game);
    assert_eq!(game.bench(YOU, 1).damage_counters(), DamageCounters(1));
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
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

/// 使っているトレーナーズを、手札にもどす命令。
fn return_the_used_card() -> Effect {
    Effect::seq([
        collect(CardSource::Playing),
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ])
}

/// 使っている途中のカードは、手札にもどせばトラッシュされない。
#[test]
fn a_trainer_in_use_can_return_to_the_hand() {
    const CARD: CardId = CardId(31);
    let draw = Effect::Draw {
        player: PlayerSpec::You,
        count: Expr::Const(1),
    };
    let cards = catalog()
        .add_item(CARD, UseEffect::new(draw.and_then(return_the_used_card())))
        .build();
    let you = Side::new().active(MON).hand([CARD]).deck([OTHER]);
    let mut game = Scenario::new(cards)
        .you(you.prizes([OTHER]))
        .opponent(Side::new().active(MON).prizes([OTHER]))
        .build();
    game.play(CARD);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER, CARD]);
    assert_eq!(game.ids(YOU, Zone::Discard), []);
    assert_eq!(game.ids(YOU, Zone::Playing), []);
}

/// 手札から使ったトレーナーズの効果でなければ、もどすカードは無い。
#[test]
fn nothing_returns_unless_a_trainer_is_in_use() {
    let attacker = TestPokemon::basic(EnergyType::Fire, 100)
        .attack(&[], 10)
        .effect(return_the_used_card());
    let cards = catalog().add_pokemon(EX, attacker).build();
    let you = Side::new().active(EX).hand([OTHER]);
    let mut game = Scenario::new(cards)
        .you(you.prizes([OTHER]))
        .opponent(Side::new().active(MON).deck([MON]).prizes([OTHER]))
        .build();
    game.use_attack(0);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
    assert_eq!(game.ids(YOU, Zone::Discard), []);
}

/// 同じタイプは 1 つと数える。基本エネルギーも、そのタイプで数える。
#[test]
fn types_are_counted_once_each() {
    let count = |hand: &[CardId]| {
        let effect = Effect::seq([
            collect(CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Hand,
            }),
            Effect::PlaceDamageCounters {
                target: Target::Active(OPP),
                count: Expr::TypesOf(V0),
            },
        ]);
        let you = Side::new().active(MON).hand(hand.to_vec());
        let mut game = resolving_against(you, Side::new().active(MON), effect);
        assert_resolved(&mut game);
        game.damage_counters(OPPONENT).0
    };
    assert_eq!(count(&[]), 0);
    assert_eq!(count(&[MON, EVOLVED]), 1);
    assert_eq!(count(&[MON, OTHER, FILLER, EX]), 3);
    assert_eq!(count(&[MON, FIRE_ENERGY]), 1);
    assert_eq!(count(&[MON, WATER_ENERGY]), 2);
}

#[test]
fn cards_are_filtered_by_the_printed_retreat_cost() {
    let count = |retreat| {
        let from = CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Hand,
        };
        let filter = CardFilter::RetreatCostIs(RetreatCost(retreat));
        let you = Side::new().active(MON).hand([MON, MON, FIRE_ENERGY, OTHER]);
        let expr = Expr::CardsMatching { from, filter };
        counted(you, Side::new().active(MON), expr)
    };
    assert_eq!(count(3), 2);
    assert_eq!(count(2), 0);
}

/// 選択肢の番号が枚数になり、山札の枚数より多くは選べない。
#[test]
fn up_to_some_cards_are_discarded_from_the_deck() {
    for (deck, most) in [(5, 3), (3, 3), (2, 2)] {
        for count in 0..=most {
            let effect = Effect::discard_deck_top_up_to(PlayerSpec::You, 3, V0);
            let you = Side::new().active(MON).deck(vec![OTHER; deck]);
            let mut game = resolving_against(you, Side::new().active(MON), effect);
            let options: Vec<Choice> = (0..=most).map(Choice::Option).collect();
            assert_eq!(game.decision().choices(), options);
            game.choose_option(count);
            assert_resolved(&mut game);
            assert_eq!(game.ids(YOU, Zone::Discard).len(), usize::from(count));
        }
    }
    let effect = Effect::discard_deck_top_up_to(PlayerSpec::You, 3, V0);
    let you = Side::new().active(MON);
    let mut empty = resolving_against(you, Side::new().active(MON), effect);
    assert_resolved(&mut empty);
}
