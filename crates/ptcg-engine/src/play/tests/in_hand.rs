//! 手札にあるときに使う特性、相手の手札と山札を見る効果、名前とタグでポケモンを限る条件（#261）。
//! 根拠は公式 Q&A のビブラーバ「ふるえるはね」とネイティオ「エナジーリープ」。

use super::*;
use crate::effect::PokemonTraits;
use crate::event::Event;
use crate::ids::PlayerId;
use crate::rng::GameRng;
use crate::testing::{Checked, check_information_set};
use crate::{GameConfig, RuleSet};

/// 手札にあるなら、自身をトラッシュして、自分の山札を上から 1 枚見る。
const PEEPER: CardId = CardId(1);
/// 何もしないたねポケモン。
const PLAIN: CardId = CardId(2);
/// 進化ポケモンをふくむ、場の特性をすべてなくす。
const SILENCER: CardId = CardId(3);
/// 手札がほかに無いときだけ、手札で使える。自身をトラッシュして、山札を 1 枚引く。
const LONELY: CardId = CardId(4);
/// タグ「ルールを持つポケモン」を持つ。
const RULED: CardId = CardId(5);
/// 手札にあるなら、自身をトラッシュして山札を 1 枚引き、使っている途中のトレーナーズを手札にもどす。
const RETURNER: CardId = CardId(6);
/// 手札にあるなら、自身をトラッシュし、ベンチに出して、山札を 1 枚引く。
const RISER: CardId = CardId(7);
/// 相手が、手札から特性を持つポケモンを場に出せない。
const GLARER: CardId = CardId(8);
const FIRE: CardId = CardId(11);
const WATER: CardId = CardId(12);
/// [`PLAIN`] にだけつけられる特殊エネルギー。
const FUSSY: CardId = CardId(13);
/// 相手の手札を見て、相手の山札を上から 1 枚見るサポート。
const REPORTER: CardId = CardId(21);
/// 相手の手札を見て、エネルギーを 1 枚選び、相手のポケモンにつけるグッズ。
const LEAP: CardId = CardId(22);
/// 「ルールを持つポケモン」をのぞく自分のポケモン全員を 20 回復するグッズ。
const HEAL_PLAIN: CardId = CardId(23);
/// [`PLAIN`] か [`LONELY`] と同じ名前のポケモンを 1 匹選び、手札にもどすグッズ。
const BOUNCE_NAMED: CardId = CardId(24);
/// [`RETURNER`] と同じ効果のグッズ。
const RETURNING_ITEM: CardId = CardId(25);

fn look(player: PlayerSpec, store: Var) -> Effect {
    Effect::LookAtDeckTop {
        player,
        count: Expr::Const(1),
        store,
    }
}

fn opponents_hand() -> CardSource {
    CardSource::Zone {
        player: PlayerSpec::Opponent,
        zone: CardZone::Hand,
    }
}

fn leap() -> Effect {
    let to = Var(1);
    let found = Cond::Compare(Expr::Count(V0), Cmp::Ge, Expr::Const(1));
    let energy = CardFilter::Not(Box::new(CardFilter::Pokemon.or(CardFilter::AnyTrainer)));
    let attach = Effect::seq([
        Effect::ChooseReceiver {
            energy: V0,
            from: PokemonGroup::Field(PlayerSpec::Opponent),
            filter: PokemonFilter::Any,
            store: to,
        },
        Effect::AttachEnergy {
            cards: V0,
            to: Target::Chosen(to),
        },
    ]);
    Effect::seq([
        choose(opponents_hand(), energy),
        Effect::when(found, attach),
    ])
}

/// 山札を 1 枚引く。その後、使っている途中のトレーナーズを手札にもどす。
fn draw_and_return() -> Effect {
    draw(1).and_then(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Playing,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ]))
}

fn cards() -> Arc<dyn CardCatalog> {
    let basic = || TestPokemon::basic(EnergyType::Fire, 100);
    let empty_hand = Cond::Compare(
        Expr::CardsIn {
            player: PlayerSpec::You,
            zone: CardZone::Hand,
        },
        Cmp::Eq,
        Expr::Const(0),
    );
    let negate = Passive::new(
        Recipients::Field(FieldFilter::new(Whose::Both, Position::Any)),
        ContinuousEffect::NegateAbilities,
    );
    let heal = Effect::seq([
        Effect::CollectPokemonMatching {
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::AllOf(PokemonTraits {
                except_tag: Some(CardTag::RuleBox),
                ..PokemonTraits::default()
            }),
            store: V0,
        },
        Effect::Heal {
            target: Target::Chosen(V0),
            amount: Expr::Const(20),
        },
    ]);
    let bounce = Effect::seq([
        Effect::ChoosePokemon {
            chooser: PlayerSpec::You,
            from: PokemonGroup::Field(PlayerSpec::You),
            filter: PokemonFilter::AllOf(PokemonTraits {
                name: Some(PLAIN),
                or_name: Some(LONELY),
                ..PokemonTraits::default()
            }),
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::ReturnToHand {
            target: Target::Chosen(V0),
        },
    ]);
    let report = Effect::seq([
        Effect::CollectCards {
            from: opponents_hand(),
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::Reveal { cards: V0 },
        look(PlayerSpec::Opponent, Var(1)),
    ]);
    let peek = UseEffect::new(look(PlayerSpec::You, V0));
    let rise = Effect::seq([
        Effect::CollectCards {
            from: CardSource::ThisCard,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Bench,
        },
        draw(1),
    ]);
    let glare = Passive::new(
        Recipients::Players(Whose::Opponent),
        ContinuousEffect::CannotPlayPokemonWithAbility { except: None },
    );
    TestCatalog::new()
        .add_pokemon(PEEPER, basic().activated_in_hand("のぞき見", peek))
        .add_pokemon(PLAIN, basic())
        .add_pokemon(
            RETURNER,
            basic().activated_in_hand("もどる", UseEffect::new(draw_and_return())),
        )
        .add_item(RETURNING_ITEM, UseEffect::new(draw_and_return()))
        .add_pokemon(SILENCER, basic().ability([negate]))
        .add_pokemon(
            LONELY,
            basic().activated_in_hand("ひとり", UseEffect::new(draw(1)).when(empty_hand)),
        )
        .add_pokemon(
            RISER,
            basic().activated_in_hand("おきあがる", UseEffect::new(rise)),
        )
        .add_pokemon(GLARER, basic().ability([glare]))
        .add_pokemon(RULED, basic().tags([CardTag::RuleBox]))
        .add_energy(FIRE, EnergyType::Fire)
        .add_energy(WATER, EnergyType::Water)
        .add_special_energy(FUSSY, Provides::Type(EnergyType::Fire), 1)
        .attach_only_to(FUSSY, [PLAIN])
        .add_supporter(REPORTER, UseEffect::new(report))
        .add_item(LEAP, UseEffect::new(leap()))
        .add_item(HEAL_PLAIN, UseEffect::new(heal))
        .add_item(BOUNCE_NAMED, UseEffect::new(bounce))
        .build()
}

fn table(you: Side, opponent: Side) -> Game {
    Scenario::new(cards())
        .you(you.prizes([FIRE]))
        .opponent(opponent.prizes([FIRE]))
        .build()
}

fn from_hand(game: &Game, id: CardId) -> Choice {
    Choice::UseAbility {
        pokemon: game.in_hand(YOU, id),
        ability: AbilityIndex(0),
    }
}

/// `viewer` から見た、`owner` の山札の中で分かっているカード。
fn known_in_deck(game: &Game, viewer: PlayerId, owner: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let known = seen.player(owner).deck().known().iter();
    known.map(|card| card.id()).collect()
}

/// 探索用に作り直しても、`viewer` の見えないものが漏れない。
fn assert_hides(game: &mut Game, viewer: PlayerId) {
    game.decision();
    let cards = game.state().cards().iter();
    let theirs = cards.filter(|card| card.owner() != viewer);
    let deck: Vec<_> = theirs.map(|card| card.id()).collect();
    let mut rng = GameRng::from_seed([7; 32]);
    let checked = check_information_set(game.state(), viewer, &deck, &mut rng);
    assert_eq!(checked, Checked::Ok);
}

/// 使ったカードはトラッシュされ、山札は変わらず、見た人だけが上のカードを知る。
#[test]
fn an_ability_used_in_the_hand_discards_the_card_and_shows_only_its_user() {
    let you = Side::new().active(PLAIN).hand([PEEPER]).deck([WATER, FIRE]);
    let mut game = table(you, Side::new().active(PLAIN).deck([FIRE]));
    let card = game.in_hand(YOU, PEEPER);
    let choice = from_hand(&game, PEEPER);
    assert!(game.offers(choice));
    game.state_mut().take_events();
    game.apply(choice);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), []);
    assert_eq!(game.ids(YOU, Zone::Discard), [PEEPER]);
    assert_eq!(game.state().zones(YOU).deck().len(), 2);
    assert_eq!(known_in_deck(&game, YOU, YOU), [WATER]);
    assert_eq!(known_in_deck(&game, OPPONENT, YOU), []);
    assert_eq!(game.state().check_invariants(), Ok(()));
    assert_hides(&mut game, YOU);
    assert_hides(&mut game, OPPONENT);

    let taken = game.state_mut().take_events();
    let used = |event: &Event| matches!(event, Event::HandAbilityUsed { card: seen, .. } if seen.idx() == card);
    let shown = |event: &Event| matches!(event, Event::CardRevealed { .. });
    for (viewer, sees) in [(YOU, true), (OPPONENT, false)] {
        let events = taken.view(viewer);
        assert!(events.iter().any(used));
        assert_eq!(events.iter().any(shown), sees);
    }
}

/// 山札が無ければ使えない（公式 Q&A のビブラーバ）。場にいるときは使えない。
#[test]
fn an_ability_used_in_the_hand_needs_a_card_to_look_at() {
    let opponent = || Side::new().active(PLAIN).deck([FIRE]);
    let mut empty = table(Side::new().active(PLAIN).hand([PEEPER]), opponent());
    let choice = from_hand(&empty, PEEPER);
    assert!(!empty.offers(choice));
    let mut in_play = table(Side::new().active(PEEPER).deck([FIRE]), opponent());
    let choice = ability(&in_play, None);
    assert!(!in_play.offers(choice));
}

/// 自身をベンチに出す特性は、手札から出せないなら使えない（公式 Q&A のロケット団のアーボック）。
#[test]
fn an_ability_that_benches_its_card_needs_the_card_to_be_playable() {
    for (opponent, usable) in [(PLAIN, true), (GLARER, false)] {
        let you = Side::new().active(PLAIN).hand([RISER, PEEPER]).deck([FIRE]);
        let mut game = table(you, Side::new().active(opponent).deck([FIRE]));
        let rise = from_hand(&game, RISER);
        assert_eq!(game.offers(rise), usable);
        let peek = from_hand(&game, PEEPER);
        assert!(game.offers(peek));
    }
}

/// 場の特性をなくす効果では、手札の特性はなくならない（公式 Q&A のビブラーバと「伝説の溶岩洞」）。
#[test]
fn an_ability_used_in_the_hand_is_not_negated_on_the_field() {
    let you = Side::new().active(PLAIN).hand([PEEPER]).deck([FIRE]);
    let mut game = table(you, Side::new().active(SILENCER).deck([FIRE]));
    let choice = from_hand(&game, PEEPER);
    assert!(game.offers(choice));
}

/// 同じカードは 1 つの選択肢にまとめ、どの 1 枚でも答えられる。使っていないもう 1 枚は、同じ番に使える。
#[test]
fn each_copy_in_the_hand_can_be_used() {
    let you = Side::new()
        .active(PLAIN)
        .hand([PEEPER, PEEPER])
        .deck([FIRE]);
    let mut game = table(you, Side::new().active(PLAIN).deck([FIRE]));
    let uses = |game: &mut Game| {
        let choices = game.decision().choices().to_vec();
        let uses = choices.into_iter();
        uses.filter(|choice| matches!(choice, Choice::UseAbility { .. }))
            .collect::<Vec<_>>()
    };
    assert_eq!(uses(&mut game).len(), 1);
    let all = game.state().choice_copies(YOU);
    let copies = all
        .iter()
        .find(|copies| matches!(copies.choice(), Choice::UseAbility { .. }));
    assert_eq!(copies.unwrap().copies().len(), 2);
    let other = copies.unwrap().copies()[1];
    game.state_mut().apply_copy(other).unwrap();
    let [again] = uses(&mut game)[..] else {
        panic!("もう 1 枚が使えない");
    };
    game.apply(again);
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Discard), [PEEPER, PEEPER]);
}

/// 使うカード自身は、手札の枚数に数えない。
#[test]
fn the_used_card_is_not_counted_in_the_hand() {
    for (hand, usable) in [(vec![LONELY], true), (vec![LONELY, FIRE], false)] {
        let you = Side::new().active(PLAIN).hand(hand).deck([FIRE]);
        let mut game = table(you, Side::new().active(PLAIN).deck([FIRE]));
        let choice = from_hand(&game, LONELY);
        assert_eq!(game.offers(choice), usable);
    }
}

/// 見た相手の手札と山札の上は、見た人だけが知る。山札の持ち主には、上のカードが分からない。
#[test]
fn looking_at_the_opponents_hand_and_deck_tells_only_the_viewer() {
    let you = Side::new().active(PLAIN).hand([REPORTER]).deck([FIRE]);
    let opponent = Side::new()
        .active(PLAIN)
        .hand([WATER, FIRE])
        .deck([WATER, FIRE]);
    let mut game = table(you, opponent);
    game.play(REPORTER);
    game.decision();
    let seen = game.state().observe(YOU);
    assert_eq!(seen.player(OPPONENT).hand().known().len(), 2);
    assert_eq!(known_in_deck(&game, YOU, OPPONENT), [WATER]);
    assert_eq!(known_in_deck(&game, OPPONENT, OPPONENT), []);
    assert_eq!(known_in_deck(&game, OPPONENT, YOU), []);
    assert_hides(&mut game, YOU);
    assert_hides(&mut game, OPPONENT);
}

/// 相手の手札が 0 枚でも、山札を見られるので使える。どちらも無ければ使えない（公式 Q&A のレポーター）。
#[test]
fn either_the_hand_or_the_deck_is_enough_to_look() {
    for (hand, deck, usable) in [
        (vec![], vec![FIRE], true),
        (vec![FIRE], vec![], true),
        (vec![], vec![], false),
    ] {
        let you = Side::new().active(PLAIN).hand([REPORTER]).deck([FIRE]);
        let opponent = Side::new().active(PLAIN).hand(hand).deck(deck);
        let mut game = table(you, opponent);
        assert_eq!(play_offered(&mut game, REPORTER), usable);
    }
}

/// エネルギーがあれば必ず選ぶ（公式 Q&A のネイティオ）。つけられないポケモンも、つける先に選べる。
#[test]
fn energy_from_the_opponents_hand_goes_to_their_pokemon() {
    let you = Side::new().active(PLAIN).hand([LEAP]).deck([FIRE]);
    let opponent = Side::new()
        .active(RULED)
        .bench(PLAIN)
        .bench(PLAIN)
        .hand([PLAIN, FUSSY, WATER])
        .deck([FIRE]);
    let mut game = table(you, opponent);
    game.play(LEAP);
    let decision = game.decision();
    assert_eq!(decision.player(), YOU);
    assert_eq!(decision.choices().len(), 2);
    assert!(!game.offers(Choice::Done));
    let fussy = game.in_hand(OPPONENT, FUSSY);
    game.choose(fussy);
    assert_eq!(game.decision().choices().len(), 3);
    let last = game.bench(OPPONENT, 1).card();
    game.choose(last);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.bench(OPPONENT, 1).energies(), [fussy]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [PLAIN, WATER]);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

/// つけられないポケモンを選ぶと、つけたあとにトラッシュする（公式 Q&A のブルンゲル「おせっかい」と
/// ストロングエネルギー。手札からつける例は無いので類推）。互換モードでは、つける先に選べず、手札に残る。
#[test]
fn energy_that_the_chosen_pokemon_cannot_hold_is_discarded() {
    let game = |rules| {
        let opponent = Side::new().active(RULED).hand([FUSSY, WATER]);
        let mut game = Scenario::new(cards())
            .you(Side::new().active(PLAIN).hand([LEAP]).prizes([FIRE]))
            .opponent(opponent.deck([FIRE]).prizes([FIRE]))
            .config(GameConfig {
                rules,
                ..GameConfig::default()
            })
            .build();
        game.play(LEAP);
        let fussy = game.in_hand(OPPONENT, FUSSY);
        game.choose(fussy);
        game
    };
    let mut official = game(RuleSet::Official);
    let active = official.active(OPPONENT).card();
    official.choose(active);
    assert_eq!(official.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(official.active(OPPONENT).energies(), []);
    assert_eq!(official.ids(OPPONENT, Zone::Hand), [WATER]);
    assert_eq!(official.ids(OPPONENT, Zone::Discard), [FUSSY]);

    let mut compatible = game(RuleSet::CabtCompatible);
    assert_eq!(compatible.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(compatible.ids(OPPONENT, Zone::Hand), [FUSSY, WATER]);
}

/// エネルギーが無ければ、相手の手札を見るだけで終わる。手札が 0 枚なら使えない。
#[test]
fn without_energy_the_opponents_hand_is_only_seen() {
    let game = |hand: Vec<CardId>| {
        let you = Side::new().active(PLAIN).hand([LEAP]).deck([FIRE]);
        table(you, Side::new().active(PLAIN).hand(hand).deck([FIRE]))
    };
    let mut seen = game(vec![PLAIN]);
    seen.play(LEAP);
    assert_eq!(seen.waiting(), (YOU, DecisionKind::MainAction));
    let view = seen.state().observe(YOU);
    assert_eq!(view.player(OPPONENT).hand().known().len(), 1);
    assert!(!play_offered(&mut game(vec![]), LEAP));
}

/// 「（「ルールを持つポケモン」をのぞく）」。回復するポケモンがいなければ使えない（上級ガイド p.27）。
#[test]
fn pokemon_with_a_tag_can_be_left_out() {
    let game = |plain: u16| {
        let you = Side::new()
            .active(pokemon(RULED).counters(3))
            .bench(pokemon(PLAIN).counters(plain))
            .hand([HEAL_PLAIN])
            .deck([FIRE]);
        table(you, Side::new().active(PLAIN).deck([FIRE]))
    };
    let mut healed = game(3);
    healed.play(HEAL_PLAIN);
    healed.decision();
    assert_eq!(healed.active(YOU).damage_counters().0, 3);
    assert_eq!(healed.bench(YOU, 0).damage_counters().0, 1);
    assert!(!play_offered(&mut game(0), HEAL_PLAIN));
}

/// 「「●●」または「▲▲」」。
#[test]
fn pokemon_of_either_name_can_be_chosen() {
    let you = Side::new()
        .active(RULED)
        .bench(PLAIN)
        .bench(LONELY)
        .hand([BOUNCE_NAMED])
        .deck([FIRE]);
    let mut game = table(you, Side::new().active(PLAIN).deck([FIRE]));
    game.play(BOUNCE_NAMED);
    let named = [0, 1].map(|index| Choice::Card(game.bench(YOU, index).card()));
    assert_eq!(game.decision().choices(), named);
}

/// 使ったトレーナーズは手札にもどせるが、手札で使った特性のカードはもうトラッシュにあるので、もどらない。
#[test]
fn only_a_trainer_in_use_counts_as_the_card_in_use() {
    let start = |id| {
        let you = Side::new().active(PLAIN).hand([id]).deck([WATER]);
        table(you, Side::new().active(PLAIN).deck([FIRE]))
    };
    let mut ability = start(RETURNER);
    let choice = from_hand(&ability, RETURNER);
    ability.apply(choice);
    ability.decision();
    assert_eq!(ability.ids(YOU, Zone::Hand), [WATER]);
    assert_eq!(ability.ids(YOU, Zone::Discard), [RETURNER]);

    let mut item = start(RETURNING_ITEM);
    item.play(RETURNING_ITEM);
    item.decision();
    assert_eq!(item.ids(YOU, Zone::Hand), [WATER, RETURNING_ITEM]);
    assert_eq!(item.ids(YOU, Zone::Discard), []);
    for game in [&ability, &item] {
        assert_eq!(game.ids(YOU, Zone::Playing), []);
        assert_eq!(game.state().check_invariants(), Ok(()));
    }
}
