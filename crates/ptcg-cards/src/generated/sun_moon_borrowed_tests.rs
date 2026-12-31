//! サン＆ムーン期の、ほかのカードのワザやサポートの効果を使う効果文（#344）と、GX ワザも使うウソッキー
//! 「みようみまね」（#364）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, YOU};
use ptcg_engine::{CardId, SpecialCondition, TrainerKind, Zone};

use super::more_tests::{
    CARD, FIRE, ITEM, PLAIN, USER, assert_main, count, offered, scenario_with,
};
use super::sun_moon_mechanism_tests::{gx, lent, settle};
use super::xy_mechanism_tests::{attacker, counters, mine, named, theirs, with_extra};
use crate::testing::{attack, trainer};

const EXTRA: CardId = CardId(40);
/// 効果の無い GX ワザ。
const GX_NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";

/// [`EXTRA`] が 30 ダメージと「どくにする」のワザを使ったあとの、自分の番。
fn after_their_attack(text: &str, is_gx: bool, attacks: bool) -> Game {
    let mut foe = named(EXTRA, "あいて");
    let used = if is_gx {
        GX_NOTE
    } else {
        "相手のバトルポケモンをどくにする。"
    };
    foe.attacks.push(attack(Some((30, None)), used));
    let you = mine().active(USER);
    let mut game = with_extra(attacker(None, text), [foe], you, theirs().active(EXTRA));
    game.end_turn();
    if attacks {
        game.use_attack(1);
    } else {
        game.end_turn();
    }
    settle(&mut game);
    assert_main(&mut game, YOU);
    game
}

fn poisoned(game: &Game) -> bool {
    let conditions = game.active(OPPONENT).conditions();
    conditions.has(SpecialCondition::Poisoned)
}

/// エネルギーがついていなくても、ダメージも効果も使う（公式 Q&A のミミッキュ「まねっこ」）。
#[effect_test(
    "前の相手の番に、相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、そのワザをこのワザとして使う。"
)]
fn the_opponents_last_attack_is_repeated() {
    let text = "前の相手の番に、相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、そのワザをこのワザとして使う。";
    for (is_gx, attacks, dealt) in [
        (false, true, true),
        (true, true, false),
        (false, false, false),
    ] {
        let mut game = after_their_attack(text, is_gx, attacks);
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(poisoned(&game), dealt, "{is_gx} {attacks}");
        assert_eq!(counters(&mut game, OPPONENT) > 0, dealt);
    }
}

/// 相手も「まねっこ」を使っていたら、使うワザが無い（公式 Q&A のミミッキュ「まねっこ」どうし）。
#[test]
fn repeating_a_repeated_attack_does_nothing() {
    let text = "前の相手の番に、相手のポケモンがワザ（GXワザをのぞく）を使っていたなら、そのワザをこのワザとして使う。";
    let you = mine().active(USER);
    let mut game = with_extra(attacker(None, text), [], you, theirs().active(USER));
    game.use_attack(1);
    game.use_attack(0);
    assert_main(&mut game, YOU);
    assert_eq!(counters(&mut game, YOU), 5);
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

const MIMICRY: &str =
    "前の相手の番に、相手のポケモンがワザを使っていたなら、そのワザをこのワザとして使う。";

fn gx_used(game: &Game) -> bool {
    game.state().observe(YOU).player(YOU).gx_attack_used()
}

/// GX ワザも使い、自分が GX ワザを使ったことになる（公式 Q&A のウソッキーとカビゴンGX）。
#[effect_test(
    "前の相手の番に、相手のポケモンがワザを使っていたなら、そのワザをこのワザとして使う。"
)]
fn a_mimicry_repeats_gx_attacks_too() {
    // どくなら、ポケモンチェックの 1 個を足す。
    for (is_gx, attacks, dealt) in [(false, true, 4), (true, true, 3), (false, false, 0)] {
        let mut game = after_their_attack(MIMICRY, is_gx, attacks);
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(poisoned(&game), attacks && !is_gx);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
        assert_eq!(gx_used(&game), is_gx);
    }
}

/// すでに GX ワザを使っていれば、失敗する（公式 Q&A のウソッキーとアシレーヌGX）。
#[test]
fn a_mimicry_cannot_use_a_second_gx_attack() {
    for spent in [true, false] {
        let mut user = attacker(None, MIMICRY);
        user.attacks.push(attack(Some((10, None)), GX_NOTE));
        let mut foe = named(EXTRA, "あいて");
        foe.attacks.push(attack(Some((30, None)), GX_NOTE));
        let you = mine().active(USER);
        let mut game = with_extra(user, [foe], you, theirs().active(EXTRA));
        // 0：みようみまね、1：50 ダメージ、2：10 ダメージの GX ワザ。
        game.use_attack(if spent { 2 } else { 1 });
        game.use_attack(1);
        assert_main(&mut game, YOU);
        let before = counters(&mut game, OPPONENT);
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        let dealt = counters(&mut game, OPPONENT) - before;
        assert_eq!(dealt, if spent { 0 } else { 3 });
    }
}

/// 「みようみまね」で GX ワザを使った番は、GX ワザを使った番に数える（公式 Q&A のウツロイド「ナイトキャップ」からの
/// 類推）。
#[test]
fn a_gx_attack_by_mimicry_is_a_gx_attack_of_that_turn() {
    let throw = "前の相手の番に、相手のポケモンがGXワザを使っていたなら、相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。";
    for (index, is_gx) in [(1, true), (2, false)] {
        let mut foe = named(EXTRA, "あいて");
        foe.attacks.push(attack(Some((30, None)), GX_NOTE));
        foe.attacks.push(attack(Some((30, None)), ""));
        foe.attacks.push(attack(None, throw));
        let you = mine().active(USER).bench(PLAIN);
        let foes = theirs().active(EXTRA);
        let mut game = with_extra(attacker(None, MIMICRY), [foe], you, foes);
        game.end_turn();
        game.use_attack(index);
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game.use_attack(3);
        settle(&mut game);
        let active = game.id_of(game.active(YOU).card());
        assert_eq!(active, if is_gx { PLAIN } else { USER });
    }
}

#[effect_test(
    "相手のバトルポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。"
)]
fn an_attack_of_the_active_pokemon_except_gx_is_copied() {
    let text =
        "相手のバトルポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。";
    let mut foe = gx(named(EXTRA, "あいて"));
    foe.attacks.clear();
    foe.attacks.push(attack(Some((30, None)), ""));
    foe.attacks.push(attack(Some((180, None)), GX_NOTE));
    let you = mine().active(USER);
    let mut game = with_extra(attacker(None, text), [foe], you, theirs().active(EXTRA));
    game.use_attack(0);
    assert_eq!(lent(&mut game), [EXTRA]);
    settle(&mut game);
    assert_eq!(counters(&mut game, OPPONENT), 3);
}

/// 使う条件を満たさないサポートも、トラッシュはする（公式 Q&A のニンフィアとグラジオ）。
#[effect_test(
    "相手の手札を見る。のぞむなら、その中にあるサポートを、1枚トラッシュする。その場合、そのサポートの効果を、このワザの効果として使う。"
)]
fn a_seen_supporter_is_discarded_and_used() {
    let text = "相手の手札を見る。のぞむなら、その中にあるサポートを、1枚トラッシュする。その場合、そのサポートの効果を、このワザの効果として使う。";
    let draw = "自分の山札を2枚引く。";
    let start = || {
        let supporter = trainer(CARD.0, TrainerKind::Supporter, draw);
        let you = mine().active(USER).hand([FIRE]);
        let foe = theirs().active(PLAIN).hand([CARD, ITEM]);
        let mut game = scenario_with(attacker(None, text), supporter, Vec::new(), you, foe).build();
        game.use_attack(0);
        game
    };
    let mut used = start();
    assert_eq!(offered(&mut used), [CARD]);
    settle(&mut used);
    assert_eq!(count(&used, YOU, Zone::Hand), 3);
    assert_eq!(count(&used, OPPONENT, Zone::Discard), 1);

    let mut declined = start();
    declined.done();
    assert_main(&mut declined, OPPONENT);
    assert_eq!(count(&declined, YOU, Zone::Hand), 1);
    assert_eq!(count(&declined, OPPONENT, Zone::Discard), 0);
}

#[effect_test(
    "相手の手札を見る。のぞむなら、その中にあるポケモンを、1枚トラッシュする。その場合、そのポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。"
)]
fn a_seen_pokemon_is_discarded_and_its_attack_used() {
    let text = "相手の手札を見る。のぞむなら、その中にあるポケモンを、1枚トラッシュする。その場合、そのポケモンが持っているワザ（GXワザをのぞく）を1つ選び、このワザとして使う。";
    let mut seen = named(EXTRA, "みえた");
    seen.attacks.clear();
    seen.attacks.push(attack(Some((30, None)), ""));
    let you = mine().active(USER);
    let foe = theirs().active(PLAIN).hand([EXTRA, ITEM]);
    let mut game = with_extra(attacker(None, text), [seen], you, foe);
    game.use_attack(0);
    assert_eq!(offered(&mut game), [EXTRA]);
    settle(&mut game);
    assert_eq!(counters(&mut game, OPPONENT), 3);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [EXTRA]);
}
