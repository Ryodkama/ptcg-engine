//! 化石から進化するポケモンの特性と、どうぐに書かれているワザの効果文が、対戦で働くことのテスト（#227）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, YOU, pokemon};
use ptcg_engine::{CoinFace::Heads, CoinFace::Tails, DamageMark, Zone};

use super::more_tests::*;

const TIMES: Option<DamageMark> = Some(DamageMark::Times);

/// 次の判断まで進めたあとの、相手のバトルポケモンのダメカンの数。
fn taken(game: &mut Game) -> u16 {
    game.decision();
    game.damage_counters(OPPONENT).0
}

fn use_ability(game: &mut Game) {
    let ability = active_ability(game);
    game.apply(ability);
}

/// ベンチのポケモンへのダメージも減らす。ベンチにいれば働かない。
#[effect_test(
    "このポケモンがバトル場にいるかぎり、自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-10」される。"
)]
fn an_active_pokemon_reduces_damage_to_all() {
    let text = "このポケモンがバトル場にいるかぎり、自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-10」される。";
    for (active, counters) in [(USER, 4), (PLAIN, 5)] {
        let foe = side().active(active).bench(USER).deck([FIRE; 9]);
        let mut game = with_ability(text, side().active(FIGHTER), foe).build();
        game.use_attack(0);
        assert_eq!(taken(&mut game), counters, "{active:?}");
    }
}

/// 水エネルギーがついているポケモンだけで、2 匹いても重ならない。
#[effect_test(
    "このポケモンがいるかぎり、水エネルギーがついている自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-50」される。この特性の効果は重ならない。"
)]
fn pokemon_with_water_energy_take_less_damage() {
    let text = "このポケモンがいるかぎり、水エネルギーがついている自分のポケモン全員が、相手のポケモンから受けるワザのダメージは「-50」される。この特性の効果は重ならない。";
    for (energy, counters) in [(WATER, 0), (FIRE, 5)] {
        let foe = side()
            .active(pokemon(PLAIN).energies([energy]))
            .bench(USER)
            .bench(USER)
            .deck([FIRE; 9]);
        let mut game = with_ability(text, side().active(FIGHTER), foe).build();
        game.use_attack(0);
        assert_eq!(taken(&mut game), counters, "{energy:?}");
    }
}

/// 特殊エネルギーがはずれれば、もとの HP にもどる。
#[effect_test(
    "このポケモンに特殊エネルギーがついているなら、このポケモンは最大HPが「＋150」される。"
)]
fn special_energy_raises_the_max_hp() {
    let text =
        "このポケモンに特殊エネルギーがついているなら、このポケモンは最大HPが「＋150」される。";
    for (energy, knocked_out) in [(MIST, false), (FIRE, true)] {
        let user = pokemon(USER).counters(16).energies([energy]);
        let foe = side().active(user).bench(PLAIN).deck([FIRE; 9]);
        let mut game = with_ability(text, side().active(FIGHTER), foe).build();
        game.use_attack(0);
        game.decision();
        let discarded = game.ids(OPPONENT, Zone::Discard).contains(&USER);
        assert_eq!(discarded, knocked_out, "{energy:?}");
    }
}

/// オモテのときだけ、相手のバトルポケモンのエネルギーを手札にもどす。
#[effect_test(
    "自分の番に1回使える。コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。"
)]
fn heads_returns_an_energy_to_the_hand() {
    let text = "自分の番に1回使える。コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。";
    for (face, returned) in [(Heads, 1), (Tails, 0)] {
        let foe = side().active(pokemon(FIGHTER).energies([FIRE, WATER]));
        let mut game = with_ability(text, side().active(USER), foe)
            .coins([face])
            .build();
        use_ability(&mut game);
        if face == Heads {
            choose(&mut game, WATER);
        }
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), returned);
        assert_eq!(energies(&game, OPPONENT), 2 - returned);
    }
}

/// バトル場にいるときだけ使える。
#[effect_test(
    "このポケモンがバトル場にいるなら、自分の番に1回使える。コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。"
)]
fn an_active_pokemon_discards_an_energy_with_heads() {
    let text = "このポケモンがバトル場にいるなら、自分の番に1回使える。コインを1回投げオモテなら、相手のバトルポケモンについているエネルギーを1個選び、トラッシュする。";
    let foe = || side().active(pokemon(FIGHTER).energies([FIRE, WATER]));
    for (face, discarded) in [(Heads, 1), (Tails, 0)] {
        let mut game = with_ability(text, side().active(USER), foe())
            .coins([face])
            .build();
        use_ability(&mut game);
        if face == Heads {
            choose(&mut game, WATER);
        }
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), discarded);
        assert_eq!(energies(&game, OPPONENT), 2 - discarded);
    }
    let mut game = with_ability(text, side().active(PLAIN).bench(USER), foe()).build();
    let ability = ability_of(game.bench(YOU, 0).card());
    assert!(!game.offers(ability));
}

#[effect_test("相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。")]
fn an_attack_returns_an_energy_to_the_hand() {
    let text = "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。";
    let foe = side()
        .active(pokemon(FIGHTER).energies([FIRE, WATER]))
        .deck([FIRE; 9]);
    let mut game = with_attack(Some((30, None)), text, side().active(USER), foe).build();
    game.use_attack(0);
    choose(&mut game, WATER);
    assert_eq!(taken(&mut game), 3);
    assert_eq!(energies(&game, OPPONENT), 1);
    assert!(game.ids(OPPONENT, Zone::Hand).contains(&WATER));
}

/// サポートやエネルギーは数えない。
#[effect_test("相手のトラッシュにあるグッズの枚数×30ダメージ。")]
fn damage_counts_items_in_the_opponents_discard_pile() {
    let text = "相手のトラッシュにあるグッズの枚数×30ダメージ。";
    let you = side().active(USER).discard([ITEM; 5]);
    let foe = foe().discard([ITEM, SUPPORTER, ITEM, FIRE, TOOL]);
    let mut game = with_attack(Some((30, TIMES)), text, you, foe).build();
    game.use_attack(0);
    assert_eq!(taken(&mut game), 6);
}

/// 特殊エネルギーも数える。
#[effect_test("相手の手札を見て、その中にあるエネルギーの枚数×80ダメージ。")]
fn damage_counts_energies_in_the_opponents_hand() {
    let text = "相手の手札を見て、その中にあるエネルギーの枚数×80ダメージ。";
    let foe = foe().hand([FIRE, MIST, ITEM, PLAIN]);
    let mut game = with_attack(Some((80, TIMES)), text, side().active(USER), foe).build();
    game.use_attack(0);
    assert_eq!(taken(&mut game), 16);
}

/// 次の自分の番だけ増える。
#[effect_test(
    "次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+150」される。"
)]
fn the_next_attack_does_more_damage() {
    let text = "次の自分の番、このポケモンが使うワザの、相手のバトルポケモンへのダメージは「+150」される。";
    let you = side().active(USER).deck([FIRE; 9]);
    let mut game = with_attack(Some((10, None)), text, you, foe()).build();
    game.use_attack(0);
    assert_eq!(taken(&mut game), 1);
    game.end_turn();
    game.use_attack(0);
    assert_eq!(taken(&mut game), 17);
}

/// 「テラスタル」のポケモンだけを、ベンチも回復する。エネルギーは、すべてトラッシュする。
#[effect_test(
    "このポケモンについているエネルギーをすべてトラッシュし、自分の「テラスタル」のポケモン全員のHPを、すべて回復する。"
)]
fn terastal_pokemon_are_healed() {
    let text = "このポケモンについているエネルギーをすべてトラッシュし、自分の「テラスタル」のポケモン全員のHPを、すべて回復する。";
    let you = side()
        .active(pokemon(USER).energies([FIRE, MIST]).counters(3))
        .bench(pokemon(TERA).counters(5))
        .bench(pokemon(PLAIN).counters(4));
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(energies(&game, YOU), 0);
    assert_eq!(count(&game, YOU, Zone::Discard), 2);
    assert_eq!(game.damage_counters(YOU).0, 3);
    assert_eq!([0, 1].map(|at| bench_counters(&game, YOU, at)), [0, 4]);
}

/// バトルポケモンと、特殊エネルギーは選べない。
#[effect_test(
    "自分の山札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。そして山札を切る。"
)]
fn basic_energies_go_from_the_deck_to_the_bench() {
    let text = "自分の山札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。そして山札を切る。";
    let you = side()
        .active(USER)
        .bench(PLAIN)
        .bench(DARK)
        .deck([FIRE, WATER, MIST, ITEM]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    let mut seen = offered(&mut game);
    seen.sort();
    assert_eq!(seen, [FIRE, WATER]);
    choose(&mut game, FIRE);
    choose(&mut game, WATER);
    // 1 枚ずつ、つけるカードとつける先を選ぶ。
    choose(&mut game, FIRE);
    assert_eq!(offered(&mut game), [PLAIN, DARK]);
    choose(&mut game, DARK);
    choose(&mut game, WATER);
    choose(&mut game, DARK);
    assert_main(&mut game, OPPONENT);
    assert_eq!(energies(&game, YOU), 0);
    assert_eq!(game.bench(YOU, 0).energies().len(), 0);
    assert_eq!(game.bench(YOU, 1).energies().len(), 2);
}
