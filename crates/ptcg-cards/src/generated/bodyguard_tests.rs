//! プレイヤーと手札が、相手のワザの効果を受けなくなる特性（ガラガラ「ようじんぼう」）が、対戦で働くことのテスト。
//! どの場面も公式 Q&A にある（#364）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, YOU};
use ptcg_engine::{CardId, Choice, SpecialCondition, Stage, TrainerKind, Zone};

use super::more_tests::{
    CARD, DARK, FIGHTER, FIRE, PLAIN, PSYCHIC, USER, WATER, assert_main, choose, count,
    scenario_with,
};
use super::xy_mechanism_tests::{attacker, counters, evolves, mine, named, seen, theirs};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, trainer};

const GUARD: CardId = CardId(40);

const TEXT: &str = "このポケモンがいるかぎり、このカードの持ち主とその手札は、相手のポケモンが使うワザの効果を受けない。すでに受けている効果は、すべてなくなる。";

fn guard() -> Pokemon {
    let mut guard = named(GUARD, "まもる");
    guard.abilities.push(ability(TEXT));
    guard
}

fn item() -> CardData {
    trainer(CARD.0, TrainerKind::Item, "自分の山札を2枚引く。")
}

/// 自分が `text` のワザを使い、相手のベンチに `bench` がいる。相手の手札は 3 枚。
fn attacked(text: &str, bench: CardId) -> Game {
    let you = mine().active(USER).bench(PLAIN).hand([FIRE]);
    let foe = theirs()
        .active(FIGHTER)
        .bench(bench)
        .hand([CARD, DARK, WATER]);
    let extra = vec![CardData::Pokemon(guard())];
    let mut game = scenario_with(attacker(None, text), item(), extra, you, foe).build();
    game.use_attack(0);
    game
}

/// 手札は見られず、トラッシュもされない。山札も引かない。
#[effect_test(
    "このポケモンがいるかぎり、このカードの持ち主とその手札は、相手のポケモンが使うワザの効果を受けない。すでに受けている効果は、すべてなくなる。"
)]
fn a_guarded_player_keeps_the_hand() {
    let look = "相手の手札を見て、その中にあるカードを1枚、ロストゾーンに置く。";
    let mut game = attacked(look, GUARD);
    assert_main(&mut game, OPPONENT);
    // 番のはじめに 1 枚引いている。
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 4);
    for card in game.state().zones(OPPONENT).hand() {
        assert!(!game.state().card(*card).unwrap().is_known_by(YOU));
    }

    let draw = "おたがいのプレイヤーは、それぞれ自分の山札を2枚引く。";
    for (bench, hand) in [(GUARD, 4), (PSYCHIC, 6)] {
        let mut game = attacked(draw, bench);
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, YOU, Zone::Hand), 3);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), hand);
    }
}

/// 山札の上のカードはトラッシュされる。
#[test]
fn a_guarded_players_deck_is_still_discarded() {
    let dig = "相手の山札を上から1枚トラッシュする。";
    let mut game = attacked(dig, GUARD);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 1);
}

/// 手札の枚数で決まるダメージは変わらない。
#[test]
fn a_guarded_hand_is_still_counted() {
    let bully = "相手の手札の枚数×20ダメージ追加。";
    let foe = theirs()
        .active(FIGHTER)
        .bench(GUARD)
        .hand([CARD, DARK, WATER]);
    let extra = vec![CardData::Pokemon(guard())];
    let user = attacker(Some(20), bully);
    let you = mine().active(USER);
    let mut game = scenario_with(user, item(), extra, you, foe).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 8);
}

/// 相手は、ポケモンもワザも選ばない。
#[test]
fn a_guarded_player_makes_no_choices() {
    let lull = "相手は相手自身のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをねむりにする。";
    let mut game = attacked(lull, GUARD);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.id_of(game.active(OPPONENT).card()), FIGHTER);
    let asleep = seen(&game, OPPONENT, |pokemon| {
        pokemon.conditions().has(SpecialCondition::Asleep)
    });
    assert!(!asleep);

    let mimic =
        "相手は相手自身の場のポケモンが持っているワザを1つ選ぶ。選ばれたワザをこのワザとして使う。";
    let mut game = attacked(mimic, GUARD);
    assert_main(&mut game, OPPONENT);
    assert_eq!(counters(&mut game, OPPONENT), 0);
}

/// 次の番の制限は、プレイヤーが受けるものは働かず、ポケモンが受けるものは働く。
#[test]
fn a_guarded_player_ignores_lasting_effects() {
    let shake = "次の相手の番、相手は手札からグッズを出して使えない。";
    let law = "次の相手の番、相手のポケモン全員はワザが使えない。（新しく出したポケモンも含む。）［対戦中、自分はGXワザを1回しか使えない。］";
    for (bench, plays) in [(GUARD, true), (PSYCHIC, false)] {
        let mut game = attacked(shake, bench);
        let card = game.in_hand(OPPONENT, CARD);
        assert_eq!(game.offers(Choice::Play { card }), plays);
        let mut game = attacked(law, bench);
        assert_main(&mut game, OPPONENT);
        assert!(game.offered_attacks().is_empty());
    }
}

/// 効果を受けたあとで場に出ても、受けている効果はなくなる。
#[test]
fn a_guard_clears_what_was_received() {
    let shake = "次の相手の番、相手は手札からグッズを出して使えない。";
    let evolution = evolves(guard(), Stage::Stage1, "ふつう");
    let foe = theirs().active(FIGHTER).bench(PLAIN).hand([CARD, GUARD]);
    let extra = vec![CardData::Pokemon(evolution)];
    let user = attacker(None, shake);
    let you = mine().active(USER);
    let mut game = scenario_with(user, item(), extra, you, foe).build();
    game.use_attack(0);
    let item = game.in_hand(OPPONENT, CARD);
    assert!(!game.offers(Choice::Play { card: item }));
    let card = game.in_hand(OPPONENT, GUARD);
    let target = game.bench(OPPONENT, 0).card();
    game.apply(Choice::Evolve { card, target });
    assert!(game.offers(Choice::Play { card: item }));
}

/// サイドの入れ替えは、使ったプレイヤーだけが行う。
#[test]
fn a_guarded_player_keeps_the_prizes() {
    let sting = "おたがいのプレイヤーは、それぞれサイドをすべて山札にもどして切る。その後、それぞれ山札を上から3枚、サイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］";
    let mut game = attacked(sting, GUARD);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.state().zones(YOU).prizes().len(), 3);
    assert_eq!(game.state().zones(OPPONENT).prizes().len(), 6);
}

/// ポケモンにかかる効果で、番が終わる。
#[test]
fn a_guarded_players_turn_still_ends_by_its_pokemon() {
    let yawn = "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、相手の番は終わる。";
    let mut game = attacked(yawn, GUARD);
    assert_main(&mut game, OPPONENT);
    let energy = game.in_hand(OPPONENT, WATER);
    let to = game.active(OPPONENT).card();
    game.apply(Choice::Attach { energy, to });
    assert_main(&mut game, YOU);
}

/// 入れ替えは、ポケモンが受けるので行い、出すポケモンは相手が選ぶ。
#[test]
fn a_guarded_players_pokemon_is_still_switched() {
    let throw = "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］";
    let clutch = "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。その後、新しく出てきたポケモンに160ダメージ。";
    for (text, dealt) in [(throw, 0), (clutch, 16)] {
        let mut game = attacked(text, GUARD);
        assert_eq!(game.waiting().0, OPPONENT);
        choose(&mut game, GUARD);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.id_of(game.active(OPPONENT).card()), GUARD);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

/// 「相手は相手自身のポケモンを1匹選ぶ」は行わず、ダメージも無い（「むりやりねかす」からの類推）。
#[test]
fn a_guarded_player_does_not_choose_who_is_hit() {
    let stamp = "相手は相手自身のポケモンを1匹選ぶ。そのポケモンに、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let mut game = attacked(stamp, GUARD);
    assert_main(&mut game, OPPONENT);
    assert_eq!(counters(&mut game, OPPONENT), 0);
}

/// 相手のサイドをふやすワザも、働かない（「スティンガーGX」からの類推）。
#[test]
fn a_guarded_players_prizes_do_not_grow() {
    let parasite = "相手の山札を上から2枚、相手のサイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］";
    let injection = "相手のトラッシュにある好きなカードを1枚、相手に見せてから、ウラにして相手のサイドとして置く。［対戦中、自分はGXワザを1回しか使えない。］";
    for (bench, more) in [(GUARD, 0), (PSYCHIC, 1)] {
        for (text, added) in [(parasite, 2), (injection, 1)] {
            let you = mine().active(USER).bench(PLAIN);
            let foe = theirs().active(FIGHTER).bench(bench).discard([FIRE]);
            let extra = vec![CardData::Pokemon(guard())];
            let mut game = scenario_with(attacker(None, text), item(), extra, you, foe).build();
            let before = game.state().zones(OPPONENT).prizes().len();
            game.use_attack(0);
            while game.waiting().0 == YOU {
                let first = game.decision().choices()[0];
                game.apply(first);
            }
            let after = game.state().zones(OPPONENT).prizes().len();
            assert_eq!(after, before + more * added);
        }
    }
}
