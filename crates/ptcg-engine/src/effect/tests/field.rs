//! 場のポケモンを退化させる、手札にもどす、入れ替えるなど、場のカードを動かす命令と、選び方のテスト。

use super::*;
use crate::applied::Duration;
use crate::catalog::{ContinuousEffect, FieldFilter, Passive, Position, Recipients, Whose};
use crate::damage::DamageSpec;
use crate::state::GameState;
use crate::testing::{OPPONENT, pokemon};

const TOOL: CardId = CardId(20);
/// [`EVOLVED`] から進化する 2 進化ポケモン。
const STAGE2: CardId = CardId(21);
/// トラッシュから動かせないスタジアム。
const STUCK: CardId = CardId(22);
/// 水のたねポケモンと、[`MON`] から進化する水のポケモン。
const WET: CardId = CardId(23);
const WET_STAGE1: CardId = CardId(24);
/// おたがいに、水のほかのポケモンか、炎のほかのポケモンを場に出せないスタジアム。
const WET_ONLY: CardId = CardId(25);
const FIRE_ONLY: CardId = CardId(26);

const YOURS: PlayerSpec = PlayerSpec::You;
const THEIRS: PlayerSpec = PlayerSpec::Opponent;

fn only(energy_type: EnergyType) -> [Passive; 1] {
    let both = Recipients::Players(Whose::Both);
    [Passive::new(
        both,
        ContinuousEffect::OnlyTypeInPlay(energy_type),
    )]
}

fn game(you: Side, opponent: Side) -> Game {
    let catalog = catalog()
        .add_tool(TOOL, [])
        .add_pokemon(
            STAGE2,
            TestPokemon::basic(EnergyType::Fire, 160).evolves_from(Stage::Stage2, EVOLVED),
        )
        .add_stadium(
            STUCK,
            [Passive::new(
                Recipients::This,
                ContinuousEffect::StaysInDiscard,
            )],
        )
        .add_pokemon(WET, TestPokemon::basic(EnergyType::Water, 100))
        .add_pokemon(
            WET_STAGE1,
            TestPokemon::basic(EnergyType::Water, 100).evolves_from(Stage::Stage1, MON),
        )
        .add_stadium(WET_ONLY, only(EnergyType::Water))
        .add_stadium(FIRE_ONLY, only(EnergyType::Fire));
    Scenario::new(catalog.build())
        .turn(3)
        .you(you.prizes([OTHER, MON]))
        .opponent(opponent.prizes([OTHER]))
        .build()
}

/// [`MON`] を [`EVOLVED`] に進化させ、エネルギーとどうぐとダメカンを持たせた相手のバトルポケモン。
fn evolve_opponent(game: &mut Game) -> CardIdx {
    let hand = crate::zones::Location::new(OPPONENT, Zone::Hand);
    let base = game.active(OPPONENT).card();
    let evolved = game.in_hand(OPPONENT, EVOLVED);
    game.state_mut().evolve(evolved, hand, base).unwrap();
    let condition = crate::condition::SpecialCondition::Poisoned;
    game.state_mut()
        .apply_condition(evolved, condition, None)
        .unwrap();
    evolved
}

fn check_saved(game: &mut Game) {
    game.decision();
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_value(state).unwrap();
    assert_eq!(&GameState::restore(saved, game.catalog()).unwrap(), state);
}

/// 退化しても、付いているカードとダメカンは残り、特殊状態はなくなる。はがしたカードは手札に入り、その番には
/// 進化できない。
#[test]
fn devolving_returns_the_top_card_and_keeps_the_rest() {
    let active = pokemon(MON)
        .energies([FIRE_ENERGY])
        .tools([TOOL])
        .counters(4);
    let you = Side::new().active(MON).bench(EVOLVED);
    let mut game = game(
        you,
        Side::new().active(active).hand([EVOLVED]).deck([MON; 2]),
    );
    let evolved = evolve_opponent(&mut game);
    game.state_mut().take_events();
    game.resolve(Effect::Devolve {
        target: Target::Active(THEIRS),
        to: Destination::Hand,
    });
    check_saved(&mut game);
    let active = game.active(OPPONENT);
    assert_eq!(game.id_of(active.card()), MON);
    assert_eq!((active.energies().len(), active.tools().len()), (1, 1));
    assert_eq!(active.damage_counters().0, 4);
    assert!(active.conditions().is_empty());
    assert_eq!(game.state().zones(OPPONENT).hand(), [evolved]);
    let devolved = events(&mut game, |event| {
        if let Event::Devolved { card, .. } = event {
            Some(card.idx())
        } else {
            None
        }
    });
    assert_eq!(devolved, [evolved]);
    game.end_turn();
    // 退化したのは前の番なので、もう進化できる。
    let evolves = |game: &mut Game| {
        let decision = game.decision();
        let mut choices = decision.choices().iter();
        choices.any(|choice| matches!(choice, Choice::Evolve { .. }))
    };
    assert!(evolves(&mut game));
    game.resolve(Effect::Devolve {
        target: Target::Active(YOURS),
        to: Destination::Hand,
    });
    game.decision();

    // 進化前のカードが無ければ、退化しない。
    let benched = game.bench(YOU, 0).card();
    game.resolve(Effect::Devolve {
        target: Target::Bench(YOURS),
        to: Destination::Hand,
    });
    game.decision();
    assert_eq!(game.bench(YOU, 0).card(), benched);
}

/// 上級ガイド p.32：退化すると、かかっていた効果がなくなる。ほかのポケモンの効果は残る。
#[test]
fn devolving_clears_the_effects_on_the_pokemon() {
    let opponent = Side::new().active(MON).hand([EVOLVED]);
    let mut game = game(Side::new().active(MON), opponent);
    evolve_opponent(&mut game);
    let costly = |player| Effect::ApplyContinuous {
        target: Target::Active(player),
        effect: ContinuousEffect::RetreatCost(1),
        duration: Duration::UntilEndOfOpponentsNextTurn,
    };
    game.resolve(Effect::seq([costly(YOURS), costly(THEIRS)]));
    game.decision();
    let holders = |game: &Game| -> Vec<_> {
        let held = game.state().effects().holders();
        held.map(|(pokemon, _)| pokemon).collect()
    };
    let yours = game.active(YOU).id();
    assert_eq!(holders(&game).len(), 2);
    game.resolve(Effect::Devolve {
        target: Target::Active(THEIRS),
        to: Destination::Hand,
    });
    check_saved(&mut game);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), MON);
    assert_eq!(holders(&game), [yours]);
}

/// 退化した番には進化できず、進化したことにもならない。
#[test]
fn a_pokemon_devolved_this_turn_cannot_evolve() {
    let you = Side::new().active(MON).hand([EVOLVED]);
    let mut game = game(you, Side::new().active(MON));
    let target = game.active(YOU).card();
    let card = game.in_hand(YOU, EVOLVED);
    game.apply(Choice::Evolve { card, target });
    let any_evolved = |game: &Game| {
        let filter = PokemonFilter::Evolved;
        let from = PokemonGroup::Field(PlayerSpec::You);
        let cond = Cond::has_pokemon(from, filter);
        holds_now(game.state(), &cond, YOU, None)
    };
    game.decision();
    assert!(any_evolved(&game));
    game.resolve(Effect::Devolve {
        target: Target::This,
        to: Destination::DeckTop,
    });
    game.decision();
    assert!(!any_evolved(&game));
    assert_eq!(game.state().zones(YOU).deck(), [card]);
    let deck = crate::zones::Location::new(YOU, Zone::Deck);
    let hand = crate::zones::Location::new(YOU, Zone::Hand);
    game.state_mut().move_card(card, deck, hand).unwrap();
    assert!(!game.offers(Choice::Evolve { card, target }));
}

/// ポケモンのカードだけが手札にもどり、進化前のカードももどる。バトル場が空けば、次を出す。
#[test]
fn returning_a_pokemon_discards_its_other_cards() {
    let active = pokemon(MON).energies([FIRE_ENERGY]).tools([TOOL]);
    let opponent = Side::new().active(active).bench(OTHER).hand([EVOLVED]);
    let mut game = game(Side::new().active(MON), opponent);
    evolve_opponent(&mut game);
    game.resolve(Effect::ReturnToHand {
        target: Target::Active(THEIRS),
    });
    check_saved(&mut game);
    let (player, kind) = game.waiting();
    assert_eq!(player, OPPONENT);
    assert!(matches!(kind, DecisionKind::NewActive { .. }));
    let mut hand = game.ids(OPPONENT, Zone::Hand);
    hand.sort_unstable();
    assert_eq!(hand, [MON, EVOLVED]);
    let mut discard = game.ids(OPPONENT, Zone::Discard);
    discard.sort_unstable();
    assert_eq!(discard, [FIRE_ENERGY, TOOL]);
}

/// 山札のポケモンを、空いたバトル場に出す。バトル場にいれば何もしない。
#[test]
fn a_pokemon_can_be_put_in_the_empty_active_spot() {
    let choose = Effect::ChooseCards {
        chooser: YOURS,
        from: CardSource::Zone {
            player: YOURS,
            zone: CardZone::Deck,
        },
        filter: CardFilter::BasicPokemon,
        selection: Selection::Exactly(Expr::Const(1)),
        store: V0,
    };
    let leave = Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V1,
        },
        Effect::MoveCards {
            cards: V1,
            to: Destination::Discard,
        },
    ]);
    for leaves in [true, false] {
        let you = Side::new().active(MON).bench(MON).deck([OTHER]);
        let mut game = game(you, Side::new().active(MON));
        let before = game.active(YOU).card();
        let mut effects = vec![choose.clone()];
        effects.extend(leaves.then(|| leave.clone()));
        effects.push(Effect::PutInActive { card: V0 });
        game.resolve(Effect::Seq(effects));
        let other = card_in(&game, YOU, Zone::Deck, OTHER);
        game.choose(other);
        assert_resolved(&mut game);
        let active = if leaves { other } else { before };
        assert_eq!(game.active(YOU).card(), active);
    }
}

/// 「別のタイプは場に出せない」は、進化、カードの入れ替え、バトル場に直接出すときも働く。
#[test]
fn another_type_cannot_enter_play_in_any_way() {
    let first = |zone| Effect::CollectCards {
        from: CardSource::Zone {
            player: YOURS,
            zone,
        },
        filter: CardFilter::Pokemon,
        store: V0,
    };
    for (stadium, enters) in [(WET_ONLY, true), (FIRE_ONLY, false)] {
        let scene = |side: Side| {
            let you = side.active(MON).bench(MON).stadium(stadium);
            game(you, Side::new().active(MON))
        };
        let mut evolving = scene(Side::new().hand([WET_STAGE1]));
        let (card, target) = (
            evolving.in_hand(YOU, WET_STAGE1),
            evolving.active(YOU).card(),
        );
        assert_eq!(evolving.offers(Choice::Evolve { card, target }), enters);

        // 山札から、効果で進化させる。
        let mut chosen = scene(Side::new().deck([WET_STAGE1]));
        chosen.resolve(Effect::seq([
            Effect::ChooseCards {
                chooser: YOURS,
                from: CardSource::Zone {
                    player: YOURS,
                    zone: CardZone::Deck,
                },
                filter: CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime),
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::Discard,
            },
        ]));
        let choices = chosen.decision().choices().to_vec();
        let offered = choices
            .iter()
            .any(|choice| matches!(choice, Choice::Card(_)));
        assert_eq!(offered, enters);

        let mut replacing = scene(Side::new().discard([WET]));
        replacing.resolve(Effect::seq([
            first(CardZone::Discard),
            Effect::ReplaceCard {
                card: V0,
                pokemon: Target::This,
            },
        ]));
        assert_resolved(&mut replacing);
        let id = replacing.id_of(replacing.active(YOU).card());
        assert_eq!(id == WET, enters);

        let mut placing = scene(Side::new().discard([WET]));
        placing.resolve(Effect::seq([
            first(CardZone::Discard),
            Effect::PutInPlaceOf {
                card: V0,
                pokemon: Target::This,
            },
        ]));
        assert_resolved(&mut placing);
        let id = placing.id_of(placing.active(YOU).card());
        assert_eq!(id == WET, enters);

        let mut putting = scene(Side::new().deck([WET]));
        putting.resolve(Effect::seq([
            first(CardZone::Deck),
            Effect::CollectPokemon {
                target: Target::This,
                store: V1,
            },
            Effect::MoveCards {
                cards: V1,
                to: Destination::Discard,
            },
            Effect::PutInActive { card: V0 },
        ]));
        let waits = matches!(putting.waiting().1, DecisionKind::NewActive { .. });
        assert_eq!(waits, !enters);
        assert_eq!(putting.ids(YOU, Zone::Deck).is_empty(), enters);
    }
}

/// ベンチポケモンも、空いたバトル場に出せる。ダメカンとエネルギーはそのまま。
#[test]
fn a_benched_pokemon_can_fill_the_empty_active_spot() {
    let benched = pokemon(OTHER).counters(2).energies([FIRE_ENERGY]);
    let you = Side::new().active(MON).bench(benched).bench(MON);
    let mut game = game(you, Side::new().active(MON));
    let card = game.bench(YOU, 0).card();
    game.resolve(Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V1,
        },
        Effect::MoveCards {
            cards: V1,
            to: Destination::Discard,
        },
        Effect::ChoosePokemon {
            chooser: YOURS,
            from: PokemonGroup::Bench(YOURS),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::PutInActive { card: V0 },
    ]));
    game.choose(card);
    assert_resolved(&mut game);
    check_saved(&mut game);
    let active = game.active(YOU);
    assert_eq!((active.card(), active.energies().len()), (card, 1));
    assert_eq!(active.damage_counters().0, 2);
    assert_eq!(game.state().zones(YOU).bench().len(), 1);
}

/// トラッシュのポケモンと入れ替えると、もとのカードはトラッシュに置かれる。
#[test]
fn replacing_from_the_discard_puts_the_old_card_there() {
    let you = Side::new()
        .active(pokemon(MON).counters(2))
        .discard([OTHER]);
    let mut game = game(you, Side::new().active(MON));
    let old = game.active(YOU).card();
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: YOURS,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Pokemon,
            store: V0,
        },
        Effect::ReplaceCard {
            card: V0,
            pokemon: Target::This,
        },
    ]));
    check_saved(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), OTHER);
    assert_eq!(game.damage_counters(YOU).0, 2);
    assert_eq!(game.state().zones(YOU).discard(), [old]);
}

/// ついているカードごとトラッシュし、いた場所に、トラッシュのポケモンを新しく出す。ベンチが無くても、対戦は続く
/// （公式 Q&A のゾロアーク「げんえいへんげ」）。
#[test]
fn a_pokemon_from_the_discard_takes_the_place() {
    let change = |pokemon| {
        Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: YOURS,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::Pokemon,
                store: V0,
            },
            Effect::PutInPlaceOf { card: V0, pokemon },
        ])
    };
    let worn = || pokemon(MON).counters(2).energies([FIRE_ENERGY]);
    let you = Side::new().active(worn()).discard([OTHER]);
    let mut active = game(you, Side::new().active(MON));
    active.resolve(change(Target::This));
    let you = Side::new().active(MON).bench(worn()).discard([OTHER]);
    let mut bench = game(you, Side::new().active(MON));
    bench.resolve(change(Target::Bench(YOURS)));
    for (game, on_bench) in [(&mut active, false), (&mut bench, true)] {
        assert_resolved(game);
        check_saved(game);
        let entered = if on_bench {
            game.bench(YOU, 0)
        } else {
            game.active(YOU)
        };
        assert_eq!(game.id_of(entered.card()), OTHER);
        assert_eq!(entered.damage_counters().0, 0);
        assert!(entered.energies().is_empty());
        let mut discard = game.ids(YOU, Zone::Discard);
        discard.sort_unstable();
        let mut expected = [MON, FIRE_ENERGY];
        expected.sort_unstable();
        assert_eq!(discard, expected);
    }
}

/// もとのポケモンの特性がなくしていた相手の特性は、いた場所に出るポケモンの特性より先に働き始める（公式の記述なし）。
#[test]
fn an_ability_entering_in_place_works_after_the_others() {
    let silence = || {
        TestPokemon::basic(EnergyType::Colorless, 100).ability([Passive::new(
            Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
            ContinuousEffect::NegateAbilities,
        )])
    };
    let cards = TestCatalog::new()
        .add_pokemon(MON, silence())
        .add_pokemon(OTHER, silence());
    let mut game = Scenario::new(cards.build())
        .turn(3)
        .you(Side::new().active(MON).discard([OTHER]).deck([MON]))
        .opponent(Side::new().active(MON).deck([MON]))
        .build();
    game.waiting();
    let [mine, theirs] = [YOU, OPPONENT].map(|player| game.active(player).card());
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: YOURS,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Pokemon,
            store: V0,
        },
        Effect::PutInPlaceOf {
            card: V0,
            pokemon: Target::This,
        },
    ]));
    assert_ne!(game.state().ability_order(), [theirs]);
    assert_resolved(&mut game);
    assert_ne!(game.active(YOU).card(), mine);
    assert_eq!(game.state().ability_order(), [theirs]);
}

/// サイドを山札の下にもどし、同じ枚数を山札の上から置く。どのカードが置かれたかは、だれも知らない。
#[test]
fn prizes_can_be_replaced_from_the_deck() {
    let you = Side::new()
        .active(MON)
        .deck([FILLER, FIRE_ENERGY, FIRE_ENERGY]);
    let mut game = game(you, Side::new().active(MON));
    let zones = game.state().zones(YOU);
    let (deck, prizes) = (zones.deck().to_vec(), zones.prizes().to_vec());
    game.resolve(Effect::ReplacePrizes { player: YOURS });
    check_saved(&mut game);
    let zones = game.state().zones(YOU);
    // 山札の上は、並びの後ろ。
    let mut replaced = zones.prizes().to_vec();
    replaced.sort_unstable();
    let mut top = deck[1..].to_vec();
    top.sort_unstable();
    assert_eq!(replaced, top);
    assert_eq!(zones.deck()[2], deck[0]);
    let mut bottom = zones.deck()[..2].to_vec();
    bottom.sort_unstable();
    let mut old = prizes;
    old.sort_unstable();
    assert_eq!(bottom, old);
    for player in PlayerId::ALL {
        let view = game.state().observe(player);
        let side = view.player(YOU);
        assert!(side.prizes().known().is_empty() && side.deck().known().is_empty());
    }
}

/// 選んだワザだけが使えなくなる。
#[test]
fn a_chosen_attack_can_be_forbidden() {
    let two = TestPokemon::basic(EnergyType::Fire, 100)
        .attack(&[], 10)
        .attack(&[], 20);
    let cards = TestCatalog::new().add_pokemon(MON, two).build();
    let side = || Side::new().active(MON).deck([MON; 3]).prizes([MON; 2]);
    let scenario = Scenario::new(cards).turn(3).you(side());
    let mut game = scenario.opponent(side()).build();
    game.resolve(Effect::seq([
        Effect::ChooseAttack {
            chooser: YOURS,
            from: AttackSource::Pokemon(PokemonGroup::Active(THEIRS), PokemonFilter::Any),
            optional: false,
            store: V0,
        },
        Effect::ForbidAttack {
            target: Target::Active(THEIRS),
            attack: V0,
            others: false,
            duration: Duration::OpponentsNextTurn,
        },
    ]));
    let second = game.decision().choices()[1];
    game.apply(second);
    game.end_turn();
    assert_eq!(game.offered_attacks(), [0]);
    game.end_turn();
    game.end_turn();
    assert_eq!(game.offered_attacks(), [0, 1]);
}

/// 同じポケモンを何度選んでもよい。1 匹ずつ、選んだ回数を数える。
#[test]
fn the_same_pokemon_can_be_picked_repeatedly() {
    let damage = Expr::TimesPicked {
        picked: V0,
        pokemon: Var(2),
    };
    let damage = Expr::Mul(Box::new(damage), Box::new(Expr::Const(20)));
    let effect = Effect::seq([
        Effect::ChoosePokemon {
            chooser: YOURS,
            from: PokemonGroup::Field(THEIRS),
            filter: PokemonFilter::Any,
            selection: Selection::Repeated(Expr::Const(4)),
            store: V0,
        },
        Effect::CollectPokemon {
            target: Target::Chosen(V0),
            store: V1,
        },
        Effect::ForEachPokemon {
            pokemon: V1,
            each: Var(2),
            body: Box::new(Effect::Damage(DamageSpec::new(
                Target::Chosen(Var(2)),
                damage,
            ))),
        },
    ]);
    let opponent = Side::new().active(MON).bench(MON);
    let mut game = game(Side::new().active(MON), opponent);
    game.resolve(effect);
    let [active, benched] = [game.active(OPPONENT).card(), game.bench(OPPONENT, 0).card()];
    for card in [active, benched, active, active] {
        check_saved(&mut game);
        assert_eq!(effect_decision(&mut game).choices().len(), 2);
        game.choose(card);
    }
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT).0, 6);
    assert_eq!(game.bench(OPPONENT, 0).damage_counters().0, 2);
}

/// 「手札が4枚以下になるようにトラッシュする」：決まった数までは、終えられない。
#[test]
fn at_least_a_number_of_cards_must_be_chosen() {
    let mut game = resolving(
        Side::new().active(MON).hand([MON, OTHER, EVOLVED]),
        choose_from_hand(
            CardFilter::Any,
            Selection::Between(Expr::Const(2), Expr::Const(4)),
            V0,
        ),
    );
    for done in [false, false, true] {
        assert_eq!(game.offers(Choice::Done), done);
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_resolved(&mut game);
}

/// 「相手の場のポケモンと同じ名前のポケモン」。
#[test]
fn a_card_can_share_its_name_with_a_pokemon_in_play() {
    let filter = CardFilter::SameNameAsField(THEIRS);
    let mut game = resolving(
        Side::new().active(OTHER).hand([OTHER, FIRE_ENERGY, MON]),
        choose_from_hand(filter, Selection::Exactly(Expr::Const(1)), V0),
    );
    let mon = game.in_hand(YOU, MON);
    let choices = game.decision().choices().to_vec();
    assert!(choices.contains(&Choice::Card(mon)));
    let cards = choices.iter().filter(|c| matches!(c, Choice::Card(_)));
    assert_eq!(cards.count(), 1);
}

/// トラッシュから動かせないカードは、選べず、まとめて動かしても残る。
#[test]
fn some_cards_stay_in_the_discard_pile() {
    let mut game = game(
        Side::new().active(MON).discard([STUCK, MON]),
        Side::new().active(MON),
    );
    let from = CardSource::Zone {
        player: YOURS,
        zone: CardZone::Discard,
    };
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckTop,
        },
    ]));
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [STUCK]);
    assert_eq!(game.ids(YOU, Zone::Deck), [MON]);
}
