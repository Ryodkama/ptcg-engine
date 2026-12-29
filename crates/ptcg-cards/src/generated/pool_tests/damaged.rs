//! 「ワザのダメージを受けたとき」の効果を、いつの状態で決めるか（#284）。

use super::attaching::{CURSED_LAND, special};
use super::*;

const LUCKY: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の山札を1枚引く。";
const GIFT: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の手札が7枚になるように、山札を引く。";
const BREACH: &str = "このポケモンがいるかぎり、おたがいの場のポケモンについている特殊エネルギーの効果はすべてなくなり、無色エネルギー1個ぶんとしてはたらく。";
const RETALIATE: &str = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを3個のせる。";
const SPADE: &str = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、相手の山札を上から2枚トラッシュする。";
const DEVOLVE: &str = "相手の進化しているバトルポケモンから、「進化カード」を1枚はがして退化させる。はがしたカードは、相手の手札にもどす。";

/// 攻撃するポケモン。特性、ワザのダメージと効果を決める。
fn attacker(ability_text: Option<&str>, damage: u16, text: &str) -> CardData {
    let mut pokemon = named(FIRST, "こうげきするポケモン", 300);
    pokemon.abilities.extend(ability_text.map(ability));
    pokemon.attacks[0] = attack(Some((damage, None)), text);
    CardData::Pokemon(pokemon)
}

/// 特性が `ability_text` で `energy` のついた、HP 200 のポケモンが `damage` を受けたあとの、相手の手札の枚数。
/// 次の番のはじめに引く 1 枚もふくむ。
fn hand_after_damage(
    cursed: bool,
    ability_text: &str,
    energy: &str,
    (counters, damage): (u16, u16),
) -> usize {
    let cards = vec![
        attacker(cursed.then_some(CURSED_LAND), damage, ""),
        special(THIRD, "ためすエネルギー2", energy),
    ];
    let active = pokemon(HOLDER).energies([THIRD]).counters(counters);
    let you = Side::new().active(FIRST).deck([FIRE; 6]);
    let opponent = Side::new().active(active).bench(PLAIN).deck([FIRE; 6]);
    let mut game = place(cards, with_ability(ability_text), no_card(), you, opponent).build();
    let before = game.ids(OPPONENT, Zone::Hand).len();
    hit(&mut game);
    finish_knock_outs(&mut game);
    main_phase_of(&mut game, OPPONENT);
    game.ids(OPPONENT, Zone::Hand).len() - before
}

fn main_phase_of(game: &mut Game, player: PlayerId) {
    assert_eq!(game.waiting(), (player, DecisionKind::MainAction));
}

/// ダメージを受けたことで働くようになった特殊エネルギーは、そのダメージでは働かない（公式 Q&A の
/// ラッキーエネルギー、ヨノワール「ゴーストブリーチ」、ディンルーex「じゅばくのだいち」）。
#[test]
fn an_energy_negated_before_the_damage_does_not_draw() {
    assert_eq!(hand_after_damage(true, BREACH, LUCKY, (0, 150)), 1);
    assert_eq!(hand_after_damage(false, BREACH, LUCKY, (0, 150)), 1);
    // もとからダメカンがのっていて、特性がなくなっている。
    assert_eq!(hand_after_damage(true, BREACH, LUCKY, (1, 150)), 2);
    assert_eq!(hand_after_damage(true, NOT_TESTED, LUCKY, (0, 150)), 2);
}

/// きぜつしたときの効果は、きぜつしたときの状態で決める（公式 Q&A のギフトエネルギー、ヨノワール、
/// ディンルーex）。
#[test]
fn a_knock_out_is_judged_when_the_pokemon_is_knocked_out() {
    assert_eq!(hand_after_damage(true, BREACH, GIFT, (0, 200)), 8);
    assert_eq!(hand_after_damage(true, BREACH, GIFT, (0, 150)), 1);
    assert_eq!(hand_after_damage(false, BREACH, GIFT, (0, 200)), 1);
}

/// 受けたダメージで特性がなくなれば、「ダメージを受けたとき」の特性は働かない（公式 Q&A のサボネア
/// 「はんげきばり」とディンルーex）。
#[test]
fn an_ability_negated_by_the_damage_does_not_work() {
    for (cursed, placed) in [(true, 0), (false, 3)] {
        let cards = vec![attacker(cursed.then_some(CURSED_LAND), 30, "")];
        let (you, opponent) = (Side::new().active(FIRST), Side::new().active(HOLDER));
        let holder = with_ability(RETALIATE);
        let mut game = place(cards, holder, no_card(), you, opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, YOU), placed);
    }
}

/// 相手の、特殊エネルギーと「のろいのスコップ」のついたポケモンが進化し、自分が `damage` ダメージと `text` のワザを
/// 使えるところ。
fn devolved(damage: u16, text: &str) -> Game {
    let mut base = holder();
    base.hp = Hp(100);
    let evolved = evolution(
        SECOND,
        "しんかしたポケモン",
        Stage::Stage1,
        "ためすポケモン",
    );
    let cards = vec![
        attacker(None, damage, text),
        CardData::Pokemon(evolved),
        special(THIRD, "ためすエネルギー2", LUCKY),
    ];
    let tool = trainer(CARD.0, TrainerKind::Tool, SPADE);
    let active = pokemon(HOLDER).energies([THIRD]).tools([CARD]);
    let opponent = Side::new().active(active).bench(PLAIN).hand([SECOND]);
    let you = Side::new().active(FIRST).deck([FIRE; 6]);
    let mut game = place(cards, base, tool, you, opponent).build();
    game.end_turn();
    let card = game.in_hand(OPPONENT, SECOND);
    let target = game.active(OPPONENT).card();
    game.apply(Choice::Evolve { card, target });
    game.end_turn();
    game.decision();
    game
}

/// ダメージを受けたあとに退化したポケモンは、ダメージを受けたポケモンではない（公式 Q&A のディアルガ
/// 「ときをけずる」とラッキーエネルギー、のろいのスコップ）。
#[test]
fn a_devolved_pokemon_is_not_the_one_that_was_damaged() {
    for (text, drawn, trashed) in [(DEVOLVE, 1, 0), ("", 1, 0)] {
        let mut game = devolved(50, text);
        let before = game.ids(OPPONENT, Zone::Hand).len();
        hit(&mut game);
        main_phase_of(&mut game, OPPONENT);
        // 退化すると、はがしたカードが 1 枚もどる。退化しなければ、ラッキーエネルギーで 1 枚引く。
        let hand = game.ids(OPPONENT, Zone::Hand);
        assert_eq!(hand.contains(&SECOND), text == DEVOLVE);
        assert_eq!(hand.len() - before - 1, drawn);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), trashed);
    }
    // 退化して残り HP がなくなったときと、ダメージできぜつしたとき。
    for (damage, trashed) in [(120, 0), (300, 2)] {
        let text = if damage == 120 { DEVOLVE } else { "" };
        let mut game = devolved(damage, text);
        hit(&mut game);
        finish_knock_outs(&mut game);
        main_phase_of(&mut game, OPPONENT);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), trashed);
    }
}
