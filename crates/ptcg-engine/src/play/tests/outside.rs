//! トラッシュにあるカードと、番のはじめに引いて手札に加える前のカードを使うこと（#294）。根拠は公式 Q&A の
//! ザクロ、タマタマ「ぞうしょく」、エンペルト「きんきゅうふじょう」、ハスブレロ「トップエントリー」、きんのたま。

use super::*;
use crate::StepResult;
use crate::catalog::UseFrom;
use crate::determinize::DeterminizeError;
use crate::event::Event;
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};
use crate::turn::OncePerTurn;

/// 何もしないたねポケモン。
const PLAIN: CardId = CardId(1);
/// トラッシュにあるなら、手札にもどせる。
const SPROUT: CardId = CardId(2);
/// トラッシュにあり、手札が無いなら、ベンチに出て、自身にダメカンを 3 個のせる。
const DIVER: CardId = CardId(3);
/// 番のはじめに引いたら、ベンチに出せる。
const RISER: CardId = CardId(4);
/// トラッシュにあるなら、ベンチに出て、番が終わる。
const PHOENIX: CardId = CardId(5);
/// 場の特性をすべてなくす。
const SILENCER: CardId = CardId(6);
/// 相手は、特性とトレーナーズの効果で、トラッシュのカードを手札に加えられない。
const COLONY: CardId = CardId(7);
/// 番のはじめに引いたら、山札を 1 枚引ける。
const HERALD: CardId = CardId(8);
/// トラッシュにあるなら、山札を 1 枚引ける。
const DIGGER: CardId = CardId(9);
const FIRE: CardId = CardId(11);
/// 山札を 1 枚引くサポート。トラッシュにあるなら、このカード以外の手札を 2 枚トラッシュして、手札に加えられる。
const MANTLE: CardId = CardId(21);
/// 番のはじめに引いたら、山札を 3 枚引けるグッズ。
const BALL: CardId = CardId(22);
/// 山札を 1 枚引くグッズ。
const DRAW: CardId = CardId(23);

fn this_to(to: Destination) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from: CardSource::ThisCard,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards { cards: V0, to },
    ])
}

fn at_least_one(count: Expr) -> Cond {
    Cond::Compare(count, Cmp::Ge, Expr::Const(1))
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Fire, 100);
    let to_bench = || {
        UseEffect::new(this_to(Destination::Bench))
            .when(at_least_one(Expr::BenchRoom(PlayerSpec::You)))
    };
    let hand = Expr::CardsIn {
        player: PlayerSpec::You,
        zone: CardZone::Hand,
    };
    let dive = UseEffect::new(Effect::seq([
        this_to(Destination::Bench),
        Effect::PlaceDamageCounters {
            target: Target::Chosen(V0),
            count: Expr::Const(3),
        },
    ]))
    .when(Cond::Compare(hand, Cmp::Eq, Expr::Const(0)));
    let burn = UseEffect::new(Effect::seq([this_to(Destination::Bench), Effect::EndTurn]));
    let negate = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        ContinuousEffect::NegateAbilities,
    );
    let colony = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::CannotTakeFromDiscard,
    );
    let take_back = UseEffect::new(this_to(Destination::Hand)).cost(UseCost::DiscardFromHand {
        filter: CardFilter::Not(Box::new(CardFilter::SameName(MANTLE))),
        count: 2,
    });
    TestCatalog::new()
        .add_pokemon(PLAIN, basic())
        .add_pokemon(
            SPROUT,
            basic().activated_from(
                "ふえる",
                UseFrom::Discard,
                UseEffect::new(this_to(Destination::Hand)),
            ),
        )
        .add_pokemon(
            DIVER,
            basic().activated_from("うかぶ", UseFrom::Discard, dive),
        )
        .add_pokemon(
            RISER,
            basic().activated_from("出る", UseFrom::Drawn, to_bench()),
        )
        .add_pokemon(
            HERALD,
            basic().activated_from("しらせる", UseFrom::Drawn, UseEffect::new(draw(1))),
        )
        .add_pokemon(
            PHOENIX,
            basic().activated_from("もえる", UseFrom::Discard, burn),
        )
        .add_pokemon(
            DIGGER,
            basic().activated_from("ほる", UseFrom::Discard, UseEffect::new(draw(1))),
        )
        .add_pokemon(SILENCER, basic().ability([negate]))
        .add_pokemon(COLONY, basic().ability([colony]))
        .add_energy(FIRE, EnergyType::Fire)
        .add_supporter(MANTLE, UseEffect::new(draw(1)))
        .used_from(MANTLE, UseFrom::Discard, take_back)
        .add_drawn_item(BALL, UseEffect::new(draw(3)))
        .add_item(DRAW, UseEffect::new(draw(1)))
        .build()
}

fn scenario(you: Side, opponent: Side) -> Scenario {
    Scenario::new(cards())
        .you(you.prizes([FIRE]))
        .opponent(opponent.prizes([FIRE]))
}

fn table(you: Side) -> Game {
    let opponent = Side::new().active(PLAIN).deck([FIRE]);
    scenario(you, opponent).build()
}

fn from_discard(game: &Game, at: usize) -> Choice {
    Choice::UseAbility {
        pokemon: game.state().zones(YOU).discard()[at],
        ability: AbilityIndex(0),
    }
}

/// トラッシュのポケモンの特性で手札にもどり、もう一度トラッシュしたら、同じ番に使える（公式 Q&A のタマタマ）。
/// 使ったカードは、両者に見える。
#[test]
fn an_ability_in_the_discard_takes_the_card_back_each_time_it_is_there() {
    let you = Side::new()
        .active(PLAIN)
        .discard([FIRE, SPROUT])
        .deck([FIRE]);
    let mut game = table(you);
    for _ in 0..2 {
        let choice = from_discard(&game, 1);
        assert!(game.offers(choice));
        game.state_mut().take_events();
        game.apply(choice);
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Hand), [SPROUT]);
        assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);
        let taken = game.state_mut().take_events();
        for viewer in [YOU, OPPONENT] {
            let used = |event: &Event| {
                matches!(event, Event::UsedOutsidePlay { from: UseFrom::Discard, ability: Some(_), card, .. }
                    if card.id() == SPROUT)
            };
            assert!(taken.view(viewer).iter().any(used));
        }
        let card = game.in_hand(YOU, SPROUT);
        let hand = Location::new(YOU, Zone::Hand);
        let discard = Location::new(YOU, Zone::Discard);
        game.state_mut().move_card(card, hand, discard).unwrap();
    }
}

/// トラッシュに残る特性は番に 1 回だけ使え、カードがトラッシュを離れてもどれば、また使える。
#[test]
fn an_ability_that_leaves_the_card_in_the_discard_is_used_once_until_it_moves() {
    let you = Side::new().active(PLAIN).discard([DIGGER]).deck([FIRE; 4]);
    for away in [Zone::Hand, Zone::Deck, Zone::LostZone] {
        let mut game = table(you.clone());
        let choice = from_discard(&game, 0);
        game.apply(choice);
        assert!(!game.offers(choice));
        let card = game.state().zones(YOU).discard()[0];
        let (away, discard) = (Location::new(YOU, away), Location::new(YOU, Zone::Discard));
        game.state_mut().move_card(card, discard, away).unwrap();
        game.state_mut().move_card(card, away, discard).unwrap();
        assert!(game.offers(choice), "{away:?}");
    }
}

/// 場の特性をなくす効果ではなくならない。トラッシュのカードを手札に加えられないなら、使えない（公式 Q&A の
/// タマタマとリククラゲ「ねんきんコロニー」）。
#[test]
fn an_ability_in_the_discard_is_stopped_only_when_the_card_cannot_come_back() {
    for (opponent, usable) in [(SILENCER, true), (COLONY, false)] {
        let you = Side::new()
            .active(PLAIN)
            .discard([SPROUT, MANTLE])
            .hand([FIRE, FIRE]);
        let opponent = Side::new().active(opponent).deck([FIRE]);
        let mut game = scenario(you.deck([FIRE]), opponent).build();
        let choice = from_discard(&game, 0);
        assert_eq!(game.offers(choice), usable);
        let card = game.state().zones(YOU).discard()[1];
        assert_eq!(game.offers(Choice::UseInDiscard { card }), usable);
    }
}

/// 条件はトラッシュのカードを使うときに見る（公式 Q&A のエンペルト）。ベンチに出たあと、自身にダメカンがのる。
#[test]
fn a_card_in_the_discard_can_enter_the_bench() {
    let you = |hand: &[CardId]| {
        let hand = hand.iter().copied();
        Side::new()
            .active(PLAIN)
            .discard([DIVER])
            .hand(hand)
            .deck([FIRE])
    };
    let mut held = table(you(&[FIRE]));
    let choice = from_discard(&held, 0);
    assert!(!held.offers(choice));
    let mut game = table(you(&[]));
    let choice = from_discard(&game, 0);
    game.apply(choice);
    game.decision();
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), DIVER);
    assert_eq!(game.bench(YOU, 0).damage_counters().0, 3);
    assert_eq!(game.ids(YOU, Zone::Discard), []);
}

/// 「使ったなら、自分の番は終わる」。
#[test]
fn using_a_card_in_the_discard_can_end_the_turn() {
    let mut game = table(Side::new().active(PLAIN).discard([PHOENIX]).deck([FIRE]));
    let choice = from_discard(&game, 0);
    game.apply(choice);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), PHOENIX);
}

/// サポートをトラッシュから手札に加えることは、サポートを使ったことにならず、同じ番に何度でもできる。加えた
/// カードは、その番に使える（公式 Q&A のザクロ）。コストに同じ名前のカードは使えない。
#[test]
fn a_supporter_comes_back_from_the_discard_without_being_played() {
    let hand = [FIRE, FIRE, FIRE, FIRE, MANTLE];
    let you = Side::new()
        .active(PLAIN)
        .discard([MANTLE, MANTLE])
        .hand(hand);
    let mut game = table(you.deck([FIRE, FIRE]));
    for left in [1, 0] {
        let card = game.state().zones(YOU).discard()[0];
        game.apply(Choice::UseInDiscard { card });
        let decision = game.decision();
        let cost = DecisionKind::UseCost {
            source: card,
            count: 2,
        };
        assert_eq!(decision.kind(), cost);
        assert_eq!(decision.choices(), [Choice::Card(game.in_hand(YOU, FIRE))]);
        assert_eq!(game.state().check_invariants(), Ok(()));
        // 相手には見えない手札から選んでいる。
        assert_eq!(
            game.state().information_set(OPPONENT),
            Err(DeterminizeError::HiddenChoice)
        );
        for _ in 0..2 {
            let fire = game.in_hand(YOU, FIRE);
            game.choose(fire);
        }
        assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
        let turn = game.state().turn().unwrap();
        assert!(!turn.has_used(OncePerTurn::PlaySupporter));
        let discard = game.ids(YOU, Zone::Discard);
        assert_eq!(discard.iter().filter(|&&id| id == MANTLE).count(), left);
    }
    assert_eq!(game.ids(YOU, Zone::Hand), [MANTLE; 3]);
    let choice = game.decision().choices()[0];
    assert!(matches!(choice, Choice::Play { card } if game.id_of(card) == MANTLE));
    game.apply(choice);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    let card = game.state().zones(YOU).discard()[4];
    assert_eq!(game.id_of(card), MANTLE);
    // コストに使えるのは、引いたエネルギー 1 枚だけ。
    assert!(!game.offers(Choice::UseInDiscard { card }));
}

/// `top` を番のはじめに引く対戦。
fn drawing(top: CardId) -> Scenario {
    let you = Side::new()
        .active(PLAIN)
        .deck([top, FIRE, FIRE, BALL, RISER]);
    let opponent = Side::new().active(SILENCER).deck([FIRE]);
    scenario(you, opponent).from_turn_start()
}

fn drawn(game: &mut Game) -> CardIdx {
    let decision = game.decision();
    let DecisionKind::DrawnCard { card } = decision.kind() else {
        panic!("引いたカードを使う判断ではない：{decision:?}");
    };
    assert_eq!(decision.player(), YOU);
    card
}

/// 番のはじめに引いたカードは、手札に加える前に使える。特性をなくす効果ではなくならない（公式 Q&A の
/// ハスブレロ、ランプラー）。
#[test]
fn a_card_drawn_for_the_turn_can_enter_the_bench() {
    let mut game = drawing(RISER).build();
    let card = drawn(&mut game);
    let ability = AbilityIndex(0);
    game.apply(Choice::UseAbility {
        pokemon: card,
        ability,
    });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.bench(YOU, 0).card(), card);
    assert_eq!(game.ids(YOU, Zone::Hand), []);
}

/// グッズは、使うとトラッシュされ、手札から使ったことにはならない。その効果で引いたカードは使えない（公式
/// Q&A のきんのたま）。使わなければ手札に加え、手札からは使えない。
#[test]
fn an_item_drawn_for_the_turn_is_used_before_it_is_added_to_the_hand() {
    let mut game = drawing(BALL).build();
    let card = drawn(&mut game);
    game.apply(Choice::Play { card });
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand), [FIRE, FIRE, BALL]);
    assert_eq!(game.ids(YOU, Zone::Discard), [BALL]);
    assert!(game.state().observe(YOU).player(YOU).played().is_empty());

    let mut kept = drawing(BALL).build();
    let card = drawn(&mut kept);
    kept.done();
    assert_eq!(kept.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(kept.ids(YOU, Zone::Hand), [BALL]);
    assert!(!kept.offers(Choice::Play { card }));
}

/// ほかの効果で引いたカードと、使えないカードでは、判断を出さない。
#[test]
fn only_a_usable_card_drawn_for_the_turn_is_asked_about() {
    let mut other = drawing(FIRE).build();
    assert_eq!(other.waiting(), (YOU, DecisionKind::MainAction));

    let you = Side::new().active(PLAIN).hand([DRAW]).deck([RISER, FIRE]);
    let mut by_item = table(you);
    by_item.play(DRAW);
    assert_eq!(by_item.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(by_item.ids(YOU, Zone::Hand), [RISER]);

    let bench = |side: Side| (0..5).fold(side, |side, _| side.bench(PLAIN));
    let you = bench(Side::new().active(PLAIN)).deck([RISER, FIRE]);
    let opponent = Side::new().active(PLAIN).deck([FIRE]);
    let mut full = scenario(you, opponent).from_turn_start().build();
    assert_eq!(full.waiting(), (YOU, DecisionKind::MainAction));
}

/// 引いたカードを使えることも、使わなかったことも、相手には分からない。相手の観測と出来事は、使えないカードを
/// 引いたときと同じで、探索用の状態は、番の中の行動を待っている状態になる。
#[test]
fn the_opponent_cannot_tell_that_a_usable_card_was_drawn() {
    let seen = |game: &mut Game| {
        let state = game.state();
        let info = state.information_set(OPPONENT).unwrap();
        (state.observe(OPPONENT), info)
    };
    let events = |game: &mut Game| game.state_mut().take_events().view(OPPONENT);
    let recorded = |scenario: Scenario| {
        let mut game = scenario.build();
        game.state_mut()
            .set_event_recording(crate::EventRecording::On);
        game
    };

    let mut usual = recorded(drawing(FIRE));
    assert_eq!(usual.waiting(), (YOU, DecisionKind::MainAction));
    let mut asked = recorded(drawing(RISER));
    drawn(&mut asked);
    assert_eq!(asked.state().observe(OPPONENT).decision(), None);
    let expected = seen(&mut usual);
    // 山札の中身が違うので、比べるのは相手に見えるものだけ。
    assert_eq!(seen(&mut asked), expected);
    let usual_events = events(&mut usual);
    assert_eq!(events(&mut asked), usual_events);

    let mut rng = GameRng::from_seed([3; 32]);
    let ids = |game: &Game| {
        let cards = game.state().cards().iter();
        let own = cards.filter(|card| card.owner() == YOU);
        own.map(|card| card.id()).collect::<Vec<_>>()
    };
    let (yours, theirs) = (ids(&asked), {
        let cards = asked.state().cards().iter();
        let own = cards.filter(|card| card.owner() == OPPONENT);
        own.map(|card| card.id()).collect::<Vec<_>>()
    });
    for (viewer, deck) in [(OPPONENT, &yours), (YOU, &theirs)] {
        let checked = check_information_set(asked.state(), viewer, deck, &mut rng);
        assert_eq!(checked, Checked::Ok);
    }
    let info = asked.state().information_set(OPPONENT).unwrap();
    let mut world = info.determinize(&yours, &mut rng).unwrap();
    let crate::StepResult::Decision(decision) = world.step() else {
        panic!("判断を待っている");
    };
    assert_eq!(
        (decision.player(), decision.kind()),
        (YOU, DecisionKind::MainAction)
    );

    asked.done();
    asked.decision();
    assert_eq!(seen(&mut asked), expected);
    assert_eq!(events(&mut asked), []);
}

/// 判断の途中で保存して読み込んでも、使うときも使わないときも、続きは同じになる。
#[test]
fn a_game_saved_while_asking_about_the_drawn_card_goes_on() {
    for top in [RISER, HERALD, BALL] {
        let mut game = drawing(top).build();
        drawn(&mut game);
        let saved = serde_json::to_value(game.state()).unwrap();
        for choice in game.decision().choices() {
            let mut restored = GameState::restore(saved.clone(), cards()).unwrap();
            assert_eq!(&restored, game.state());
            assert_eq!(restored.step(), StepResult::Decision(game.decision()));
            let mut kept = game.state().clone();
            for state in [&mut kept, &mut restored] {
                state.apply(*choice).unwrap();
                state.step();
                assert_eq!(state.check_invariants(), Ok(()));
            }
            assert_eq!(kept, restored);
        }
    }
}

/// 特性を使っても場に出ないポケモンは、効果のあとで手札に加える。公式 Q&A に答えはない。
#[test]
fn a_drawn_pokemon_that_stays_out_of_play_is_added_to_the_hand() {
    let mut game = drawing(HERALD).build();
    let card = drawn(&mut game);
    game.apply(Choice::UseAbility {
        pokemon: card,
        ability: AbilityIndex(0),
    });
    game.decision();
    let zones = game.state().zones(YOU);
    assert_eq!(zones.hand().last(), Some(&card));
    assert_eq!(zones.hand().len(), 2);
    assert!(zones.playing().is_empty());
}
