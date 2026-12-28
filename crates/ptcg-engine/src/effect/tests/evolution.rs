//! 山札から進化させる効果のテスト。根拠は公式 Q&A と上級ガイド p.8、16、31、53。

use super::*;
use crate::catalog::{
    ContinuousEffect, DeclaredWhen, Passive, PassiveCondition, Recipients, TriggerWhen,
};
use crate::condition::SpecialCondition;
use crate::config::{ChanceMode, GameConfig};
use crate::damage::DamageCounters;
use crate::decision::{ChanceOutcome, StepResult};
use crate::rng::GameRng;
use crate::testing::{Checked, OPPONENT, check_information_set, pokemon};

const BASIC: CardId = CardId(1);
/// [`BASIC`] から進化する。進化させたとき、1 回使える特性を持つ。
const STAGE1: CardId = CardId(2);
/// [`STAGE1`] から進化する。
const STAGE2: CardId = CardId(3);
const OTHER_BASIC: CardId = CardId(4);
/// [`OTHER_BASIC`] から進化する。
const OTHER_STAGE1: CardId = CardId(5);
/// 後攻プレイヤーの最初の番なら、出したばかりでも進化できる。[`STAGE1`] と同じ系統ではない。
const EARLY: CardId = CardId(6);
const EARLY_STAGE1: CardId = CardId(7);

/// ワザで、自分の場のポケモンを 1 匹ずつ山札から進化させる。
const CALLER: CardId = CardId(8);
const CALLER_STAGE1: CardId = CardId(9);
/// ワザのダメージを受けたとき、自分のポケモン 1 匹にダメカンを 1 個のせる。
const WATCHER: CardId = CardId(10);

const V2: Var = Var(2);

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Grass, 100);
    let early = Passive::new(Recipients::This, ContinuousEffect::EvolveAnyTurn);
    TestCatalog::new()
        .add_pokemon(BASIC, basic())
        .add_pokemon(
            STAGE1,
            basic()
                .evolves_from(Stage::Stage1, BASIC)
                .declared(DeclaredWhen::Evolved, draw(1)),
        )
        .add_pokemon(STAGE2, basic().evolves_from(Stage::Stage2, STAGE1))
        .add_pokemon(OTHER_BASIC, basic())
        .add_pokemon(
            OTHER_STAGE1,
            basic().evolves_from(Stage::Stage1, OTHER_BASIC),
        )
        .add_pokemon(
            EARLY,
            basic().ability([early.only_while(PassiveCondition::SecondPlayersFirstTurn)]),
        )
        .add_pokemon(EARLY_STAGE1, basic().evolves_from(Stage::Stage1, EARLY))
        .add_pokemon(
            CALLER,
            basic()
                .attack(&[], 10)
                .effect(evolve_all(Target::Field(PlayerSpec::You), Effect::seq([]))),
        )
        .add_pokemon(CALLER_STAGE1, basic().evolves_from(Stage::Stage1, CALLER))
        .add_pokemon(
            WATCHER,
            basic().trigger(
                TriggerWhen::Damaged,
                Effect::seq([
                    Effect::ChoosePokemon {
                        chooser: PlayerSpec::You,
                        from: PokemonGroup::Field(PlayerSpec::You),
                        filter: PokemonFilter::Any,
                        selection: Selection::Exactly(Expr::Const(1)),
                        store: V0,
                    },
                    Effect::PlaceDamageCounters {
                        target: Target::Chosen(V0),
                        count: Expr::Const(1),
                    },
                ]),
            ),
        )
        .build()
}

fn game(turn: u32, you: Side) -> Game {
    Scenario::new(cards())
        .turn(turn)
        .you(you.prizes([BASIC]))
        .opponent(Side::new().active(BASIC).prizes([BASIC]).deck([BASIC; 3]))
        .build()
}

fn evolutions(zone: CardZone, of: Target, store: Var) -> Effect {
    Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: CardSource::Zone {
            player: PlayerSpec::You,
            zone,
        },
        filter: CardFilter::EvolvesFrom(of, EvolveTiming::AnyTime),
        selection: Selection::Exactly(Expr::Const(1)),
        store,
    }
}

/// 「このポケモンから進化するカードを、自分の●●から1枚選び、このポケモンにのせて進化させる。」
fn evolve_this(zone: CardZone) -> Effect {
    Effect::seq([
        Effect::CollectPokemon {
            target: Target::This,
            store: V0,
        },
        evolutions(zone, Target::Chosen(V0), V1),
        Effect::Evolve {
            card: V1,
            pokemon: V0,
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
    ])
}

/// C++ 版は、山札が無ければ「かくせい」を選ばせない。公式では宣言できる（上級ガイド p.7、9〜11）。
#[test]
fn an_empty_deck_matters_only_in_the_compatible_mode() {
    let cards = || {
        let caller = TestPokemon::basic(EnergyType::Grass, 100);
        let caller = caller.attack_without_damage(&[]);
        TestCatalog::new()
            .add_pokemon(CALLER, caller.effect(evolve_this(CardZone::Deck)))
            .build()
    };
    let scenario = |deck: &[CardId]| {
        let you = Side::new().active(CALLER).prizes([CALLER]);
        Scenario::new(cards())
            .you(you.deck(deck.iter().copied()))
            .opponent(Side::new().active(CALLER).prizes([CALLER]))
    };
    assert_eq!(scenario(&[]).build().offered_attacks(), [0]);
    let compatible = |deck| scenario(deck).cabt_compatible().build().offered_attacks();
    assert!(compatible(&[]).is_empty());
    assert_eq!(compatible(&[CALLER]), [0]);
}

fn choices(game: &mut Game) -> Vec<CardId> {
    let decision = effect_decision(game);
    let cards = decision.choices().iter().filter_map(|choice| {
        if let Choice::Card(card) = choice {
            Some(*card)
        } else {
            None
        }
    });
    cards.map(|card| game.id_of(card)).collect()
}

/// 公式 Q&A のワザマシン エヴォリューション（後攻の最初の番、進化したばかりのポケモン）：効果での進化は、
/// 書かれていなければ時期の制限を受けない。ダメカンは残り、特殊状態はなくなる（上級ガイド p.9）。
#[test]
fn an_effect_evolves_from_the_deck_on_any_turn() {
    for turn in [1, 2, 3] {
        let active = pokemon(BASIC)
            .counters(3)
            .condition(SpecialCondition::Poisoned);
        let deck = [OTHER_STAGE1, STAGE2, STAGE1, BASIC];
        let mut game = game(turn, Side::new().active(active).deck(deck));
        game.resolve(evolve_this(CardZone::Deck));
        // 進化先のカードだけを選べる。1 進化をとばした 2 進化は、進化するカードではない。
        assert_eq!(choices(&mut game), [STAGE1]);
        let card = card_in(&game, YOU, Zone::Deck, STAGE1);
        game.choose(card);
        assert_resolved(&mut game);
        let evolved = game.active(YOU);
        assert_eq!(evolved.card(), card);
        assert_eq!(evolved.damage_counters(), DamageCounters(3));
        assert!(evolved.conditions().is_empty());
        assert_eq!(evolved.entered_turn(), Some(turn));
        assert_eq!(shuffles(&mut game), 1);
    }
}

/// 上級ガイド p.16：山札から条件つきで選ぶので、選ばなくてもよい。山札は切る。
#[test]
fn choosing_no_card_only_shuffles() {
    let mut game = game(3, Side::new().active(BASIC).deck([STAGE1, BASIC]));
    game.resolve(evolve_this(CardZone::Deck));
    game.done();
    assert_resolved(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), BASIC);
    assert_eq!(shuffles(&mut game), 1);
}

/// 公式 Q&A のハハコモリ「こそだて」とモロバレル：山札から進化させても、「手札から出して進化させたとき」の
/// 特性は使えない。手札からなら使える。
#[test]
fn only_evolving_from_the_hand_lets_the_ability_be_used() {
    for (zone, usable) in [(CardZone::Deck, false), (CardZone::Hand, true)] {
        let you = Side::new().active(BASIC).deck([BASIC, BASIC, STAGE1]);
        let mut game = game(3, you.hand([STAGE1]));
        game.resolve(evolve_this(zone));
        let place = if zone == CardZone::Deck {
            Zone::Deck
        } else {
            Zone::Hand
        };
        let card = card_in(&game, YOU, place, STAGE1);
        game.choose(card);
        assert_resolved(&mut game);
        let choice = Choice::UseAbility {
            pokemon: card,
            ability: crate::ids::AbilityIndex(0),
        };
        assert_eq!(game.offers(choice), usable, "{zone:?}");
    }
}

/// 公式 Q&A のミツル：効果で進化させた番に、手札からは続けて進化させられない。効果でなら、進化した番でも
/// 進化させられる。
#[test]
fn a_pokemon_evolved_by_an_effect_waits_a_turn_to_evolve_from_the_hand() {
    let you = Side::new()
        .active(BASIC)
        .hand([STAGE2])
        .deck([STAGE2, STAGE1]);
    let mut game = game(3, you);
    game.resolve(evolve_this(CardZone::Deck));
    let card = card_in(&game, YOU, Zone::Deck, STAGE1);
    game.choose(card);
    assert_resolved(&mut game);
    let evolve = Choice::Evolve {
        card: game.in_hand(YOU, STAGE2),
        target: card,
    };
    assert!(!game.offers(evolve));

    game.resolve(evolve_this(CardZone::Deck));
    let card = card_in(&game, YOU, Zone::Deck, STAGE2);
    game.choose(card);
    assert_resolved(&mut game);
    assert_eq!(game.id_of(game.active(YOU).card()), STAGE2);
}

/// 「ベンチポケモン全員からそれぞれ進化するカードを、1枚ずつ選び」。1 匹ごとに選び、選ばない
/// ポケモンがいてもよい。山札は最後に 1 回切る。
#[test]
fn each_pokemon_gets_its_own_card() {
    let you = Side::new()
        .active(BASIC)
        .bench(BASIC)
        .bench(STAGE1)
        .bench(OTHER_BASIC)
        .deck([STAGE1, STAGE1, STAGE2, OTHER_STAGE1]);
    let mut game = game(3, you);
    game.resolve(Effect::seq([
        Effect::CollectPokemon {
            target: Target::Bench(PlayerSpec::You),
            store: V0,
        },
        Effect::ForEachPokemon {
            pokemon: V0,
            each: V1,
            body: Box::new(Effect::seq([
                evolutions(CardZone::Deck, Target::Chosen(V1), V2),
                Effect::Evolve {
                    card: V2,
                    pokemon: V1,
                },
            ])),
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
    ]));
    assert_eq!(choices(&mut game), [STAGE1]);
    let card = card_in(&game, YOU, Zone::Deck, STAGE1);
    game.choose(card);
    assert_eq!(choices(&mut game), [STAGE2]);
    game.done();
    assert_eq!(choices(&mut game), [OTHER_STAGE1]);
    let card = card_in(&game, YOU, Zone::Deck, OTHER_STAGE1);
    game.choose(card);
    assert_resolved(&mut game);
    let bench = [0, 1, 2].map(|index| game.id_of(game.bench(YOU, index).card()));
    assert_eq!(bench, [STAGE1, STAGE1, OTHER_STAGE1]);
    assert_eq!(game.id_of(game.active(YOU).card()), BASIC);
    assert_eq!(shuffles(&mut game), 1);
}

/// 進化先を先に選ぶときは、そのカードへ進化できるポケモンだけを選べる。時期の制限を守る効果では、この番に
/// 出したポケモンと、おたがいの最初の番を除く（公式 Q&A の偉大な大樹）。
#[test]
fn the_timing_rule_can_be_kept() {
    let effect = |timing| {
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                filter: CardFilter::EvolvesFrom(Target::Field(PlayerSpec::You), timing),
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: PokemonGroup::Field(PlayerSpec::You),
                filter: PokemonFilter::EvolvesInto(V0, timing),
                selection: Selection::Exactly(Expr::Const(1)),
                store: V1,
            },
            Effect::Evolve {
                card: V0,
                pokemon: V1,
            },
        ])
    };
    // 場の BASIC は前からいて、手札の BASIC と OTHER_BASIC はこの番に出す。
    let ready = |turn| {
        let you = Side::new()
            .active(BASIC)
            .hand([BASIC, OTHER_BASIC])
            .deck([OTHER_STAGE1, STAGE1]);
        let mut game = game(turn, you);
        for id in [BASIC, OTHER_BASIC] {
            let card = game.in_hand(YOU, id);
            game.apply(Choice::PlayBasic { card });
        }
        game
    };
    for (timing, cards, bases) in [
        (EvolveTiming::ByRule, vec![STAGE1], 1),
        (EvolveTiming::AnyTime, vec![STAGE1, OTHER_STAGE1], 2),
    ] {
        let mut game = ready(3);
        game.resolve(effect(timing));
        assert_eq!(choices(&mut game), cards, "{timing:?}");
        let card = card_in(&game, YOU, Zone::Deck, STAGE1);
        game.choose(card);
        assert_eq!(choices(&mut game), vec![BASIC; bases], "{timing:?}");
    }
    let mut first = ready(2);
    first.resolve(effect(EvolveTiming::ByRule));
    assert_resolved(&mut first);
}

/// 公式 Q&A のオニスズメ「ぬけがけしんか」：後攻プレイヤーの最初の番だけ、出したばかりでも手札から
/// 進化できる。
#[test]
fn a_pokemon_can_evolve_on_the_second_players_first_turn() {
    for (turn, early) in [(1, false), (2, true), (3, false), (4, false)] {
        let you = Side::new()
            .active(BASIC)
            .hand([EARLY, EARLY_STAGE1, STAGE1]);
        let mut game = game(turn, you);
        let card = game.in_hand(YOU, EARLY);
        game.apply(Choice::PlayBasic { card });
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, EARLY_STAGE1),
            target: card,
        };
        assert_eq!(game.offers(evolve), early, "{turn}");
        // 特性を持たないポケモンは、ルールのとおり。
        let evolve = Choice::Evolve {
            card: game.in_hand(YOU, STAGE1),
            target: game.active(YOU).card(),
        };
        assert_eq!(game.offers(evolve), turn > 2, "{turn}");
    }
}

/// 山札を見て選んだのは自分だけで、相手には場に出たカードだけが見える。相手が山札にあると知っている同じ
/// カードは、1 枚ぶん分からなくなる（docs/design-decisions.md 7.1）。
#[test]
fn the_opponent_sees_only_the_evolved_card() {
    for evolves in [true, false] {
        let you = Side::new().active(BASIC).deck([STAGE1, STAGE1, STAGE2]);
        let mut game = game(3, you);
        game.decision();
        let shown = game.state().zones(YOU).deck()[..2].to_vec();
        for card in shown {
            game.state_mut().reveal(card, OPPONENT).unwrap();
        }
        game.resolve(evolve_this(CardZone::Deck));
        let decision = effect_decision(&mut game);
        let known = |game: &Game, viewer| {
            let view = game.state().observe(viewer);
            view.player(YOU).deck().known().len()
        };
        assert_eq!((known(&game, YOU), known(&game, OPPONENT)), (3, 2));
        if evolves {
            game.apply(decision.choices()[0]);
        } else {
            game.done();
        }
        assert_resolved(&mut game);
        // 切ったので、残りの山札はどちらも知らない。
        assert_eq!((known(&game, YOU), known(&game, OPPONENT)), (0, 0));
        let view = game.state().observe(OPPONENT);
        let active = view.player(YOU).active().unwrap().card().unwrap();
        assert_eq!(active.id(), if evolves { STAGE1 } else { BASIC });
    }
}

fn evolve_the_bench(first: Effect) -> Effect {
    evolve_all(Target::Bench(PlayerSpec::You), first)
}

fn evolve_all(target: Target, first: Effect) -> Effect {
    Effect::seq([
        Effect::CollectPokemon { target, store: V0 },
        Effect::ForEachPokemon {
            pokemon: V0,
            each: V1,
            body: Box::new(Effect::seq([
                first,
                evolutions(CardZone::Deck, Target::Chosen(V1), V2),
                Effect::Evolve {
                    card: V2,
                    pokemon: V1,
                },
            ])),
        },
        Effect::ShuffleDeck {
            player: PlayerSpec::You,
        },
    ])
}

/// 1 匹ずつ選んでいる途中でも、自分に見えるものだけから状態を作り直せ、続きを進められる。
#[test]
fn a_loop_can_be_rebuilt_in_the_middle() {
    let you = Side::new()
        .active(BASIC)
        .bench(BASIC)
        .bench(STAGE1)
        .bench(OTHER_BASIC)
        .deck([BASIC, STAGE1, STAGE2, OTHER_STAGE1, OTHER_BASIC]);
    let mut game = game(3, you);
    game.resolve(evolve_the_bench(Effect::seq([])));
    let mut sampler = GameRng::from_seed([5; 32]);
    let deck = [BASIC; 5];
    for card in [STAGE1, STAGE2, OTHER_STAGE1] {
        assert_eq!(choices(&mut game), [card]);
        let checked = check_information_set(game.state(), YOU, &deck, &mut sampler);
        assert_eq!(checked, Checked::Ok, "{card:?}");
        let info = game.state().information_set(YOU).unwrap();
        let mut built = info.determinize(&deck, &mut sampler).unwrap();
        while let StepResult::Decision(decision) = built.step()
            && decision.kind() != DecisionKind::MainAction
        {
            built.apply(decision.choices()[0]).unwrap();
        }
        let bench = built.zones(YOU).bench().iter();
        let bench: Vec<CardId> = bench
            .map(|pokemon| built.card(pokemon.card()).unwrap().id())
            .collect();
        assert_eq!(bench, [STAGE1, STAGE2, OTHER_STAGE1]);
        game.choose(card_in(&game, YOU, Zone::Deck, card));
    }
    assert_resolved(&mut game);
}

/// 1 匹ずつの効果の中で投げるコインも、外から決められる。
#[test]
fn coins_in_a_loop_can_come_from_outside() {
    let coin = Effect::seq([
        Effect::FlipCoins {
            player: PlayerSpec::You,
            flips: Flips::Times(Expr::Const(1)),
            store: Var(3),
        },
        Effect::when(Cond::heads(Var(3)), counters_on_opponent(1)),
    ]);
    let you = Side::new()
        .active(BASIC)
        .bench(BASIC)
        .bench(BASIC)
        .deck([STAGE1, STAGE1]);
    let mut game = Scenario::new(cards())
        .you(you.prizes([BASIC]))
        .opponent(Side::new().active(BASIC).prizes([BASIC]))
        .config(GameConfig {
            chance: ChanceMode::External,
            ..GameConfig::default()
        })
        .build();
    game.resolve(evolve_the_bench(coin));
    for (outcome, counters) in [(ChanceOutcome::Tails, 0), (ChanceOutcome::Heads, 1)] {
        assert!(matches!(game.step(), StepResult::Chance(_)));
        game.state_mut().apply_chance(outcome).unwrap();
        assert_eq!(choices(&mut game), [STAGE1]);
        assert_eq!(game.damage_counters(OPPONENT), DamageCounters(counters));
        game.choose(card_in(&game, YOU, Zone::Deck, STAGE1));
    }
    assert_resolved(&mut game);
}

fn assert_can_be_saved(game: &Game) {
    let state = game.state();
    assert_eq!(state.check_invariants(), Ok(()));
    let saved = serde_json::to_string(state).unwrap();
    let mut deserializer = serde_json::Deserializer::from_str(&saved);
    let restored = crate::state::GameState::restore(&mut deserializer, game.catalog()).unwrap();
    assert_eq!(&restored, state);
}

/// ワザを使ったポケモンが、そのワザで進化したあとも、続きの選択と「ダメージを受けたとき」の選択を待つ間に、
/// 保存して復元でき、見えるものだけから作り直せる（公式 Q&A のロケット団のニドリーナ「あくのめざめ」）。
#[test]
fn an_attacker_can_evolve_in_the_middle_of_its_attack() {
    let you = Side::new()
        .active(CALLER)
        .bench(BASIC)
        .prizes([BASIC])
        .deck([CALLER_STAGE1, STAGE1, BASIC]);
    let watchers = Side::new().active(WATCHER).bench(BASIC).prizes([BASIC]);
    let mut game = Scenario::new(cards())
        .you(you)
        .opponent(watchers.deck([BASIC; 3]))
        .build();
    let theirs = [WATCHER, BASIC, BASIC, BASIC, BASIC, BASIC];
    let mut sampler = GameRng::from_seed([5; 32]);
    game.use_attack(0);
    for card in [CALLER_STAGE1, STAGE1] {
        assert_eq!(choices(&mut game), [card]);
        assert_can_be_saved(&game);
        let checked = check_information_set(game.state(), YOU, &theirs, &mut sampler);
        assert_eq!(checked, Checked::Ok, "{card:?}");
        game.choose(card_in(&game, YOU, Zone::Deck, card));
    }
    assert_eq!(effect_decision(&mut game).player(), OPPONENT);
    assert_eq!(game.id_of(game.active(YOU).card()), CALLER_STAGE1);
    assert_can_be_saved(&game);
    let watcher = game.active(OPPONENT).card();
    game.choose(watcher);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(2));
}

/// 前の回で場を離れたポケモンのぶんは行わない。
#[test]
fn a_loop_skips_a_pokemon_that_has_left_play() {
    let you = Side::new().active(BASIC).bench(BASIC).bench(BASIC);
    let mut game = game(3, you.deck([STAGE1; 3]));
    let bench = |store| Effect::CollectPokemon {
        target: Target::Bench(PlayerSpec::You),
        store,
    };
    game.resolve(Effect::seq([
        bench(V0),
        Effect::ForEachPokemon {
            pokemon: V0,
            each: V1,
            body: Box::new(Effect::seq([
                draw(1),
                bench(V2),
                Effect::MoveCards {
                    cards: V2,
                    to: Destination::DeckBottom,
                },
            ])),
        },
    ]));
    assert_resolved(&mut game);
    assert!(game.state().zones(YOU).bench().is_empty());
    assert_eq!(game.ids(YOU, Zone::Hand), [STAGE1]);
}

/// 「このカードと入れ替える」。いちばん上のカードだけが替わり、もとのカードは山札にもどる。進化前のカード、
/// ダメカン、受けている効果、場に出た番は残る（公式 Q&A のイルカマン「マイティチェンジ」）。
#[test]
fn replacing_the_top_card_keeps_everything_else() {
    let effect = |choose_from: CardFilter| {
        Effect::seq([
            Effect::ApplyContinuous {
                target: Target::This,
                effect: ContinuousEffect::MaxHp(30),
                duration: crate::applied::Duration::WhileInPlay,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Deck,
                },
                filter: choose_from,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::ReplaceCard {
                card: V0,
                pokemon: Target::This,
            },
            Effect::ShuffleDeck {
                player: PlayerSpec::You,
            },
        ])
    };
    let start = || {
        let active = pokemon(BASIC)
            .counters(3)
            .condition(SpecialCondition::Poisoned);
        let you = Side::new().active(active).hand([STAGE1]);
        let mut game = game(3, you.deck([OTHER_STAGE1, BASIC]));
        let choice = Choice::Evolve {
            card: game.in_hand(YOU, STAGE1),
            target: game.active(YOU).card(),
        };
        game.apply(choice);
        game.decision();
        let evolved = game.active(YOU).card();
        let poisoned = SpecialCondition::Poisoned;
        game.state_mut()
            .apply_condition(evolved, poisoned, None)
            .unwrap();
        game
    };
    let mut game = start();
    let before = game.active(YOU).clone();
    game.resolve(effect(CardFilter::SameName(OTHER_STAGE1)));
    let card = card_in(&game, YOU, Zone::Deck, OTHER_STAGE1);
    game.choose(card);
    assert_resolved(&mut game);
    let after = game.active(YOU);
    assert_eq!(after.card(), card);
    assert_eq!(after.id(), before.id());
    assert_eq!(after.evolved_from(), before.evolved_from());
    assert_eq!(after.damage_counters(), DamageCounters(3));
    assert_eq!(after.conditions(), before.conditions());
    assert_eq!(after.entered_turn(), before.entered_turn());
    let derived = game.state().derived().pokemon(card).unwrap();
    assert_eq!(derived.max_hp(), Some(crate::catalog::Hp(130)));
    let mut deck = game.ids(YOU, Zone::Deck);
    deck.sort();
    assert_eq!(deck, [BASIC, STAGE1]);
    assert_can_be_saved(&game);
    // もとのカードが山札にもどったことは両者に分かり、どこにあるかは分からない。
    for viewer in PlayerId::ALL {
        let view = game.state().observe(viewer);
        let deck = view.player(YOU).deck();
        assert!(deck.positions().is_empty(), "{viewer:?}");
    }

    // 切る前なら、もとのカードが山札の上にあることが両者に見える。
    let mut unshuffled = start();
    let Effect::Seq(mut steps) = effect(CardFilter::SameName(OTHER_STAGE1)) else {
        panic!("効果の並びでない");
    };
    steps.pop();
    unshuffled.resolve(Effect::Seq(steps));
    let card = card_in(&unshuffled, YOU, Zone::Deck, OTHER_STAGE1);
    unshuffled.choose(card);
    assert_resolved(&mut unshuffled);
    for viewer in PlayerId::ALL {
        let view = unshuffled.state().observe(viewer);
        assert_eq!(view.player(YOU).deck().positions().len(), 1, "{viewer:?}");
    }

    // 選ばなければ、何も替わらない。
    let mut none = start();
    none.resolve(effect(CardFilter::SameName(OTHER_STAGE1)));
    none.done();
    assert_resolved(&mut none);
    assert_eq!(none.id_of(none.active(YOU).card()), STAGE1);
}

/// 入れ替える効果でしか場に出せないポケモンは、1 進化でもふしぎなアメでも進化できず、効果でベンチに出すために
/// 選べず、選んだカードがそれでもベンチに出ない（公式 Q&A のイルカマンexとスリーパー、キングドラex）。
#[test]
fn a_card_that_enters_only_by_replacing_enters_no_other_way() {
    const BANNED_STAGE1: CardId = CardId(11);
    const BANNED_STAGE2: CardId = CardId(12);
    const BANNED_BASIC: CardId = CardId(13);
    const BANNED: [CardId; 3] = [BANNED_STAGE1, BANNED_STAGE2, BANNED_BASIC];
    let basic = || TestPokemon::basic(EnergyType::Grass, 100);
    let stage = |stage, base| basic().evolves_from(stage, base);
    let cards = TestCatalog::new()
        .add_pokemon(BASIC, basic())
        .add_pokemon(STAGE1, stage(Stage::Stage1, BASIC))
        .add_pokemon(STAGE2, stage(Stage::Stage2, STAGE1))
        .add_pokemon(
            BANNED_STAGE1,
            stage(Stage::Stage1, BASIC).enters_only_by_replacing(),
        )
        .add_pokemon(
            BANNED_STAGE2,
            stage(Stage::Stage2, STAGE1).enters_only_by_replacing(),
        )
        .add_pokemon(BANNED_BASIC, basic().enters_only_by_replacing())
        .build();
    let start = |you: Side| {
        let opponent = Side::new().active(BASIC).prizes([BASIC]).deck([BASIC; 3]);
        let you = you.active(BASIC).prizes([BASIC]);
        Scenario::new(Arc::clone(&cards))
            .turn(3)
            .you(you)
            .opponent(opponent)
            .build()
    };
    let ids = |game: &mut Game| {
        let choices = game.decision().choices().to_vec();
        let cards = choices.into_iter().filter_map(|choice| {
            if let Choice::Card(card) = choice {
                Some(game.id_of(card))
            } else {
                None
            }
        });
        cards.collect::<Vec<_>>()
    };

    // 手札から。
    let mut hand = start(Side::new().hand(BANNED).hand([STAGE1]));
    let decision = hand.decision();
    let plays = decision
        .choices()
        .iter()
        .filter(|choice| matches!(choice, Choice::PlayBasic { .. } | Choice::Evolve { .. }));
    assert_eq!(plays.count(), 1);
    hand.resolve(Effect::ChooseCards {
        chooser: PlayerSpec::You,
        from: CardSource::Zone {
            player: PlayerSpec::You,
            zone: CardZone::Hand,
        },
        filter: CardFilter::SkipsStage1,
        selection: Selection::UpTo(Expr::Const(1)),
        store: V0,
    });
    assert_resolved(&mut hand);

    // 山札、トラッシュ、手札からベンチに出す効果。
    let any = || Selection::UpTo(Expr::Const(5));
    let bench = Destination::Bench;
    let mut deck = start(Side::new().deck(BANNED).deck([STAGE2]));
    deck.resolve(Effect::search_deck(CardFilter::Pokemon, any(), bench, V0));
    assert_eq!(ids(&mut deck), [STAGE2]);
    let mut looked = start(Side::new().deck(BANNED).deck([STAGE2]));
    looked.resolve(Effect::look_and_take(
        Expr::Const(4),
        CardFilter::Pokemon,
        any(),
        bench,
        V0,
        V1,
    ));
    assert_eq!(ids(&mut looked), [STAGE2]);
    for zone in [CardZone::Hand, CardZone::Discard] {
        let side = |cards: Vec<CardId>| {
            if zone == CardZone::Hand {
                Side::new().hand(cards)
            } else {
                Side::new().discard(cards)
            }
        };
        let take = || Effect::take_cards(zone, CardFilter::Pokemon, any(), bench, V0);
        let mut some = start(side([&BANNED[..], &[STAGE2]].concat()));
        some.resolve(take());
        assert_eq!(ids(&mut some), [STAGE2]);
        // ほかに出せるポケモンがいなければ、使っても何も変わらない。
        let none = start(side(BANNED.to_vec()));
        assert!(!may_change(none.state(), &take(), YOU, None, None, None));
    }

    // 選ばせ方によらず、ベンチには出ない。
    let mut forced = start(Side::new().discard(BANNED));
    forced.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: bench,
        },
    ]));
    assert_resolved(&mut forced);
    assert!(forced.state().zones(YOU).bench().is_empty());
    assert_eq!(forced.ids(YOU, Zone::Discard).len(), BANNED.len());
}
