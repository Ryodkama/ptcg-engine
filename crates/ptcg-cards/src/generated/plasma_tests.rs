//! 「プラズマ団」のカード（#328）が、対戦で働くことのテスト。
//!
//! 「プラズマ団」は、ポケモン、トレーナーズ、特殊エネルギーに書かれているカードの区分。名前に「プラズマ団」と付いていても、
//! 区分が書かれていないカードは「プラズマ団」のカードではない。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, DamageMark, EnergyType, RetreatCost, TrainerKind, Zone,
};

use super::more_tests::{ability_of, assert_main, basic_energy, choose, offered};
use crate::data::{CardData, Pokemon, SpecialEnergy};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, trainer};

/// 50 ダメージのワザを持つ、「プラズマ団」でないポケモン。
const FIGHTER: CardId = CardId(1);
/// 確かめる効果文を持つ「プラズマ団」のポケモン。
const USER: CardId = CardId(2);
/// 「プラズマ団」のポケモン。にげるためのエネルギーは 3 個。
const PLASMA: CardId = CardId(3);
/// 確かめる効果文のトレーナーズ。
const CARD: CardId = CardId(4);
/// 「プラズマ団」のグッズ。
const PLASMA_ITEM: CardId = CardId(5);
/// 「プラズマ団」の特殊エネルギー「プラズマエネルギー」。
const PLASMA_ENERGY: CardId = CardId(6);
const FIRE: CardId = CardId(7);

pub(super) const ENERGY_TEXT: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードを手札からポケモンにつけたとき、そのポケモンのHPを「30」回復する。";

fn tags() -> CardTags {
    CardTags::new([CardTag::TeamPlasma]).unwrap()
}

fn plasma(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.tags = tags();
    pokemon
}

fn scenario(user: Pokemon, card: CardData, you: Side, opponent: Side) -> Scenario {
    let mut fighter = basic(FIGHTER.0, "たたかう", 200);
    fighter.attacks.push(attack(Some((50, None)), ""));
    let mut heavy = plasma(PLASMA, "おもい");
    heavy.retreat = RetreatCost(3);
    let mut item = trainer(PLASMA_ITEM.0, TrainerKind::Item, "");
    if let CardData::Trainer(item) = &mut item {
        item.tags = tags();
    }
    let cards = vec![
        CardData::Pokemon(fighter),
        CardData::Pokemon(user),
        CardData::Pokemon(heavy),
        card,
        item,
        CardData::SpecialEnergy(SpecialEnergy {
            id: PLASMA_ENERGY,
            name: "プラズマエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: tags(),
            text: ENERGY_TEXT.to_owned(),
        }),
        basic_energy(FIRE, "炎", EnergyType::Fire),
    ];
    Scenario::new(db(cards)).turn(3).you(you).opponent(opponent)
}

fn with_attack(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    you: Side,
    foe: Side,
) -> Game {
    let mut user = plasma(USER, "ためす");
    user.attacks.push(attack(damage, text));
    let card = trainer(CARD.0, TrainerKind::Item, NOT_TESTED);
    scenario(user, card, you, foe).build()
}

fn with_ability(text: &str, you: Side, foe: Side) -> Game {
    let mut user = plasma(USER, "ためす");
    user.abilities.push(ability(text));
    let card = trainer(CARD.0, TrainerKind::Item, NOT_TESTED);
    scenario(user, card, you, foe).build()
}

fn with_card(kind: TrainerKind, text: &str, you: Side) -> Game {
    let card = trainer(CARD.0, kind, text);
    scenario(plasma(USER, "ためす"), card, you, foe()).build()
}

fn side() -> Side {
    Side::new().prizes([FIRE; 6]).deck([FIRE; 9])
}

fn foe() -> Side {
    side().active(FIGHTER)
}

/// 次の判断まで進めたあとの、相手のバトルポケモンのダメカンの数。
fn counters(game: &mut Game) -> u16 {
    game.decision();
    game.damage_counters(OPPONENT).0
}

/// ポケモン、トレーナーズ、エネルギーのどれでも、「プラズマ団」のカードならトラッシュできる。
#[effect_test(
    "自分の手札から「プラズマ団」のカードを1枚選び、トラッシュする。その後、自分の山札を4枚引く。"
)]
fn a_team_plasma_card_is_discarded_to_draw() {
    let text = "自分の手札から「プラズマ団」のカードを1枚選び、トラッシュする。その後、自分の山札を4枚引く。";
    let hand = [CARD, FIGHTER, PLASMA, PLASMA_ITEM, PLASMA_ENERGY, FIRE];
    let mut game = with_card(
        TrainerKind::Supporter,
        text,
        side().active(FIGHTER).hand(hand),
    );
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLASMA, PLASMA_ITEM, PLASMA_ENERGY]);
    choose(&mut game, PLASMA_ITEM);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 8);
    assert!(game.ids(YOU, Zone::Discard).contains(&PLASMA_ITEM));

    // トラッシュできるカードが無ければ使えない。
    let you = side().active(FIGHTER).hand([CARD, FIGHTER, FIRE]);
    let mut none = with_card(TrainerKind::Supporter, text, you);
    let card = none.in_hand(YOU, CARD);
    assert!(!none.offers(Choice::Play { card }));
}

/// 名前で「プラズマエネルギー」を探し、「プラズマ団」のポケモンにだけつける。
#[effect_test(
    "自分の山札から「プラズマエネルギー」を1枚選び、自分の「プラズマ団」のポケモンにつける。そして山札を切る。"
)]
fn a_plasma_energy_is_attached_to_a_team_plasma_pokemon() {
    let text = "自分の山札から「プラズマエネルギー」を1枚選び、自分の「プラズマ団」のポケモンにつける。そして山札を切る。";
    let you = Side::new()
        .prizes([FIRE; 6])
        .deck([FIRE, PLASMA_ENERGY, PLASMA_ITEM]);
    let you = you.active(FIGHTER).bench(PLASMA).bench(USER).hand([CARD]);
    let mut game = with_card(TrainerKind::Item, text, you);
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLASMA_ENERGY]);
    choose(&mut game, PLASMA_ENERGY);
    assert_eq!(offered(&mut game), [USER, PLASMA]);
    choose(&mut game, PLASMA);
    assert_main(&mut game, YOU);
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);
}

/// ワザを使ったポケモンも、「プラズマ団」のポケモンなら数える。
#[effect_test("自分の場にいる「プラズマ団」のポケモンの数×30ダメージ。")]
fn an_attack_counts_team_plasma_pokemon() {
    let text = "自分の場にいる「プラズマ団」のポケモンの数×30ダメージ。";
    let you = side().active(USER).bench(PLASMA).bench(FIGHTER);
    let foe = foe().bench(PLASMA);
    let mut game = with_attack(Some((30, Some(DamageMark::Times))), text, you, foe);
    game.use_attack(0);
    assert_eq!(counters(&mut game), 6);
}

/// ほかのエネルギーがついていても、ダメージは増えない。
#[effect_test("このポケモンに「プラズマエネルギー」がついているなら、40ダメージを追加。")]
fn an_attached_plasma_energy_adds_damage() {
    let text = "このポケモンに「プラズマエネルギー」がついているなら、40ダメージを追加。";
    for (energy, expected) in [(PLASMA_ENERGY, 9), (FIRE, 5)] {
        let you = side().active(pokemon(USER).energies([energy]));
        let mut game = with_attack(Some((50, Some(DamageMark::Plus))), text, you, foe());
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{energy:?}");
    }
}

/// 相手のポケモンが「プラズマ団」かどうかを見る。
#[effect_test("相手のバトルポケモンが「プラズマ団」のポケモンなら、40ダメージを追加。")]
fn an_attack_is_strong_against_team_plasma() {
    let text = "相手のバトルポケモンが「プラズマ団」のポケモンなら、40ダメージを追加。";
    for (active, expected) in [(PLASMA, 9), (FIGHTER, 5)] {
        let foe = side().active(active);
        let you = side().active(USER);
        let mut game = with_attack(Some((50, Some(DamageMark::Plus))), text, you, foe);
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{active:?}");
    }
}

/// 「プラズマ団」のポケモンだけ、にげるためのエネルギーが 2 個少なくなる。
#[effect_test(
    "このポケモンがいるかぎり、自分の「プラズマ団」のポケモン全員のにげるために必要なエネルギーは、それぞれ2個ぶん少なくなる。"
)]
fn team_plasma_pokemon_retreat_for_less() {
    let text = "このポケモンがいるかぎり、自分の「プラズマ団」のポケモン全員のにげるために必要なエネルギーは、それぞれ2個ぶん少なくなる。";
    for (active, energies, retreats) in [
        (PLASMA, 1, true),
        (PLASMA, 0, false),
        (FIGHTER, 1, true),
        (FIGHTER, 0, false),
    ] {
        let active = pokemon(active).energies(vec![FIRE; energies]);
        let mut game = with_ability(text, side().active(active).bench(USER), foe());
        assert_eq!(game.offers(Choice::Retreat), retreats, "{energies}");
    }
}

/// 同じ番に何回でも使え、「プラズマエネルギー」だけをつけ替えられる。
#[effect_test(
    "自分のポケモンについている「プラズマエネルギー」を1個選び、自分の別のポケモンにつけ替える。この特性は、自分の番に何回でも使える。"
)]
fn plasma_energies_are_moved_any_number_of_times() {
    let text = "自分のポケモンについている「プラズマエネルギー」を1個選び、自分の別のポケモンにつけ替える。この特性は、自分の番に何回でも使える。";
    let active = pokemon(FIGHTER).energies([PLASMA_ENERGY, FIRE]);
    let mut game = with_ability(text, side().active(active).bench(USER), foe());
    let choice = ability_of(game.bench(YOU, 0).card());
    for (active, bench) in [(1, 1), (2, 0)] {
        game.apply(choice);
        while game.waiting().1 != ptcg_engine::DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.active(YOU).energies().len(), active);
        assert_eq!(game.bench(YOU, 0).energies().len(), bench);
    }
}

/// 相手のバトルポケモンについているエネルギーを数える。
#[effect_test(
    "このポケモンに「プラズマエネルギー」がついているなら、相手のバトルポケモンについているエネルギーの数×30ダメージを追加。"
)]
fn a_plasma_energy_counts_the_opponents_energies() {
    let text = "このポケモンに「プラズマエネルギー」がついているなら、相手のバトルポケモンについているエネルギーの数×30ダメージを追加。";
    for (energy, expected) in [(PLASMA_ENERGY, 9), (FIRE, 3)] {
        let you = side().active(pokemon(USER).energies([energy]));
        let foe = side().active(pokemon(FIGHTER).energies([FIRE, FIRE]));
        let mut game = with_attack(Some((30, Some(DamageMark::Plus))), text, you, foe);
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{energy:?}");
    }
}

/// 相手のバトルポケモンにのっているダメカンを数える。
#[effect_test(
    "このポケモンに「プラズマエネルギー」がついているなら、相手のバトルポケモンにのっているダメカンの数×10ダメージを追加。"
)]
fn a_plasma_energy_counts_the_opponents_damage_counters() {
    let text = "このポケモンに「プラズマエネルギー」がついているなら、相手のバトルポケモンにのっているダメカンの数×10ダメージを追加。";
    for (energy, expected) in [(PLASMA_ENERGY, 12), (FIRE, 10)] {
        let you = side().active(pokemon(USER).energies([energy]));
        let foe = side().active(pokemon(FIGHTER).counters(2));
        let mut game = with_attack(Some((80, Some(DamageMark::Plus))), text, you, foe);
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{energy:?}");
    }
}

/// 「プラズマエネルギー」をトラッシュできなければ、ダメージも与えない。
#[effect_test(
    "このポケモンについている「プラズマエネルギー」を1個選び、トラッシュする。トラッシュできないなら、このワザは失敗。"
)]
fn the_attack_fails_without_a_plasma_energy() {
    let text = "このポケモンについている「プラズマエネルギー」を1個選び、トラッシュする。トラッシュできないなら、このワザは失敗。";
    for (energies, damage, left) in [([PLASMA_ENERGY, FIRE], 12, 1), ([FIRE, FIRE], 0, 2)] {
        let you = side().active(pokemon(USER).energies(energies));
        let mut game = with_attack(Some((120, None)), text, you, foe());
        game.use_attack(0);
        if damage > 0 {
            assert_eq!(offered(&mut game), [PLASMA_ENERGY]);
            choose(&mut game, PLASMA_ENERGY);
        }
        assert_eq!(counters(&mut game), damage);
        assert_eq!(game.active(YOU).energies().len(), left);
    }
}

/// 「プラズマ団」のポケモンだけをきぜつさせる。
#[effect_test(
    "相手のバトルポケモンが「プラズマ団」のポケモンなら、きぜつさせる。（「プラズマ団」のポケモンでないなら、このワザは失敗。）"
)]
fn a_team_plasma_pokemon_is_knocked_out() {
    let text = "相手のバトルポケモンが「プラズマ団」のポケモンなら、きぜつさせる。（「プラズマ団」のポケモンでないなら、このワザは失敗。）";
    for (active, discarded) in [(PLASMA, vec![PLASMA]), (FIGHTER, vec![])] {
        let foe = side().active(active).bench(FIGHTER);
        let mut game = with_attack(None, text, side().active(USER), foe);
        game.use_attack(0);
        if !discarded.is_empty() {
            game.take_prize(0);
        }
        game.decision();
        assert_eq!(game.ids(OPPONENT, Zone::Discard), discarded);
    }
}

/// 加えるカードは相手に見せる。同じ名前の特性は、別のポケモンのものでも番に 1 回だけ。
#[effect_test(
    "自分の山札から「プラズマ団」のカードを1枚選び、相手に見せてから、手札に加える。そして山札を切る。この特性は、自分の番に1回使える。使ったなら、この番に同じ名前の特性は使えない。"
)]
fn a_team_plasma_card_is_searched_once_a_turn() {
    let text = "自分の山札から「プラズマ団」のカードを1枚選び、相手に見せてから、手札に加える。そして山札を切る。この特性は、自分の番に1回使える。使ったなら、この番に同じ名前の特性は使えない。";
    let you = Side::new().prizes([FIRE; 6]).active(USER).bench(USER);
    let mut game = with_ability(text, you.deck([FIRE, PLASMA_ITEM, FIGHTER]), foe());
    let [first, second] = [game.active(YOU).card(), game.bench(YOU, 0).card()].map(ability_of);
    assert!(game.offers(first) && game.offers(second));
    game.apply(first);
    assert_eq!(offered(&mut game), [PLASMA_ITEM]);
    choose(&mut game, PLASMA_ITEM);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [PLASMA_ITEM]);
    assert!(!game.offers(first) && !game.offers(second));
    let observation = game.state().observe(OPPONENT);
    let known = observation.player(YOU).hand().known();
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].id(), PLASMA_ITEM);
}
