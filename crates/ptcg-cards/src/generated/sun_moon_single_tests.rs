//! サン＆ムーン期の 1 枚ずつの効果文（#344）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardIdx, Choice, CoinFace::Heads, CoinFace::Tails, EnergyType, PlayerId, Resistance,
    RetreatCost, SpecialCondition, Stage, TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, EVOLVED, FIGHTER, FIRE, GRASS, ITEM, PLAIN, SUPPORTER, TOOL, USER, WATER, active_ability,
    assert_main, basic_energy, bench_counters, can_play, choose, count, energies, foe, offered,
    plain_card, scenario, scenario_with, side,
};
use super::sun_moon_mechanism_tests::{gx, settle, typed};
use super::union_tests::{PARTS, parts};
use super::xy_mechanism_tests::{
    attacker, counters, evolves, gifted, mine, named, theirs, with_extra,
};
use crate::data::CardData;
use crate::testing::{attack, basic, trainer};

/// 場面ごとに足すカード。
const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const METAL: CardId = CardId(42);

/// `text` のワザを使ったところ。
fn used(damage: Option<u16>, text: &str, you: Side, foe: Side) -> Game {
    let mut game = scenario(attacker(damage, text), plain_card(), you, foe).build();
    game.use_attack(0);
    game
}

fn confused(game: &Game, player: PlayerId) -> bool {
    let conditions = game.active(player).conditions();
    conditions.has(SpecialCondition::Confused)
}

fn benched(game: &Game, player: PlayerId, index: usize) -> CardIdx {
    game.bench(player, index).card()
}

/// `player` のベンチポケモンそれぞれのダメカンの数。
fn on_bench<const N: usize>(game: &Game, player: PlayerId) -> [u16; N] {
    std::array::from_fn(|index| bench_counters(game, player, index))
}

// --- ワザ ---

/// 「ポケモンGX・EX」だけを選べる。いなくても、ワザは使える（公式 Q&A のフーパGX「なぞめくわっかGX」）。
#[effect_test(
    "相手の「ポケモンGX・EX」を6回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×30ダメージ。（1匹を2回以上選べる。）［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_ring_hits_only_gx_and_ex_six_times() {
    let text = "相手の「ポケモンGX・EX」を6回選び、選んだポケモン全員に、弱点・抵抗力を計算せず、選んだ回数×30ダメージ。（1匹を2回以上選べる。）［対戦中、自分はGXワザを1回しか使えない。］";
    let foe = theirs().active(EXTRA).bench(EXTRA).bench(PLAIN);
    let extra = [gx(named(EXTRA, "ルールGX"))];
    let mut game = with_extra(attacker(None, text), extra, mine().active(USER), foe);
    game.use_attack(0);
    let [front, back] = [game.active(OPPONENT).card(), benched(&game, OPPONENT, 0)];
    for target in [front, back, front, front, back, front] {
        assert_eq!(offered(&mut game), [EXTRA, EXTRA]);
        game.choose(target);
    }
    assert_eq!(counters(&mut game, OPPONENT), 12);
    assert_eq!(on_bench(&game, OPPONENT), [6, 0]);

    let mut alone = used(None, text, mine().active(USER), foe_with_bench());
    assert_main(&mut alone, OPPONENT);
    assert_eq!(counters(&mut alone, OPPONENT), 0);
}

fn foe_with_bench() -> Side {
    theirs().active(FIGHTER).bench(EVOLVED)
}

#[effect_test(
    "おたがいのポケモン（闘ポケモンをのぞく）全員に、それぞれ20ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_dust_storm_spares_fighting_pokemon() {
    let text = "おたがいのポケモン（闘ポケモンをのぞく）全員に、それぞれ20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let tough = typed(named(EXTRA, "かくとう"), EnergyType::Fighting);
    let you = mine().active(USER).bench(EXTRA);
    let foe = theirs().active(FIGHTER).bench(EXTRA).bench(PLAIN);
    let mut game = with_extra(attacker(None, text), [tough], you, foe);
    game.use_attack(0);
    assert_eq!(counters(&mut game, YOU), 2);
    assert_eq!(counters(&mut game, OPPONENT), 2);
    assert_eq!(on_bench(&game, YOU), [0]);
    assert_eq!(on_bench(&game, OPPONENT), [0, 2]);
}

#[effect_test(
    "このポケモンにダメカンがのっているなら、50ダメージ追加し、おたがいのバトルポケモンをこんらんにする。"
)]
fn a_hurt_pokemon_rages_and_confuses_both() {
    let text = "このポケモンにダメカンがのっているなら、50ダメージ追加し、おたがいのバトルポケモンをこんらんにする。";
    for (hurt, dealt) in [(1, 10), (0, 5)] {
        let you = mine().active(pokemon(USER).counters(hurt));
        let mut game = used(Some(50), text, you, foe());
        assert_eq!(counters(&mut game, OPPONENT), dealt);
        for player in [YOU, OPPONENT] {
            assert_eq!(confused(&game, player), hurt > 0);
        }
    }
}

/// 0 個は選べない（公式 Q&A のマンムー「ぶちかます」）。
#[effect_test("このポケモンにダメカンを9個までのせ、のせた数×10ダメージ追加。")]
fn a_ram_places_at_least_one_counter() {
    let text = "このポケモンにダメカンを9個までのせ、のせた数×10ダメージ追加。";
    let mut game = used(Some(90), text, mine().active(USER), foe());
    // 最初の選択肢が 1 個、最後が 9 個。
    assert!(!game.offers(Choice::Option(9)));
    game.choose_option(3);
    assert_eq!(counters(&mut game, OPPONENT), 13);
    assert_eq!(counters(&mut game, YOU), 4);
}

/// 残り HP が同じなら選ぶ。このポケモンは数えない。
#[effect_test(
    "このポケモン以外の、おたがいの場のポケモン全員の中から、残りHPが一番少ないポケモンのうち1匹を選び、きぜつさせる。"
)]
fn an_ambush_knocks_out_the_weakest_pokemon() {
    let text = "このポケモン以外の、おたがいの場のポケモン全員の中から、残りHPが一番少ないポケモンのうち1匹を選び、きぜつさせる。";
    let you = |own: u16| {
        let dying = pokemon(USER).counters(19);
        mine().active(dying).bench(pokemon(PLAIN).counters(own))
    };
    let foe = || theirs().active(FIGHTER).bench(pokemon(PLAIN).counters(5));
    let mut one = used(None, text, you(0), foe());
    choose(&mut one, PLAIN);
    one.decision();
    assert_eq!(one.ids(OPPONENT, Zone::Discard), [PLAIN]);
    assert_eq!(count(&one, YOU, Zone::Discard), 0);

    let mut tied = used(None, text, you(5), foe());
    assert_eq!(offered(&mut tied), [PLAIN, PLAIN]);
    let own = benched(&tied, YOU, 0);
    tied.choose(own);
    tied.decision();
    assert_eq!(tied.ids(YOU, Zone::Discard), [PLAIN]);
}

/// 弱点は計算する。
#[effect_test("このワザのダメージは、抵抗力と相手のバトルポケモンにかかっている効果を計算しない。")]
fn a_throw_ignores_resistance_and_effects_but_not_weakness() {
    let text = "このワザのダメージは、抵抗力と相手のバトルポケモンにかかっている効果を計算しない。";
    let guard = "このポケモンが受けるワザのダメージは「-30」される。";
    let mut target = gifted(guard);
    target.id = EXTRA;
    target.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    target.resistance = Some(Resistance {
        energy_type: EnergyType::Fire,
        minus: 20,
    });
    for (index, dealt) in [(0, 10), (1, 5)] {
        let foe = theirs().active(EXTRA);
        let you = mine().active(USER);
        let mut game = with_extra(attacker(Some(50), text), [target.clone()], you, foe);
        game.use_attack(index);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

/// 自分のポケモンにも与えるのは、追加したときだけ。バトル場のこのポケモンも選べる。
#[effect_test(
    "のぞむなら、80ダメージ追加。その場合、自分のポケモン1匹にも、80ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_discharge_also_hurts_an_own_pokemon() {
    let text = "のぞむなら、80ダメージ追加。その場合、自分のポケモン1匹にも、80ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let game = || {
        let you = mine().active(USER).bench(PLAIN);
        used(Some(80), text, you, foe())
    };
    let mut more = game();
    more.yes();
    assert_eq!(offered(&mut more), [USER, PLAIN]);
    choose(&mut more, PLAIN);
    assert_eq!(counters(&mut more, OPPONENT), 16);
    assert_eq!(on_bench(&more, YOU), [8]);
    let mut plain = game();
    plain.no();
    assert_eq!(counters(&mut plain, OPPONENT), 8);
    assert_eq!(on_bench(&plain, YOU), [0]);
}

#[effect_test(
    "のぞむなら、おたがいのバトルポケモンについているすべてのカードを、それぞれの山札にもどして切る。"
)]
fn a_whirlwind_returns_everything_attached_to_the_decks() {
    let text = "のぞむなら、おたがいのバトルポケモンについているすべてのカードを、それぞれの山札にもどして切る。";
    let game = || {
        let own = pokemon(USER).energies([FIRE, WATER]).tools([TOOL]);
        let target = pokemon(FIGHTER).energies([GRASS]).tools([TOOL]);
        let foe = theirs()
            .active(target)
            .bench(pokemon(PLAIN).energies([FIRE]));
        used(None, text, mine().active(own), foe)
    };
    let mut back = game();
    back.yes();
    assert_main(&mut back, OPPONENT);
    // 相手は番のはじめに 1 枚引いている。
    assert_eq!(count(&back, YOU, Zone::Deck), 9 + 3);
    assert_eq!(count(&back, OPPONENT, Zone::Deck), 9 + 2 - 1);
    for player in [YOU, OPPONENT] {
        assert_eq!(energies(&back, player), 0);
        assert!(back.active(player).tools().is_empty());
    }
    assert_eq!(back.bench(OPPONENT, 0).energies().len(), 1);
    let mut kept = game();
    kept.no();
    assert_main(&mut kept, OPPONENT);
    assert_eq!(count(&kept, YOU, Zone::Deck), 9);
}

#[effect_test(
    "コインを3回投げ、オモテの数×10ダメージを相手のポケモン全員に、ウラの数×10ダメージを自分のポケモン全員に、それぞれ与える。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_dance_hits_foes_on_heads_and_friends_on_tails() {
    let text = "コインを3回投げ、オモテの数×10ダメージを相手のポケモン全員に、ウラの数×10ダメージを自分のポケモン全員に、それぞれ与える。［ベンチは弱点・抵抗力を計算しない。］";
    let you = mine().active(USER).bench(PLAIN);
    let user = attacker(None, text);
    let scene = scenario(user, plain_card(), you, foe_with_bench());
    let mut game = scene.coins([Heads, Tails, Heads]).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 2);
    assert_eq!(on_bench(&game, OPPONENT), [2]);
    assert_eq!(counters(&mut game, YOU), 1);
    assert_eq!(on_bench(&game, YOU), [1]);
}

/// 相手が前の番に使ったのが GX ワザのときだけ。ほかのワザの効果で GX ワザを使ったときも（公式 Q&A のウツロイド
/// 「ナイトキャップ」）。
#[effect_test(
    "前の相手の番に、相手のポケモンがGXワザを使っていたなら、相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。"
)]
fn a_heracross_throws_back_a_gx_attacker() {
    let text = "前の相手の番に、相手のポケモンがGXワザを使っていたなら、相手のバトルポケモンと、ついているすべてのカードを、相手の山札にもどして切る。";
    let returned = |index: u8, borrowed: Option<usize>| {
        let mut rival = named(EXTRA, "あいて");
        let note = "［対戦中、自分はGXワザを1回しか使えない。］";
        rival.attacks.push(attack(Some((60, None)), note));
        let borrow = "相手のバトルポケモンが持つワザを1つ選び、このワザとして使う。";
        rival.attacks.push(attack(None, borrow));
        let foe = theirs()
            .active(pokemon(EXTRA).energies([FIRE]))
            .bench(PLAIN);
        let mut user = attacker(Some(20), text);
        user.attacks.push(attack(Some((60, None)), note));
        let mut game = with_extra(user, [rival], mine().active(USER), foe);
        game.end_turn();
        game.use_attack(index);
        if let Some(borrowed) = borrowed {
            let choice = game.decision().choices()[borrowed];
            game.apply(choice);
        }
        assert_main(&mut game, YOU);
        let deck = count(&game, OPPONENT, Zone::Deck);
        game.use_attack(0);
        settle(&mut game);
        assert_eq!(count(&game, OPPONENT, Zone::Prizes), 6);
        // 相手は番のはじめに 1 枚引いている。
        count(&game, OPPONENT, Zone::Deck) + 1 - deck
    };
    assert_eq!(returned(1, None), 2);
    assert_eq!(returned(0, None), 0);
    assert_eq!(returned(2, Some(2)), 2);
    assert_eq!(returned(2, Some(1)), 0);
}

#[effect_test("相手のバトルポケモンが「ポケモンGX・EX」なら、このワザのダメージは「30」になる。")]
fn a_patrol_is_weaker_against_gx() {
    let text = "相手のバトルポケモンが「ポケモンGX・EX」なら、このワザのダメージは「30」になる。";
    for (target, dealt) in [(EXTRA, 3), (FIGHTER, 12)] {
        let extra = [gx(named(EXTRA, "ルールGX"))];
        let foe = theirs().active(target);
        let mut game = with_extra(attacker(Some(120), text), extra, mine().active(USER), foe);
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

#[effect_test("相手のバトルポケモンの最大HPが「100」以上なら、このワザは失敗。")]
fn an_attack_fails_against_a_large_pokemon() {
    let text = "相手のバトルポケモンの最大HPが「100」以上なら、このワザは失敗。";
    for (hp, dealt) in [(90, 5), (100, 0)] {
        let foe = theirs().active(EXTRA);
        let extra = [basic(EXTRA.0, "うける", hp)];
        let mut game = with_extra(attacker(Some(50), text), extra, mine().active(USER), foe);
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

/// 6 個ついていても、5 個ぶんまで。
#[effect_test(
    "相手のベンチポケモン1匹にも、このポケモンについている鋼エネルギーの数×20ダメージ。ベンチへのダメージは鋼エネルギー5個ぶんまで。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_steel_rain_counts_up_to_five_metal_energies() {
    let text = "相手のベンチポケモン1匹にも、このポケモンについている鋼エネルギーの数×20ダメージ。ベンチへのダメージは鋼エネルギー5個ぶんまで。［ベンチは弱点・抵抗力を計算しない。］";
    for (metal, dealt) in [(2, 4), (6, 10)] {
        let attached = std::iter::repeat_n(METAL, metal).chain([FIRE]);
        let you = mine().active(pokemon(USER).energies(attached));
        let energy = vec![basic_energy(METAL, "鋼", EnergyType::Metal)];
        let mut user = named(USER, "ためす");
        user.attacks[0].text = text.to_owned();
        let mut game = scenario_with(user, plain_card(), energy, you, foe_with_bench()).build();
        game.use_attack(0);
        choose(&mut game, EVOLVED);
        assert_eq!(counters(&mut game, OPPONENT), 5);
        assert_eq!(on_bench(&game, OPPONENT), [dealt]);
    }
}

/// バトルポケモンを選んでも、弱点を計算しない。
#[effect_test(
    "相手のポケモン1匹に、そのポケモンについているエネルギーの数×20ダメージ。このワザのダメージは弱点・抵抗力を計算しない。"
)]
fn a_beam_follows_the_energies_of_its_target() {
    let text = "相手のポケモン1匹に、そのポケモンについているエネルギーの数×20ダメージ。このワザのダメージは弱点・抵抗力を計算しない。";
    let mut target = named(EXTRA, "うける");
    target.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    for (index, dealt) in [(None, [6, 0]), (Some(0), [0, 2])] {
        let front = pokemon(EXTRA).energies([FIRE; 3]);
        let foe = theirs()
            .active(front)
            .bench(pokemon(PLAIN).energies([FIRE]));
        let extra = [target.clone()];
        let mut game = with_extra(attacker(None, text), extra, mine().active(USER), foe);
        game.use_attack(0);
        let front = game.active(OPPONENT).card();
        let target = index.map_or(front, |index| benched(&game, OPPONENT, index));
        game.choose(target);
        assert_eq!(counters(&mut game, OPPONENT), dealt[0]);
        assert_eq!(on_bench(&game, OPPONENT), [dealt[1]]);
    }
}

/// ベンチのポケモンどうしでもよい。
#[effect_test("相手の場に、自分の場のポケモンと同じ名前のポケモンがいるなら、70ダメージ追加。")]
fn an_imitation_needs_the_same_name_on_both_sides() {
    let text = "相手の場に、自分の場のポケモンと同じ名前のポケモンがいるなら、70ダメージ追加。";
    for (own, dealt) in [(PLAIN, 12), (EVOLVED, 5)] {
        let you = mine().active(USER).bench(own);
        let foe = theirs().active(FIGHTER).bench(PLAIN);
        let mut game = used(Some(50), text, you, foe);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

/// 水エネルギーは、相手の場のどのポケモンについていてもよい。
#[effect_test(
    "相手の場のポケモンに水エネルギーがついている場合、のぞむなら、このワザのダメージを、相手のバトルポケモンではなくベンチポケモン1匹に与える。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_water_trace_redirects_the_damage() {
    let text = "相手の場のポケモンに水エネルギーがついている場合、のぞむなら、このワザのダメージを、相手のバトルポケモンではなくベンチポケモン1匹に与える。［ベンチは弱点・抵抗力を計算しない。］";
    let game = |energy: CardId| {
        let foe = theirs()
            .active(FIGHTER)
            .bench(pokemon(EVOLVED).energies([energy]));
        used(Some(60), text, mine().active(USER), foe)
    };
    let mut moved = game(WATER);
    moved.yes();
    choose(&mut moved, EVOLVED);
    assert_eq!(counters(&mut moved, OPPONENT), 0);
    assert_eq!(on_bench(&moved, OPPONENT), [6]);
    let mut kept = game(WATER);
    kept.no();
    assert_eq!(counters(&mut kept, OPPONENT), 6);
    let mut dry = game(FIRE);
    assert_main(&mut dry, OPPONENT);
    assert_eq!(counters(&mut dry, OPPONENT), 6);
}

#[effect_test(
    "相手の山札を上から1枚トラッシュする。トラッシュしたカードがポケモンなら、相手のバトルポケモンに、そのポケモンのHPぶんのダメージを与える。"
)]
fn a_bone_hits_for_the_hp_of_the_discarded_pokemon() {
    let text = "相手の山札を上から1枚トラッシュする。トラッシュしたカードがポケモンなら、相手のバトルポケモンに、そのポケモンのHPぶんのダメージを与える。";
    for (top, dealt) in [(PLAIN, 10), (FIRE, 0)] {
        let foe = side().active(FIGHTER).deck([top, FIRE, FIRE]);
        let mut game = used(None, text, mine().active(USER), foe);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [top]);
    }
}

/// 場に出ていない V-UNION の HP は調べられないので、ダメージを与えない（公式 Q&A のアローラ ガラガラ「みたまくずし」）。
#[test]
fn a_bone_does_not_know_the_hp_of_a_union_card() {
    let text = "相手の山札を上から1枚トラッシュする。トラッシュしたカードがポケモンなら、相手のバトルポケモンに、そのポケモンのHPぶんのダメージを与える。";
    let foe = side().active(FIGHTER).deck([PARTS[0], FIRE, FIRE]);
    let user = attacker(None, text);
    let you = mine().active(USER);
    let mut game = scenario_with(user, plain_card(), parts(), you, foe).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 0);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [PARTS[0]]);
}

#[effect_test(
    "相手は相手自身のポケモンを1匹選ぶ。そのポケモンに、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn the_opponent_picks_who_is_hit() {
    let text = "相手は相手自身のポケモンを1匹選ぶ。そのポケモンに、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let mut game = used(None, text, mine().active(USER), foe_with_bench());
    assert_eq!(game.waiting().0, OPPONENT);
    choose(&mut game, EVOLVED);
    assert_eq!(counters(&mut game, OPPONENT), 0);
    assert_eq!(on_bench(&game, OPPONENT), [9]);
}

/// ワザを使うポケモンも、「うたう」を持っていれば数える（公式 Q&A のメロエッタ「さいごのがっしょう」）。
#[effect_test(
    "自分の場にいるワザ「うたう」を持つポケモンの数ぶんコインを投げ、オモテの数×10ダメージを、相手のポケモン全員にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_chorus_flips_a_coin_for_each_singer() {
    let text = "自分の場にいるワザ「うたう」を持つポケモンの数ぶんコインを投げ、オモテの数×10ダメージを、相手のポケモン全員にそれぞれ与える。［ベンチは弱点・抵抗力を計算しない。］";
    let dealt = |name: &str| {
        let mut user = attacker(None, text);
        user.attacks[1].name = name.to_owned();
        let mut singer = named(EXTRA, "なかま");
        singer.attacks[0].name = "うたう".to_owned();
        let you = mine().active(USER).bench(EXTRA).bench(PLAIN);
        let extra = vec![CardData::Pokemon(singer)];
        let scene = scenario_with(user, plain_card(), extra, you, foe_with_bench());
        let mut game = scene.coins([Heads; 5]).build();
        game.use_attack(0);
        let front = counters(&mut game, OPPONENT);
        assert_eq!(on_bench(&game, OPPONENT), [front]);
        front
    };
    assert_eq!(dealt("うたう"), 2);
    assert_eq!(dealt("ワザ"), 1);
}

#[effect_test("自分の場のにげるためのエネルギーが4個のポケモンの数ぶん、山札を引く。")]
fn heavy_pokemon_let_you_draw() {
    let text = "自分の場のにげるためのエネルギーが4個のポケモンの数ぶん、山札を引く。";
    let mut heavy = named(EXTRA, "おもい");
    heavy.retreat = RetreatCost(4);
    let you = mine().active(USER).bench(EXTRA).bench(EXTRA).bench(PLAIN);
    let foe = theirs().active(EXTRA);
    let mut game = with_extra(attacker(None, text), [heavy], you, foe);
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, YOU, Zone::Hand), 2);
}

/// どうぐは、つけても手札に加えてもよい。もうついているポケモンにはつけられない。
#[effect_test(
    "自分の山札にあるグッズを1枚、相手に見せてから、手札に加える。そして山札を切る。そのカードが「ポケモンのどうぐ」の場合、のぞむなら、手札に加える前に、自分の場の「ポケモンのどうぐ」がついていないポケモンに、そのカードをつける。"
)]
fn a_fetched_tool_may_be_attached_at_once() {
    let text = "自分の山札にあるグッズを1枚、相手に見せてから、手札に加える。そして山札を切る。そのカードが「ポケモンのどうぐ」の場合、のぞむなら、手札に加える前に、自分の場の「ポケモンのどうぐ」がついていないポケモンに、そのカードをつける。";
    let game = |bench: &[CardId]| {
        let you = side().active(pokemon(USER).tools([TOOL]));
        let you = bench.iter().fold(you, |side, &id| side.bench(id));
        let you = you.deck([FIRE, ITEM, TOOL, SUPPORTER, FIRE]);
        let mut game = used(None, text, you, foe());
        assert_eq!(offered(&mut game), [ITEM, TOOL]);
        game
    };
    let mut attached = game(&[PLAIN, EVOLVED]);
    choose(&mut attached, TOOL);
    attached.yes();
    assert_eq!(offered(&mut attached), [PLAIN, EVOLVED]);
    choose(&mut attached, PLAIN);
    assert_main(&mut attached, OPPONENT);
    assert_eq!(attached.bench(YOU, 0).tools().len(), 1);
    assert_eq!(count(&attached, YOU, Zone::Hand), 0);

    let mut kept = game(&[PLAIN]);
    choose(&mut kept, TOOL);
    kept.no();
    assert_main(&mut kept, OPPONENT);
    assert_eq!(kept.ids(YOU, Zone::Hand), [TOOL]);

    for (bench, card) in [(&[PLAIN][..], ITEM), (&[], TOOL)] {
        let mut fetched = game(bench);
        choose(&mut fetched, card);
        assert_main(&mut fetched, OPPONENT);
        assert_eq!(fetched.ids(YOU, Zone::Hand), [card]);
        assert_eq!(count(&fetched, YOU, Zone::Deck), 4);
    }
}

#[effect_test(
    "自分の手札が1枚なら、100ダメージ追加。3枚なら、相手のバトルポケモンをこんらんにする。6枚なら、相手のベンチポケモン全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_melody_depends_on_the_hand() {
    let text = "自分の手札が1枚なら、100ダメージ追加。3枚なら、相手のバトルポケモンをこんらんにする。6枚なら、相手のベンチポケモン全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (hand, front, bench) in [(1, 12, 0), (2, 2, 0), (3, 2, 0), (6, 2, 3), (7, 2, 0)] {
        let you = mine().active(USER).hand(vec![FIRE; hand]);
        let mut game = used(Some(20), text, you, foe_with_bench());
        assert_eq!(counters(&mut game, OPPONENT), front, "{hand}");
        assert_eq!(on_bench(&game, OPPONENT), [bench], "{hand}");
        assert_eq!(confused(&game, OPPONENT), hand == 3, "{hand}");
    }
}

#[effect_test(
    "自分の手札にあるグッズを1枚トラッシュし、相手のポケモン1匹に、弱点・抵抗力を計算せず、60ダメージ。トラッシュできないなら、このワザは失敗。"
)]
fn a_bone_drop_costs_an_item() {
    let text = "自分の手札にあるグッズを1枚トラッシュし、相手のポケモン1匹に、弱点・抵抗力を計算せず、60ダメージ。トラッシュできないなら、このワザは失敗。";
    let game = |hand: [CardId; 2]| {
        let you = mine().active(USER).hand(hand);
        used(None, text, you, foe_with_bench())
    };
    let mut paid = game([ITEM, SUPPORTER]);
    choose(&mut paid, ITEM);
    choose(&mut paid, EVOLVED);
    assert_main(&mut paid, OPPONENT);
    assert_eq!(paid.ids(YOU, Zone::Discard), [ITEM]);
    assert_eq!(on_bench(&paid, OPPONENT), [6]);
    let mut failed = game([FIRE, SUPPORTER]);
    assert_main(&mut failed, OPPONENT);
    assert_eq!(on_bench(&failed, OPPONENT), [0]);
    assert_eq!(count(&failed, YOU, Zone::Hand), 2);
}

/// どうぐがついているポケモンは選べない。1 匹ずつ、山札からつけるどうぐを選ぶ。
#[effect_test(
    "「ポケモンのどうぐ」がついていない自分のベンチポケモンを好きなだけ選ぶ。その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、選んだポケモンにそれぞれつける。そして山札を切る。"
)]
fn a_delivery_equips_the_bench() {
    let text = "「ポケモンのどうぐ」がついていない自分のベンチポケモンを好きなだけ選ぶ。その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、選んだポケモンにそれぞれつける。そして山札を切る。";
    let you = side().active(USER).deck([TOOL, FIRE, TOOL, ITEM]);
    let you = you.bench(PLAIN).bench(EVOLVED);
    let you = you.bench(pokemon(FIGHTER).tools([TOOL]));
    let game = || used(None, text, you.clone(), foe());
    let mut both = game();
    assert_eq!(offered(&mut both), [PLAIN, EVOLVED]);
    choose(&mut both, PLAIN);
    choose(&mut both, EVOLVED);
    while both.waiting().0 == YOU {
        assert!(offered(&mut both).iter().all(|&id| id == TOOL));
        choose(&mut both, TOOL);
    }
    for index in 0..3 {
        assert_eq!(both.bench(YOU, index).tools().len(), 1);
    }
    assert_eq!(count(&both, YOU, Zone::Deck), 2);
    let mut none = game();
    none.done();
    assert_main(&mut none, OPPONENT);
    assert_eq!(count(&none, YOU, Zone::Deck), 4);
}

/// 自分が、投げる順を決めて、相手のポケモンのぶんも投げる（公式 Q&A のバンギラス「ダークストーム」）。
#[effect_test(
    "おたがいのベンチポケモン全員に、コインを1回ずつ投げ、オモテが出たポケモンに、それぞれ60ダメージ。このワザのダメージは、弱点・抵抗力を計算しない。"
)]
fn a_storm_flips_a_coin_for_every_benched_pokemon() {
    let text = "おたがいのベンチポケモン全員に、コインを1回ずつ投げ、オモテが出たポケモンに、それぞれ60ダメージ。このワザのダメージは、弱点・抵抗力を計算しない。";
    let you = mine().active(USER).bench(PLAIN);
    let foe = foe_with_bench().bench(PLAIN);
    let scene = scenario(attacker(None, text), plain_card(), you, foe);
    let mut game = scene.coins([Heads, Tails, Heads]).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [PLAIN, PLAIN, EVOLVED]);
    for target in [
        benched(&game, OPPONENT, 0),
        benched(&game, YOU, 0),
        benched(&game, OPPONENT, 1),
    ] {
        if game.waiting().0 == YOU {
            game.choose(target);
        }
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(on_bench(&game, OPPONENT), [6, 6]);
    assert_eq!(on_bench(&game, YOU), [0]);
    assert_eq!(counters(&mut game, OPPONENT), 0);
}

// --- 特性 ---

/// オモテは見ない。
#[effect_test(
    "自分の番に1回使える。相手の山札を上から1枚、オモテを見ないで、相手の山札の下にもどす。"
)]
fn a_tail_puts_the_top_card_on_the_bottom() {
    let text =
        "自分の番に1回使える。相手の山札を上から1枚、オモテを見ないで、相手の山札の下にもどす。";
    let foe = side().active(FIGHTER).deck([ITEM, FIRE, FIRE]);
    let user = gifted(text);
    let mut game = scenario(user, plain_card(), mine().active(USER), foe).build();
    let ability = active_ability(&game);
    game.apply(ability);
    assert_main(&mut game, YOU);
    for player in [YOU, OPPONENT] {
        let seen = game.state().observe(player);
        assert!(seen.player(OPPONENT).deck().known().is_empty());
    }
    let ability = active_ability(&game);
    assert!(!game.offers(ability));
    for expected in [vec![FIRE], vec![FIRE; 2], vec![FIRE, FIRE, ITEM]] {
        game.end_turn();
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.ids(OPPONENT, Zone::Hand), expected);
        game.end_turn();
    }
}

// --- トレーナーズ ---

/// トレーナーズ [`CARD`] を手札に持つ場面。
fn with_trainer(text: &str, extra: Vec<CardData>, you: Side, foe: Side) -> Game {
    let card = trainer(CARD.0, TrainerKind::Item, text);
    scenario_with(named(USER, "ためす"), card, extra, you.hand([CARD]), foe).build()
}

#[effect_test(
    "自分の手札にある基本エネルギーを1枚、自分の草または炎または水タイプの2進化ポケモンにつける。"
)]
fn a_mask_feeds_a_stage_2_of_three_types() {
    let text = "自分の手札にある基本エネルギーを1枚、自分の草または炎または水タイプの2進化ポケモンにつける。";
    use EnergyType::{Fire, Grass, Lightning, Water};
    let playable = |pokemon_type: EnergyType, stage: Stage, hand: &[CardId]| {
        let target = typed(
            evolves(named(EXTRA, "しんかけい"), stage, "しんか"),
            pokemon_type,
        );
        let you = mine().active(FIGHTER).bench(EXTRA).bench(EVOLVED);
        let extra = vec![CardData::Pokemon(target)];
        let you = you.hand(hand.iter().copied());
        let mut game = with_trainer(text, extra, you, foe());
        if !can_play(&mut game) {
            return false;
        }
        game.play(CARD);
        settle(&mut game);
        assert_eq!(game.bench(YOU, 0).energies().len(), 1);
        true
    };
    for pokemon_type in [Grass, Fire, Water] {
        assert!(playable(pokemon_type, Stage::Stage2, &[FIRE]));
    }
    assert!(!playable(Lightning, Stage::Stage2, &[FIRE]));
    assert!(!playable(Fire, Stage::Stage1, &[FIRE]));
    assert!(!playable(Fire, Stage::Stage2, &[ITEM]));
}

/// 書かれている名前のポケモンだけにつけ替える。
#[effect_test(
    "自分の場のポケモンについている水エネルギーを好きなだけ選び、自分の「コダック」「タッツー」「ヒトデマン」「スターミーGX」「コイキング」「ギャラドス」「ラプラス」に好きなようにつけ替える。"
)]
fn a_stream_gathers_water_energies() {
    let text = "自分の場のポケモンについている水エネルギーを好きなだけ選び、自分の「コダック」「タッツー」「ヒトデマン」「スターミーGX」「コイキング」「ギャラドス」「ラプラス」に好きなようにつけ替える。";
    let game = |name: &str| {
        let extra = vec![CardData::Pokemon(named(EXTRA, name))];
        let you = mine().active(pokemon(FIGHTER).energies([WATER, WATER, FIRE]));
        with_trainer(text, extra, you.bench(EXTRA).bench(PLAIN), foe())
    };
    for name in [
        "コダック",
        "タッツー",
        "ヒトデマン",
        "スターミーGX",
        "コイキング",
        "ギャラドス",
        "ラプラス",
    ] {
        let mut game = game(name);
        game.play(CARD);
        while game.waiting().0 == YOU && !offered(&mut game).is_empty() {
            let pick = offered(&mut game)[0];
            assert!([WATER, EXTRA].contains(&pick), "{pick:?}");
            choose(&mut game, pick);
        }
        assert_main(&mut game, YOU);
        assert_eq!(energies(&game, YOU), 1, "{name}");
        assert_eq!(game.bench(YOU, 0).energies().len(), 2, "{name}");
    }
    assert!(!can_play(&mut game("カメックス")));
}

#[effect_test(
    "自分の手札にあるエネルギーを1枚、自分の「イシツブテ」「ゴローン」「ゴローニャ」「イワークGX」「カラカラ」「サイホーン」「サイドン」「ウソッキー」の中から1匹につける。"
)]
fn a_training_feeds_one_of_the_named_pokemon() {
    let text = "自分の手札にあるエネルギーを1枚、自分の「イシツブテ」「ゴローン」「ゴローニャ」「イワークGX」「カラカラ」「サイホーン」「サイドン」「ウソッキー」の中から1匹につける。";
    let game = |name: &str| {
        let extra = vec![CardData::Pokemon(named(EXTRA, name))];
        let you = mine().active(FIGHTER).bench(EXTRA).hand([FIRE]);
        with_trainer(text, extra, you, foe())
    };
    for name in [
        "イシツブテ",
        "ゴローン",
        "ゴローニャ",
        "イワークGX",
        "カラカラ",
        "サイホーン",
        "サイドン",
        "ウソッキー",
    ] {
        let mut game = game(name);
        game.play(CARD);
        settle(&mut game);
        assert_eq!(game.bench(YOU, 0).energies().len(), 1, "{name}");
    }
    assert!(!can_play(&mut game("イワーク")));
}

#[effect_test(
    "自分の山札にある、相手の場のポケモンと同じタイプのポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_friend_ball_finds_a_type_the_opponent_has() {
    let text = "自分の山札にある、相手の場のポケモンと同じタイプのポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。";
    let water = |id, name| CardData::Pokemon(typed(named(id, name), EnergyType::Water));
    let grass = CardData::Pokemon(typed(named(METAL, "くさポケ"), EnergyType::Grass));
    let extra = vec![water(EXTRA, "みず"), water(OTHER, "みずポケ"), grass];
    let you = side().active(USER).deck([OTHER, METAL, PLAIN, FIRE]);
    let foe = theirs().active(FIGHTER).bench(EXTRA);
    let mut game = with_trainer(text, extra, you, foe);
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLAIN, OTHER]);
    choose(&mut game, OTHER);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER]);
    let seen = game.state().observe(OPPONENT);
    assert_eq!(seen.player(YOU).hand().known().len(), 1);
}

/// 自分から引く。引かなくてもよく、相手は自分で決める。
#[effect_test(
    "おたがいのプレイヤーは、のぞむなら、それぞれ山札を3枚まで引く。（カードを引くのは自分から。）"
)]
fn a_hospitality_lets_both_players_draw() {
    let text = "おたがいのプレイヤーは、のぞむなら、それぞれ山札を3枚まで引く。（カードを引くのは自分から。）";
    let mut game = with_trainer(text, Vec::new(), mine().active(USER), foe());
    game.play(CARD);
    assert_eq!(game.waiting().0, YOU);
    game.yes();
    assert!(!game.offers(Choice::Option(3)));
    game.choose_option(1);
    assert_eq!(game.waiting().0, OPPONENT);
    assert_eq!(count(&game, YOU, Zone::Hand), 2);
    game.no();
    assert_main(&mut game, YOU);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 0);

    // 山札より多い枚数は選べない。
    let you = side().active(USER).deck([FIRE; 2]);
    let mut short = with_trainer(text, Vec::new(), you, foe());
    short.play(CARD);
    short.yes();
    assert!(short.offers(Choice::Option(1)));
    assert!(!short.offers(Choice::Option(2)));
}

/// 相手の手札が無ければ使えない（公式 Q&A のシオンタウン）。
#[effect_test("おたがいのプレイヤーは、自分の番ごとに1回、相手の手札を見てよい。")]
fn a_haunted_town_shows_the_opponents_hand() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、相手の手札を見てよい。";
    let game = |hand: &[CardId]| {
        let you = mine().active(USER).stadium(CARD);
        let foe = foe().hand(hand.iter().copied());
        let card = trainer(CARD.0, TrainerKind::Stadium, text);
        scenario(named(USER, "ためす"), card, you, foe).build()
    };
    let mut seen = game(&[ITEM, PLAIN]);
    seen.apply(Choice::UseStadium);
    settle(&mut seen);
    let view = seen.state().observe(YOU);
    assert_eq!(view.player(OPPONENT).hand().known().len(), 2);
    assert!(!seen.offers(Choice::UseStadium));
    assert!(!game(&[]).offers(Choice::UseStadium));
}

/// 進化ポケモンを直接ベンチに出し、番が終わる。1 枚も選ばなくても終わる。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札にある「なぞの化石」から進化するポケモンを2枚まで、ベンチに出してよい。その場合、山札を切る。この効果を使ったなら、自分の番は終わる。"
)]
fn a_lab_restores_pokemon_and_ends_the_turn() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札にある「なぞの化石」から進化するポケモンを2枚まで、ベンチに出してよい。その場合、山札を切る。この効果を使ったなら、自分の番は終わる。";
    let game = || {
        let restored = evolves(named(EXTRA, "ふっかつ"), Stage::Stage1, "なぞの化石");
        let fossil = named(OTHER, "なぞの化石");
        let extra = [restored, fossil].map(CardData::Pokemon).to_vec();
        let you = side()
            .active(USER)
            .deck([EXTRA, EVOLVED, EXTRA, EXTRA, FIRE]);
        let card = trainer(CARD.0, TrainerKind::Stadium, text);
        let you = you.stadium(CARD);
        scenario_with(named(USER, "ためす"), card, extra, you, foe()).build()
    };
    let mut two = game();
    two.apply(Choice::UseStadium);
    assert_eq!(offered(&mut two), [EXTRA]);
    choose(&mut two, EXTRA);
    choose(&mut two, EXTRA);
    assert_main(&mut two, OPPONENT);
    assert_eq!(count(&two, YOU, Zone::Deck), 3);
    assert_eq!(two.id_of(benched(&two, YOU, 1)), EXTRA);
    let mut none = game();
    none.apply(Choice::UseStadium);
    none.done();
    assert_main(&mut none, OPPONENT);
}

#[effect_test("自分の山札を2枚引く。おたがいのバトルポケモンが同じタイプなら、さらに2枚引く。")]
fn a_shared_type_draws_two_more() {
    let text = "自分の山札を2枚引く。おたがいのバトルポケモンが同じタイプなら、さらに2枚引く。";
    let water = typed(named(EXTRA, "みず"), EnergyType::Water);
    for (target, drawn) in [(FIGHTER, 4), (EXTRA, 2)] {
        let extra = vec![CardData::Pokemon(water.clone())];
        let foe = theirs().active(target).bench(FIGHTER);
        let mut game = with_trainer(text, extra, mine().active(USER), foe);
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
    }
}
