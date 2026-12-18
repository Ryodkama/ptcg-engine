//! スタジアムのテスト（#124）。

use std::sync::Arc;

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    AbilityIndex, CardId, Choice, DecisionKind, EnergyType, SpecialCondition, Stage, TrainerKind,
    Zone,
};

use crate::data::{CardData, Pokemon};
use crate::db::CardDb;
use crate::testing::{ability, basic, db, energy, trainer};

const TOWER: &str = "おたがいの場の無色ポケモン全員の特性は、すべてなくなる。";
const MOUNTAIN: &str = "おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。";
const FOREST: &str = "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。";
const BEACH: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の水ポケモンを、ベンチの水ポケモンと入れ替えてよい。";
const CANDY: &str = "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）";
const LOOK: &str = "自分の番に1回使える。自分の山札を上から2枚見て、どちらか1枚を選び、手札に加える。残りのカードは、山札の下にもどす。";

const STADIUM: CardId = CardId(1);
const FILL: CardId = CardId(2);
const COLORLESS: CardId = CardId(10);
const FIRE: CardId = CardId(11);
const GRASS: CardId = CardId(12);
const GRASS_STAGE1: CardId = CardId(13);
const GRASS_STAGE2: CardId = CardId(14);
const FIRE_FROM_GRASS: CardId = CardId(15);
const FIRE_STAGE1: CardId = CardId(16);
const WATER: CardId = CardId(17);
const OTHER_WATER: CardId = CardId(18);
const CANDY_CARD: CardId = CardId(19);

/// `of_type` の `stage` のポケモン。進化ポケモンなら `from` から進化する。
fn mon(id: CardId, name: &str, of_type: EnergyType, stage: Stage, from: Option<&str>) -> CardData {
    CardData::Pokemon(Pokemon {
        pokemon_type: of_type,
        stage,
        evolves_from: from.map(str::to_owned),
        ..basic(id.0, name, 150)
    })
}

/// `text` のスタジアム（ID は [`STADIUM`]）と、試すためのカード。
fn cards(text: &str) -> Arc<CardDb> {
    let with_look = |id: CardId, name: &str, of_type| {
        let mut card = Pokemon {
            pokemon_type: of_type,
            ..basic(id.0, name, 100)
        };
        card.abilities.push(ability(LOOK));
        CardData::Pokemon(card)
    };
    db(vec![
        trainer(STADIUM.0, TrainerKind::Stadium, text),
        energy(FILL.0),
        with_look(COLORLESS, "無色のポケモン", EnergyType::Colorless),
        with_look(FIRE, "炎のポケモン", EnergyType::Fire),
        mon(GRASS, "草のたね", EnergyType::Grass, Stage::Basic, None),
        mon(
            GRASS_STAGE1,
            "草の1進化",
            EnergyType::Grass,
            Stage::Stage1,
            Some("草のたね"),
        ),
        mon(
            GRASS_STAGE2,
            "草の2進化",
            EnergyType::Grass,
            Stage::Stage2,
            Some("草の1進化"),
        ),
        mon(
            FIRE_FROM_GRASS,
            "草から進化する炎",
            EnergyType::Fire,
            Stage::Stage1,
            Some("草のたね"),
        ),
        mon(
            FIRE_STAGE1,
            "炎の1進化",
            EnergyType::Fire,
            Stage::Stage1,
            Some("炎のポケモン"),
        ),
        mon(WATER, "水のポケモン", EnergyType::Water, Stage::Basic, None),
        mon(
            OTHER_WATER,
            "別の水のポケモン",
            EnergyType::Water,
            Stage::Basic,
            None,
        ),
        trainer(CANDY_CARD.0, TrainerKind::Item, CANDY),
    ])
}

fn uses_look(game: &mut Game, pokemon: ptcg_engine::CardIdx) -> bool {
    game.offers(Choice::UseAbility {
        pokemon,
        ability: AbilityIndex(0),
    })
}

#[effect_test("おたがいの場の無色ポケモン全員の特性は、すべてなくなる。")]
fn tower_negates_abilities_of_colorless_pokemon_only() {
    let mut game = Scenario::new(cards(TOWER))
        .you(
            Side::new()
                .active(COLORLESS)
                .bench(FIRE)
                .hand([STADIUM])
                .deck([FILL; 4]),
        )
        .opponent(Side::new().active(COLORLESS))
        .build();
    let colorless = game.active(YOU).card();
    let fire = game.bench(YOU, 0).card();
    assert!(uses_look(&mut game, colorless));
    game.play(STADIUM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(!uses_look(&mut game, colorless));
    assert!(uses_look(&mut game, fire));
}

#[effect_test("おたがいの場の無色ポケモン全員の特性は、すべてなくなる。")]
fn tower_played_by_the_opponent_also_works_on_your_pokemon() {
    let mut game = Scenario::new(cards(TOWER))
        .you(Side::new().active(COLORLESS).deck([FILL; 4]))
        .opponent(Side::new().active(FIRE).stadium(STADIUM))
        .build();
    let colorless = game.active(YOU).card();
    assert!(!uses_look(&mut game, colorless));
}

/// ダメカンが 12 個のった 2 進化ポケモンとたねポケモンが自分のベンチにいて、相手のベンチの
/// 2 進化ポケモンには 11 個のっている。
fn mountain_game() -> Game {
    Scenario::new(cards(MOUNTAIN))
        .you(
            Side::new()
                .active(FIRE)
                .bench(pokemon(GRASS_STAGE2).counters(12))
                .bench(pokemon(GRASS).counters(12))
                .hand([STADIUM])
                .prizes([FILL; 3]),
        )
        .opponent(
            Side::new()
                .active(FIRE)
                .bench(pokemon(GRASS_STAGE2).counters(11))
                .prizes([FILL; 3]),
        )
        .build()
}

#[effect_test("おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。")]
fn mountain_lowers_max_hp_of_stage2_pokemon() {
    let mut game = mountain_game();
    game.play(STADIUM);
    // HP 150 が 120 になり、ダメカン 12 個の 2 進化ポケモンだけがきぜつする。
    assert_eq!(
        game.waiting(),
        (OPPONENT, DecisionKind::TakePrize { count: 1 })
    );
    game.take_prize(0);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.state().zones(YOU).bench().len(), 1);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), GRASS);
    assert!(game.ids(YOU, Zone::Discard).contains(&GRASS_STAGE2));
    // 相手の 2 進化ポケモンは、残り HP 10 で残る。
    assert_eq!(game.id_of(game.bench(OPPONENT, 0).card()), GRASS_STAGE2);
}

#[effect_test("おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。")]
fn mountain_works_on_the_opponents_stage2_pokemon() {
    let mut game = Scenario::new(cards(MOUNTAIN))
        .you(Side::new().active(FIRE).hand([STADIUM]).prizes([FILL; 3]))
        .opponent(
            Side::new()
                .active(FIRE)
                .bench(pokemon(GRASS_STAGE2).counters(12))
                .prizes([FILL; 3]),
        )
        .build();
    game.play(STADIUM);
    assert_eq!(game.waiting(), (YOU, DecisionKind::TakePrize { count: 1 }));
    game.take_prize(0);
    assert!(game.state().zones(OPPONENT).bench().is_empty());
}

fn evolutions(game: &mut Game) -> Vec<(CardId, ptcg_engine::CardIdx)> {
    let choices = game.decision().choices().to_vec();
    choices
        .into_iter()
        .filter_map(|choice| {
            if let Choice::Evolve { card, target } = choice {
                Some((game.id_of(card), target))
            } else {
                None
            }
        })
        .collect()
}

fn forest_game(turn: u32, hand: &[CardId]) -> Game {
    Scenario::new(cards(FOREST))
        .turn(turn)
        .you(Side::new().active(FIRE).hand(hand.iter().copied()))
        .opponent(Side::new().active(FIRE).stadium(STADIUM))
        .build()
}

/// たねポケモン `id` を手札からベンチに出し、出したポケモンを返す。
fn play_basic(game: &mut Game, id: CardId) -> ptcg_engine::CardIdx {
    let card = game.in_hand(YOU, id);
    game.apply(Choice::PlayBasic { card });
    card
}

#[effect_test(
    "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。"
)]
fn forest_lets_grass_pokemon_evolve_on_the_turn_they_are_played() {
    let mut game = forest_game(3, &[GRASS, GRASS_STAGE1, GRASS_STAGE2]);
    let basic = play_basic(&mut game, GRASS);
    assert_eq!(evolutions(&mut game), [(GRASS_STAGE1, basic)]);
    let stage1 = game.in_hand(YOU, GRASS_STAGE1);
    game.apply(Choice::Evolve {
        card: stage1,
        target: basic,
    });
    // 公式 Q&A：進化したばかりの草ポケモンも、続けて草ポケモンに進化できる。
    assert_eq!(evolutions(&mut game), [(GRASS_STAGE2, stage1)]);
}

#[effect_test(
    "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。"
)]
fn forest_needs_grass_on_both_sides_of_the_evolution() {
    // 草ポケモンから炎ポケモンへは進化できない（公式 Q&A）。
    let mut game = forest_game(3, &[GRASS, FIRE_FROM_GRASS]);
    play_basic(&mut game, GRASS);
    assert!(evolutions(&mut game).is_empty());
    // 草ポケモンでないポケモンは、出したばかりなら進化できない。
    let mut game = forest_game(3, &[FIRE, FIRE_STAGE1]);
    let fresh = play_basic(&mut game, FIRE);
    let old = game.active(YOU).card();
    assert_eq!(evolutions(&mut game), [(FIRE_STAGE1, old)]);
    assert_ne!(old, fresh);
}

#[effect_test(
    "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。"
)]
fn forest_does_not_allow_evolution_on_the_first_turns() {
    for turn in [1, 2] {
        let mut game = forest_game(turn, &[GRASS, GRASS_STAGE1]);
        play_basic(&mut game, GRASS);
        assert!(evolutions(&mut game).is_empty(), "{turn} 番目の番");
    }
}

#[effect_test(
    "おたがいの草ポケモン全員は、出したばかりの番（最初の自分の番をのぞく）でも草ポケモンに進化できる。"
)]
fn forest_does_not_lift_the_restriction_of_rare_candy() {
    // 公式 Q&A：ふしぎなアメは、出したばかりのポケモンには使えないまま。
    let mut game = forest_game(3, &[GRASS, GRASS_STAGE2, CANDY_CARD]);
    play_basic(&mut game, GRASS);
    let candy = game.in_hand(YOU, CANDY_CARD);
    assert!(!game.offers(Choice::Play { card: candy }));
}

fn beach_game(you: Side) -> Game {
    Scenario::new(cards(BEACH))
        .you(you)
        .opponent(
            Side::new()
                .active(WATER)
                .stadium(STADIUM)
                .deck([FILL; 3])
                .prizes([FILL; 3]),
        )
        .build()
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の水ポケモンを、ベンチの水ポケモンと入れ替えてよい。"
)]
fn beach_switches_water_pokemon_once_per_turn() {
    // 相手が出したスタジアムも使える。
    let mut game = beach_game(
        Side::new()
            .active(pokemon(WATER).condition(SpecialCondition::Asleep))
            .bench(FIRE)
            .bench(OTHER_WATER)
            .deck([FILL; 3])
            .prizes([FILL; 3]),
    );
    let old = game.active(YOU).card();
    let water = game.bench(YOU, 1).card();
    game.apply(Choice::UseStadium);
    // ベンチの水ポケモンだけを選べる。
    assert_eq!(game.decision().choices(), [Choice::Card(water)]);
    game.choose(water);
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert_eq!(game.active(YOU).card(), water);
    assert_eq!(game.bench(YOU, 1).card(), old);
    // ねむりでも入れ替えられ、ベンチにもどると特殊状態は消える（上級ガイド p.25〜26）。
    assert!(game.bench(YOU, 1).conditions().is_empty());
    // スタジアムは場に残り、この番はもう使えない。
    assert_eq!(
        game.state()
            .zones(OPPONENT)
            .stadium()
            .map(|c| game.id_of(c)),
        Some(STADIUM)
    );
    assert!(!game.offers(Choice::UseStadium));
    // 次の自分の番は、また使える。
    game.end_turn();
    game.end_turn();
    assert_eq!(game.waiting(), (YOU, DecisionKind::MainAction));
    assert!(game.offers(Choice::UseStadium));
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトル場の水ポケモンを、ベンチの水ポケモンと入れ替えてよい。"
)]
fn beach_needs_water_pokemon_in_the_active_spot_and_on_the_bench() {
    let mut game = beach_game(Side::new().active(FIRE).bench(WATER));
    assert!(!game.offers(Choice::UseStadium));
    let mut game = beach_game(Side::new().active(WATER).bench(FIRE));
    assert!(!game.offers(Choice::UseStadium));
}
