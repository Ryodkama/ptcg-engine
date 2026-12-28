//! 効果の中の選択のテスト。根拠は上級ガイド p.16〜17、31、40〜41、61、68〜71。

use super::*;
use crate::decision::Picks;
use crate::testing::OPPONENT;
use crate::{GameConfig, RuleSet};

/// 自分のトラッシュから `selection` の数だけ選んで手札に加える。
fn recover(filter: CardFilter, selection: Selection) -> Effect {
    Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter,
            selection,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ])
}

/// 上級ガイド p.17、40：指定の数は任意に減らせない。対象が足りなければ、指定に一番近い数を選ぶ。
#[test]
fn exact_count_is_capped_by_what_is_there_and_cannot_be_cut_short() {
    let you = Side::new()
        .active(MON)
        .discard([FIRE_ENERGY, OTHER, FIRE_ENERGY]);
    let mut game = resolving(
        you,
        recover(CardFilter::BasicEnergy, Selection::Exactly(Expr::Const(3))),
    );
    let decision = effect_decision(&mut game);
    assert_eq!(decision.picks(), Picks::exactly(2));
    // 同じカードは 1 つの選択肢にまとめる。数が足りないうちは「終わり」を選べない。
    let fire = card_in(&game, YOU, Zone::Discard, FIRE_ENERGY);
    assert_eq!(decision.choices(), [Choice::Card(fire)]);
    game.choose(fire);
    let decision = effect_decision(&mut game);
    assert!(!decision.offers(Choice::Done));
    game.choose(decision.choices()[0].card());
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE_ENERGY, FIRE_ENERGY]);
    assert_eq!(game.ids(YOU, Zone::Discard), [OTHER]);
}

/// 上級ガイド p.40〜41：「●●まで」は、ワザなら 0 枚を選べる。
#[test]
fn up_to_allows_choosing_none() {
    let mut game = resolving(
        Side::new().active(MON).discard([OTHER]),
        recover(CardFilter::Any, Selection::UpTo(Expr::Const(2))),
    );
    let decision = effect_decision(&mut game);
    assert!(decision.offers(Choice::Done));
    game.done();
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [OTHER]);
}

/// 上級ガイド p.16、68〜69：山札から条件つきで選ぶときは、指定より少なくても 0 枚でもよい。
/// 「好きなカード」は指定の枚数を選ぶ。
#[test]
fn searching_the_deck_for_a_kind_may_find_nothing_but_any_card_must_be_taken() {
    let deck = [OTHER, FIRE_ENERGY, FILLER];
    let search = |filter| {
        Effect::search_deck(
            filter,
            Selection::Exactly(Expr::Const(1)),
            Destination::Hand,
            V0,
        )
    };

    let mut game = resolving(
        Side::new().active(MON).deck(deck),
        search(CardFilter::BasicEnergy),
    );
    let decision = effect_decision(&mut game);
    assert_eq!(prompt(&mut game), EffectPrompt::Cards);
    assert!(decision.offers(Choice::Done));

    // 組み合わせでも、どのカードも満たすなら「好きなカード」と同じ。
    for any in [
        CardFilter::Any,
        CardFilter::Any.or(CardFilter::Pokemon),
        CardFilter::AllOf(Vec::new()),
        CardFilter::Any.except(CardFilter::AnyOf(Vec::new())),
    ] {
        let mut game = resolving(Side::new().active(MON).deck(deck), search(any));
        let decision = effect_decision(&mut game);
        assert!(!decision.offers(Choice::Done));
        assert_eq!(decision.choices().len(), 3);
    }
}

/// 上級ガイド p.16、61：山札を見たら、何も選ばなくても山札を切る。選ぶ側は山札を見る。
#[test]
fn searching_shuffles_even_when_nothing_is_taken() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FILLER]),
        Effect::search_deck(
            CardFilter::BasicEnergy,
            Selection::Exactly(Expr::Const(1)),
            Destination::Hand,
            V0,
        ),
    );
    // 選べるものが無いので、判断を出さずに終える。
    assert_resolved(&mut game);
    assert_eq!(shuffles(&mut game), 1);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 選ぶ側は山札を見るが、相手は見ない。
#[test]
fn the_searcher_sees_the_deck_and_the_opponent_does_not() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FIRE_ENERGY]),
        Effect::search_deck(
            CardFilter::BasicEnergy,
            Selection::Exactly(Expr::Const(1)),
            Destination::Hand,
            V0,
        ),
    );
    effect_decision(&mut game);
    let energy = card_in(&game, YOU, Zone::Deck, FIRE_ENERGY);
    let card = game.state().card(energy).unwrap();
    assert!(card.is_known_by(YOU));
    assert!(!card.is_known_by(OPPONENT));
}

/// 「相手に見せて、手札に加える」：見せて手札に加えたカードは、相手も手札にあると知っている。
/// 移す出来事も、相手にカードを伏せずに出す（docs/design-decisions.md 7.1）。
#[test]
fn a_card_revealed_and_added_to_the_hand_stays_known_to_the_opponent() {
    let search = |revealed| {
        let search = if revealed {
            Effect::search_deck_revealed
        } else {
            Effect::search_deck
        };
        search(
            CardFilter::BasicEnergy,
            Selection::Exactly(Expr::Const(1)),
            Destination::Hand,
            V0,
        )
    };
    for revealed in [true, false] {
        let mut game = resolving(
            Side::new().active(MON).deck([OTHER, FIRE_ENERGY]),
            search(revealed),
        );
        let energy = card_in(&game, YOU, Zone::Deck, FIRE_ENERGY);
        game.choose(energy);
        assert_resolved(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [FIRE_ENERGY]);
        let card = game.state().card(energy).unwrap();
        assert!(card.is_known_by(YOU));
        assert_eq!(card.is_known_by(OPPONENT), revealed);
        let known = game
            .state()
            .observe(OPPONENT)
            .player(YOU)
            .hand()
            .known()
            .to_vec();
        assert_eq!(known.len(), usize::from(revealed));
        let seen = game
            .state_mut()
            .take_events()
            .view(OPPONENT)
            .into_iter()
            .any(|event| matches!(event, Event::CardMoved { card, .. } if card.idx() == energy));
        assert_eq!(seen, revealed);
    }
}

/// 上級ガイド p.31：ベンチに空きが無いとき、ベンチに出すワザは山札を見ずに終える。
#[test]
fn benching_from_the_deck_with_a_full_bench_does_not_look() {
    let mut you = Side::new().active(MON).deck([OTHER, MON]);
    for _ in 0..5 {
        you = you.bench(OTHER);
    }
    let mut game = resolving(
        you,
        Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::UpTo(Expr::Const(2)),
            Destination::Bench,
            V0,
        ),
    );
    assert_resolved(&mut game);
    assert_eq!(shuffles(&mut game), 0);
    let deck = card_in(&game, YOU, Zone::Deck, MON);
    assert!(!game.state().card(deck).unwrap().is_known_by(YOU));
}

/// ベンチに出すときは、空きより多くは選ばせない。
#[test]
fn benching_from_the_deck_chooses_at_most_the_room() {
    let mut you = Side::new().active(MON).deck([OTHER, MON, OTHER]);
    for _ in 0..4 {
        you = you.bench(OTHER);
    }
    let mut game = resolving(
        you,
        Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::UpTo(Expr::Const(2)),
            Destination::Bench,
            V0,
        ),
    );
    assert_eq!(effect_decision(&mut game).picks().max(), 1);
    let mon = card_in(&game, YOU, Zone::Deck, MON);
    game.choose(mon);
    assert_resolved(&mut game);
    assert_eq!(game.bench(YOU, 4).card(), mon);
    assert_eq!(shuffles(&mut game), 1);
}

/// 効果で山札からベンチに出すなら、進化ポケモンも進化前のカード無しで出せる（公式 Q&A のロトム
/// 「ロトコール」とロトムVSTAR）。進化したことにはならず、出した番には進化できない。きぜつすれば、その
/// カードのサイドの枚数をとられる。
#[test]
fn an_evolved_card_can_be_benched_from_the_deck() {
    const PRIZED: CardId = CardId(31);
    const NEXT: CardId = CardId(32);
    let stage1 = TestPokemon::basic(EnergyType::Fire, 130).evolves_from(Stage::Stage1, MON);
    let stage2 = TestPokemon::basic(EnergyType::Fire, 160).evolves_from(Stage::Stage2, PRIZED);
    let cards = catalog()
        .add_pokemon(PRIZED, stage1.prizes(2))
        .add_pokemon(NEXT, stage2)
        .build();
    let mut game = Scenario::new(cards)
        .you(
            Side::new()
                .active(MON)
                .hand([NEXT])
                .deck([PRIZED, OTHER, WATER_ENERGY, WATER_ENERGY])
                .prizes([OTHER]),
        )
        .opponent(Side::new().active(MON).deck([OTHER; 3]).prizes([OTHER; 3]))
        .turn(4)
        .build();
    game.resolve(Effect::search_deck(
        CardFilter::PokemonOfStage(Stage::Stage1),
        Selection::AnyNumber,
        Destination::Bench,
        V0,
    ));
    let card = card_in(&game, YOU, Zone::Deck, PRIZED);
    game.choose(card);
    if game.waiting() != (YOU, DecisionKind::MainAction) {
        game.done();
    }
    assert_resolved(&mut game);
    let benched = game.bench(YOU, 0);
    assert_eq!(benched.card(), card);
    assert!(benched.evolved_from().is_empty());
    assert_eq!(benched.damage_counters().0, 0);

    let evolve = Choice::Evolve {
        card: game.in_hand(YOU, NEXT),
        target: card,
    };
    assert!(!game.offers(evolve));
    // この番に進化したことにはならない
    game.resolve(Effect::switch_own_active(V1));
    if game.waiting() != (YOU, DecisionKind::MainAction) {
        game.choose(card);
    }
    assert_resolved(&mut game);
    game.resolve(Effect::when(
        Cond::Evolved(Target::Active(PlayerSpec::You)),
        counters_on_opponent(1),
    ));
    assert_resolved(&mut game);
    assert_eq!(game.damage_counters(OPPONENT).0, 0);

    // 次の自分の番には進化できる
    game.end_turn();
    game.end_turn();
    assert!(game.offers(evolve));

    // HP 130 で、きぜつすると相手はサイドを 2 枚とる
    game.place_damage_counters(card, 12);
    game.resolve(Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::You),
        count: Expr::Const(0),
    });
    assert_eq!(game.active(YOU).card(), card);
    game.resolve(Effect::PlaceDamageCounters {
        target: Target::Active(PlayerSpec::You),
        count: Expr::Const(1),
    });
    while !matches!(game.waiting().1, DecisionKind::TakePrize { .. }) {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 2 })
    );
}

/// エネルギーなど、ポケモンでないカードは出せない。
#[test]
fn only_pokemon_can_be_benched() {
    let effect = Effect::take_cards(
        CardZone::Discard,
        CardFilter::Any,
        Selection::Exactly(Expr::Const(1)),
        Destination::Bench,
        V0,
    );
    let mut game = resolving(Side::new().active(MON).discard([WATER_ENERGY]), effect);
    if game.waiting() != (YOU, DecisionKind::MainAction) {
        let energy = card_in(&game, YOU, Zone::Discard, WATER_ENERGY);
        game.choose(energy);
    }
    assert_resolved(&mut game);
    assert!(game.state().zones(YOU).bench().is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard), [WATER_ENERGY]);
}

/// ベンチが満員で山札を見なかったときは、前の探索で選んだカードを結果に残さない。
#[test]
fn a_skipped_search_leaves_no_earlier_result() {
    let mut you = Side::new().active(MON).deck([OTHER, MON, FILLER]);
    for _ in 0..4 {
        you = you.bench(OTHER);
    }
    let search = || {
        Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::Exactly(Expr::Const(1)),
            Destination::Bench,
            V0,
        )
    };
    let mut game = resolving(
        you,
        Effect::seq([
            search(),
            search(),
            Effect::when(
                Cond::Compare(Expr::Count(V0), Cmp::Gt, Expr::Const(0)),
                draw(1),
            ),
        ]),
    );
    let mon = card_in(&game, YOU, Zone::Deck, MON);
    game.choose(mon);
    assert_resolved(&mut game);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 公式 Q&A のマサキの転送：山札の上から見たカードを、もどすカードが 1 枚も無くても山札を切る。
/// 上級ガイド p.70〜71 の書き方とは違う（docs/design-effects.md 2.3）。
#[test]
fn looking_at_the_top_shuffles_even_when_no_card_goes_back() {
    let look = || {
        Effect::look_and_take(
            Expr::Const(2),
            CardFilter::Any,
            Selection::AnyNumber,
            Destination::Hand,
            V0,
            V1,
        )
    };
    let deck = [OTHER, FIRE_ENERGY, FILLER];

    // 2 枚とも加えても、残りの山札を切る。山札が 0 枚になっても止まらない。
    for deck in [&deck[..], &deck[..2]] {
        let side = Side::new().active(MON).deck(deck.iter().copied());
        let mut game = resolving(side, look());
        for _ in 0..2 {
            let card = effect_decision(&mut game).choices()[0].card();
            game.choose(card);
        }
        assert_resolved(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [OTHER, FIRE_ENERGY]);
        assert_eq!(shuffles(&mut game), 1);
    }

    // 1 枚だけ加えたら、残りを山札にもどして切る。
    let mut game = resolving(Side::new().active(MON).deck(deck), look());
    let other = card_in(&game, YOU, Zone::Deck, OTHER);
    // 見るのは上から 2 枚だけ。
    assert_eq!(
        effect_decision(&mut game).choices(),
        [
            Choice::Card(other),
            Choice::Card(card_in(&game, YOU, Zone::Deck, FIRE_ENERGY)),
            Choice::Done
        ]
    );
    game.choose(other);
    game.done();
    assert_resolved(&mut game);
    assert_eq!(shuffles(&mut game), 1);
}

/// 順番を選ぶ判断：手札のカードを 1 枚ずつ選び、選んだ順に山札の下に置く。
#[test]
fn ordering_puts_cards_in_the_chosen_order() {
    let mut game = resolving(
        Side::new()
            .active(MON)
            .hand([OTHER, FIRE_ENERGY])
            .deck([FILLER]),
        Effect::seq([
            choose_from_hand(CardFilter::Any, Selection::All, V0),
            Effect::MoveCards {
                cards: V0,
                to: Destination::DeckBottom,
            },
        ]),
    );
    assert_eq!(prompt(&mut game), EffectPrompt::Order);
    let energy = game.in_hand(YOU, FIRE_ENERGY);
    game.choose(energy);
    let other = game.in_hand(YOU, OTHER);
    // 残りが 1 枚でも、順番を決める判断として出す。
    assert_eq!(effect_decision(&mut game).choices(), [Choice::Card(other)]);
    game.choose(other);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Deck), [FILLER, FIRE_ENERGY, OTHER]);
}

/// 「のぞむなら」に答える。
#[test]
fn optional_part_runs_only_when_wanted() {
    let effect = || Effect::Optional {
        chooser: PlayerSpec::You,
        effect: Box::new(draw(1)),
    };
    let mut game = resolving(Side::new().active(MON).deck([OTHER]), effect());
    assert_eq!(prompt(&mut game), EffectPrompt::YesNo);
    game.yes();
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);

    let mut game = resolving(Side::new().active(MON).deck([OTHER]), effect());
    game.no();
    assert_resolved(&mut game);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 効果の中から 1 つを選ぶ。選ぶのは指定したプレイヤー。
#[test]
fn choosing_one_runs_the_chosen_option() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER]),
        Effect::ChooseOne {
            chooser: PlayerSpec::Opponent,
            options: vec![draw(1), counters_on_opponent(2)],
        },
    );
    let decision = effect_decision(&mut game);
    assert_eq!(decision.player(), OPPONENT);
    assert_eq!(prompt(&mut game), EffectPrompt::Option { count: 2 });
    game.choose_option(1);
    assert_resolved(&mut game);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
    assert_eq!(game.damage_counters(OPPONENT).0, 2);
}

trait ChoiceCard {
    fn card(&self) -> CardIdx;
}

impl ChoiceCard for Choice {
    fn card(&self) -> CardIdx {
        let Choice::Card(card) = *self else {
            panic!("カードの選択肢ではない：{self:?}");
        };
        card
    }
}

/// 山札の上から見てベンチに出すときも、空きが無ければ山札を見ない（上級ガイド p.31）。
#[test]
fn looking_to_bench_with_a_full_bench_does_not_look() {
    let mut you = Side::new().active(MON).deck([OTHER, MON]);
    for _ in 0..5 {
        you = you.bench(OTHER);
    }
    let mut game = resolving(
        you,
        Effect::look_and_take(
            Expr::Const(2),
            CardFilter::BasicPokemon,
            Selection::AnyNumber,
            Destination::Bench,
            V0,
            V1,
        ),
    );
    assert_resolved(&mut game);
    assert_eq!(shuffles(&mut game), 0);
    let top = card_in(&game, YOU, Zone::Deck, OTHER);
    assert!(!game.state().card(top).unwrap().is_known_by(YOU));
}

/// 「すべて」をベンチに出すときも、空きより多くは選ばせない。
#[test]
fn benching_all_is_limited_by_the_room() {
    let mut you = Side::new().active(MON).deck([OTHER, MON, OTHER]);
    for _ in 0..4 {
        you = you.bench(OTHER);
    }
    let mut game = resolving(
        you,
        Effect::search_deck(
            CardFilter::BasicPokemon,
            Selection::All,
            Destination::Bench,
            V0,
        ),
    );
    assert_eq!(effect_decision(&mut game).picks().max(), 1);
}

/// 見たカードから相手が選ぶときは、相手にもそのカードを見せる。
#[test]
fn the_opponent_choosing_from_looked_cards_sees_them() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FIRE_ENERGY]),
        Effect::seq([
            Effect::LookAtDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(1),
                store: V0,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::Opponent,
                from: CardSource::Looked(V0),
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V1,
            },
        ]),
    );
    assert_eq!(effect_decision(&mut game).player(), OPPONENT);
    let top = card_in(&game, YOU, Zone::Deck, OTHER);
    assert!(game.state().card(top).unwrap().is_known_by(OPPONENT));
}

/// 「好きなようにつける」：選んだエネルギーを 1 枚ずつ、選んだポケモンにつける。
#[test]
fn chosen_energy_is_attached_one_by_one_as_chosen() {
    let mut game = resolving(
        Side::new()
            .active(MON)
            .bench(OTHER)
            .discard([FIRE_ENERGY, FIRE_ENERGY]),
        Effect::seq([
            Effect::ChooseCards {
                chooser: PlayerSpec::You,
                from: CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(2)),
                store: V0,
            },
            Effect::attach_freely(V0, PokemonGroup::Field(PlayerSpec::You), V1, Var(2)),
        ]),
    );
    for _ in 0..2 {
        let Some(&Choice::Card(card)) = effect_decision(&mut game).choices().first() else {
            panic!("カードを選ぶ判断ではない");
        };
        game.choose(card);
    }
    let (active, benched) = (game.active(YOU).card(), game.bench(YOU, 0).card());
    for to in [active, benched] {
        assert_eq!(prompt(&mut game), EffectPrompt::Cards);
        let Some(&Choice::Card(energy)) = effect_decision(&mut game).choices().first() else {
            panic!("カードを選ぶ判断ではない");
        };
        game.choose(energy);
        assert_eq!(prompt(&mut game), EffectPrompt::Pokemon);
        game.choose(to);
    }
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 1);
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);
}

/// `LIMITED` と炎エネルギーを選んでつける場面。`LIMITED` は、`OTHER` にしかつけられない。
fn attaching_limited(rules: RuleSet, bench: Option<CardId>) -> (Game, CardIdx, CardIdx) {
    let cards = catalog()
        .add_special_energy(LIMITED, crate::Provides::AllTypes, 1)
        .attach_only_to(LIMITED, [OTHER]);
    let mut you = Side::new().active(MON).discard([LIMITED, FIRE_ENERGY]);
    if let Some(bench) = bench {
        you = you.bench(bench);
    }
    let mut game = Scenario::new(cards.build())
        .you(you)
        .opponent(Side::new().active(MON))
        .config(GameConfig {
            rules,
            ..GameConfig::default()
        })
        .build();
    game.resolve(Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: CardZone::Discard,
            },
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(2)),
            store: V0,
        },
        Effect::attach_freely(V0, PokemonGroup::Field(PlayerSpec::You), V1, Var(2)),
    ]));
    let limited = card_in(&game, YOU, Zone::Discard, LIMITED);
    let fire = card_in(&game, YOU, Zone::Discard, FIRE_ENERGY);
    game.choose(limited);
    game.choose(fire);
    (game, limited, fire)
}

const LIMITED: CardId = CardId(91);

/// つけられないポケモンも選べて、つけたあとにトラッシュする（公式 Q&A のブルンゲル「おせっかい」とストロング
/// エネルギー）。
#[test]
fn energy_attached_where_it_cannot_stay_is_discarded() {
    let (mut game, limited, fire) = attaching_limited(RuleSet::Official, Some(OTHER));
    let (active, benched) = (game.active(YOU).card(), game.bench(YOU, 0).card());
    game.choose(limited);
    assert!(game.offers(Choice::Card(benched)));
    game.state_mut().take_events();
    game.choose(active);
    game.choose(fire);
    game.choose(active);
    assert_resolved(&mut game);
    let events = game.state_mut().take_events();
    let events = events.view(YOU);
    let attached = |event: &&Event| matches!(event, Event::EnergyAttached { .. });
    assert_eq!(events.iter().filter(attached).count(), 2);
    assert_eq!(game.active(YOU).energies(), [fire]);
    assert_eq!(game.ids(YOU, Zone::Discard), [LIMITED]);
}

/// 互換モードでは、つける先に、選んだエネルギーをつけられるポケモンだけを選べる（#234）。
#[test]
fn only_pokemon_that_can_hold_the_energy_are_offered() {
    let (mut game, limited, fire) = attaching_limited(RuleSet::CabtCompatible, Some(OTHER));
    let (active, benched) = (game.active(YOU).card(), game.bench(YOU, 0).card());
    game.choose(limited);
    assert_eq!(prompt(&mut game), EffectPrompt::Pokemon);
    assert!(!game.offers(Choice::Card(active)));
    game.choose(benched);
    game.choose(fire);
    assert!(game.offers(Choice::Card(benched)));
    game.choose(active);
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies(), [fire]);
    assert_eq!(game.bench(YOU, 0).energies(), [limited]);
}

/// 互換モードでは、どのポケモンにもつけられないエネルギーは、もう一度選べず、ほかのエネルギーをつけ残さない（#234）。
#[test]
fn an_energy_that_cannot_be_attached_is_not_offered_again() {
    let (mut game, limited, fire) = attaching_limited(RuleSet::CabtCompatible, None);
    let active = game.active(YOU).card();
    game.choose(limited);
    assert_eq!(prompt(&mut game), EffectPrompt::Cards);
    assert!(!game.offers(Choice::Card(limited)));
    game.choose(fire);
    game.choose(active);
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies(), [fire]);
    assert_eq!(game.ids(YOU, Zone::Discard), [LIMITED]);
}

/// 選んだカードから選び直すとき、山札のカードは選ぶ側に見せ、条件つきなら 0 枚でもよい
/// （上級ガイド p.16、68〜69）。
#[test]
fn choosing_again_from_chosen_deck_cards_shows_them_to_the_chooser() {
    let mut game = resolving(
        Side::new().active(MON).deck([OTHER, FIRE_ENERGY]),
        Effect::seq([
            Effect::LookAtDeckTop {
                player: PlayerSpec::You,
                count: Expr::Const(2),
                store: V0,
            },
            Effect::ChooseCards {
                chooser: PlayerSpec::Opponent,
                from: CardSource::Chosen(V0),
                filter: CardFilter::BasicEnergy,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V1,
            },
        ]),
    );
    let decision = effect_decision(&mut game);
    assert_eq!(decision.player(), OPPONENT);
    assert_eq!(decision.picks().min(), 0);
    let energy = card_in(&game, YOU, Zone::Deck, FIRE_ENERGY);
    assert!(game.state().card(energy).unwrap().is_known_by(OPPONENT));
}

/// 「自分の山札から「●●」を1枚選び」。名前で選ぶ。
#[test]
fn cards_can_be_chosen_by_name() {
    const REPRINT: CardId = CardId(90);
    let cards = catalog()
        .add_pokemon(
            REPRINT,
            TestPokemon::basic(EnergyType::Water, 60).named_as(OTHER),
        )
        .build();
    let mut game = Scenario::new(cards)
        .you(
            Side::new()
                .active(MON)
                .discard([OTHER, MON, REPRINT, FIRE_ENERGY])
                .prizes([OTHER]),
        )
        .opponent(Side::new().active(MON).prizes([OTHER]))
        .build();
    game.resolve(Effect::take_cards(
        CardZone::Discard,
        CardFilter::SameName(OTHER),
        Selection::UpTo(Expr::Const(2)),
        Destination::Hand,
        V0,
    ));
    let offered: Vec<CardId> = game
        .decision()
        .choices()
        .iter()
        .filter_map(|choice| {
            if let Choice::Card(card) = choice {
                Some(game.id_of(*card))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(offered, [OTHER, REPRINT]);
}
