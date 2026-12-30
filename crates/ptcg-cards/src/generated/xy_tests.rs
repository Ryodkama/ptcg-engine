//! XY 期のカードで足した、ワザと特性の効果文（#329）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace::Heads, CoinFace::Tails, DamageMark, DecisionKind,
    EnergyType, PlayerId, SpecialCondition, Stage, TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, DARK, DARKNESS, EVOLVED, FIGHTER, FIGHTING, FIRE, GRASS, GRASS_POKEMON, ITEM, LIGHTNING,
    MIST, PLAIN, PLUS, PSYCHIC, STADIUM, SUPPORTER, TOOL, USER, WATER, ability_of, active,
    active_ability, assert_main, basic_energy, bench_counters, choose, count, energies, foe,
    offered, plain_card, scenario, scenario_with, side, user, with_ability, with_attack,
};
use crate::data::{CardData, Pokemon, SpecialEnergy};
use crate::testing::{ability, attack, basic, trainer};

const TIMES: Option<DamageMark> = Some(DamageMark::Times);

/// `text` のワザだけを持つ [`USER`]。
fn attacker(damage: Option<(u16, Option<DamageMark>)>, text: &str) -> Pokemon {
    let mut user = user();
    user.attacks.push(attack(damage, text));
    user
}

/// 残りの判断を、どれも最初の選択肢で終える。
fn finish(game: &mut Game) {
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
}

/// 次の判断まで進めたあとの、相手のバトルポケモンのダメカンの数。
fn counters(game: &mut Game) -> u16 {
    game.decision();
    game.damage_counters(OPPONENT).0
}

/// 「のぞむなら」に答える。
fn answer(game: &mut Game, yes: bool) {
    if yes { game.yes() } else { game.no() }
}

/// 無色エネルギー 2 個ぶんの特殊エネルギー。
fn double_colorless() -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id: CARD,
        name: "ダブルターボエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは「-20」される。".to_owned(),
    })
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn old_ex(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon
}

/// 名前が `name` のたねポケモン。
fn named(id: CardId, name: &str) -> CardData {
    CardData::Pokemon(basic(id.0, name, 200))
}

fn with_ability_of(mut pokemon: Pokemon, text: &str) -> Pokemon {
    pokemon.abilities.push(ability(text));
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon
}

/// `text` の特性を持つ、「ふつう」から進化する [`USER`]。
fn evolving(text: &str) -> Pokemon {
    let mut user = with_ability_of(user(), text);
    user.stage = Stage::Stage1;
    user.evolves_from = Some("ふつう".to_owned());
    user
}

/// 手札の [`USER`] を、バトル場のポケモンにのせて進化させる。
fn evolve_active(game: &mut Game) {
    let card = game.in_hand(YOU, USER);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
}

/// 場に出したときや進化させたときの特性を使う。
fn declare(game: &mut Game) {
    let choices = game.decision().choices().to_vec();
    let mut uses = choices
        .into_iter()
        .filter(|choice| matches!(choice, Choice::UseAbility { .. }));
    game.apply(uses.next().unwrap());
}

/// 手札の [`USER`] をベンチに出す。
fn put_on_bench(game: &mut Game) {
    let card = game.in_hand(YOU, USER);
    game.apply(Choice::PlayBasic { card });
}

// --- 「のぞむなら」のワザ ---

/// ついているエネルギーが無ければ、追加は無い。
#[effect_test(
    "のぞむなら、このポケモンについているエネルギーをすべてトラッシュしてよい。その場合、70ダメージを追加。"
)]
fn all_energies_may_be_discarded_for_more_damage() {
    let text = "のぞむなら、このポケモンについているエネルギーをすべてトラッシュしてよい。その場合、70ダメージを追加。";
    for (attached, yes, expected, left) in [
        (vec![FIRE, WATER], true, 14, 0),
        (vec![FIRE, WATER], false, 7, 2),
        (vec![], true, 7, 0),
    ] {
        let you = side().active(pokemon(USER).energies(attached));
        let mut game = with_attack(Some((70, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        if game.waiting().0 == YOU {
            answer(&mut game, yes);
        }
        assert_eq!(counters(&mut game), expected);
        assert_eq!(energies(&game, YOU), left);
    }
}

/// 決めたタイプのエネルギーだけをトラッシュする。
#[effect_test(
    "のぞむなら、このポケモンについている雷エネルギーをすべてトラッシュしてよい。その場合、60ダメージを追加。"
)]
fn all_energies_of_a_type_may_be_discarded_for_more_damage() {
    let text = "のぞむなら、このポケモンについている雷エネルギーをすべてトラッシュしてよい。その場合、60ダメージを追加。";
    for (yes, expected, left) in [(true, 12, 1), (false, 6, 3)] {
        let you = side().active(pokemon(USER).energies([LIGHTNING, WATER, LIGHTNING]));
        let mut game = with_attack(Some((60, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_eq!(counters(&mut game), expected);
        assert_eq!(energies(&game, YOU), left);
    }
}

/// 手札にもどせなければ、追加は無い。
#[effect_test(
    "のぞむなら、このポケモンについている水エネルギーを1個選び、手札にもどしてよい。その場合、20ダメージを追加。"
)]
fn an_energy_may_return_to_the_hand_for_more_damage() {
    let text = "のぞむなら、このポケモンについている水エネルギーを1個選び、手札にもどしてよい。その場合、20ダメージを追加。";
    for (yes, expected, hand) in [(true, 8, vec![WATER]), (false, 6, vec![])] {
        let you = side().active(pokemon(USER).energies([WATER, FIRE]));
        let mut game = with_attack(Some((60, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        if yes {
            assert_eq!(offered(&mut game), [WATER]);
            choose(&mut game, WATER);
        }
        assert_eq!(counters(&mut game), expected);
        assert_eq!(game.ids(YOU, Zone::Hand), hand);
    }
}

/// 選んだときだけ、相手はマヒになり、自分もダメージを受ける。
#[effect_test(
    "のぞむなら、50ダメージを追加し、相手のバトルポケモンをマヒにしてよい。その場合、このポケモンにも30ダメージ。"
)]
fn paralysis_and_more_damage_hurt_the_user() {
    let text = "のぞむなら、50ダメージを追加し、相手のバトルポケモンをマヒにしてよい。その場合、このポケモンにも30ダメージ。";
    for (yes, expected, own) in [(true, 17, 3), (false, 12, 0)] {
        let you = side().active(USER);
        let mut game = with_attack(Some((120, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_eq!(counters(&mut game), expected);
        assert_eq!(game.damage_counters(YOU).0, own);
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), yes);
    }
}

/// おたがいの 3 枚ずつの中の、エネルギーをすべて数える。特殊エネルギーも数える。
#[effect_test(
    "のぞむなら、おたがいの山札を上から3枚ずつトラッシュしてよい。その場合、そのトラッシュした中にあるエネルギーの枚数×40ダメージを追加。"
)]
fn energies_discarded_from_both_decks_add_damage() {
    let text = "のぞむなら、おたがいの山札を上から3枚ずつトラッシュしてよい。その場合、そのトラッシュした中にあるエネルギーの枚数×40ダメージを追加。";
    for (yes, expected, left) in [(true, 16, [1, 1]), (false, 4, [4, 4])] {
        let you = side().active(USER).deck([FIRE, ITEM, ITEM, FIRE]);
        let foe = side().active(FIGHTER).deck([WATER, MIST, ITEM, FIRE]);
        let mut game = with_attack(Some((40, PLUS)), text, you, foe).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_eq!(counters(&mut game), expected);
        // 相手は、自分の番のはじめに 1 枚引いている。
        assert_eq!(count(&game, YOU, Zone::Deck), left[0]);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), left[1] - 1);
    }
}

/// 選ばなければ、山札はトラッシュしない。
#[effect_test(
    "のぞむなら、30ダメージを追加してよい。その場合、おたがいの山札を上からそれぞれ3枚ずつトラッシュする。"
)]
fn more_damage_discards_both_decks() {
    let text = "のぞむなら、30ダメージを追加してよい。その場合、おたがいの山札を上からそれぞれ3枚ずつトラッシュする。";
    for (yes, expected, discarded) in [(true, 16, 3), (false, 13, 0)] {
        let you = side().active(USER).deck([FIRE; 9]);
        let mut game = with_attack(Some((130, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_eq!(counters(&mut game), expected);
        for player in [YOU, OPPONENT] {
            assert_eq!(count(&game, player, Zone::Discard), discarded);
        }
    }
}

/// 水エネルギーだけを数え、自分の山札だけをトラッシュする。
#[effect_test(
    "のぞむなら、このポケモンについている水エネルギーの数×20ダメージを追加してよい。その場合、自分の山札を上から2枚トラッシュする。"
)]
fn attached_energies_may_add_damage_for_the_own_deck() {
    let text = "のぞむなら、このポケモンについている水エネルギーの数×20ダメージを追加してよい。その場合、自分の山札を上から2枚トラッシュする。";
    for (yes, expected, discarded) in [(true, 16, 2), (false, 12, 0)] {
        let holder = pokemon(USER).energies([WATER, FIRE, WATER]);
        let you = side().active(holder).deck([FIRE; 9]);
        let mut game = with_attack(Some((120, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_eq!(counters(&mut game), expected);
        assert_eq!(count(&game, YOU, Zone::Discard), discarded);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), 0);
    }
}

/// コインを投げなければ、どちらの効果も無い。
#[effect_test(
    "のぞむなら、コインを1回投げてよい。オモテなら、120ダメージを追加。ウラなら、自分のベンチポケモン全員にも、それぞれ20ダメージ。［ベンチは弱点・抵抗力の計算をしない。］"
)]
fn an_optional_coin_doubles_the_damage_or_hurts_the_own_bench() {
    let text = "のぞむなら、コインを1回投げてよい。オモテなら、120ダメージを追加。ウラなら、自分のベンチポケモン全員にも、それぞれ20ダメージ。［ベンチは弱点・抵抗力の計算をしない。］";
    for (coin, expected, benched) in [(Some(Heads), 18, 0), (Some(Tails), 6, 2), (None, 6, 0)] {
        let you = side().active(USER).bench(PLAIN).bench(PSYCHIC);
        let mut game = with_attack(Some((60, PLUS)), text, you, foe())
            .coins(coin)
            .build();
        game.use_attack(0);
        answer(&mut game, coin.is_some());
        assert_eq!(counters(&mut game), expected, "{coin:?}");
        for index in [0, 1] {
            assert_eq!(bench_counters(&game, YOU, index), benched);
        }
    }
}

/// 両方あれば、どちらか 1 つを選ぶ。基本エネルギーは選べない。
#[effect_test(
    "のぞむなら、相手のバトルポケモンについている特殊エネルギーを1個、または場に出ているスタジアムのどちらかを選び、トラッシュしてよい。"
)]
fn a_special_energy_or_the_stadium_may_be_discarded() {
    let text = "のぞむなら、相手のバトルポケモンについている特殊エネルギーを1個、または場に出ているスタジアムのどちらかを選び、トラッシュしてよい。";
    let game = |energy: CardId, stadium: bool| {
        let mut you = side().active(USER);
        if stadium {
            you = you.stadium(STADIUM);
        }
        let foe = side()
            .active(pokemon(FIGHTER).energies([energy]))
            .deck([FIRE; 9]);
        let mut game = scenario(
            attacker(Some((120, None)), text),
            double_colorless(),
            you,
            foe,
        )
        .build();
        game.use_attack(0);
        game
    };
    let discarded = |mut game: Game| {
        assert_eq!(counters(&mut game), 12);
        let own = count(&game, YOU, Zone::Discard);
        (energies(&game, OPPONENT), own)
    };
    for (option, left) in [(0, (0, 0)), (1, (1, 1))] {
        let mut both = game(CARD, true);
        both.yes();
        both.choose_option(option);
        finish(&mut both);
        assert_eq!(discarded(both), left);
    }
    let mut stadium = game(FIRE, true);
    stadium.yes();
    assert_eq!(discarded(stadium), (1, 1));
    let mut energy = game(CARD, false);
    energy.yes();
    finish(&mut energy);
    assert_eq!(discarded(energy), (0, 0));
}

/// トラッシュしたカードが炎エネルギーでなければ、追加は無い。
#[effect_test(
    "のぞむなら、自分の山札を上から1枚トラッシュしてよい。その場合、トラッシュしたカードが炎エネルギーなら、50ダメージを追加。"
)]
fn the_top_card_may_be_discarded_for_more_damage() {
    let text = "のぞむなら、自分の山札を上から1枚トラッシュしてよい。その場合、トラッシュしたカードが炎エネルギーなら、50ダメージを追加。";
    for (top, yes, expected, left) in [(FIRE, true, 8, 1), (WATER, true, 3, 1), (FIRE, false, 3, 2)]
    {
        let you = side().active(USER).deck([top, FIRE]);
        let mut game = with_attack(Some((30, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_eq!(counters(&mut game), expected);
        assert_eq!(count(&game, YOU, Zone::Deck), left);
    }
}

// --- ダメージが変わるワザ ---

/// 特殊状態は、ダメージを追加したあとに回復する。
#[effect_test(
    "このポケモンが特殊状態なら、80ダメージを追加。その後、このポケモンの特殊状態をすべて回復する。"
)]
fn a_condition_adds_damage_and_is_recovered() {
    let text = "このポケモンが特殊状態なら、80ダメージを追加。その後、このポケモンの特殊状態をすべて回復する。";
    let burned = SpecialCondition::Burned;
    for (holder, expected) in [(pokemon(USER).condition(burned), 16), (pokemon(USER), 8)] {
        let mut game = with_attack(Some((80, PLUS)), text, side().active(holder), foe()).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected);
        assert!(!has(&game, YOU, burned));
    }
}

/// 抵抗力を計算しないのは、スタジアムが出ているときだけ。
#[effect_test(
    "場にスタジアムが出ているなら、50ダメージを追加。その場合、このワザのダメージは、相手のバトルポケモンの抵抗力とかかっている効果の計算をしない。"
)]
fn a_stadium_adds_damage_that_ignores_resistance() {
    let text = "場にスタジアムが出ているなら、50ダメージを追加。その場合、このワザのダメージは、相手のバトルポケモンの抵抗力とかかっている効果の計算をしない。";
    let mut tough = basic(CARD.0, "かたい", 300);
    tough.resistance = Some(ptcg_engine::Resistance {
        energy_type: EnergyType::Fire,
        minus: 20,
    });
    for (stadium, expected) in [(true, 20), (false, 13)] {
        let mut user = user();
        user.attacks.push(attack(Some((150, PLUS)), text));
        let mut you = side().active(USER);
        if stadium {
            you = you.stadium(STADIUM);
        }
        let card = CardData::Pokemon(tough.clone());
        let mut game = scenario(user, card, you, side().active(CARD).deck([FIRE; 9])).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected);
    }
}

/// オモテのダメージは相手だけ、ウラのダメージは自分だけ。
#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンに30ダメージ。ウラなら、このポケモンに30ダメージ。"
)]
fn the_coin_decides_who_is_damaged() {
    let text = "コインを1回投げオモテなら、相手のバトルポケモンに30ダメージ。ウラなら、このポケモンに30ダメージ。";
    for (coin, expected) in [(Heads, (3, 0)), (Tails, (0, 3))] {
        let mut game = with_attack(None, text, side().active(USER), foe())
            .coins([coin])
            .build();
        game.use_attack(0);
        let theirs = counters(&mut game);
        assert_eq!((theirs, game.damage_counters(YOU).0), expected);
    }
}

/// おたがいの手札のグッズだけを数える。
#[effect_test("おたがいの手札を見せ合い、その中にあるグッズの枚数×20ダメージ。")]
fn items_in_both_hands_add_damage() {
    let text = "おたがいの手札を見せ合い、その中にあるグッズの枚数×20ダメージ。";
    let you = side().active(USER).hand([ITEM, FIRE, ITEM]);
    let foe = foe().hand([ITEM, SUPPORTER, TOOL]);
    let mut game = with_attack(Some((20, TIMES)), text, you, foe).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game), 6);
}

/// 残り HP は、ダメージを与えたあとで見る。ダメージを与えていなければ働かない。
#[effect_test(
    "このワザのダメージで、相手のバトルポケモンの残りHPが「60」以下になったなら、そのポケモンをきぜつさせる。"
)]
fn a_weakened_pokemon_is_knocked_out() {
    let text = "このワザのダメージで、相手のバトルポケモンの残りHPが「60」以下になったなら、そのポケモンをきぜつさせる。";
    for (before, knocked_out) in [(10, true), (9, false)] {
        let holder = pokemon(FIGHTER).counters(before);
        let foe = side().active(holder).bench(PLAIN).deck([FIRE; 9]);
        let mut game = with_attack(Some((40, None)), text, side().active(USER), foe).build();
        game.use_attack(0);
        game.decision();
        let taken = game.waiting().0 == YOU;
        assert_eq!(taken, knocked_out, "ダメカン {before}");
    }
}

/// 見せたサイドは、対戦が終わるまでオモテのまま。
#[effect_test(
    "ウラになっている自分のサイドを1枚選び、そのサイドをオモテにする。そのカードがポケモンなら、60ダメージを追加。（対戦が終わるまで、そのサイドはオモテのまま。）"
)]
fn a_pokemon_turned_up_from_the_prizes_adds_damage() {
    let text = "ウラになっている自分のサイドを1枚選び、そのサイドをオモテにする。そのカードがポケモンなら、60ダメージを追加。（対戦が終わるまで、そのサイドはオモテのまま。）";
    for (prize, expected) in [(PLAIN, 12), (FIRE, 6)] {
        let you = Side::new().active(USER).prizes([prize; 6]).deck([FIRE; 9]);
        let mut game = with_attack(Some((60, PLUS)), text, you, foe()).build();
        game.use_attack(0);
        game.take_prize(2);
        assert_eq!(counters(&mut game), expected);
        assert_eq!(face_down_prizes_next_turn(&mut game), 5);
    }
}

/// 次の自分の番に同じワザを使ったとき、選べるウラのサイドの数。
fn face_down_prizes_next_turn(game: &mut Game) -> usize {
    game.end_turn();
    game.use_attack(0);
    game.decision().choices().len()
}

/// 見たサイドはウラのまま残る。
#[effect_test("ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。")]
fn a_prize_is_looked_at_and_put_back() {
    let text = "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。";
    let you = side().active(USER).deck([FIRE; 9]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    game.take_prize(3);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, YOU, Zone::Prizes), 6);
    assert_eq!(face_down_prizes_next_turn(&mut game), 6);
}

/// 自分のスタジアムではダメージ、相手のスタジアムでは回復。
#[effect_test(
    "場に自分のスタジアムが出ているなら、40ダメージを追加。相手のスタジアムが出ているなら、このポケモンのHPを「40」回復する。"
)]
fn the_owner_of_the_stadium_decides_the_effect() {
    let text = "場に自分のスタジアムが出ているなら、40ダメージを追加。相手のスタジアムが出ているなら、このポケモンのHPを「40」回復する。";
    for (owner, expected, own) in [(None, 8, 5), (Some(YOU), 12, 5), (Some(OPPONENT), 8, 1)] {
        let mut you = side().active(pokemon(USER).counters(5));
        let mut foe = foe();
        match owner {
            Some(YOU) => you = you.stadium(STADIUM),
            Some(_) => foe = foe.stadium(STADIUM),
            None => {}
        }
        let mut game = with_attack(Some((80, PLUS)), text, you, foe).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{owner:?}");
        assert_eq!(game.damage_counters(YOU).0, own, "{owner:?}");
    }
}

/// もどすポケモンがいなければ、追加は無い。
#[effect_test(
    "相手の手札を見て、その中のポケモンを1枚選び、相手の山札の下にもどす。もどした場合、30ダメージを追加。"
)]
fn a_pokemon_in_the_opponents_hand_goes_under_the_deck() {
    let text = "相手の手札を見て、その中のポケモンを1枚選び、相手の山札の下にもどす。もどした場合、30ダメージを追加。";
    for (hand, expected, left) in [(vec![PLAIN, ITEM], 6, 1), (vec![ITEM], 3, 1)] {
        let foe = foe().hand(hand);
        let mut game = with_attack(Some((30, PLUS)), text, side().active(USER), foe).build();
        game.use_attack(0);
        if expected == 6 {
            assert_eq!(offered(&mut game), [PLAIN]);
            choose(&mut game, PLAIN);
        }
        assert_eq!(counters(&mut game), expected);
        // 相手は、自分の番のはじめに 1 枚引いている。
        assert_eq!(count(&game, OPPONENT, Zone::Hand), left + 1);
        let bottom = game.ids(OPPONENT, Zone::Deck).last().copied();
        assert_eq!(bottom == Some(PLAIN), expected == 6);
    }
}

/// 名前ごとに 1 回ずつ数える。
#[effect_test(
    "自分のベンチにそれぞれ、「ユニラン」がいるなら30ダメージを追加、「ダブラン」がいるなら60ダメージを追加。"
)]
fn each_named_friend_on_the_bench_adds_damage() {
    let text = "自分のベンチにそれぞれ、「ユニラン」がいるなら30ダメージを追加、「ダブラン」がいるなら60ダメージを追加。";
    let first = |bench: &[CardId]| {
        let mut user = basic(USER.0, "ダブラン", 200);
        user.attacks.push(attack(Some((10, PLUS)), text));
        let you = bench
            .iter()
            .fold(side().active(USER), |you, &id| you.bench(id));
        let mut game = scenario(user, named(CARD, "ユニラン"), you, foe()).build();
        game.use_attack(0);
        counters(&mut game)
    };
    assert_eq!(first(&[]), 1);
    assert_eq!(first(&[CARD, CARD]), 4);
    assert_eq!(first(&[USER]), 7);
    assert_eq!(first(&[USER, CARD]), 10);
}

/// 自分のほうが多いか同じなら、追加は無い。
#[effect_test(
    "自分の場のポケモンの数が、相手の場のポケモンの数より少ないなら、その少ない数×60ダメージを追加。"
)]
fn fewer_pokemon_add_damage() {
    let text = "自分の場のポケモンの数が、相手の場のポケモンの数より少ないなら、その少ない数×60ダメージを追加。";
    for (mine, theirs, expected) in [(0, 2, 15), (1, 1, 3), (2, 0, 3)] {
        let you = (0..mine).fold(side().active(USER), |you, _| you.bench(PLAIN));
        let foe = (0..theirs).fold(foe(), |foe, _| foe.bench(PLAIN));
        let mut game = with_attack(Some((30, PLUS)), text, you, foe).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{mine} 対 {theirs}");
    }
}

/// 数えたカードは、山札にもどす。
#[effect_test(
    "自分の山札を上から4枚オモテにして、その中の水エネルギーの数×40ダメージを追加。その後、オモテにしたカードをすべて山札にもどし、山札を切る。"
)]
fn energies_revealed_from_the_deck_add_damage() {
    let text = "自分の山札を上から4枚オモテにして、その中の水エネルギーの数×40ダメージを追加。その後、オモテにしたカードをすべて山札にもどし、山札を切る。";
    let you = side().active(USER).deck([WATER, FIRE, WATER, ITEM, WATER]);
    let mut game = with_attack(Some((40, PLUS)), text, you, foe()).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game), 12);
    assert_eq!(count(&game, YOU, Zone::Deck), 5);
}

// --- エネルギーをつける、はがすワザ ---

/// 特殊エネルギーが無ければ、次の相手の番に守られない。
#[effect_test(
    "相手のバトルポケモンについている特殊エネルギーを1個選び、トラッシュする。トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。"
)]
fn discarding_a_special_energy_protects_the_user() {
    let text = "相手のバトルポケモンについている特殊エネルギーを1個選び、トラッシュする。トラッシュした場合、次の相手の番、このポケモンはワザのダメージや効果を受けない。";
    for (energy, damaged) in [(CARD, 0), (FIRE, 5)] {
        let foe = side()
            .active(pokemon(FIGHTER).energies([energy]))
            .deck([FIRE; 9]);
        let you = side().active(USER).deck([FIRE; 9]);
        let mut game = scenario(
            attacker(Some((10, None)), text),
            double_colorless(),
            you,
            foe,
        )
        .build();
        game.use_attack(0);
        finish(&mut game);
        assert_eq!(game.waiting().0, OPPONENT);
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(game.damage_counters(YOU).0, damaged);
    }
}

/// つけ替えたポケモンだけを回復する。ベンチがいなければ、つけ替えない。
#[effect_test(
    "このポケモンについているフェアリーエネルギーを1個選び、ベンチポケモンにつけ替える。その後、つけ替えたポケモンのHPを「50」回復する。"
)]
fn an_energy_moved_to_the_bench_heals() {
    let text = "このポケモンについているフェアリーエネルギーを1個選び、ベンチポケモンにつけ替える。その後、つけ替えたポケモンのHPを「50」回復する。";
    let fairy = || basic_energy(CARD, "フェアリー", EnergyType::Fairy);
    for benched in [true, false] {
        let mut you = side().active(pokemon(USER).energies([CARD, FIRE]));
        if benched {
            you = you.bench(pokemon(PLAIN).counters(6)).bench(PSYCHIC);
        }
        let mut user = user();
        user.attacks.push(attack(Some((100, None)), text));
        let mut game = scenario(user, fairy(), you, foe()).build();
        game.use_attack(0);
        if benched {
            assert_eq!(offered(&mut game), [CARD]);
            choose(&mut game, CARD);
            choose(&mut game, PLAIN);
        }
        assert_eq!(counters(&mut game), 10);
        assert_eq!(energies(&game, YOU), 2 - usize::from(benched));
        if benched {
            assert_eq!(bench_counters(&game, YOU, 0), 1);
            assert_eq!(game.bench(YOU, 0).energies().len(), 1);
        }
    }
}

/// 選んだポケモンの数まで、タイプのちがう基本エネルギーを 1 枚ずつつける。
#[effect_test(
    "自分のポケモンを3匹選ぶ。その後、選んだ数ぶんまでの、ちがうタイプの基本エネルギーを自分の山札から選び、選んだポケモンにそれぞれ1枚ずつつける。そして山札を切る。"
)]
fn different_energies_are_attached_one_each() {
    let text = "自分のポケモンを3匹選ぶ。その後、選んだ数ぶんまでの、ちがうタイプの基本エネルギーを自分の山札から選び、選んだポケモンにそれぞれ1枚ずつつける。そして山札を切る。";
    let you = side()
        .active(USER)
        .bench(PLAIN)
        .bench(PSYCHIC)
        .bench(DARK)
        .deck([FIRE, FIRE, WATER, GRASS, ITEM]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    for id in [USER, PLAIN, PSYCHIC] {
        choose(&mut game, id);
    }
    choose(&mut game, FIRE);
    assert_eq!(offered(&mut game), [GRASS, WATER]);
    choose(&mut game, WATER);
    choose(&mut game, GRASS);
    finish(&mut game);
    assert_eq!(energies(&game, YOU), 1);
    let benched = [0, 1, 2].map(|index| game.bench(YOU, index).energies().len());
    assert_eq!(benched, [1, 1, 0]);
}

/// つけなかったなら、回復しない。
#[effect_test(
    "自分の山札から基本エネルギーを1枚選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンのHPを「40」回復する。"
)]
fn an_attached_energy_heals_the_user() {
    let text = "自分の山札から基本エネルギーを1枚選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンのHPを「40」回復する。";
    for (deck, attached, left) in [([FIRE, ITEM], 1, 2), ([ITEM, ITEM], 0, 6)] {
        let you = side().active(pokemon(USER).counters(6)).deck(deck);
        let mut game = with_attack(None, text, you, foe()).build();
        game.use_attack(0);
        finish(&mut game);
        assert_eq!(energies(&game, YOU), attached);
        assert_eq!(game.damage_counters(YOU).0, left);
    }
}

/// つけなかったなら、入れ替えない。
#[effect_test(
    "自分の山札から雷エネルギーを1枚選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンをベンチポケモンと入れ替える。"
)]
fn an_attached_energy_switches_the_user_out() {
    let text = "自分の山札から雷エネルギーを1枚選び、このポケモンにつける。そして山札を切る。つけた場合、このポケモンをベンチポケモンと入れ替える。";
    for (deck, front) in [([LIGHTNING, FIRE], PLAIN), ([FIRE, FIRE], USER)] {
        let you = side().active(USER).bench(PLAIN).deck(deck);
        let mut game = with_attack(None, text, you, foe()).build();
        game.use_attack(0);
        finish(&mut game);
        assert_eq!(active(&game, YOU), front);
        assert_eq!(
            count(&game, YOU, Zone::Deck),
            1 + usize::from(front == USER)
        );
    }
}

/// 闘エネルギーでなければ、トラッシュしたまま。
#[effect_test(
    "自分の山札を上から1枚トラッシュし、そのカードが闘エネルギーなら、このポケモンにつける。"
)]
fn a_discarded_energy_is_attached_to_the_user() {
    let text =
        "自分の山札を上から1枚トラッシュし、そのカードが闘エネルギーなら、このポケモンにつける。";
    for (top, attached) in [(FIGHTING, 1), (FIRE, 0)] {
        let you = side().active(USER).deck([top, ITEM]);
        let mut game = with_attack(Some((10, None)), text, you, foe()).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), 1);
        assert_eq!(energies(&game, YOU), attached);
        assert_eq!(count(&game, YOU, Zone::Discard), 1 - attached);
    }
}

/// どうぐもエネルギーも、それぞれの持ち主の山札にもどる。
#[effect_test(
    "おたがいのポケモン全員についているすべてのカードを、持ち主の山札にもどす。そして、それぞれ山札を切る。"
)]
fn every_attached_card_returns_to_the_decks() {
    let text = "おたがいのポケモン全員についているすべてのカードを、持ち主の山札にもどす。そして、それぞれ山札を切る。";
    let loaded = |id| pokemon(id).energies([FIRE, WATER]).tools([TOOL]);
    let you = side()
        .active(loaded(USER))
        .bench(loaded(PLAIN))
        .deck([ITEM; 2]);
    let foe = side().active(loaded(FIGHTER)).deck([ITEM; 2]);
    let mut game = with_attack(None, text, you, foe).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, YOU, Zone::Deck), 8);
    // 相手は、自分の番のはじめに 1 枚引いている。
    assert_eq!(count(&game, OPPONENT, Zone::Deck), 4);
    assert_eq!([YOU, OPPONENT].map(|p| energies(&game, p)), [0, 0]);
    assert!(game.active(OPPONENT).tools().is_empty());
    assert!(game.bench(YOU, 0).energies().is_empty());
}

/// ワザのダメージできぜつしたときだけ、相手のエネルギーをトラッシュする。
#[effect_test(
    "次の相手の番、このポケモンが、相手のポケモンからワザのダメージできぜつしたなら、ワザを使ったポケモンについているエネルギーを1個選び、トラッシュする。"
)]
fn the_attacker_loses_an_energy_after_a_knock_out() {
    let text = "次の相手の番、このポケモンが、相手のポケモンからワザのダメージできぜつしたなら、ワザを使ったポケモンについているエネルギーを1個選び、トラッシュする。";
    for (before, left) in [(16, 1), (0, 2)] {
        let you = side()
            .active(pokemon(USER).counters(before))
            .bench(PLAIN)
            .deck([FIRE; 9]);
        let foe = side()
            .active(pokemon(FIGHTER).energies([FIRE, WATER]))
            .deck([FIRE; 9]);
        let mut game = with_attack(None, text, you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game.use_attack(0);
        finish(&mut game);
        assert_eq!(energies(&game, OPPONENT), left, "ダメカン {before}");
    }
}

/// どくのダメカンは 4 個のる。
#[effect_test(
    "このポケモンについているエネルギーをすべてトラッシュし、相手のバトルポケモンをどくとマヒにする。ポケモンチェックのとき、このどくでのせるダメカンの数は4個になる。"
)]
fn a_strong_poison_and_paralysis_cost_all_energies() {
    let text = "このポケモンについているエネルギーをすべてトラッシュし、相手のバトルポケモンをどくとマヒにする。ポケモンチェックのとき、このどくでのせるダメカンの数は4個になる。";
    let you = side().active(pokemon(USER).energies([FIRE, WATER]));
    let mut game = with_attack(Some((40, None)), text, you, foe()).build();
    game.use_attack(0);
    // ワザの 4 個と、ポケモンチェックの 4 個。
    assert_eq!(counters(&mut game), 8);
    assert_eq!(energies(&game, YOU), 0);
    for condition in [SpecialCondition::Poisoned, SpecialCondition::Paralyzed] {
        assert!(has(&game, OPPONENT, condition));
    }
}

// --- 手札と山札のワザ ---

/// 相手から行う。多ければトラッシュし、少なければ引く。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の手札を4枚にする。（多いなら手札をトラッシュし、少ないなら山札を引く。4枚にするのは相手から。）"
)]
fn an_attack_makes_both_hands_four_cards() {
    let text = "おたがいのプレイヤーは、それぞれ、自分の手札を4枚にする。（多いなら手札をトラッシュし、少ないなら山札を引く。4枚にするのは相手から。）";
    let you = side().active(USER).hand([ITEM]).deck([FIRE; 9]);
    let mut game = with_attack(None, text, you, foe().hand([WATER; 7])).build();
    game.use_attack(0);
    assert_eq!(game.waiting().0, OPPONENT);
    finish(&mut game);
    assert_eq!(count(&game, YOU, Zone::Hand), 4);
    // 相手は、自分の番のはじめに 1 枚引いている。
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 5);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 3);
}

/// ダメカンがのっていなければ、トラッシュしない。
#[effect_test("このポケモンにダメカンがのっているなら、相手の山札を上から4枚トラッシュする。")]
fn a_damaged_user_discards_the_opponents_deck() {
    let text = "このポケモンにダメカンがのっているなら、相手の山札を上から4枚トラッシュする。";
    for (before, discarded) in [(1, 4), (0, 0)] {
        let you = side().active(pokemon(USER).counters(before));
        let mut game = with_attack(None, text, you, foe()).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), discarded);
    }
}

/// すべてウラなら、手札を見ない。
#[effect_test(
    "コインを3回投げ、1回でもオモテなら、相手の手札を見る。その後、その中のカードをオモテの数ぶん選び、トラッシュする。"
)]
fn heads_count_the_cards_discarded_from_a_seen_hand() {
    let text = "コインを3回投げ、1回でもオモテなら、相手の手札を見る。その後、その中のカードをオモテの数ぶん選び、トラッシュする。";
    for (coins, discarded) in [([Heads, Tails, Heads], 2), ([Tails; 3], 0)] {
        let foe = foe().hand([ITEM, PLAIN, WATER]);
        let mut game = with_attack(None, text, side().active(USER), foe)
            .coins(coins)
            .build();
        game.use_attack(0);
        if discarded == 2 {
            assert_eq!(game.waiting().0, YOU);
            choose(&mut game, PLAIN);
            choose(&mut game, WATER);
        }
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), discarded);
    }
}

/// オモテの数だけ、相手の手札を山札にもどす。
#[effect_test(
    "コインを3回投げ、オモテの数ぶん、相手の手札からオモテを見ないでカードを選ぶ。その後、そのカードを見てから相手の山札にもどし、山札を切る。"
)]
fn unseen_cards_go_back_to_the_opponents_deck() {
    let text = "コインを3回投げ、オモテの数ぶん、相手の手札からオモテを見ないでカードを選ぶ。その後、そのカードを見てから相手の山札にもどし、山札を切る。";
    let foe = foe().hand([ITEM, PLAIN, WATER]);
    let mut game = with_attack(None, text, side().active(USER), foe)
        .coins([Heads, Heads, Tails])
        .build();
    game.use_attack(0);
    finish(&mut game);
    // 相手は、自分の番のはじめに 1 枚引いている。
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
    assert_eq!(count(&game, OPPONENT, Zone::Deck), 10);
}

/// 投げるのも選ぶのも相手。
#[effect_test("相手はコインを4回投げ、ウラの数ぶん、相手は相手自身の手札を選び、トラッシュする。")]
fn tails_make_the_opponent_discard() {
    let text = "相手はコインを4回投げ、ウラの数ぶん、相手は相手自身の手札を選び、トラッシュする。";
    let foe = foe().hand([ITEM, PLAIN, WATER]);
    let mut game = with_attack(None, text, side().active(USER), foe)
        .coins([Heads, Tails, Tails, Heads])
        .build();
    game.use_attack(0);
    assert_eq!(game.waiting().0, OPPONENT);
    choose(&mut game, ITEM);
    choose(&mut game, WATER);
    assert_main(&mut game, OPPONENT);
    let mut discarded = game.ids(OPPONENT, Zone::Discard);
    discarded.sort();
    assert_eq!(discarded, [ITEM, WATER]);
}

/// 「ピカチュウ」がベンチにいなければ引けない。
#[effect_test("自分のベンチに「ピカチュウ」がいるなら、山札を3枚引く。")]
fn a_named_friend_on_the_bench_draws_cards() {
    let text = "自分のベンチに「ピカチュウ」がいるなら、山札を3枚引く。";
    for (friend, drawn) in [(CARD, 3), (PLAIN, 0)] {
        let mut user = user();
        user.attacks.push(attack(None, text));
        let you = side().active(USER).bench(friend).deck([FIRE; 9]);
        let mut game = scenario(user, named(CARD, "ピカチュウ"), you, foe()).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
    }
}

/// 最初のグッズだけを加える。
#[effect_test(
    "自分の山札を上から1枚ずつオモテにして、最初に出た「グッズ」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。"
)]
fn the_first_item_of_the_deck_is_taken() {
    let text = "自分の山札を上から1枚ずつオモテにして、最初に出た「グッズ」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。";
    for (deck, hand) in [
        (vec![FIRE, SUPPORTER, ITEM, FIRE, ITEM], vec![ITEM]),
        (vec![FIRE, SUPPORTER], vec![]),
    ] {
        let size = deck.len();
        let you = side().active(USER).deck(deck);
        let mut game = with_attack(None, text, you, foe()).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.ids(YOU, Zone::Hand), hand);
        assert_eq!(count(&game, YOU, Zone::Deck), size - hand.len());
    }
}

/// 切らなければ、見たカードは上に残る。
#[effect_test("自分の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切ってよい。")]
fn the_top_card_is_looked_at_and_the_deck_may_be_shuffled() {
    let text = "自分の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切ってよい。";
    for yes in [true, false] {
        let you = side().active(USER).deck([ITEM, FIRE, WATER]);
        let mut game = with_attack(None, text, you, foe()).build();
        game.use_attack(0);
        answer(&mut game, yes);
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, YOU, Zone::Deck), 3);
        if !yes {
            assert_eq!(game.ids(YOU, Zone::Deck), [ITEM, FIRE, WATER]);
        }
    }
}

/// トラッシュした水エネルギー 1 枚につき、相手は 3 枚。
#[effect_test(
    "自分の山札を上から3枚トラッシュし、その中の水エネルギーの枚数×3枚ぶん、相手の山札を上からトラッシュする。"
)]
fn discarded_energies_discard_the_opponents_deck() {
    let text = "自分の山札を上から3枚トラッシュし、その中の水エネルギーの枚数×3枚ぶん、相手の山札を上からトラッシュする。";
    let you = side().active(USER).deck([WATER, FIRE, WATER, WATER]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, YOU, Zone::Discard), 3);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 6);
}

/// 見るだけで、山札の枚数は変わらない。
#[effect_test("自分の山札を見る。そして山札を切る。")]
fn the_own_deck_is_looked_at() {
    let text = "自分の山札を見る。そして山札を切る。";
    let you = side().active(USER).deck([WATER, FIRE, ITEM]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    let mut deck = game.ids(YOU, Zone::Deck);
    deck.sort();
    assert_eq!(deck, [ITEM, FIRE, WATER]);
}

/// 出したポケモンにだけつける。特殊エネルギーは選べない。
#[effect_test(
    "自分の山札からたねポケモンを1枚選び、ベンチに出す。その後、山札から基本エネルギーを2枚まで選び、出したポケモンにつける。そして山札を切る。"
)]
fn a_benched_pokemon_comes_with_energies() {
    let text = "自分の山札からたねポケモンを1枚選び、ベンチに出す。その後、山札から基本エネルギーを2枚まで選び、出したポケモンにつける。そして山札を切る。";
    let deck = [EVOLVED, PLAIN, FIRE, WATER, MIST];
    let you = side().active(USER).deck(deck);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [PLAIN]);
    choose(&mut game, PLAIN);
    assert_eq!(offered(&mut game), [FIRE, WATER]);
    choose(&mut game, FIRE);
    choose(&mut game, WATER);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.bench(YOU, 0).energies().len(), 2);
    assert_eq!(energies(&game, YOU), 0);
}

// --- 相手の場とトラッシュのワザ ---

/// 「ポケモンEX」以外からは受ける。バトル場をはなれたら、効果はなくなる。
#[effect_test(
    "次の相手の番、自分のポケモン全員は、相手の「ポケモンEX」からワザのダメージを受けない。このポケモンがバトル場をはなれたら、この効果はなくなる。"
)]
fn old_ex_cannot_damage_while_the_user_stays_active() {
    let text = "次の相手の番、自分のポケモン全員は、相手の「ポケモンEX」からワザのダメージを受けない。このポケモンがバトル場をはなれたら、この効果はなくなる。";
    for (attacker, damaged) in [(CARD, 0), (FIGHTER, 5)] {
        let mut user = user();
        user.attacks.push(attack(Some((100, None)), text));
        let card = CardData::Pokemon(old_ex(CARD, "ためすEX"));
        let you = side().active(USER).deck([FIRE; 9]);
        let foe = side().active(attacker).deck([FIRE; 9]);
        let mut game = scenario(user, card, you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game.use_attack(0);
        assert_main(&mut game, YOU);
        assert_eq!(game.damage_counters(YOU).0, damaged);
    }
}

/// たねポケモンだけを、相手のベンチに出せる。空きが無ければ、何もしない。
#[effect_test(
    "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。その後、そのポケモンにダメカンを3個のせる。"
)]
fn a_discarded_basic_is_put_on_the_opponents_bench() {
    let text = "相手のトラッシュからたねポケモンを1枚選び、相手のベンチに出す。その後、そのポケモンにダメカンを3個のせる。";
    for benched in [0, 5] {
        let foe = foe().discard([EVOLVED, PLAIN, FIRE]);
        let foe = (0..benched).fold(foe, |foe, _| foe.bench(FIGHTER));
        let mut game = with_attack(None, text, side().active(USER), foe).build();
        game.use_attack(0);
        if benched == 0 {
            assert_eq!(offered(&mut game), [PLAIN]);
            choose(&mut game, PLAIN);
            assert_main(&mut game, OPPONENT);
            assert_eq!(bench_counters(&game, OPPONENT, 0), 3);
        }
        assert_main(&mut game, OPPONENT);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), 2 + benched / 5);
    }
}

/// 使ったサポートは、相手のトラッシュに残る。
#[effect_test("相手のトラッシュにあるサポートを1枚選び、このワザの効果として使う。")]
fn a_supporter_in_the_opponents_discard_is_used() {
    let text = "相手のトラッシュにあるサポートを1枚選び、このワザの効果として使う。";
    let card = trainer(CARD.0, TrainerKind::Supporter, "自分の山札を2枚引く。");
    let mut user = user();
    user.attacks.push(attack(None, text));
    let you = side().active(USER).deck([FIRE; 9]);
    let mut game = scenario(user, card, you, foe().discard([ITEM, CARD])).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [CARD]);
    choose(&mut game, CARD);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, YOU, Zone::Hand), 2);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 2);
}

/// 選んだタイプの弱点になり、次の自分の番のワザで 2 倍になる。
#[effect_test(
    "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このワザを受けたポケモンの弱点は選ばれたタイプになる。［弱点は「×2」でダメージ計算をする。］"
)]
fn the_weakness_becomes_the_chosen_type() {
    let text = "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このワザを受けたポケモンの弱点は選ばれたタイプになる。［弱点は「×2」でダメージ計算をする。］";
    // 選択肢は、草、炎の順。
    for (option, expected) in [(1, 10), (0, 5)] {
        let mut user = user();
        user.attacks.push(attack(None, text));
        user.attacks.push(attack(Some((50, None)), ""));
        let you = side().active(USER).deck([FIRE; 9]);
        let mut game = scenario(user, plain_card(), you, foe()).build();
        game.use_attack(0);
        game.choose_option(option);
        assert_main(&mut game, OPPONENT);
        game.end_turn();
        game.use_attack(1);
        assert_eq!(counters(&mut game), expected);
    }
}

// --- 起動の特性 ---

/// 草ポケモンだけは、どくにならない。
#[effect_test(
    "おたがいのバトルポケモン（草ポケモンはのぞく）を、それぞれどくにする。この特性は、自分の番に1回使える。"
)]
fn both_active_pokemon_but_grass_are_poisoned() {
    let text = "おたがいのバトルポケモン（草ポケモンはのぞく）を、それぞれどくにする。この特性は、自分の番に1回使える。";
    let you = side().active(FIGHTER).bench(USER);
    let foe = side().active(GRASS_POKEMON).deck([FIRE; 9]);
    let mut game = with_ability(text, you, foe).build();
    let choice = ability_of(game.bench(YOU, 0).card());
    game.apply(choice);
    assert_main(&mut game, YOU);
    let poisoned = SpecialCondition::Poisoned;
    assert_eq!(
        [YOU, OPPONENT].map(|p| has(&game, p, poisoned)),
        [true, false]
    );
    assert!(!game.offers(choice));
}

/// 払ったエネルギーは選べない。手札が無ければ使えない（公式 Q&A のスターミー「うちゅうビーコン」）。
#[effect_test(
    "自分の手札を1枚選び、トラッシュする。その後、自分のトラッシュから基本エネルギーを2枚選び、相手に見せてから、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）この特性は、自分の番に1回使える。"
)]
fn a_card_is_traded_for_two_energies() {
    let text = "自分の手札を1枚選び、トラッシュする。その後、自分のトラッシュから基本エネルギーを2枚選び、相手に見せてから、手札に加える。（このカードの効果でトラッシュしたエネルギーは選べない。）この特性は、自分の番に1回使える。";
    let game = |hand: Vec<CardId>, discard: Vec<CardId>| {
        let you = side().active(USER).hand(hand).discard(discard);
        with_ability(text, you, foe()).build()
    };
    let mut two = game(vec![GRASS, ITEM], vec![FIRE, WATER, MIST, LIGHTNING]);
    let choice = active_ability(&two);
    two.apply(choice);
    choose(&mut two, GRASS);
    assert_eq!(offered(&mut two), [FIRE, LIGHTNING, WATER]);
    choose(&mut two, FIRE);
    choose(&mut two, WATER);
    assert_main(&mut two, YOU);
    let mut hand = two.ids(YOU, Zone::Hand);
    hand.sort();
    assert_eq!(hand, [ITEM, FIRE, WATER]);
    assert!(!two.offers(choice));

    // トラッシュに基本エネルギーが無くても使える。トラッシュしたばかりのエネルギーは選べない。
    let mut nothing = game(vec![FIRE, ITEM], vec![MIST]);
    let choice = active_ability(&nothing);
    nothing.apply(choice);
    choose(&mut nothing, FIRE);
    assert_main(&mut nothing, YOU);
    assert_eq!(nothing.ids(YOU, Zone::Hand), [ITEM]);
    assert_eq!(count(&nothing, YOU, Zone::Discard), 2);

    let mut empty = game(vec![], vec![FIRE]);
    let choice = active_ability(&empty);
    assert!(!empty.offers(choice));
}

/// ベンチにいるときだけ使える。きぜつではないので、サイドはとられない。
#[effect_test(
    "この特性は、自分の番に1回、このポケモンがベンチにいるなら使えて、使ったなら、このポケモンと、ついているカードをすべてトラッシュする（きぜつにはならない）。自分の山札を1枚引く。"
)]
fn a_benched_pokemon_is_discarded_to_draw() {
    let text = "この特性は、自分の番に1回、このポケモンがベンチにいるなら使えて、使ったなら、このポケモンと、ついているカードをすべてトラッシュする（きぜつにはならない）。自分の山札を1枚引く。";
    let you = side()
        .active(FIGHTER)
        .bench(pokemon(USER).energies([WATER]))
        .deck([ITEM, FIRE]);
    let mut game = with_ability(text, you, foe()).build();
    let choice = ability_of(game.bench(YOU, 0).card());
    game.apply(choice);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [ITEM]);
    assert_eq!(count(&game, YOU, Zone::Discard), 2);
    assert_eq!(count(&game, OPPONENT, Zone::Prizes), 6);

    let mut front = with_ability(text, side().active(USER).deck([ITEM]), foe()).build();
    let choice = active_ability(&front);
    assert!(!front.offers(choice));
}

/// ダメカンもエネルギーも引きつぐ。もとのカードは手札にもどる。
#[effect_test(
    "自分の手札から「ギルガルド」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。この特性は、自分の番に1回使える。"
)]
fn a_pokemon_trades_places_with_its_namesake_in_the_hand() {
    let text = "自分の手札から「ギルガルド」を1枚選び、このカードと入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。この特性は、自分の番に1回使える。";
    let shield = with_ability_of(basic(USER.0, "ギルガルド", 200), text);
    let game = |hand: CardId| {
        let you = side()
            .active(pokemon(USER).energies([FIRE]).counters(4))
            .hand([hand]);
        scenario(shield.clone(), named(CARD, "ギルガルド"), you, foe()).build()
    };
    let mut both = game(CARD);
    let choice = active_ability(&both);
    both.apply(choice);
    finish(&mut both);
    assert_eq!(active(&both, YOU), CARD);
    assert_eq!(both.damage_counters(YOU).0, 4);
    assert_eq!(energies(&both, YOU), 1);
    assert_eq!(both.ids(YOU, Zone::Hand), [USER]);

    let mut none = game(PLAIN);
    let choice = active_ability(&none);
    assert!(!none.offers(choice));
}

/// 炎のたねポケモンだけが強くなる。使ったあとに場に出したポケモンも強くなる。
#[effect_test(
    "自分の手札から炎エネルギーを1枚選び、トラッシュする。その場合、この番、自分の炎タイプのたねポケモンが使うワザの、相手のバトルポケモンへのダメージは、「+30」される。この特性は、自分の番に1回使える。"
)]
fn a_discarded_energy_strengthens_basic_fire_pokemon() {
    let text = "自分の手札から炎エネルギーを1枚選び、トラッシュする。その場合、この番、自分の炎タイプのたねポケモンが使うワザの、相手のバトルポケモンへのダメージは、「+30」される。この特性は、自分の番に1回使える。";
    let you = side().active(USER).hand([WATER, FIRE]).deck([FIRE; 9]);
    let mut game = with_ability(text, you, foe()).build();
    let choice = active_ability(&game);
    game.apply(choice);
    if game.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(&mut game), [FIRE]);
        choose(&mut game, FIRE);
    }
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);
    game.use_attack(0);
    assert_eq!(counters(&mut game), 8);

    let mut stage1 = with_ability_of(user(), text);
    stage1.stage = Stage::Stage1;
    stage1.evolves_from = Some("ふつう".to_owned());
    let you = side().active(USER).hand([FIRE]).deck([FIRE; 9]);
    let mut other = scenario(stage1, plain_card(), you, foe()).build();
    let choice = active_ability(&other);
    other.apply(choice);
    finish(&mut other);
    other.use_attack(0);
    assert_eq!(counters(&mut other), 5);

    let you = side().active(USER).hand([WATER]);
    let mut none = with_ability(text, you, foe()).build();
    let choice = active_ability(&none);
    assert!(!none.offers(choice));
}

/// バトル場にいるときだけ使える（公式 Q&A のテッカニン「ウイングバズ」）。
#[effect_test(
    "自分の手札を1枚トラッシュし、相手の山札を上から1枚トラッシュする。この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。"
)]
fn a_card_is_discarded_to_discard_the_opponents_deck() {
    let text = "自分の手札を1枚トラッシュし、相手の山札を上から1枚トラッシュする。この特性は、このポケモンがバトル場にいるなら、自分の番に1回使える。";
    let mut game = with_ability(text, side().active(USER).hand([ITEM]), foe()).build();
    let choice = active_ability(&game);
    game.apply(choice);
    finish(&mut game);
    let discarded = [YOU, OPPONENT].map(|p| count(&game, p, Zone::Discard));
    assert_eq!(discarded, [1, 1]);

    // 手札が無くても、相手の山札が無くても使える。
    let theirs = side().active(FIGHTER);
    for (hand, foe, expected) in [(vec![], foe(), [0, 1]), (vec![ITEM], theirs, [1, 0])] {
        let mut game = with_ability(text, side().active(USER).hand(hand), foe).build();
        let choice = active_ability(&game);
        game.apply(choice);
        finish(&mut game);
        let discarded = [YOU, OPPONENT].map(|p| count(&game, p, Zone::Discard));
        assert_eq!(discarded, expected);
    }
    let you = side().active(FIGHTER).bench(USER).hand([ITEM]);
    let mut benched = with_ability(text, you, foe()).build();
    let choice = ability_of(benched.bench(YOU, 0).card());
    assert!(!benched.offers(choice));
}

/// 選んだプレイヤーだけが、手札を引き直す。
#[effect_test(
    "自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどし、山札を切る。その後、選ばれたプレイヤーは山札を4枚引く。この特性は、自分の番に1回使える。"
)]
fn the_chosen_player_draws_a_new_hand() {
    let text = "自分または相手のどちらかを選び、選ばれたプレイヤーは、手札をすべて山札にもどし、山札を切る。その後、選ばれたプレイヤーは山札を4枚引く。この特性は、自分の番に1回使える。";
    for (option, expected) in [(0, [4, 6]), (1, [2, 4])] {
        let you = side().active(USER).hand([ITEM; 2]).deck([FIRE; 9]);
        let mut game = with_ability(text, you, foe().hand([ITEM; 6])).build();
        let choice = active_ability(&game);
        game.apply(choice);
        game.choose_option(option);
        assert_main(&mut game, YOU);
        assert_eq!(
            [YOU, OPPONENT].map(|p| count(&game, p, Zone::Hand)),
            expected
        );
    }
}

// --- 場に出したとき、進化させたときの特性 ---

/// 相手は、残りのサイドの枚数だけ引く。使わなくてもよい。
#[effect_test(
    "この特性は、このカードを手札から出して進化させたとき、1回使える。相手は相手自身の手札をすべて山札にもどし、山札を切る。その後、相手は相手自身のサイドの残り枚数ぶん、山札を引く。"
)]
fn evolving_refreshes_the_opponents_hand() {
    let text = "この特性は、このカードを手札から出して進化させたとき、1回使える。相手は相手自身の手札をすべて山札にもどし、山札を切る。その後、相手は相手自身のサイドの残り枚数ぶん、山札を引く。";
    for (used, hand) in [(true, 2), (false, 5)] {
        let you = side().active(PLAIN).hand([USER]);
        let foe = Side::new()
            .active(FIGHTER)
            .prizes([FIRE; 2])
            .hand([ITEM; 5])
            .deck([FIRE; 9]);
        let mut game = scenario(evolving(text), plain_card(), you, foe).build();
        evolve_active(&mut game);
        if used {
            declare(&mut game);
        }
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), hand);
    }
}

/// 「ポケモンEX」だけを選べる。同じ名前のポケモンは選べない。
#[effect_test(
    "この特性は、このカードを手札からベンチに出したとき、1回使える。自分の山札から「ポケモンEX」（「フーパEX」をのぞく）を3枚まで選び、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn playing_to_the_bench_finds_old_ex() {
    let text = "この特性は、このカードを手札からベンチに出したとき、1回使える。自分の山札から「ポケモンEX」（「フーパEX」をのぞく）を3枚まで選び、相手に見せてから、手札に加える。そして山札を切る。";
    let mut hoopa = old_ex(USER, "フーパEX");
    hoopa.abilities.push(ability(text));
    let card = CardData::Pokemon(old_ex(CARD, "ためすEX"));
    let you = side()
        .active(FIGHTER)
        .hand([USER])
        .deck([CARD, USER, PLAIN, CARD]);
    let mut game = scenario(hoopa, card, you, foe()).build();
    put_on_bench(&mut game);
    declare(&mut game);
    assert_eq!(offered(&mut game), [CARD]);
    choose(&mut game, CARD);
    choose(&mut game, CARD);
    finish(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [CARD, CARD]);
}

/// 1 個でもつけ替えたなら、バトル場に出る。
#[effect_test(
    "この特性は、このカードを手札からベンチに出したとき、1回使える。自分の場のポケモンについている基本エネルギーを好きなだけ選び、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。"
)]
fn gathering_energies_brings_the_pokemon_to_the_front() {
    let text = "この特性は、このカードを手札からベンチに出したとき、1回使える。自分の場のポケモンについている基本エネルギーを好きなだけ選び、このポケモンにつけ替える。つけ替えた場合、このポケモンをバトルポケモンと入れ替える。";
    let you = side()
        .active(pokemon(FIGHTER).energies([FIRE, MIST]))
        .bench(pokemon(PLAIN).energies([WATER]))
        .hand([USER]);
    let mut game = with_ability(text, you, foe()).build();
    put_on_bench(&mut game);
    declare(&mut game);
    assert_eq!(offered(&mut game), [FIRE, WATER]);
    choose(&mut game, WATER);
    game.done();
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, YOU), USER);
    assert_eq!(energies(&game, YOU), 1);
}

/// 相手がとったサイドの枚数ぶんをつける。
#[effect_test(
    "この特性は、このカードを手札から出して進化させたとき、1回使える。自分のトラッシュから、相手がすでにとったサイドの枚数ぶんの悪エネルギーを選び、このポケモンにつける。"
)]
fn energies_from_the_discard_match_the_opponents_taken_prizes() {
    let text = "この特性は、このカードを手札から出して進化させたとき、1回使える。自分のトラッシュから、相手がすでにとったサイドの枚数ぶんの悪エネルギーを選び、このポケモンにつける。";
    let foe = Side::new()
        .active(FIGHTER)
        .prizes([FIRE; 4])
        .deck([FIRE; 9]);
    let you = side()
        .active(PLAIN)
        .hand([USER])
        .discard([DARKNESS, FIRE, DARKNESS, DARKNESS]);
    let mut game = scenario(evolving(text), plain_card(), you, foe).build();
    evolve_active(&mut game);
    declare(&mut game);
    finish(&mut game);
    assert_eq!(energies(&game, YOU), 2);
    assert_eq!(count(&game, YOU, Zone::Discard), 2);
}

// --- 続く特性 ---

/// おたがいの場の「アクア団」のポケモンを合わせて、5 匹で使える。
#[effect_test(
    "おたがいの場にいる「アクア団」のポケモンの合計が4匹以下なら、このポケモンはワザが使えない。"
)]
fn an_attack_needs_five_team_members() {
    let text = "おたがいの場にいる「アクア団」のポケモンの合計が4匹以下なら、このポケモンはワザが使えない。";
    for (theirs, usable) in [(1, false), (2, true)] {
        let kyogre = with_ability_of(basic(USER.0, "アクア団のカイオーガEX", 200), text);
        let member = named(CARD, "アクア団のポチエナ");
        let you = side().active(USER).bench(CARD).bench(CARD).bench(PLAIN);
        let foe = (0..theirs).fold(foe(), |foe, _| foe.bench(CARD));
        let mut game = scenario(kyogre, member, you, foe).build();
        assert_eq!(game.offered_attacks() == [0], usable, "相手に {theirs} 匹");
    }
}

/// 名前の書かれたポケモンの無色エネルギーだけがなくなる。
#[effect_test(
    "このポケモンがいるかぎり、自分の「ニョロモ」「ニョロゾ」「ニョロボン」の、ワザに必要な無色エネルギーは、すべてなくなる。"
)]
fn named_pokemon_attack_without_colorless_energies() {
    let text = "このポケモンがいるかぎり、自分の「ニョロモ」「ニョロゾ」「ニョロボン」の、ワザに必要な無色エネルギーは、すべてなくなる。";
    for (name, usable) in [("ニョロボン", true), ("ニョロトノ", false)] {
        let mut friend = basic(CARD.0, name, 200);
        let mut costly = attack(Some((50, None)), "");
        costly.cost = vec![
            EnergyType::Water,
            EnergyType::Colorless,
            EnergyType::Colorless,
        ];
        friend.attacks.push(costly);
        let you = side().active(pokemon(CARD).energies([WATER])).bench(USER);
        let king = with_ability_of(user(), text);
        let others = ["ニョロモ", "ニョロゾ", "ニョロボン"]
            .into_iter()
            .zip(101..);
        let others = others.map(|(name, id)| self::named(CardId(id), name));
        let friend = CardData::Pokemon(friend);
        let mut game = scenario_with(king, friend, others.collect(), you, foe()).build();
        assert_eq!(game.offered_attacks() == [0], usable, "{name}");
    }
}

/// 自分の復元ポケモンだけの弱点がなくなる。
#[effect_test("このポケモンがいるかぎり、自分の復元ポケモン全員の弱点は、すべてなくなる。")]
fn own_restored_pokemon_have_no_weakness() {
    let text = "このポケモンがいるかぎり、自分の復元ポケモン全員の弱点は、すべてなくなる。";
    for (stage, expected) in [(Stage::Restored, 5), (Stage::Basic, 10)] {
        let mut target = basic(CARD.0, "ふくげん", 200);
        target.stage = stage;
        target.weakness = Some(Weakness {
            energy_type: EnergyType::Fire,
            modifier: WeaknessModifier::Times(2),
        });
        let you = side().active(FIGHTER);
        let foe = side().active(CARD).bench(USER).deck([FIRE; 9]);
        let guard = with_ability_of(user(), text);
        let mut game = scenario(guard, CardData::Pokemon(target), you, foe).build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected);
    }
}
