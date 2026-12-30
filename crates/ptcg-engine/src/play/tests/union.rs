//! 4 枚を組み合わせて 1 匹になるポケモン V-UNION（#195）。根拠は公式 Q&A のポケモンV-UNION。

use super::*;
use crate::catalog::{AttackLender, Hp, RetreatCost};
use crate::damage::DamageCounters;
use crate::determinize::PokemonSituation;
use crate::effect::matches_filter;
use crate::event::Event;
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};

const PLAIN: CardId = CardId(1);
/// 300 ダメージのワザを持つ。
const STRIKER: CardId = CardId(2);
const FIRE: CardId = CardId(11);
/// 自分のベンチポケモンを 1 匹、手札にもどすグッズ。
const BOUNCE: CardId = CardId(21);
/// 手札からカードを出せなくするスタジアム。
const NO_HAND: CardId = CardId(51);
/// トラッシュのたねポケモンのワザを使えるようにするスタジアム。
const LENDS_DISCARD: CardId = CardId(52);
/// おたがいの場のポケモンのワザを使えるようにするスタジアム。
const LENDS_FIELD: CardId = CardId(53);
/// 「左上」「右上」「左下」「右下」。
const PARTS: [CardId; 4] = [CardId(31), CardId(32), CardId(33), CardId(34)];
/// [`PARTS`] とは違う名前の V-UNION。
const OTHERS: [CardId; 4] = [CardId(41), CardId(42), CardId(43), CardId(44)];

fn cards() -> Arc<dyn CardCatalog> {
    let union = TestPokemon::basic(EnergyType::Fire, 300)
        .prizes(3)
        .retreat(0)
        .weak_to(EnergyType::Water, 2)
        .resists(EnergyType::Grass, 30)
        .attack(&[], 50);
    let bounce = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Bench(PlayerSpec::You),
            filter: PokemonFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        move_to(Destination::Hand),
    ]);
    let no_hand = Passive::new(
        Recipients::Players(Whose::Both),
        ContinuousEffect::CannotPlayFromHand,
    );
    let lends = |lender| {
        let everyone = Recipients::Field(FieldFilter::new(Whose::Both, Position::Any));
        Passive::new(everyone, ContinuousEffect::UseAttacksOf(lender))
    };
    TestCatalog::new()
        .add_pokemon(PLAIN, TestPokemon::basic(EnergyType::Fire, 100))
        .add_pokemon(
            STRIKER,
            TestPokemon::basic(EnergyType::Colorless, 100).attack(&[], 300),
        )
        .add_energy(FIRE, EnergyType::Fire)
        .add_item(BOUNCE, UseEffect::new(bounce))
        .add_stadium(NO_HAND, [no_hand])
        .add_stadium(
            LENDS_DISCARD,
            [lends(AttackLender::OwnDiscardedBasicsOfAnyKind)],
        )
        .add_stadium(LENDS_FIELD, [lends(AttackLender::BothFields)])
        .add_union(&PARTS, &union)
        .add_union(&OTHERS, &union)
        .build()
}

fn table(you: Side) -> Game {
    let opponent = Side::new().active(STRIKER).deck([FIRE; 3]);
    Scenario::new(cards())
        .you(you.prizes([FIRE; 6]).deck([FIRE; 3]))
        .opponent(opponent.prizes([FIRE; 6]))
        .build()
}

/// トラッシュのカードから出せる V-UNION の、いちばん上になるカード。
fn unions(game: &mut Game) -> Vec<CardIdx> {
    let decision = game.decision();
    let choices = decision.choices().iter();
    let cards = choices.filter_map(|&choice| {
        if let Choice::UseInDiscard { card } = choice {
            Some(card)
        } else {
            None
        }
    });
    cards.collect()
}

fn unite(game: &mut Game) -> CardIdx {
    let card = unions(game)[0];
    game.apply(Choice::UseInDiscard { card });
    game.decision();
    card
}

fn ids(game: &Game, cards: &[CardIdx]) -> Vec<CardId> {
    cards.iter().map(|&card| game.id_of(card)).collect()
}

fn saved_and_restored(game: &Game) {
    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
    assert_eq!(restored.check_invariants(), Ok(()));
}

/// トラッシュに 4 種類がそろったときだけ、自分の番にベンチに出せる。同じ種類の 4 枚や、手札のカードとは組み合わせ
/// られない。ベンチに空きが無ければ出せない。
#[test]
fn four_kinds_in_the_discard_are_needed() {
    let [a, b, c, d] = PARTS;
    let side = || Side::new().active(PLAIN);
    for you in [
        side().discard([a, b, c]),
        side().discard([b, c, d]),
        side().discard([a; 4]),
        side().discard([a, b, c]).hand([d]),
        side().hand(PARTS),
        side().discard([a, b, c, OTHERS[3]]),
        (0..5).fold(side().discard(PARTS), |side, _| side.bench(PLAIN)),
    ] {
        assert_eq!(unions(&mut table(you.clone())), [], "{you:?}");
    }
    // 並びと、余分なカードによらない。
    let mut game = table(side().discard([d, a, FIRE, b, a, c, d]));
    assert_eq!(unions(&mut game).len(), 1);
}

#[test]
fn four_cards_become_one_pokemon_seen_by_both_players() {
    let [a, b, c, d] = PARTS;
    let you = Side::new().active(PLAIN).discard([d, c, b, a, a]);
    let mut game = table(you);
    let card = unite(&mut game);
    let zones = game.state().zones(YOU);
    let [union] = zones.bench() else {
        panic!("ベンチは 1 匹");
    };
    // 1 匹と数える。
    assert_eq!((union.card(), game.id_of(card)), (card, a));
    assert_eq!(ids(&game, union.united_with()), [b, c, d]);
    // 進化しているのではない。
    assert_eq!(union.evolved_from(), []);
    assert!(!union.was_evolved());
    assert_eq!(game.ids(YOU, Zone::Discard), [a]);
    assert_eq!(game.state().max_hp(card), Some(Hp(300)));
    for viewer in [YOU, OPPONENT] {
        let view = game.state().observe(viewer);
        let seen = &view.player(YOU).bench()[0];
        let others: Vec<CardId> = seen.united_with().iter().map(|card| card.id()).collect();
        assert_eq!((seen.card().unwrap().id(), others), (a, vec![b, c, d]));
        assert_eq!(seen.evolved_from(), []);
        assert_eq!(view.player(YOU).once_per_game(), [a]);
    }
    let log = game.state_mut().take_events();
    let moved = log.events().filter(|event| {
        matches!(event, Event::CardMoved { from, to, .. }
            if from.zone == Zone::Discard && to.zone == Zone::Bench)
    });
    assert_eq!(moved.count(), 4);
    saved_and_restored(&game);
}

/// 対戦中、1 人のプレイヤーは同じ種類を 1 回だけ出せる。別の種類は出せて、相手も同じ種類を出せる。
#[test]
fn each_player_puts_each_kind_in_play_once() {
    let discard = PARTS.into_iter().chain(PARTS).chain(OTHERS);
    let you = Side::new().active(PLAIN).discard(discard);
    let opponent = Side::new().active(PLAIN).discard(PARTS).deck([FIRE; 3]);
    let mut game = Scenario::new(cards())
        .you(you.prizes([FIRE]).deck([FIRE; 3]))
        .opponent(opponent.prizes([FIRE]))
        .build();
    assert_eq!(unions(&mut game).len(), 2);
    unite(&mut game);
    let left = unions(&mut game);
    assert_eq!(ids(&game, &left), [OTHERS[0]]);
    unite(&mut game);
    assert_eq!(unions(&mut game), []);
    game.end_turn();
    let theirs = unions(&mut game);
    assert_eq!(ids(&game, &theirs), [PARTS[0]]);
}

/// ワザを使い、きぜつしたら、4 枚ともトラッシュし、相手はサイドを 3 枚とる。もう出せない。
#[test]
fn it_attacks_and_is_knocked_out_with_all_its_cards() {
    let you = Side::new()
        .active(
            pokemon(PARTS[0])
                .united_with(PARTS[1..].to_vec())
                .energies([FIRE]),
        )
        .bench(PLAIN);
    let mut game = table(you);
    game.use_attack(0);
    game.decision();
    assert_eq!(game.damage_counters(OPPONENT), DamageCounters(5));
    game.use_attack(0);
    for _ in 0..3 {
        game.take_prize(0);
    }
    let plain = game.bench(YOU, 0).card();
    game.choose(plain);
    game.decision();
    let mut left = game.ids(YOU, Zone::Discard);
    left.sort_unstable();
    let mut expected = vec![FIRE];
    expected.extend(PARTS);
    assert_eq!(left, expected);
    assert_eq!(game.state().zones(OPPONENT).prizes().len(), 3);
    saved_and_restored(&game);
    // 今は自分の番。
    assert_eq!(unions(&mut game), []);
}

/// 手札にもどすときは、4 枚とも手札にもどる（公式 Q&A のアーマーガア「そらとぶタクシー」）。
#[test]
fn all_four_cards_return_to_the_hand() {
    let you = Side::new().active(PLAIN).discard(PARTS).hand([BOUNCE]);
    let mut game = table(you);
    let card = unite(&mut game);
    game.play(BOUNCE);
    game.choose(card);
    game.decision();
    let mut hand = game.ids(YOU, Zone::Hand);
    hand.sort_unstable();
    assert_eq!(hand, PARTS);
    assert_eq!(game.state().zones(YOU).bench(), []);
    // もどったカードを、もう一度トラッシュしても出せない。
    let zone = |zone| Location::new(YOU, zone);
    for card in game.state().zones(YOU).hand().to_vec() {
        let state = game.state_mut();
        state
            .move_card(card, zone(Zone::Hand), zone(Zone::Discard))
            .unwrap();
    }
    game.end_turn();
    game.end_turn();
    assert_eq!(unions(&mut game), []);
}

/// 場に出ていないカードは、名前とタイプと区分だけを調べられる。効果でベンチに出すことはできない（公式 Q&A の
/// マメパト「とりぶえ」、フェザーボール、カイ、ベラカス「さいきのいのり」）。
#[test]
fn only_the_name_and_type_are_known_out_of_play() {
    let you = Side::new().active(PLAIN).discard(PARTS);
    let mut game = table(you);
    let card = unions(&mut game)[0];
    let unknown = [
        CardFilter::HpAtMost(Hp(400)),
        CardFilter::RetreatCostIs(RetreatCost(0)),
        CardFilter::ResistsType(EnergyType::Grass),
        CardFilter::BasicPokemon,
        CardFilter::CanBeBenched,
    ];
    let known = [
        CardFilter::Pokemon,
        CardFilter::PokemonOfType(EnergyType::Fire),
        CardFilter::PokemonWithTag(CardTag::V),
        CardFilter::SameName(PARTS[2]),
    ];
    for filter in unknown {
        assert!(!matches_filter(game.state(), card, &filter), "{filter:?}");
    }
    for filter in known {
        assert!(matches_filter(game.state(), card, &filter), "{filter:?}");
    }
    unite(&mut game);
    assert!(matches_filter(
        game.state(),
        card,
        &CardFilter::HpAtMost(Hp(400))
    ));
}

/// 見えない情報を作り直しても、組み合わせた 4 枚と、出したことの記録が残る。
#[test]
fn information_sets_keep_the_union() {
    let you = Side::new().active(PLAIN).discard(PARTS).discard(PARTS);
    let mut game = table(you);
    unite(&mut game);
    for viewer in [YOU, OPPONENT] {
        let state = game.state();
        let other = viewer.opponent();
        let cards = state.cards().iter().filter(|card| card.owner() == other);
        let deck: Vec<CardId> = cards.map(|card| card.id()).collect();
        let checked = check_information_set(state, viewer, &deck, &mut GameRng::from_seed([3; 32]));
        assert!(matches!(checked, Checked::Ok), "{checked:?}");
        let situation = state.information_set(viewer).unwrap().situation().unwrap();
        let side = if viewer == YOU {
            situation.own.public.clone()
        } else {
            situation.opponent.public.clone()
        };
        assert_eq!(side.bench[0].united_with, PARTS[1..]);
        assert_eq!(side.once_per_game, [PARTS[0]]);
        // 組み合わせたカードを省いても、同じ刷りの 4 枚になる。
        let mut omitted = situation;
        let public = if viewer == YOU {
            &mut omitted.own.public
        } else {
            &mut omitted.opponent.public
        };
        public.once_per_game.clear();
        public.bench[0] = PokemonSituation {
            united_with: Vec::new(),
            ..public.bench[0].clone()
        };
        let info = omitted.information_set(game.catalog()).unwrap();
        let seen = info.observe();
        let others = seen.player(YOU).bench()[0].united_with();
        let others: Vec<CardId> = others.iter().map(|card| card.id()).collect();
        assert_eq!(others, PARTS[1..]);
        // 場にいるなら、もう出している。
        assert_eq!(seen.player(YOU).once_per_game(), [PARTS[0]]);
    }
}

#[test]
fn an_incomplete_union_is_not_a_valid_board() {
    let you = Side::new().active(PLAIN).discard(PARTS);
    let mut game = table(you);
    let card = unite(&mut game);
    let zones = game.state_mut().zones_mut(YOU);
    let part = zones.bench()[0].united_with()[0];
    zones.pokemon_mut(card).unwrap().unite(part);
    let violations = game.state().check_invariants().unwrap_err();
    let expected = InvariantViolation::WrongUnion { pokemon: card };
    assert!(violations.contains(&expected), "{violations:?}");
}

/// いちばん上のカードを入れ替えると、組み合わせた 4 枚とも、入れ替えたカードのあった領域に行く。新しいポケモンは
/// 1 枚で 1 匹で、ついているカードとダメカンだけを引きつぐ（クチナシ）。
#[test]
fn replacing_a_union_moves_all_its_cards() {
    let union = pokemon(PARTS[0])
        .united_with(PARTS[1..].to_vec())
        .energies([FIRE])
        .counters(2);
    let side = || Side::new().active(union.clone());
    for (zone, you) in [
        (Zone::Discard, side().discard([PLAIN])),
        (Zone::Hand, side().hand([PLAIN])),
        (Zone::Deck, side().deck([FIRE, PLAIN])),
    ] {
        let opponent = Side::new().active(STRIKER).deck([FIRE; 3]);
        let mut game = Scenario::new(cards())
            .you(you.prizes([FIRE; 6]).deck([FIRE; 3]))
            .opponent(opponent.prizes([FIRE; 6]))
            .build();
        game.decision();
        let old = game.active(YOU).card();
        let cards = game.state().zones(YOU);
        let pile = [cards.discard(), cards.hand(), cards.deck()].concat();
        let new = pile.into_iter().find(|&card| game.id_of(card) == PLAIN);
        let new = new.unwrap();
        game.state_mut().take_events();
        assert!(game.state_mut().replace_card(new, old).unwrap());

        let active = game.active(YOU);
        assert_eq!((active.card(), active.damage_counters().0), (new, 2));
        assert_eq!(active.united_with(), []);
        assert_eq!(active.evolved_from(), []);
        assert_eq!(active.energies().len(), 1);
        assert!(!active.was_evolved());
        let mut left = game.ids(YOU, zone);
        left.retain(|id| PARTS.contains(id));
        left.sort_unstable();
        assert_eq!(left, PARTS);
        assert_eq!(game.state().max_hp(new), Some(Hp(100)));
        let log = game.state_mut().take_events();
        let replaced = log
            .events()
            .filter(|e| matches!(e, Event::CardReplaced { .. }));
        assert_eq!(replaced.count(), 1);
        let moved = log
            .events()
            .filter(|e| matches!(e, Event::CardMoved { .. }));
        assert_eq!(moved.count(), 3);
        saved_and_restored(&game);
        // もう出しているので、4 枚がトラッシュにあっても出せない。
        assert_eq!(unions(&mut game), []);
    }
}

/// 組み合わせるカードは、1 枚では、入れ替えて場に出せない。
#[test]
fn a_part_cannot_replace_a_pokemon() {
    let mut game = table(Side::new().active(PLAIN).discard(PARTS));
    let active = game.active(YOU).card();
    let part = game.state().zones(YOU).discard()[0];
    assert!(!game.state_mut().replace_card(part, active).unwrap());
    assert_eq!(game.active(YOU).card(), active);
    saved_and_restored(&game);
}

/// 場面の入力で記録を省いても、場にいた V-UNION は、きぜつしたあとに出しなおせない。
#[test]
fn a_union_in_a_situation_was_already_put_in_play() {
    let you = Side::new()
        .active(pokemon(PARTS[0]).united_with(PARTS[1..].to_vec()))
        .bench(PLAIN)
        .discard(OTHERS);
    let mut game = table(you);
    game.decision();
    let mut situation = game
        .state()
        .information_set(YOU)
        .unwrap()
        .situation()
        .unwrap();
    // 別の種類を出した記録は、そのまま残る。
    situation.own.public.once_per_game = vec![OTHERS[0]];
    let info = situation.information_set(game.catalog()).unwrap();
    let seen = info.observe();
    assert_eq!(seen.player(YOU).once_per_game(), [OTHERS[0], PARTS[0]]);
    assert_eq!(seen.player(OPPONENT).once_per_game(), []);
}

/// 手札からカードを出せない間も、トラッシュから出せる。
#[test]
fn a_union_can_enter_while_no_card_can_be_played_from_the_hand() {
    let you = Side::new()
        .active(PLAIN)
        .discard(PARTS)
        .hand([FIRE])
        .stadium(NO_HAND);
    let mut game = table(you);
    let decision = game.decision();
    let mut choices = decision.choices().iter();
    assert!(!choices.any(|choice| matches!(choice, Choice::Attach { .. })));
    unite(&mut game);
    assert_eq!(game.bench(YOU, 0).united_with().len(), 3);
}

/// 場の V-UNION のワザは、いちばん上のカードから 1 回だけ借りられる。トラッシュのカードは、たねポケモンではないので
/// 借りられない。
#[test]
fn attacks_are_lent_only_by_a_union_in_play() {
    let borrowed = |stadium| {
        let you = Side::new()
            .active(PLAIN)
            .discard(PARTS)
            .stadium(stadium)
            .prizes([FIRE; 6]);
        let union = pokemon(PARTS[0]).united_with(PARTS[1..].to_vec());
        let opponent = Side::new().active(union).prizes([FIRE; 6]);
        let mut game = Scenario::new(cards())
            .you(you.deck([FIRE; 3]))
            .opponent(opponent.deck([FIRE; 3]))
            .build();
        let top = game.active(OPPONENT).card();
        let decision = game.decision();
        let choices = decision.choices().iter();
        let lent = choices.filter_map(|&choice| {
            if let Choice::AttackOf { card, .. } = choice {
                Some(card)
            } else {
                None
            }
        });
        (lent.collect::<Vec<_>>(), top)
    };
    assert_eq!(borrowed(LENDS_DISCARD).0, []);
    let (lent, top) = borrowed(LENDS_FIELD);
    assert_eq!(lent, [top]);
}
