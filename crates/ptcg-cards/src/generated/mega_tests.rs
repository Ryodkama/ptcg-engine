//! M進化と、フレア団ハイパーギア（#329）が、カードの効果文どおりに対戦で働くことのテスト。
//!
//! M進化ポケモンになると、自分の番は終わる（カードのルール）。ルールの細かいところは、エンジンのテストで確かめる。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Scenario, Side, YOU, pokemon};
use ptcg_engine::{CardId, CardTag, CardTags, Choice, EnergyType, Stage, TrainerKind, Zone};

use super::more_tests::{CARD, FIGHTER, FIRE, assert_main, basic_energy, foe, side};
use crate::data::{CardData, Pokemon};
use crate::testing::{attack, basic, db, trainer};

/// 「ライボルトEX」。
const BASE: CardId = CardId(101);
/// 「MライボルトEX」。
const MEGA: CardId = CardId(102);

fn old_ex(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    let mut fee = attack(Some((50, None)), "");
    fee.cost = vec![EnergyType::Fire];
    pokemon.attacks.push(fee);
    pokemon
}

/// `text` のどうぐ [`CARD`] と、「ライボルトEX」「MライボルトEX」がいる対戦。
fn game(text: &str, tags: Vec<CardTag>, you: Side, foe: Side) -> Game {
    let mut fighter = basic(FIGHTER.0, "たたかう", 200);
    fighter.attacks.push(attack(Some((50, None)), ""));
    let mut mega = old_ex(MEGA, "MライボルトEX");
    mega.stage = Stage::Mega;
    mega.evolves_from = Some("ライボルトEX".to_owned());
    mega.tags = CardTags::new([CardTag::MegaEvolution, CardTag::OldEx, CardTag::RuleBox]).unwrap();
    let mut tool = trainer(CARD.0, TrainerKind::Tool, text);
    if let CardData::Trainer(tool) = &mut tool {
        tool.tags = CardTags::new(tags).unwrap();
    }
    let cards = vec![
        CardData::Pokemon(fighter),
        CardData::Pokemon(old_ex(BASE, "ライボルトEX")),
        CardData::Pokemon(mega),
        tool,
        basic_energy(FIRE, "炎", EnergyType::Fire),
    ];
    Scenario::new(db(cards))
        .turn(3)
        .you(you)
        .opponent(foe)
        .build()
}

/// ソウルリンクをつけていれば番は続き、つけていなければ終わる。
#[effect_test(
    "このカードをつけているポケモンが「MライボルトEX」になっても、自分の番は終わらない。"
)]
fn a_soul_link_keeps_the_turn_after_mega_evolution() {
    let text =
        "このカードをつけているポケモンが「MライボルトEX」になっても、自分の番は終わらない。";
    for (tools, player) in [(vec![CARD], YOU), (vec![], OPPONENT)] {
        let you = side()
            .active(pokemon(BASE).tools(tools))
            .hand([MEGA])
            .deck([FIRE; 5]);
        let mut game = game(text, vec![], you, foe());
        let card = game.in_hand(YOU, MEGA);
        let target = game.active(YOU).card();
        game.apply(Choice::Evolve { card, target });
        assert_main(&mut game, player);
        assert_eq!(game.id_of(game.active(YOU).card()), MEGA);
    }
}

/// 自分の手札のギアを、相手のバトルポケモンにつける。自分のポケモンや「ポケモンEX」でないポケモンにはつけられない。
fn attach_gear(text: &str) -> Game {
    let you = side()
        .active(BASE)
        .bench(FIGHTER)
        .hand([CARD])
        .deck([FIRE; 9]);
    let foe = side()
        .active(pokemon(BASE).energies([FIRE]))
        .bench(FIGHTER)
        .deck([FIRE; 9]);
    let mut game = game(text, vec![CardTag::FlareGear], you, foe);
    let tool = game.in_hand(YOU, CARD);
    let targets = [
        game.active(YOU).card(),
        game.bench(YOU, 0).card(),
        game.bench(OPPONENT, 0).card(),
    ];
    for to in targets {
        assert!(!game.offers(Choice::AttachTool { tool, to }));
    }
    let to = game.active(OPPONENT).card();
    game.apply(Choice::AttachTool { tool, to });
    game.end_turn();
    game
}

#[effect_test(
    "このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは、すべて「-20」される。［このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。］"
)]
fn a_jamming_net_weakens_the_opponents_attacks() {
    let mut game = attach_gear(
        "このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは、すべて「-20」される。［このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。］",
    );
    game.use_attack(0);
    assert_main(&mut game, YOU);
    assert_eq!(game.damage_counters(YOU).0, 3);
}

/// 炎エネルギー 1 個のワザに、エネルギーが 2 個要る。
#[effect_test(
    "このカードをつけているポケモンが使うワザに必要なエネルギーは、無色エネルギー1個ぶん多くなる。［このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。］"
)]
fn a_flare_gear_raises_the_attack_cost() {
    let mut game = attach_gear(
        "このカードをつけているポケモンが使うワザに必要なエネルギーは、無色エネルギー1個ぶん多くなる。［このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。］",
    );
    assert!(game.offered_attacks().is_empty());
    let energy = game.in_hand(OPPONENT, FIRE);
    let to = game.active(OPPONENT).card();
    game.apply(Choice::Attach { energy, to });
    assert_eq!(game.offered_attacks(), [0]);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
}
