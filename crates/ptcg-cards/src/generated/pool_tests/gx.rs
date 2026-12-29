//! 再録された GX ワザのカード（#299）。

use super::*;

const NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";

/// [`HOLDER`] が、本文 `text` の GX ワザと、10 ダメージのワザを持つ場面。
fn gx_game(
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    you: Side,
    opponent: Side,
) -> Game {
    let mut holder = with_text(damage, &format!("{text}{NOTE}"));
    holder.attacks.push(attack(Some((10, None)), ""));
    place(Vec::new(), holder, no_card(), you, opponent).build()
}

fn used(game: &Game) -> bool {
    game.state().observe(OPPONENT).player(YOU).gx_attack_used()
}

#[effect_test(
    "自分のベンチポケモン2匹のHPを、すべて回復する。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn two_benched_pokemon_are_healed_once_per_game() {
    let you = Side::new().active(pokemon(HOLDER).counters(1));
    let you = you.bench(pokemon(PLAIN).counters(3));
    let you = you.bench(pokemon(EX).counters(12)).bench(LEAF);
    let you = you.bench(pokemon(SPARK).counters(2)).deck([FIRE; 3]);
    let text = "自分のベンチポケモン2匹のHPを、すべて回復する。";
    let mut game = gx_game(None, text, you, plain().deck([FIRE; 3]));
    game.use_attack(0);
    // ダメカンののっていないポケモンは選べない（上級ガイド p.27）。
    assert_eq!(offered(&mut game), [PLAIN, EX, SPARK]);
    must_pick(&mut game, EX);
    must_pick(&mut game, SPARK);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(on_bench(&game, YOU), [3, 0, 0, 0]);
    assert_eq!(counters(&game, YOU), 1);
    assert!(used(&game));
    game.end_turn();
    main_phase(&mut game);
    assert_eq!(game.offered_attacks(), [1]);
}

/// マヒにならなくても、手札にもどす（公式 Q&A のデデンネGX）。
#[effect_test(
    "相手のバトルポケモンをマヒにする。このポケモンと、ついているすべてのカードを、手札にもどす。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn the_user_returns_to_the_hand_after_paralyzing() {
    let text = "相手のバトルポケモンをマヒにする。このポケモンと、ついているすべてのカードを、手札にもどす。";
    for (target, paralyzed) in [(PLAIN, true), (HIDER, false)] {
        let active = pokemon(HOLDER).energies([LIGHTNING, FIRE]).tools([TOOL]);
        let you = Side::new().active(active).bench(LEAF);
        let opponent = Side::new().active(target);
        let mut game = gx_game(Some((50, None)), text, you, opponent);
        game.use_attack(0);
        finish_knock_outs(&mut game);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), 5);
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Paralyzed), paralyzed);
        assert_eq!(
            hand(&game, YOU),
            sorted(vec![HOLDER, FIRE, LIGHTNING, TOOL])
        );
        assert_eq!(game.id_of(game.active(YOU).card()), LEAF);
        assert!(used(&game));
    }
}

/// 特殊エネルギーも選べる（公式 Q&A のソルガレオGX）。
#[effect_test(
    "自分の山札にあるエネルギーを5枚まで、自分のポケモンに好きなようにつける。そして山札を切る。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn five_energies_are_attached_from_the_deck() {
    let text = "自分の山札にあるエネルギーを5枚まで、自分のポケモンに好きなようにつける。そして山札を切る。";
    let you = Side::new().active(HOLDER).bench(LEAF);
    let you = you.deck([FIRE, SPECIAL, PLAIN, GRASS, FIRE, WATER, FIRE]);
    let mut game = gx_game(None, text, you, plain());
    game.use_attack(0);
    assert_eq!(
        offered(&mut game),
        sorted(vec![FIRE, GRASS, SPECIAL, WATER])
    );
    attach_everything(&mut game, YOU, LEAF);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(attached(&game, YOU), [0, 5]);
    assert_eq!(deck_size(&game, YOU), 2);
    assert!(used(&game));
}

/// 残っているサイドを数える（公式 Q&A のマッシブーンGX：8 枚なら 320 ダメージ）。
#[effect_test("自分のサイドの枚数×40ダメージ。［対戦中、自分はGXワザを1回しか使えない。］")]
fn each_remaining_prize_adds_damage() {
    let text = "自分のサイドの枚数×40ダメージ。";
    // 場面には、もとから 6 枚ある。
    for (more, damage) in [(0, 24), (1, 28)] {
        let you = Side::new().active(HOLDER).prizes(vec![FIRE; more]);
        let mut game = gx_game(Some((40, TIMES)), text, you, plain());
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(counters(&game, OPPONENT), damage);
        assert!(used(&game));
    }
}
