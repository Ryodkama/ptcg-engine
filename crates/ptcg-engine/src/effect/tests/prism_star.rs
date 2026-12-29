//! ◇（プリズムスター）のテスト。カードの「◇のカードは、トラッシュに行かず、ロストゾーンに置く」という決まりと、
//! 公式 Q&A による。

use super::*;
use crate::catalog::{CardTag, Provides, TriggerWhen, UseCost, UseEffect};
use crate::ids::AttackIndex;
use crate::testing::{OPPONENT, pokemon};
use crate::zones::Location;

/// ◇のたねポケモン。HP 30。にげるためのエネルギーは 1 個。
const STAR: CardId = CardId(101);
/// [`STAR`] から進化する、◇でないポケモン。HP 30。
const GROWN: CardId = CardId(102);
/// 1 番目は 30 ダメージ。2 番目は、ダメージの前に山札を 1 枚トラッシュし、その枚数 × 10 ダメージのあと、それを
/// このポケモンにつける。
const USER: CardId = CardId(103);
/// ◇の特殊エネルギー。すべてのタイプ 1 個ぶん。
const STAR_ENERGY: CardId = CardId(110);
const STAR_SUPPORTER: CardId = CardId(111);
const STAR_TOOL: CardId = CardId(112);
const STAR_STADIUM: CardId = CardId(113);
const STADIUM: CardId = CardId(114);
/// 手札を 1 枚トラッシュして使い、自分のトラッシュのカードを 1 枚、手札に加える。
const RECYCLER: CardId = CardId(115);

const OWN_ACTIVE: Target = Target::Active(PlayerSpec::You);

fn draw(count: Expr) -> Effect {
    Effect::Draw {
        player: PlayerSpec::You,
        count,
    }
}

fn mill(count: u16) -> Effect {
    Effect::DiscardDeckTop {
        player: PlayerSpec::You,
        count: Expr::Const(count),
        store: V0,
    }
}

fn attach_milled() -> Effect {
    Effect::AttachEnergy {
        cards: V0,
        to: Target::This,
    }
}

fn move_all(from: CardSource, to: Destination) -> Effect {
    Effect::seq([
        Effect::CollectCards {
            from,
            filter: CardFilter::Any,
            store: V0,
        },
        Effect::MoveCards { cards: V0, to },
    ])
}

fn own(zone: CardZone) -> CardSource {
    CardSource::Zone {
        player: PlayerSpec::You,
        zone,
    }
}

fn star_cards() -> Arc<dyn CardCatalog> {
    let basic = |hp| TestPokemon::basic(EnergyType::Colorless, hp);
    let milled = Expr::Mul(Box::new(Expr::Count(V0)), Box::new(Expr::Const(10)));
    let recycle = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: own(CardZone::Discard),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(1)),
            store: V0,
        },
        Effect::MoveCards {
            cards: V0,
            to: Destination::Hand,
        },
    ]);
    catalog()
        .add_pokemon(STAR, basic(30).retreat(1).tags([CardTag::PrismStar]))
        .add_pokemon(GROWN, basic(30).evolves_from(Stage::Stage1, STAR))
        .add_pokemon(
            USER,
            basic(100)
                .attack(&[], 30)
                .attack_without_damage(&[])
                .before_damage(mill(1))
                .damage([crate::damage::DamageSpec::new(
                    Target::Active(PlayerSpec::Opponent),
                    milled,
                )])
                .effect(attach_milled()),
        )
        .add_special_energy(STAR_ENERGY, Provides::AllTypes, 1)
        .add_supporter(STAR_SUPPORTER, UseEffect::new(draw(Expr::Const(1))))
        .add_tool(STAR_TOOL, [])
        .add_stadium(STAR_STADIUM, [])
        .add_stadium(STADIUM, [])
        .add_item(
            RECYCLER,
            UseEffect::new(recycle).cost(UseCost::discard_from_hand(1)),
        )
        .tagged(STAR_ENERGY, [CardTag::PrismStar])
        .tagged(STAR_SUPPORTER, [CardTag::PrismStar])
        .tagged(STAR_TOOL, [CardTag::PrismStar])
        .tagged(STAR_STADIUM, [CardTag::PrismStar])
        .build()
}

fn game(you: Side, opponent: Side) -> Game {
    let side = |side: Side| side.prizes([OTHER; 3]);
    Scenario::new(star_cards())
        .turn(3)
        .you(side(you))
        .opponent(side(opponent.deck([OTHER; 5])))
        .build()
}

/// 自分の手札と山札を決め、相手のバトル場は [`MON`]。
fn yours(you: Side) -> Game {
    game(you, Side::new().active(MON))
}

fn sorted(game: &Game, player: PlayerId, zone: Zone) -> Vec<CardId> {
    let mut ids = game.ids(player, zone);
    ids.sort_unstable();
    ids
}

fn assert_lost(game: &Game, player: PlayerId, lost: &[CardId], discarded: &[CardId]) {
    assert_eq!(sorted(game, player, Zone::LostZone), lost);
    assert_eq!(sorted(game, player, Zone::Discard), discarded);
    assert_eq!(game.state().check_invariants(), Ok(()));
}

/// きぜつしたとき、ポケモンも、下に重なっているカードも、ついているカードも、◇だけがロストゾーンに行く。
#[test]
fn a_knocked_out_pokemon_loses_only_its_prism_star_cards() {
    let holder = pokemon(STAR)
        .energies([STAR_ENERGY, FIRE_ENERGY])
        .tools([STAR_TOOL]);
    let opponent = Side::new().active(holder).bench(OTHER);
    let mut game = game(Side::new().active(USER), opponent);
    // ◇でないカードに進化していても、進化前の◇のカードはロストゾーンに行く。
    let evolution = game.state_mut().add_card_to_deck(GROWN, OPPONENT);
    let base = game.active(OPPONENT).card();
    let deck = Location::new(OPPONENT, Zone::Deck);
    game.state_mut().evolve(evolution, deck, base).unwrap();
    game.use_attack(0);
    game.decision();
    assert_lost(
        &game,
        OPPONENT,
        &[STAR, STAR_ENERGY, STAR_TOOL],
        &[FIRE_ENERGY, GROWN],
    );
}

/// 使ったあとのトレーナーズと、入れ替えられたスタジアム。
#[test]
fn used_trainers_and_replaced_stadiums_are_lost() {
    let you = Side::new()
        .active(MON)
        .hand([STAR_SUPPORTER, STADIUM])
        .deck([OTHER]);
    let mut game = game(you, Side::new().active(MON).stadium(STAR_STADIUM));
    game.play(STAR_SUPPORTER);
    assert_resolved(&mut game);
    assert_lost(&game, YOU, &[STAR_SUPPORTER], &[]);
    game.play(STADIUM);
    assert_resolved(&mut game);
    assert_lost(&game, OPPONENT, &[STAR_STADIUM], &[]);
}

/// 効果で、手札、山札、ポケモンについているところからトラッシュする。両者に、ロストゾーンに動いたと伝わる。
#[test]
fn cards_discarded_by_effects_are_lost() {
    let from_hand = move_all(own(CardZone::Hand), Destination::Discard);
    let attached = |from| move_all(from, Destination::Discard);
    let holder = || {
        pokemon(MON)
            .energies([STAR_ENERGY, FIRE_ENERGY])
            .tools([STAR_TOOL])
    };
    let cases = [
        (from_hand, vec![STAR], vec![WATER_ENERGY]),
        (mill(2), vec![STAR_ENERGY], vec![OTHER]),
        (
            attached(CardSource::Attached(OWN_ACTIVE)),
            vec![STAR_ENERGY],
            vec![FIRE_ENERGY],
        ),
        (
            attached(CardSource::Tools(OWN_ACTIVE)),
            vec![STAR_TOOL],
            vec![],
        ),
    ];
    for (effect, lost, discarded) in cases {
        let mut game = yours(
            Side::new()
                .active(holder())
                .hand([STAR, WATER_ENERGY])
                .deck([STAR_ENERGY, OTHER]),
        );
        game.resolve(effect);
        assert_resolved(&mut game);
        assert_lost(&game, YOU, &lost, &discarded);
        let moved = events(&mut game, |event| {
            matches!(event, Event::CardMoved { to, .. } if to.zone == Zone::LostZone).then_some(())
        });
        assert_eq!(moved.len(), lost.len());
    }
}

/// サイドからのトラッシュと、にげるためのエネルギー。
#[test]
fn prizes_and_retreat_costs_are_lost() {
    let you = Side::new()
        .active(pokemon(STAR).energies([STAR_ENERGY]))
        .bench(OTHER);
    let mut game = yours(you);
    let prize = game.state().zones(YOU).prizes()[0];
    let star = game.state_mut().add_card_to_deck(STAR, YOU);
    let at = |zone| Location::new(YOU, zone);
    let state = game.state_mut();
    state
        .move_card(prize, at(Zone::Prizes), at(Zone::Hand))
        .unwrap();
    state
        .move_card(star, at(Zone::Deck), at(Zone::Prizes))
        .unwrap();
    state
        .move_card(star, at(Zone::Prizes), at(Zone::Discard))
        .unwrap();
    assert_lost(&game, YOU, &[STAR], &[]);

    game.apply(Choice::Retreat);
    let energy = game.active(YOU).energies()[0];
    game.choose(energy);
    game.decision();
    assert_lost(&game, YOU, &[STAR, STAR_ENERGY], &[]);
}

/// 退化してはがれた◇のカードも、いちばん上のカードの入れ替えでトラッシュに置く◇のカードも、ロストゾーンに置く
/// （公式 Q&A のクチナシ）。
#[test]
fn a_removed_top_card_is_lost() {
    let mut replaced = yours(Side::new().active(STAR).discard([MON]));
    replaced.resolve(Effect::seq([
        Effect::CollectCards {
            from: own(CardZone::Discard),
            filter: CardFilter::Pokemon,
            store: V0,
        },
        Effect::ReplaceCard {
            card: V0,
            pokemon: OWN_ACTIVE,
        },
    ]));
    assert_resolved(&mut replaced);
    assert_eq!(replaced.id_of(replaced.active(YOU).card()), MON);
    assert_lost(&replaced, YOU, &[STAR], &[]);
    let told = events(&mut replaced, |event| {
        matches!(event, Event::CardReplaced { .. } | Event::CardMoved { .. }).then_some(())
    });
    assert_eq!(told.len(), 2);

    // 進化カードが◇でなければ、トラッシュに行く。
    let mut devolved = yours(Side::new().active(STAR).hand([GROWN]));
    let (card, target) = (devolved.in_hand(YOU, GROWN), devolved.active(YOU).card());
    devolved.apply(Choice::Evolve { card, target });
    devolved.resolve(Effect::Devolve {
        target: OWN_ACTIVE,
        to: Destination::Discard,
    });
    assert_resolved(&mut devolved);
    assert_lost(&devolved, YOU, &[], &[GROWN]);
}

/// ロストゾーンに置いたカードも、「トラッシュした枚数」に数える（公式 Q&A の「ひのたまフィーバー」、
/// 「ぽいぽいスプラッシュ」など）。
#[test]
fn a_lost_card_still_counts_as_discarded() {
    let count = Effect::seq([mill(2), draw(Expr::Count(V0))]);
    let deck = [STAR_ENERGY, OTHER, OTHER, OTHER, OTHER];
    let mut game = yours(Side::new().active(MON).deck(deck));
    game.resolve(count);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 2);
}

/// 山札からトラッシュされたときに働く特性は、ロストゾーンに置かれても働く。
#[test]
fn being_lost_instead_still_triggers_being_discarded() {
    const BURR: CardId = CardId(120);
    let burr = TestPokemon::basic(EnergyType::Water, 60)
        .tags([CardTag::PrismStar])
        .trigger(
            TriggerWhen::DiscardedFromDeckByOpponent,
            draw(Expr::Const(1)),
        );
    let cards = catalog().add_pokemon(BURR, burr).build();
    let mut game = Scenario::new(cards)
        .you(Side::new().active(MON).prizes([OTHER]))
        .opponent(Side::new().active(MON).prizes([OTHER]).deck([BURR, OTHER]))
        .build();
    game.resolve(Effect::DiscardDeckTop {
        player: PlayerSpec::Opponent,
        count: Expr::Const(1),
        store: V0,
    });
    assert_resolved(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::LostZone), [BURR]);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [OTHER]);
}

/// 手札をトラッシュするコストを払える（公式 Q&A のローラースケーター）。トラッシュには増えないので、トラッシュから
/// 選ぶ効果の相手にはならない。
#[test]
fn a_cost_can_be_paid_with_a_prism_star_card() {
    let playable = |paid: CardId| {
        let mut game = yours(Side::new().active(MON).hand([RECYCLER, paid]));
        let card = game.in_hand(YOU, RECYCLER);
        game.offers(Choice::Play { card })
    };
    assert!(playable(OTHER));
    assert!(!playable(STAR));

    let hand = [RECYCLER, STAR];
    let mut game = yours(Side::new().active(MON).hand(hand).discard([OTHER]));
    game.play(RECYCLER);
    let star = game.in_hand(YOU, STAR);
    game.choose(star);
    let recycled = card_in(&game, YOU, Zone::Discard, OTHER);
    game.choose(recycled);
    assert_resolved(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
    assert_lost(&game, YOU, &[STAR], &[RECYCLER]);
}

/// 同じ効果の中で、トラッシュしたカードからつけるなら、つけられる（公式 Q&A のサイトウとビーストエネルギー◇）。
#[test]
fn a_card_discarded_by_the_same_effect_can_be_attached() {
    let mut game = yours(Side::new().active(MON).deck([STAR_ENERGY]));
    let attach = Effect::AttachEnergy {
        cards: V0,
        to: OWN_ACTIVE,
    };
    game.resolve(Effect::seq([mill(1), attach]));
    assert_resolved(&mut game);
    assert_eq!(game.active(YOU).energies().len(), 1);
    assert_lost(&game, YOU, &[], &[]);
}

/// ワザのダメージを与えたあとには、もうロストゾーンにあるので、つけられない。ダメージには数える（公式 Q&A の
/// 「ふんかだん」）。
#[test]
fn a_card_lost_before_the_damage_cannot_be_attached_after_it() {
    for (top, attached) in [(FIRE_ENERGY, 1), (STAR_ENERGY, 0)] {
        let mut game = yours(Side::new().active(USER).deck([top, OTHER]));
        game.apply(Choice::Attack {
            attack: AttackIndex(1),
        });
        game.decision();
        assert_eq!(game.damage_counters(OPPONENT).0, 1);
        assert_eq!(game.active(YOU).energies().len(), attached);
        let lost = if attached == 0 { vec![top] } else { vec![] };
        assert_lost(&game, YOU, &lost, &[]);
    }
}

/// もう動かせないカードは、「トラッシュしたカードから選ぶ」ときの選択肢にも出さない。残りから選べる数にする。
#[test]
fn a_card_lost_before_the_damage_is_not_offered_after_it() {
    let choose = Effect::seq([
        Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Chosen(V0),
            filter: CardFilter::Any,
            selection: Selection::Exactly(Expr::Const(2)),
            store: V1,
        },
        Effect::AttachEnergy {
            cards: V1,
            to: Target::This,
        },
    ]);
    let user = TestPokemon::basic(EnergyType::Colorless, 100)
        .attack(&[], 10)
        .before_damage(mill(2))
        .effect(choose);
    let cards = catalog()
        .add_pokemon(USER, user)
        .add_special_energy(STAR_ENERGY, Provides::AllTypes, 1)
        .tagged(STAR_ENERGY, [CardTag::PrismStar])
        .build();
    let side = |active| Side::new().active(active).prizes([OTHER; 3]);
    let mut game = Scenario::new(cards)
        .turn(3)
        .you(side(USER).deck([STAR_ENERGY, FIRE_ENERGY]))
        .opponent(side(MON).deck([OTHER; 3]))
        .build();
    game.use_attack(0);
    let offered = effect_decision(&mut game);
    let fire = card_in(&game, YOU, Zone::Discard, FIRE_ENERGY);
    assert_eq!(offered.choices(), [Choice::Card(fire)]);
    game.choose(fire);
    game.decision();
    assert_eq!(game.active(YOU).energies(), [fire]);
    assert_lost(&game, YOU, &[STAR_ENERGY], &[]);
}
