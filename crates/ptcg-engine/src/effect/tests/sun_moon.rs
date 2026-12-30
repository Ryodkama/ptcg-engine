//! サイドを置き直す命令と、つけたエネルギーごとの機会のテスト（#344）。

use super::prizes::assert_hides;
use super::*;
use crate::catalog::DeclaredWhen;
use crate::determinize::Situation;
use crate::testing::OPPONENT;

const YOU_SPEC: PlayerSpec = PlayerSpec::You;
const OPPONENT_SPEC: PlayerSpec = PlayerSpec::Opponent;
const V2: Var = Var(2);

/// [`SPROUT`] から進化する、炎と水のポケモン。
const SPROUT: CardId = CardId(80);
const FIRE_NEXT: CardId = CardId(81);
const WATER_NEXT: CardId = CardId(82);
/// 水エネルギーをつけるたび、1 枚引ける。
const DRINKER: CardId = CardId(83);
/// 手札からエネルギーをつけるたび、山札を 1 枚引ける。
const EATER: CardId = CardId(84);

/// 基本エネルギーをつけるたび、同じタイプの進化先を山札から選んで進化できるポケモン。
fn sprouts() -> Arc<dyn CardCatalog> {
    let next = CardFilter::EvolvesFrom(Target::This, EvolveTiming::AnyTime);
    let evolve = Effect::seq([
        Effect::ChooseCards {
            chooser: YOU_SPEC,
            from: CardSource::Zone {
                player: YOU_SPEC,
                zone: CardZone::Deck,
            },
            filter: next.and(CardFilter::PokemonOfTypeAmong(V0)),
            selection: Selection::Exactly(Expr::Const(1)),
            store: V1,
        },
        Effect::CollectPokemon {
            target: Target::This,
            store: V2,
        },
        Effect::Evolve {
            card: V1,
            pokemon: V2,
        },
    ]);
    let next =
        |energy_type| TestPokemon::basic(energy_type, 100).evolves_from(Stage::Stage1, SPROUT);
    catalog()
        .add_pokemon(
            SPROUT,
            TestPokemon::basic(EnergyType::Colorless, 60)
                .declared(DeclaredWhen::BasicEnergyAttached(V0), evolve),
        )
        .add_pokemon(
            DRINKER,
            TestPokemon::basic(EnergyType::Water, 60)
                .declared(DeclaredWhen::EnergyOfAttached(EnergyType::Water), draw(1)),
        )
        .add_pokemon(
            EATER,
            TestPokemon::basic(EnergyType::Water, 60)
                .declared(DeclaredWhen::EnergyAttached, draw(1)),
        )
        .add_pokemon(FIRE_NEXT, next(EnergyType::Fire))
        .add_pokemon(WATER_NEXT, next(EnergyType::Water))
        .build()
}

/// `viewer` の情報集合を、入力の形にして組み立て直しても、同じ入力の形になる。
fn round_trip(game: &Game, viewer: PlayerId) -> Situation {
    let info = game.state().information_set(viewer).unwrap();
    let situation = info.situation().unwrap();
    let saved = serde_json::to_value(&situation).unwrap();
    let read: Situation = serde_json::from_value(saved).unwrap();
    let built = read.information_set(game.catalog()).unwrap();
    assert_eq!(built.situation().unwrap(), situation);
    situation
}

/// どちらのプレイヤーにも、見えてよいものだけが見え、保存と組み立てで変わらない。
fn assert_kept(game: &mut Game) {
    for viewer in [YOU, OPPONENT] {
        assert_hides(game, viewer);
        round_trip(game, viewer);
    }
}

fn known(game: &Game, viewer: PlayerId, owner: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let known = seen.player(owner).prizes().known().iter();
    known.map(|card| card.id()).collect()
}

fn piles() -> Game {
    let side = || Side::new().active(MON).deck([FILLER, MON, OTHER]);
    let you = side().prizes([OTHER, FIRE_ENERGY]).discard([WATER_ENERGY]);
    let on = side().prizes([FILLER; 6]).hand([EVOLVED, OTHER]);
    let on = on.discard([WATER_ENERGY]);
    Scenario::new(cards()).you(you).opponent(on).build()
}

/// 山札の上から置いたサイドは、7 枚以上になっても、誰も中身を知らない。
#[test]
fn cards_from_the_deck_are_unknown_prizes() {
    let mut game = piles();
    game.resolve(Effect::PutDeckTopInPrizes {
        player: OPPONENT_SPEC,
        count: Expr::Const(2),
    });
    assert_resolved(&mut game);
    assert_eq!(game.state().zones(OPPONENT).prizes().len(), 8);
    for viewer in [YOU, OPPONENT] {
        assert!(known(&game, viewer, OPPONENT).is_empty());
    }
    assert_kept(&mut game);
}

/// オモテになったサイドを手札に加えて置き直すと、新しいサイドはウラになり、手札のカードは相手も知っている。
#[test]
fn face_up_prizes_are_replaced_face_down() {
    let collect = || Effect::CollectPrizes {
        player: YOU_SPEC,
        store: V0,
    };
    let mut game = piles();
    game.resolve(Effect::seq([
        collect(),
        Effect::ShowPrize {
            prize: V0,
            face_up: true,
        },
    ]));
    assert_resolved(&mut game);
    assert_eq!(known(&game, OPPONENT, YOU).len(), 2);
    assert_kept(&mut game);
    game.resolve(Effect::seq([
        collect(),
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
        Effect::PutDeckTopInPrizes {
            player: YOU_SPEC,
            count: Expr::Const(2),
        },
    ]));
    assert_resolved(&mut game);
    let seen = game.state().observe(OPPONENT);
    let seen = seen.player(YOU);
    assert!(seen.prizes().face_up().is_empty() && seen.prizes().known().is_empty());
    assert_eq!(seen.hand().known().len(), 2);
    assert_kept(&mut game);
}

/// 相手の手札とトラッシュから置いたサイドは、ウラでも、どちらのプレイヤーも知っている。
#[test]
fn cards_from_the_hand_or_the_discard_pile_are_known_prizes() {
    for (zone, held, id) in [
        (CardZone::Hand, Zone::Hand, EVOLVED),
        (CardZone::Discard, Zone::Discard, WATER_ENERGY),
    ] {
        let mut game = piles();
        let from = CardSource::Zone {
            player: OPPONENT_SPEC,
            zone,
        };
        game.resolve(Effect::seq([
            Effect::CollectCards {
                from: CardSource::Zone {
                    player: OPPONENT_SPEC,
                    zone: CardZone::Hand,
                },
                filter: CardFilter::Any,
                store: V1,
            },
            Effect::Reveal { cards: V1 },
            Effect::ChooseCards {
                chooser: YOU_SPEC,
                from,
                filter: CardFilter::Any,
                selection: Selection::Exactly(Expr::Const(1)),
                store: V0,
            },
            Effect::PutInPrizes { cards: V0 },
        ]));
        if game.waiting().1 != DecisionKind::MainAction {
            let card = card_in(&game, OPPONENT, held, id);
            game.choose(card);
        }
        assert_resolved(&mut game);
        for viewer in [YOU, OPPONENT] {
            assert_eq!(known(&game, viewer, OPPONENT), [id]);
        }
        let seen = game.state().observe(YOU);
        assert!(seen.player(OPPONENT).prizes().face_up().is_empty());
        assert_kept(&mut game);
    }
}

/// 手札の基本エネルギーをすべて、同時にバトルポケモン `active` につけた場面。
fn attached_together(active: CardId, energies: [CardId; 3]) -> Game {
    let you = Side::new().active(active).prizes([OTHER]).hand(energies);
    let you = you.deck([WATER_NEXT, FIRE_NEXT, FILLER]);
    let on = Side::new().active(MON).prizes([OTHER]);
    let mut game = Scenario::new(sprouts()).you(you).opponent(on).build();
    game.resolve(Effect::seq([
        Effect::CollectCards {
            from: CardSource::Zone {
                player: YOU_SPEC,
                zone: CardZone::Hand,
            },
            filter: CardFilter::BasicEnergy,
            store: V0,
        },
        Effect::AttachEnergy {
            cards: V0,
            to: Target::Active(YOU_SPEC),
        },
    ]));
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 3);
    game
}

/// 選べる、特性を使う行動。
fn abilities(game: &mut Game) -> Vec<Choice> {
    let choices = game.decision().choices().to_vec();
    let used = |choice: &Choice| matches!(choice, Choice::UseAbility { .. });
    choices.into_iter().filter(used).collect()
}

/// 1 枚ごとに機会ができ、それぞれが自分のエネルギーを覚える。選べる行動は 1 つだけ出す。
#[test]
fn each_attached_energy_is_kept_with_its_opportunity() {
    let mut game = attached_together(SPROUT, [FIRE_ENERGY, WATER_ENERGY, FIRE_ENERGY]);
    assert_kept(&mut game);
    let open = round_trip(&game, YOU).turn.declarable_abilities;
    let energies: Vec<Option<u8>> = open.iter().map(|open| open.energy).collect();
    assert_eq!(energies, [Some(0), Some(1), Some(2)]);
    assert_eq!(abilities(&mut game).len(), 1);
}

/// `pokemon` に、水 2 枚と炎 1 枚を同時につけると、特性を `times` 回使える。
fn assert_uses(pokemon: CardId, times: usize) {
    let mut game = attached_together(pokemon, [WATER_ENERGY, FIRE_ENERGY, WATER_ENERGY]);
    for used in 1..=times {
        assert_kept(&mut game);
        let open = abilities(&mut game);
        assert_eq!(open.len(), 1);
        game.apply(open[0]);
        assert_resolved(&mut game);
        assert_eq!(game.state().zones(YOU).hand().len(), used);
    }
    assert!(abilities(&mut game).is_empty());
}

/// 決まったタイプのエネルギーの数だけ使える（公式 Q&A のフシギバナ&ツタージャGX）。
#[test]
fn the_ability_is_used_once_per_attached_energy() {
    assert_uses(DRINKER, 2);
}

/// タイプを決めない「エネルギーをつけるたび」の特性も、つけた枚数だけ使える。
#[test]
fn the_ability_for_any_energy_is_used_once_per_attached_energy() {
    assert_uses(EATER, 3);
}
