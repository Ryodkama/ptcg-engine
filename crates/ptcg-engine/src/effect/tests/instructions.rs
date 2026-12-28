//! 命令ごとのテスト。

use super::*;
use crate::applied::{AppliedKind, Duration, Origin};
use crate::catalog::{Recipients, Whose};
use crate::damage::DamageCounters;
use crate::event::EventRecording;
use crate::ids::PokemonId;
use crate::rng::CoinFace::{Heads, Tails};
use crate::state::GameState;
use crate::testing::{OPPONENT, pokemon};
use crate::zones::Location;

/// 上級ガイド p.17：効果の一部に従えなくても、従える部分だけを行う。山札が 1 枚なら 1 枚だけ引き、
/// 効果で引けなくても負けない。
#[test]
fn draw_takes_what_the_deck_has_and_does_not_lose() {
    let mut game = resolving(Side::new().active(MON).deck([OTHER]), draw(3));
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
    assert!(game.ids(YOU, Zone::Deck).is_empty());
}

/// 上級ガイド p.27：ダメカンをのせる効果はダメージではない。弱点を計算せず、ワザのダメージの
/// 出来事とは別の出来事を出す。
#[test]
fn placing_counters_is_not_damage() {
    let mut game = resolving(Side::new().active(MON), counters_on_opponent(3));
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    let all: Vec<Event> = game.state_mut().take_events().events().collect();
    assert!(
        !all.iter()
            .any(|event| matches!(event, Event::Damaged { .. }))
    );
    let placed: Vec<_> = all
        .into_iter()
        .filter_map(|event| {
            if let Event::DamageCountersPlaced {
                pokemon,
                counters,
                source,
            } = event
            {
                Some((pokemon.id(), counters, source.map(|card| card.idx())))
            } else {
                None
            }
        })
        .collect();
    let source = Some(game.active(YOU).card());
    assert_eq!(
        placed,
        [(game.active(OPPONENT).id(), DamageCounters(3), source)]
    );
}

/// 回復は、のっているダメカンより多くは取り除かない。取り除いた数を出来事に出す。
#[test]
fn healing_removes_at_most_the_counters_on_the_pokemon() {
    let effect = Effect::Heal {
        target: Target::This,
        amount: Expr::Const(50),
    };
    let mut game = resolving(Side::new().active(pokemon(MON).counters(2)), effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
    let healed = events(&mut game, |event| {
        if let Event::Healed { counters, .. } = event {
            Some(counters)
        } else {
            None
        }
    });
    assert_eq!(healed, [DamageCounters(2)]);
}

/// ダメカンを取り除く命令は、のっている数までを取り除き、取り除いた数を変数に入れる。回復では
/// ないので、「回復していたなら」を満たさない。
#[test]
fn removing_counters_stores_the_count_and_is_not_healing() {
    let effect = Effect::seq([
        Effect::RemoveDamageCounters {
            target: Target::This,
            count: Expr::Const(5),
            store: V0,
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Count(V0),
        },
        Effect::when(
            Cond::Healed(Target::This),
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Const(10),
            },
        ),
    ]);
    let mut game = resolving(Side::new().active(pokemon(MON).counters(2)), effect);
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(YOU), DamageCounters(0));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    let removed = events(&mut game, |event| {
        assert!(!matches!(event, Event::Healed { .. }), "回復ではない");
        if let Event::DamageCountersRemoved { counters, .. } = event {
            Some(counters)
        } else {
            None
        }
    });
    assert_eq!(removed, [DamageCounters(2)]);
}

/// のせ替えの出来事の、取り除いたポケモン、のせる先、取り除いた数、のせた数。
fn moves(game: &mut Game) -> Vec<(PokemonId, PokemonId, u16, u16)> {
    events(game, |event| {
        if let Event::DamageCountersMoved {
            from,
            to,
            counters,
            placed,
        } = event
        {
            Some((from.id(), to.id(), counters.0, placed.0))
        } else {
            None
        }
    })
}

/// 自分のポケモンのダメカンを 3 個まで、相手のポケモンにのせ替える効果。
fn move_up_to_three() -> Effect {
    Effect::move_damage_counters(
        PokemonGroup::Field(PlayerSpec::You),
        PokemonGroup::Field(PlayerSpec::Opponent),
        3,
        [V0, V1, Var(2)],
    )
}

/// のせ替えは、取り除いた・のせたのあとに、元と先と数をまとめた出来事を出す。両者に同じに見える。
#[test]
fn moving_counters_is_reported_as_one_move() {
    let you = Side::new().active(MON).bench(pokemon(OTHER).counters(4));
    let mut game = resolving(you, move_up_to_three());
    let from = game.bench(YOU, 0).card();
    game.choose(from);
    game.choose_option(1);
    let to = game.active(OPPONENT).card();
    game.choose(to);
    assert_resolved(&mut game);
    let (from, to) = (game.bench(YOU, 0).id(), game.active(OPPONENT).id());
    let log = game.state_mut().take_events();
    assert_eq!(log.view(YOU), log.view(OPPONENT));
    let counters: Vec<Event> = log
        .events()
        .filter(|event| format!("{event:?}").starts_with("DamageCounters"))
        .collect();
    let [
        Event::DamageCountersRemoved { .. },
        Event::DamageCountersPlaced { .. },
        Event::DamageCountersMoved {
            from: source,
            to: target,
            counters: DamageCounters(2),
            placed: DamageCounters(2),
        },
    ] = counters[..]
    else {
        panic!("{counters:?}");
    };
    assert_eq!((source.id(), target.id()), (from, to));
}

/// のせる先を選ぶ前に保存して復元しても、出来事を出さない設定でも、同じに進む。
#[test]
fn a_move_survives_saving_and_does_not_depend_on_recording() {
    let you = Side::new().active(pokemon(MON).counters(1));
    let mut game = resolving(you, move_up_to_three());
    let from = game.active(YOU).card();
    game.choose(from);
    game.decision();
    game.state_mut().take_events();
    let json = serde_json::to_string(game.state()).unwrap();
    let play = |recording| {
        let mut state =
            GameState::restore(&mut serde_json::Deserializer::from_str(&json), cards()).unwrap();
        state.set_event_recording(recording);
        let to = state.zones(OPPONENT).active().unwrap().card();
        state.apply(Choice::Card(to)).unwrap();
        state.step();
        let moved = |event: &Event| matches!(event, Event::DamageCountersMoved { .. });
        let moves = state.take_events().events().filter(moved).count();
        (moves, serde_json::to_string(&state).unwrap())
    };
    let (on, state) = play(EventRecording::On);
    assert_eq!(on, 1);
    assert_eq!(play(EventRecording::Off), (0, state));
}

/// 2 匹から取り除いた分をまとめてのせるときは、元のポケモンごとに出す。
#[test]
fn counters_from_several_pokemon_are_reported_for_each() {
    let effect = Effect::seq([
        Effect::RemoveDamageCounters {
            target: Target::Field(PlayerSpec::You),
            count: Expr::Const(2),
            store: V0,
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Count(V0),
        },
    ]);
    let you = Side::new()
        .active(pokemon(MON).counters(1))
        .bench(MON)
        .bench(pokemon(OTHER).counters(3));
    let mut game = resolving(you, effect);
    assert_resolved(&mut game);
    let to = game.active(OPPONENT).id();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
    let (first, second) = (game.active(YOU).id(), game.bench(YOU, 1).id());
    assert_eq!(moves(&mut game), [(first, to, 1, 1), (second, to, 2, 2)]);
}

/// 回復、ただのせる効果、取り除いた数を別の計算に使う効果は、のせ替えではない。
#[test]
fn healing_and_plain_placing_are_not_moves() {
    let place = |count| Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::Opponent),
        count,
    };
    let remove = Effect::RemoveDamageCounters {
        target: Target::This,
        count: Expr::Const(1),
        store: V0,
    };
    let heal = Effect::Heal {
        target: Target::This,
        amount: Expr::Const(10),
    };
    let doubled = Expr::Mul(Box::new(Expr::Count(V0)), Box::new(Expr::Const(2)));
    for effect in [
        Effect::seq([heal, place(Expr::Const(1))]),
        Effect::seq([remove.clone(), place(Expr::Const(1))]),
        Effect::seq([remove, place(doubled)]),
    ] {
        let mut game = resolving(Side::new().active(pokemon(MON).counters(2)), effect);
        assert_resolved(&mut game);
        assert_eq!(game.damage_counters(YOU), DamageCounters(1));
        assert_ne!(game.damage_counters(OPPONENT), DamageCounters(0));
        assert_eq!(moves(&mut game), []);
    }
    // 取り除くダメカンが無ければ、のせ替えていない。
    let effect = Effect::seq([
        Effect::RemoveDamageCounters {
            target: Target::This,
            count: Expr::Const(1),
            store: V0,
        },
        place(Expr::Count(V0)),
    ]);
    let mut game = resolving(Side::new().active(MON), effect);
    assert_resolved(&mut game);
    assert_eq!(moves(&mut game), []);
}

/// コインは状態の乱数から投げ、結果を出来事に出す。オモテの数を式で使える。
#[test]
fn coin_flips_come_from_the_rng_and_are_reported() {
    let effect = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(3)),
            store: V0,
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Mul(Box::new(Expr::Heads(V0)), Box::new(Expr::Const(2))),
        },
    ]);
    let mut game = scenario(Side::new().active(MON))
        .coins([Heads, Tails, Heads])
        .build();
    game.resolve(effect);
    assert_resolved(&mut game);
    assert_eq!(game.coins_left(), 0);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(4));
    let faces = events(&mut game, |event| {
        if let Event::EffectCoinFlipped { face, .. } = event {
            Some(face)
        } else {
            None
        }
    });
    assert_eq!(faces, [Heads, Tails, Heads]);
}

/// ウラが出るまで投げる。
#[test]
fn flipping_until_tails_counts_the_heads() {
    let effect = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::UntilTails,
            store: V0,
        },
        Effect::PlaceDamageCounters {
            target: Target::Active(PlayerSpec::Opponent),
            count: Expr::Heads(V0),
        },
    ]);
    let mut game = scenario(Side::new().active(MON))
        .coins([Heads, Heads, Tails, Heads])
        .build();
    game.resolve(effect);
    assert_resolved(&mut game);
    assert_eq!(game.coins_left(), 1);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
}

/// 上級ガイド p.25、33：入れ替える効果は、にげられないとき（にげるためのエネルギーが足りない）
/// でも使え、エネルギーをトラッシュしない。ベンチにもどったポケモンは受けていた効果がなくなる。
#[test]
fn switching_needs_no_retreat_cost_and_clears_effects_of_the_benched() {
    let you = Side::new()
        .active(pokemon(MON).energies([FIRE_ENERGY]))
        .bench(OTHER);
    let mut game = scenario(you).build();
    let active = game.active(YOU).card();
    game.state_mut()
        .apply_owners_effect(
            active,
            AppliedKind::Test(1),
            Duration::WhileInPlay,
            Origin::Attack(active),
        )
        .unwrap();
    let benched = game.bench(YOU, 0).card();
    game.resolve(Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::Switch {
            player: PlayerSpec::You,
            with: V0,
            receiver: SwitchReceiver::Active,
        },
    ]));
    assert_eq!(prompt(&mut game), EffectPrompt::Pokemon);
    game.choose(benched);
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).card(), benched);
    assert_eq!(game.bench(YOU, 0).card(), active);
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
    let cleared = events(&mut game, |event| {
        if let Event::EffectsCleared { pokemon } = event {
            Some(pokemon.card().idx())
        } else {
            None
        }
    });
    assert_eq!(cleared, [active]);
}

/// 付いているエネルギーを選んでトラッシュする。
#[test]
fn attached_energy_can_be_chosen_and_discarded() {
    let you = Side::new().active(pokemon(MON).energies([FIRE_ENERGY, WATER_ENERGY]));
    let mut game = resolving(
        you,
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Attached(Target::This),
                filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::Discard,
            },
        ]),
    );
    let water = game.active(YOU).energies()[1];
    assert_eq!(effect_decision(&mut game).choices(), [Choice::Card(water)]);
    game.choose(water);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [WATER_ENERGY]);
    assert_eq!(game.active(YOU).energies().len(), 1);
}

/// 「自分の場のポケモンについているエネルギーを選び、自分の別のポケモンにつけ替える」。
/// エネルギーはバトル場とベンチのどちらからも選べ、つけ替える先からは付いていたポケモンを除く。
#[test]
fn energy_moves_from_any_own_pokemon_to_another() {
    let you = Side::new()
        .active(pokemon(MON).energies([WATER_ENERGY]))
        .bench(pokemon(OTHER).energies([FIRE_ENERGY]))
        .bench(OTHER);
    let mut game = resolving(
        you,
        Effect::move_energy(CardFilter::BasicEnergyOf(EnergyType::Fire), V0, V1),
    );
    let fire = game.bench(YOU, 0).energies()[0];
    assert_eq!(effect_decision(&mut game).choices(), [Choice::Card(fire)]);
    game.choose(fire);
    let (active, empty) = (game.active(YOU).card(), game.bench(YOU, 1).card());
    assert_eq!(
        effect_decision(&mut game).choices(),
        [Choice::Card(active), Choice::Card(empty)]
    );
    game.choose(active);
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 2);
    assert!(game.bench(YOU, 0).energies().is_empty());
    // つけ替えたので、トラッシュには行かない。
    assert!(game.ids(YOU, Zone::Discard).is_empty());
}

/// 場のポケモンが 1 匹だけなら、つけ替える先が無いので何も変わらない（上級ガイド p.7）。
#[test]
fn moving_energy_with_a_single_pokemon_changes_nothing() {
    let effect = Effect::move_energy(CardFilter::BasicEnergy, V0, V1);
    let game = scenario(Side::new().active(pokemon(MON).energies([FIRE_ENERGY]))).build();
    let state = game.state();
    assert!(!crate::effect::change::may_change(
        state, &effect, YOU, None, None, None
    ));
    let game = scenario(
        Side::new()
            .active(pokemon(MON).energies([FIRE_ENERGY]))
            .bench(OTHER),
    )
    .build();
    assert!(crate::effect::change::may_change(
        game.state(),
        &effect,
        YOU,
        None,
        None,
        None
    ));
}

/// つけ替えられないときは、前の結果が残らないよう変数を空にする。
#[test]
fn moving_energy_without_another_pokemon_clears_its_vars() {
    let mut game = resolving(
        Side::new().active(MON).hand([FIRE_ENERGY]),
        Effect::seq([
            choose_from_hand(CardFilter::Any, Selection::Exactly(Expr::Const(1)), V0),
            Effect::move_energy(CardFilter::BasicEnergy, V0, V1),
            Effect::MoveCards {
                cards: V0,
                to: Destination::Discard,
            },
        ]),
    );
    let fire = card_in(&game, YOU, Zone::Hand, FIRE_ENERGY);
    game.choose(fire);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE_ENERGY]);
}

/// 選べるエネルギーが無ければ、つけ替える先を選ばせない。
#[test]
fn moving_energy_without_matching_energy_asks_nothing() {
    let mut game = resolving(
        Side::new()
            .active(pokemon(MON).energies([WATER_ENERGY]))
            .bench(OTHER),
        Effect::move_energy(CardFilter::BasicEnergyOf(EnergyType::Fire), V0, V1),
    );
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 1);
}

/// 「別のポケモン」を数える式は、変数で変わるので、使えるかの判定では空の変数で決めない。
#[test]
fn counting_other_pokemon_depends_on_the_vars() {
    let other = Expr::PokemonMatching {
        from: PokemonGroup::Field(PlayerSpec::You),
        filter: PokemonFilter::Other(V0),
    };
    let effect = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::when(Cond::Compare(other, Cmp::Eq, Expr::Const(0)), draw(1)),
    ]);
    let game = scenario(Side::new().active(MON).deck([OTHER])).build();
    assert!(crate::effect::change::may_change(
        game.state(),
        &effect,
        YOU,
        None,
        None,
        None
    ));
}

/// 「別のポケモン」は、前に選んだポケモンを除く。
#[test]
fn other_pokemon_excludes_the_chosen_one() {
    let choose = |filter, store| Effect::ChoosePokemon {
        chooser: PlayerSpec::You,
        from: PokemonGroup::Field(PlayerSpec::You),
        filter,
        selection: Selection::Exactly(Expr::Const(1)),
        store,
    };
    let mut game = resolving(
        Side::new().active(MON).bench(OTHER).bench(OTHER),
        Effect::seq([
            choose(PokemonFilter::Any, V0),
            choose(PokemonFilter::Other(V0), V1),
            Effect::PlaceDamageCounters {
                target: Target::Chosen(V1),
                count: Expr::Const(1),
            },
        ]),
    );
    let (active, first, second) = (
        game.active(YOU).card(),
        game.bench(YOU, 0).card(),
        game.bench(YOU, 1).card(),
    );
    game.choose(first);
    assert_eq!(
        effect_decision(&mut game).choices(),
        [Choice::Card(active), Choice::Card(second)]
    );
    game.choose(second);
    assert_resolved(&mut game);
    assert_eq!(game.bench(YOU, 1).damage_counters(), DamageCounters(1));
}

/// 効果を受ける側（docs/design-effects.md 4.1、上級ガイド p.25〜26、37）。
#[test]
fn each_instruction_names_its_recipient() {
    let opponent = PlayerSpec::Opponent;
    assert_eq!(
        counters_on_opponent(1).recipient(),
        Recipient::Pokemon(Target::Active(opponent))
    );
    assert_eq!(draw(1).recipient(), Recipient::Player(PlayerSpec::You));
    assert_eq!(
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand
        }
        .recipient(),
        Recipient::HoldersOf(V0)
    );
    // 相手のベンチポケモンを選んで出すなら、選んだポケモンが受ける。
    let Effect::Seq(gust) = Effect::gust_opponent(V0) else {
        panic!("順に行う効果");
    };
    assert_eq!(gust[1].recipient(), Recipient::Pokemon(Target::Chosen(V0)));
    // 相手のバトルポケモンをベンチと入れ替えるなら、バトルポケモンが受ける。
    let Effect::Seq(switch) = Effect::switch_opponent_active(V0) else {
        panic!("順に行う効果");
    };
    assert_eq!(
        switch[1].recipient(),
        Recipient::Pokemon(Target::Active(opponent))
    );
    assert_eq!(gust[0].recipient(), Recipient::Nobody);
    assert_eq!(Effect::Custom(CustomId(1)).recipient(), Recipient::Nobody);
}

/// 相手のベンチポケモンを選び、バトルポケモンと入れ替える。新しいバトルポケモンにダメカンをのせる。
#[test]
fn gusting_brings_the_chosen_bench_pokemon_out() {
    let mut game = Scenario::new(cards())
        .you(Side::new().active(MON).prizes([OTHER]))
        .opponent(Side::new().active(MON).bench(OTHER).prizes([OTHER]))
        .build();
    game.resolve(
        Effect::gust_opponent(V0).and_then(Effect::PlaceDamageCounters {
            target: Target::Chosen(V0),
            count: Expr::Const(2),
        }),
    );
    let benched = game.bench(OPPONENT, 0).card();
    game.choose(benched);
    assert_resolved(&mut game);
    assert_eq!(game.active(OPPONENT).card(), benched);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
}

/// 場のポケモンを山札の上にもどすと、付いているカードも一緒にもどり、受けていた効果は
/// なくなる（上級ガイド p.24）。
#[test]
fn returning_a_pokemon_to_the_deck_takes_its_cards_and_clears_effects() {
    let you = Side::new()
        .active(MON)
        .bench(pokemon(OTHER).energies([WATER_ENERGY]))
        .deck([FILLER]);
    let mut game = scenario(you).build();
    let benched = game.bench(YOU, 0).card();
    let active = game.active(YOU).card();
    game.state_mut()
        .apply_owners_effect(
            benched,
            AppliedKind::Test(1),
            Duration::WhileInPlay,
            Origin::Attack(active),
        )
        .unwrap();
    game.resolve(Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckTop,
        },
    ]));
    game.choose(benched);
    assert_resolved(&mut game);
    assert!(game.state().zones(YOU).bench().is_empty());
    assert_eq!(game.ids(YOU, Zone::Deck), [WATER_ENERGY, OTHER, FILLER]);
    let cleared = events(&mut game, |event| {
        if let Event::EffectsCleared { pokemon } = event {
            Some(pokemon.card().idx())
        } else {
            None
        }
    });
    assert_eq!(cleared, [benched]);
}

/// 山札の上から見たカードを、好きな順番で山札の下にもどす。
#[test]
fn looked_cards_can_be_put_on_the_bottom_in_any_order() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FIRE_ENERGY, FILLER]),
        Effect::seq([
            Effect::LookAtDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(2),
                store: V0,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Looked(V0),
                filter: CardFilter::Any,
                selection: Selection::All,
                store: V1,
            },
            Effect::MoveCards {
                cards: V1,
                to: Destination::DeckBottom,
            },
        ]),
    );
    let other = card_in(&game, YOU, Zone::Deck, OTHER);
    let energy = card_in(&game, YOU, Zone::Deck, FIRE_ENERGY);
    assert_eq!(prompt(&mut game), EffectPrompt::Order);
    // 見たカードは自分だけが知る。
    let state = game.state();
    assert!(state.card(other).unwrap().is_known_by(YOU));
    assert!(!state.card(other).unwrap().is_known_by(OPPONENT));
    game.choose(energy);
    game.choose(other);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Deck), [FILLER, FIRE_ENERGY, OTHER]);
}

/// 上級ガイド p.23〜24（G97）：トラッシュや山札にもどすカードは、効果を使った側ではなく持ち主の
/// 領域に置く。
#[test]
fn moved_cards_go_to_their_owners_zones() {
    let opponent_cards = |zone| CardSource::Zone {
        player: PlayerSpec::Opponent,
        zone,
    };
    let effect = Effect::seq([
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
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: opponent_cards(CardZone::Hand),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::MoveCards {
            cards: V1,
            to: Destination::DeckBottom,
        },
    ]);
    let mut game = Scenario::new(cards())
        .you(Side::new().active(MON).prizes([OTHER]))
        .opponent(
            Side::new()
                .active(pokemon(MON).energies([WATER_ENERGY]))
                .hand([FIRE_ENERGY])
                .prizes([OTHER]),
        )
        .build();
    let energy = game.active(OPPONENT).energies()[0];
    let in_hand = game.in_hand(OPPONENT, FIRE_ENERGY);
    game.resolve(effect);
    game.choose(energy);
    game.choose(in_hand);
    assert_resolved(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [WATER_ENERGY]);
    assert_eq!(game.ids(OPPONENT, Zone::Deck), [FIRE_ENERGY]);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
    assert!(game.ids(YOU, Zone::Deck).is_empty());
    assert_eq!(game.state().check_invariants(), Ok(()));
}

/// 山札の上からトラッシュし、トラッシュしたカードのうち条件に合う枚数を数える。山札が足りなければ、
/// あるだけトラッシュする（上級ガイド p.17）。
#[test]
fn discarded_deck_top_can_be_counted_by_filter() {
    let count_water = |count| {
        Effect::seq([
            Effect::DiscardDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(count),
                store: V0,
            },
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::CountOf(V0, CardFilter::BasicEnergyOf(EnergyType::Water)),
            },
        ])
    };
    let deck = [WATER_ENERGY, FIRE_ENERGY, WATER_ENERGY, WATER_ENERGY];
    let mut game = resolving(Side::new().active(MON).deck(deck), count_water(3));
    assert_resolved(&mut game);
    // 見ずにトラッシュするので、動かす前に見せる出来事は出さない。
    let revealed = events(&mut game, |event| {
        matches!(
            event,
            Event::CardRevealed { .. } | Event::HiddenCardRevealed { .. }
        )
        .then_some(())
    });
    assert!(revealed.is_empty());
    assert_eq!(
        game.ids(YOU, Zone::Discard),
        [WATER_ENERGY, FIRE_ENERGY, WATER_ENERGY]
    );
    assert_eq!(game.ids(YOU, Zone::Deck), [WATER_ENERGY]);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));

    let mut game = resolving(Side::new().active(MON).deck(deck), count_water(6));
    assert_resolved(&mut game);
    assert!(game.ids(YOU, Zone::Deck).is_empty());
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(3));
}

/// 「〜をすべて」は選ばずに集め、そのまま山札にもどせる。
#[test]
fn collecting_takes_every_matching_card_without_a_choice() {
    let you =
        Side::new()
            .active(MON)
            .deck([OTHER])
            .discard([WATER_ENERGY, FIRE_ENERGY, WATER_ENERGY]);
    let mut game = resolving(
        you,
        Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::BasicEnergyOf(EnergyType::Water),
                store: V0,
            },
            Effect::PlaceDamageCounters {
                target: Target::Active(PlayerSpec::Opponent),
                count: Expr::Count(V0),
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::DeckTop,
            },
        ]),
    );
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE_ENERGY]);
    assert_eq!(
        game.ids(YOU, Zone::Deck),
        [WATER_ENERGY, WATER_ENERGY, OTHER]
    );
}

/// 継続効果を期間つきでかける。受けた効果として記録し、派生値に反映する。
#[test]
fn continuous_effect_is_applied_for_the_duration() {
    use crate::applied::Phase;
    use crate::catalog::{ContinuousEffect, DamageCondition};

    let effect = ContinuousEffect::DamageTaken {
        amount: -30,
        when: DamageCondition::Always,
    };
    let mut game = resolving(
        Side::new().active(MON),
        Effect::ApplyContinuous {
            target: Target::This,
            effect,
            duration: Duration::ThisTurn,
        },
    );
    assert_resolved(&mut game);
    let active = game.active(YOU).id();
    let applied: Vec<AppliedKind> = game
        .state()
        .effects_on(active, Phase::Turn)
        .map(|(kind, _)| kind.clone())
        .collect();
    assert_eq!(applied, [AppliedKind::Continuous(effect)]);
    assert_eq!(
        Effect::ApplyContinuous {
            target: Target::This,
            effect,
            duration: Duration::ThisTurn,
        }
        .recipient(),
        Recipient::Pokemon(Target::This)
    );
}

/// 上級ガイド p.37：プレイヤーが受ける効果は、決めた期間だけ働き、保存して復元しても残る。
#[test]
fn a_player_effect_works_only_during_its_duration() {
    use crate::applied::Phase;
    use crate::catalog::{ContinuousEffect, TrainerKind};
    use crate::derived::compute_derived;

    let side = || Side::new().active(MON).deck([FILLER; 3]).prizes([OTHER]);
    let mut game = Scenario::new(cards()).you(side()).opponent(side()).build();
    game.resolve(Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::Opponent,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
        duration: Duration::OpponentsNextTurn,
        per: None,
    });
    assert_resolved(&mut game);
    let may_play = |game: &Game, player| {
        compute_derived(game.state(), Phase::Turn).may_play(player, TrainerKind::Item)
    };
    // 次の相手の番からなので、この番はまだ働かない。
    assert!(may_play(&game, OPPONENT));
    let json = serde_json::to_string(game.state()).unwrap();
    let restored =
        GameState::restore(&mut serde_json::Deserializer::from_str(&json), cards()).unwrap();
    assert_eq!(serde_json::to_string(&restored).unwrap(), json);

    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(!may_play(&game, OPPONENT));
    assert!(may_play(&game, YOU));
    game.end_turn();
    assert_resolved(&mut game);
    assert!(may_play(&game, OPPONENT));
    assert_eq!(game.state().player_effects().holders().count(), 0);
}

/// 「このポケモン」を選ばずに変数に入れ、付いているカードごと手札にもどす。
#[test]
fn collected_pokemon_moves_with_attached_cards() {
    let effect = Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ]);
    let mut game = resolving(
        Side::new()
            .active(pokemon(MON).energies([FIRE_ENERGY]))
            .bench(OTHER),
        effect,
    );
    let benched = game.bench(YOU, 0).card();
    game.choose(benched);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [MON, FIRE_ENERGY]);
    assert_eq!(game.id_of(game.active(YOU).card()), OTHER);
}

/// プレイヤーには場にいるかぎり働く期間ではかけないので、かけなかったときは「その後」を行わない。
#[test]
fn a_player_effect_while_in_play_is_not_applied() {
    use crate::catalog::{ContinuousEffect, TrainerKind};

    let effect = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::Opponent,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
        duration: Duration::WhileInPlay,
        per: None,
    }
    .and_then(draw(1));
    let mut game = resolving(Side::new().active(MON).deck([OTHER]), effect);
    assert_resolved(&mut game);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
    assert_eq!(game.state().player_effects().holders().count(), 0);
}

/// 山札の下から見たカードを、下から順に入れる。見たカードは自分だけが知る。
#[test]
fn looking_at_the_deck_bottom_takes_cards_from_the_bottom() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FIRE_ENERGY, FILLER]),
        Effect::seq([
            Effect::LookAtDeckBottom {
                player: PlayerSpec::You,
                count: Expr::Const(2),
                store: V0,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Looked(V0),
                filter: CardFilter::Any,
                selection: Selection::All,
                store: V1,
            },
        ]),
    );
    let bottom = card_in(&game, YOU, Zone::Deck, FILLER);
    let second = card_in(&game, YOU, Zone::Deck, FIRE_ENERGY);
    let top = card_in(&game, YOU, Zone::Deck, OTHER);
    let decision = effect_decision(&mut game);
    let choices = decision.choices();
    assert_eq!(choices.len(), 2);
    assert!(choices.contains(&Choice::Card(bottom)) && choices.contains(&Choice::Card(second)));
    let state = game.state();
    assert!(state.card(bottom).unwrap().is_known_by(YOU));
    assert!(!state.card(bottom).unwrap().is_known_by(OPPONENT));
    assert!(!state.card(top).unwrap().is_known_by(YOU));
}

/// 選べるカードの条件を、または・かつ・のぞくで組み合わせる。
#[test]
fn card_filters_combine() {
    let collect = |filter| {
        Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter,
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::Hand,
            },
        ])
    };
    let discard = [MON, OTHER, FILLER, FIRE_ENERGY, WATER_ENERGY];
    let fire_or_water_energy = CardFilter::PokemonOfType(EnergyType::Fire)
        .or(CardFilter::BasicEnergyOf(EnergyType::Water));
    let mut game = resolving(
        Side::new().active(MON).discard(discard),
        collect(fire_or_water_energy),
    );
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [MON, WATER_ENERGY]);

    let not_water = CardFilter::Pokemon.except(CardFilter::PokemonOfType(EnergyType::Water));
    let mut game = resolving(Side::new().active(MON).discard(discard), collect(not_water));
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [MON, FILLER]);

    let basic_water = CardFilter::BasicPokemon.and(CardFilter::PokemonOfType(EnergyType::Water));
    let mut game = resolving(
        Side::new().active(MON).discard(discard),
        collect(basic_water),
    );
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
}

/// 手札をすべてウラにして切り、山札の下にもどす。
fn hand_to_bottom(player: PlayerSpec) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player,
                zone: CardZone::Hand,
            },
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::ShuffleToDeckBottom { cards: V0 },
    ])
}

/// 「手札をすべてウラにして切り、山札の下にもどす。」もとの山札は上に残り、順は変わらない。
/// もどした順は、もどしたプレイヤーにも分からない。下の 5 枚のどこかにあることは分かる。
#[test]
fn hidden_cards_go_to_the_bottom_of_the_deck() {
    let hand = [FIRE_ENERGY, WATER_ENERGY, MON, OTHER, EVOLVED];
    let side = Side::new().active(MON).hand(hand).deck([FILLER, FILLER]);
    let mut game = resolving(side, hand_to_bottom(PlayerSpec::You));
    assert_resolved(&mut game);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
    let state = game.state();
    // 山札の並びは、下から上。
    let deck = state.zones(YOU).deck().to_vec();
    let mut bottom: Vec<CardId> = deck[..5].iter().map(|&card| game.id_of(card)).collect();
    bottom.sort();
    let mut expected = hand.to_vec();
    expected.sort();
    assert_eq!(bottom, expected);
    assert!(deck[5..].iter().all(|&card| game.id_of(card) == FILLER));
    for &card in &deck[..5] {
        let instance = state.card(card).unwrap();
        assert!(instance.is_known_by(YOU) && !instance.is_known_by(OPPONENT));
    }
    let seen = |viewer| {
        let seen = state.observe(viewer).player(YOU).deck().clone();
        assert_eq!(seen.positions(), []);
        seen.groups().to_vec()
    };
    let [group] = &seen(YOU)[..] else {
        panic!("もどした 5 枚が 1 つの組になる");
    };
    assert_eq!(group.from_top(), [2, 3, 4, 5, 6]);
    let mut cards = deck[..5].to_vec();
    cards.sort_unstable();
    let known: Vec<CardIdx> = group.cards().iter().map(|card| card.idx()).collect();
    assert_eq!(known, cards);
    assert_eq!(seen(OPPONENT), []);
}

/// 相手の手札から選んで山札の下に置いた人は、そのカードと位置、残りの手札を知っている。相手が
/// 引いても変わらない（docs/design-decisions.md 7.1）。
#[test]
fn whoever_chose_a_card_keeps_knowing_where_it_went() {
    let from_hand = |chooser| {
        Effect::seq([
            Effect::ChooseCards {
                chooser,
                from: CardSource::Zone {
                    player: PlayerSpec::Opponent,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::DeckBottom,
            },
            Effect::Draw {
                player: PlayerSpec::Opponent,
                count: Expr::Const(1),
            },
        ])
    };
    let game = |chooser| {
        let side = || Side::new().active(MON).prizes([OTHER]);
        let mut game = Scenario::new(cards())
            .you(side())
            .opponent(
                side()
                    .hand([FIRE_ENERGY, WATER_ENERGY, OTHER])
                    .deck([FILLER, FILLER]),
            )
            .build();
        game.resolve(from_hand(chooser));
        let chosen = game.in_hand(OPPONENT, WATER_ENERGY);
        game.choose(chosen);
        assert_resolved(&mut game);
        let seen = game.state().observe(YOU);
        let theirs = seen.player(OPPONENT);
        let hand: Vec<CardId> = theirs.hand().known().iter().map(|card| card.id()).collect();
        let deck: Vec<(u32, CardIdx)> = theirs
            .deck()
            .positions()
            .iter()
            .map(|at| (at.from_top(), at.card().idx()))
            .collect();
        (chosen, hand, deck)
    };
    let (chosen, hand, deck) = game(PlayerSpec::You);
    assert_eq!(hand, [FIRE_ENERGY, OTHER]);
    assert_eq!(deck, [(1, chosen)]);
    // 相手が自分で選んだら、どのカードかは分からない。
    let (_, hand, deck) = game(PlayerSpec::Opponent);
    assert_eq!((hand, deck), (Vec::new(), Vec::new()));
}

/// 相手が山札の上から何枚かを見て、1 枚を伏せて手札に加え、残りを動かしても、見た範囲より下の、位置を
/// 知っていたカードは動いていないと分かる。範囲の中のどれが動いたかは分からない。
#[test]
fn a_hidden_pick_from_the_looked_cards_keeps_what_lies_below() {
    for rest in [Destination::Discard, Destination::DeckBottom] {
        let mut views = Vec::new();
        for pick in 0..3 {
            let effect = Effect::seq([
                Effect::LookAtDeckTop {
                    player: PlayerSpec::You,
                    count: Expr::Const(3),
                    store: V0,
                },
                Effect::ChooseCards {
                    chooser: PlayerSpec::You,
                    from: CardSource::Looked(V0),
                    filter: CardFilter::Any,
                    selection: Selection::Exactly(Expr::Const(1)),
                    store: V1,
                },
                Effect::MoveCards {
                    cards: V1,
                    to: Destination::Hand,
                },
                Effect::CollectCards {
                    from: CardSource::Looked(V0),
                    filter: CardFilter::Any,
                    store: V1,
                },
                Effect::MoveCards {
                    cards: V1,
                    to: rest,
                },
            ]);
            let deck = [MON, OTHER, FIRE_ENERGY, WATER_ENERGY, FILLER, EVOLVED];
            let mut game = scenario(Side::new().active(MON).deck(deck)).build();
            let state = game.state_mut();
            // 山札の並びは、最後がいちばん上。
            let [below, first] = [3, 5].map(|from_top| state.zones(YOU).deck()[5 - from_top]);
            let top = *state.zones(YOU).deck().last().unwrap();
            // 相手は、上から 4 枚目と 6 枚目、いちばん上を知っている。
            for card in [below, first, top] {
                state.reveal_in_place(card, OPPONENT).unwrap();
            }
            game.resolve(effect);
            let choice = game.decision().choices()[pick];
            game.apply(choice);
            assert_resolved(&mut game);
            let state = game.state();
            assert_eq!(state.check_invariants(), Ok(()));
            let seen = state.observe(OPPONENT);
            let positions: Vec<(u32, CardIdx)> = seen
                .player(YOU)
                .deck()
                .positions()
                .iter()
                .map(|at| (at.from_top(), at.card().idx()))
                .collect();
            assert_eq!(positions, [(0, below), (2, first)]);
            assert_eq!(seen.player(YOU).hand().known(), []);
            views.push((seen, positions));
        }
        // 山札の下にもどすなら、どれを取っても同じに見える。
        if rest == Destination::DeckBottom {
            assert!(views.iter().all(|view| *view == views[0]));
        }
    }
}

/// 山札から選び、切ってから上に置いたカードは、選んだ人だけが位置を知っている。
#[test]
fn a_card_put_on_top_after_shuffling_is_known_to_whoever_chose_it() {
    let effect = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Deck,
            },
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::DeckTop,
        },
    ]);
    let side = Side::new().active(MON).deck([FILLER, OTHER, FIRE_ENERGY]);
    let mut game = resolving(side, effect);
    let chosen = card_in(&game, YOU, Zone::Deck, OTHER);
    game.choose(chosen);
    assert_resolved(&mut game);
    let positions = |viewer| {
        let seen = game.state().observe(viewer);
        let positions = seen.player(YOU).deck().positions().to_vec();
        positions
            .into_iter()
            .map(|at| (at.from_top(), at.card().idx()))
            .collect::<Vec<_>>()
    };
    assert_eq!(positions(YOU), [(0, chosen)]);
    assert_eq!(positions(OPPONENT), []);
}

/// 切ってからもどすので、どのカードがどこへ行ったかは、もどしたプレイヤーの出来事にも出さない。
#[test]
fn hidden_cards_move_face_down_for_both_players() {
    let side = Side::new().active(MON).hand([FIRE_ENERGY, OTHER]);
    let mut game = resolving(side, hand_to_bottom(PlayerSpec::You));
    assert_resolved(&mut game);
    let log = game.state_mut().take_events();
    for viewer in [YOU, OPPONENT] {
        let seen = log.view(viewer);
        let count = |pred: fn(&Event) -> bool| seen.iter().filter(|event| pred(event)).count();
        let hidden = count(|event| matches!(event, Event::HiddenCardMoved { .. }));
        let shown = count(|event| matches!(event, Event::CardMoved { .. }));
        assert_eq!((hidden, shown), (2, 0), "{viewer:?}");
    }
}

/// 切ってからもどすので、順はシードで変わる。
#[test]
fn the_order_of_hidden_cards_is_random() {
    let order = |seed: u8| {
        let hand = [FIRE_ENERGY, WATER_ENERGY, MON, OTHER, EVOLVED];
        let mut game = scenario(Side::new().active(MON).hand(hand))
            .seed([seed; 32])
            .build();
        game.resolve(hand_to_bottom(PlayerSpec::You));
        assert_resolved(&mut game);
        game.ids(YOU, Zone::Deck)
    };
    assert_eq!(order(1), order(1));
    assert!((2..10).any(|seed| order(seed) != order(1)));
}

/// 公式 Q&A のナンジャモ：もどすカードが無くても、どちらかがもどせば「その後」を行う。どちらの
/// 手札も無ければ行わない。
#[test]
fn hiding_no_cards_does_not_count_for_and_then() {
    for (opponent_hand, drawn) in [(1, 1), (0, 0)] {
        let effect = Effect::seq([
            hand_to_bottom(PlayerSpec::You),
            hand_to_bottom(PlayerSpec::Opponent),
        ])
        .and_then(draw(1));
        let mut game = Scenario::new(cards())
            .you(Side::new().active(MON).deck([FILLER]).prizes([OTHER]))
            .opponent(
                Side::new()
                    .active(MON)
                    .hand(vec![OTHER; opponent_hand])
                    .prizes([OTHER]),
            )
            .build();
        game.resolve(effect);
        assert_resolved(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), drawn);
        assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), opponent_hand);
    }
}

/// 山札を下から引く。足りなければ、あるだけ引く。どのカードを引いたかは、自分だけが知る。
#[test]
fn cards_are_drawn_from_the_bottom_of_the_deck() {
    let bottom = |count| Effect::DrawFromBottom {
        player: PlayerSpec::You,
        count: Expr::Const(count),
    };
    let deck = [OTHER, FIRE_ENERGY, FILLER];
    let mut game = resolving(Side::new().active(MON).deck(deck), bottom(2));
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [FILLER, FIRE_ENERGY]);
    assert_eq!(game.ids(YOU, Zone::Deck), [OTHER]);
    let drawn = card_in(&game, YOU, Zone::Hand, FILLER);
    assert!(!game.state().card(drawn).unwrap().is_known_by(OPPONENT));

    let mut game = resolving(Side::new().active(MON).deck(deck), bottom(5));
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 3);
}

/// 前に山札の下に置いたカードを引けば、位置を知っていた相手には、どのカードかが分かる。
#[test]
fn drawing_a_card_known_to_be_at_the_bottom_shows_which_it_is() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FILLER]),
        Effect::seq([]),
    );
    let known = card_in(&game, YOU, Zone::Deck, FILLER);
    game.state_mut().reveal_in_place(known, OPPONENT).unwrap();
    game.resolve(Effect::DrawFromBottom {
        player: PlayerSpec::You,
        count: Expr::Const(1),
    });
    assert_resolved(&mut game);
    assert!(game.state().card(known).unwrap().is_known_by(OPPONENT));
}

/// 公式 Q&A のマホイップとスコヴィラン：ついている基本エネルギーのタイプと、カードに書かれたタイプを比べる。
#[test]
fn pokemon_can_be_filtered_by_the_type_of_attached_basic_energy() {
    let filter = CardFilter::PokemonOfBasicEnergyOn(Target::This);
    for (energies, expected) in [
        (vec![FIRE_ENERGY], vec![MON, EVOLVED]),
        (vec![FIRE_ENERGY, WATER_ENERGY], vec![MON, OTHER, EVOLVED]),
        (vec![], vec![]),
    ] {
        let active = pokemon(MON).energies(energies);
        let hand = [MON, OTHER, FILLER, EVOLVED, FIRE_ENERGY];
        let mut game = scenario(Side::new().active(active).hand(hand)).build();
        game.resolve(Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Hand,
                },
                filter: filter.clone(),
                store: V0,
            },
            Effect::MoveCards {
                cards: V0,
                to: Destination::Discard,
            },
        ]));
        assert_resolved(&mut game);
        assert_eq!(game.ids(YOU, Zone::Discard), expected);
    }
}

/// 「このポケモンがバトル場をはなれたら、この効果はなくなる」。もどっても、なくなったまま。
#[test]
fn a_player_effect_can_end_when_its_user_leaves_the_active_spot() {
    use crate::catalog::{ContinuousEffect, TrainerKind};

    let effect = Effect::ApplyContinuousToPlayer {
        player: PlayerSpec::Opponent,
        recipients: Recipients::Players(Whose::Own),
        effect: ContinuousEffect::CannotPlay(TrainerKind::Item),
        duration: Duration::OpponentsNextTurnWhileUserActive,
        per: None,
    };
    let side = || {
        let side = Side::new().active(MON).bench(OTHER).deck([FILLER; 3]);
        side.hand([EVOLVED]).discard([OTHER]).prizes([OTHER; 2])
    };
    let started = || {
        let mut game = Scenario::new(cards()).you(side()).opponent(side()).build();
        game.resolve(effect.clone());
        assert_resolved(&mut game);
        game
    };
    let on_opponent = |game: &Game| game.state().player_effects().holders().count();

    let mut game = started();
    let json = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(json, cards()).unwrap();
    assert_eq!(&restored, game.state());
    let seen = game.state().observe(OPPONENT);
    assert!(seen.player(OPPONENT).effects()[0].while_user_active());
    // 相手のポケモンが入れ替わっても残る。
    let theirs = game.bench(OPPONENT, 0).card();
    game.state_mut().switch_active(OPPONENT, theirs).unwrap();
    assert_eq!(on_opponent(&game), 1);
    game.end_turn();
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    let may_play = |game: &Game| {
        let derived = game.state().derived();
        derived.may_play(OPPONENT, TrainerKind::Item)
    };
    assert!(!may_play(&game));
    let user = game.active(YOU).card();
    let benched = game.bench(YOU, 0).card();
    game.state_mut().switch_active(YOU, benched).unwrap();
    game.state_mut().switch_active(YOU, user).unwrap();
    assert_eq!(on_opponent(&game), 0);
    assert!(may_play(&game));

    let mut game = started();
    let user = game.active(YOU).card();
    game.state_mut().return_pokemon_to_hand(user).unwrap();
    assert_eq!(on_opponent(&game), 0);

    // 進化しても、バトル場をはなれない。
    let mut game = started();
    let (evolution, base) = (game.in_hand(YOU, EVOLVED), game.active(YOU).card());
    let hand = Location::new(YOU, Zone::Hand);
    game.state_mut().evolve(evolution, hand, base).unwrap();
    assert_eq!(on_opponent(&game), 1);

    // いちばん上のカードが替わっても、同じポケモンのまま。
    let own_active = Target::Active(PlayerSpec::You);
    game.resolve(Effect::Devolve {
        target: own_active,
        to: Destination::Hand,
    });
    assert_resolved(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), MON);
    assert_eq!(on_opponent(&game), 1);
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::BasicPokemon,
            store: V0,
        },
        Effect::ReplaceCard {
            card: V0,
            pokemon: own_active,
        },
    ]));
    assert_resolved(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), OTHER);
    assert_eq!(on_opponent(&game), 1);

    game.resolve(Effect::KnockOut { target: own_active });
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    assert_eq!(on_opponent(&game), 0);
}
