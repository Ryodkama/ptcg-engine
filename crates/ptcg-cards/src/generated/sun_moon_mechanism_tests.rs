//! サン&ムーン期の新しい仕組みを使う効果文（#344）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, DamageMark, DecisionKind, EnergyType, PlayerId, Resistance,
    RetreatCost, SpecialCondition, Stage, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, EVOLVED, FIGHTER, FIRE, GIFTED, GRASS, ITEM, LIGHTNING, MIST, PLAIN, PSYCHIC_ENERGY,
    SUPPORTER, USER, WATER, ability_of, assert_main, basic_energy, bench_counters, choose, count,
    energies, foe, next_own_turn, plain_card, scenario, scenario_with, side,
};
use super::xy_mechanism_tests::{
    attacker, counters, evolves, gifted, max_hp, mine, named, seen, theirs, with_extra,
};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, trainer};

/// 場面ごとに足すカード。
const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const THIRD: CardId = CardId(42);

const RANGER: &str =
    "おたがいのプレイヤーと、おたがいのポケモンにかかっているワザの効果は、すべてなくなる。";
const SWITCH: &str = "自分のバトルポケモンをベンチポケモンと入れ替える。";
const PUSH: &str =
    "相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］";
const PARALYZE_GX: &str =
    "相手のバトルポケモンをマヒにする。［対戦中、自分はGXワザを1回しか使えない。］";

pub(super) fn tagged(mut pokemon: Pokemon, tags: &[CardTag]) -> Pokemon {
    pokemon.tags = CardTags::new(tags.iter().copied()).unwrap();
    pokemon
}

pub(super) fn gx(pokemon: Pokemon) -> Pokemon {
    tagged(pokemon, &[CardTag::Gx, CardTag::RuleBox])
}

pub(super) fn typed(mut pokemon: Pokemon, pokemon_type: EnergyType) -> Pokemon {
    pokemon.pokemon_type = pokemon_type;
    pokemon
}

/// 次のメインの行動まで、どの判断にも最初の選択肢で答える。
pub(super) fn settle(game: &mut Game) {
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
}

/// 手札から何かを出すか使う選択肢があるか。
fn plays_from_hand(game: &mut Game) -> bool {
    let choices = game.decision().choices().to_vec();
    choices.into_iter().any(|choice| {
        !matches!(
            choice,
            Choice::Attack { .. } | Choice::Retreat | Choice::EndTurn
        )
    })
}

fn types(game: &Game, player: PlayerId) -> Vec<EnergyType> {
    seen(game, player, |p| p.stats().unwrap().types().to_vec())
}

/// `tool` をつけた `holder` が、`attacker` の 50 ダメージのワザを受けたときのダメカンの数。
fn guarded(tool: &str, holder: EnergyType, attacker: Pokemon) -> u16 {
    let holder = typed(named(USER, "ためす"), holder);
    let you = mine().active(pokemon(USER).tools([CARD]));
    let foe = theirs().active(attacker.id);
    let tool = trainer(CARD.0, TrainerKind::Tool, tool);
    let extra = vec![CardData::Pokemon(attacker)];
    let mut game = scenario_with(holder, tool, extra, you, foe).build();
    game.end_turn();
    game.use_attack(0);
    counters(&mut game, YOU)
}

/// `text` の特性の [`USER`] が、`attacker` の最初のワザを受けたときのダメカンの数。
fn endured(text: &str, attacker: Pokemon) -> u16 {
    let foe = theirs().active(attacker.id);
    let mut game = with_extra(gifted(text), [attacker], mine().active(USER), foe);
    game.end_turn();
    game.use_attack(0);
    counters(&mut game, YOU)
}

// --- 対戦が終わるまで続く効果 ---

/// ほかのポケモンのワザも、あとの番のワザも強くなる。「ポケモンレンジャー」でなくなる（公式 Q&A の
/// アルセウス&ディアルガ&パルキアGX「オルタージェネシスGX」）。
#[effect_test(
    "この対戦が終わるまで、自分のポケモン全員が使うワザの、相手のバトルポケモンへのダメージはすべて「+30」される。追加で水エネルギーが1個ついているなら、そのワザのダメージで相手のバトルポケモンをきぜつさせた場合、サイドを1枚多くとる。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn an_altered_creation_strengthens_the_whole_side_for_good() {
    let text = "この対戦が終わるまで、自分のポケモン全員が使うワザの、相手のバトルポケモンへのダメージはすべて「+30」される。追加で水エネルギーが1個ついているなら、そのワザのダメージで相手のバトルポケモンをきぜつさせた場合、サイドを1枚多くとる。［対戦中、自分はGXワザを1回しか使えない。］";
    let game = || {
        let you = mine().active(USER).bench(EXTRA).hand([CARD, ITEM]);
        let extra = vec![CardData::Pokemon(named(EXTRA, "なかま"))];
        let ranger = trainer(CARD.0, TrainerKind::Supporter, RANGER);
        let foe = theirs().active(pokemon(FIGHTER));
        let mut game = scenario_with(attacker(None, text), ranger, extra, you, foe).build();
        game.use_attack(0);
        next_own_turn_of(&mut game);
        game
    };
    let mut lasting = game();
    lasting.use_attack(1);
    assert_eq!(counters(&mut lasting, OPPONENT), 8);
    next_own_turn_of(&mut lasting);
    lasting.use_attack(1);
    assert_eq!(counters(&mut lasting, OPPONENT), 16);

    let mut ended = game();
    ended.play(CARD);
    ended.use_attack(1);
    assert_eq!(counters(&mut ended, OPPONENT), 5);
}

/// 相手の番を何もせずに終え、自分の番にもどる。
pub(super) fn next_own_turn_of(game: &mut Game) {
    settle(game);
    game.end_turn();
    assert_main(game, YOU);
}

/// 水エネルギーが追加でついていたときだけ、サイドを 1 枚多くとる。
#[test]
fn an_altered_creation_takes_one_more_prize() {
    let text = "この対戦が終わるまで、自分のポケモン全員が使うワザの、相手のバトルポケモンへのダメージはすべて「+30」される。追加で水エネルギーが1個ついているなら、そのワザのダメージで相手のバトルポケモンをきぜつさせた場合、サイドを1枚多くとる。［対戦中、自分はGXワザを1回しか使えない。］";
    let left = |energy: CardId, target: Side| {
        let you = mine().active(pokemon(USER).energies([energy]));
        let mut user = attacker(None, text);
        user.attacks.push(attack(Some((50, None)), PUSH));
        user.attacks
            .push(attack(None, "相手のバトルポケモンをきぜつさせる。"));
        let foe = target.bench(pokemon(EVOLVED).counters(1));
        let mut game = scenario(user, plain_card(), you, foe).build();
        game.use_attack(0);
        next_own_turn_of(&mut game);
        game
    };
    let taken = |mut game: Game, attack: u8| {
        game.use_attack(attack);
        settle(&mut game);
        6 - count(&game, YOU, Zone::Prizes)
    };
    let weak = || theirs().active(pokemon(FIGHTER).counters(14));
    assert_eq!(taken(left(WATER, weak()), 1), 2);
    assert_eq!(taken(left(FIRE, weak()), 1), 1);
    // きぜつする前にベンチにもどったポケモンや、ワザの効果でのきぜつでは増えない（公式 Q&A）。
    assert_eq!(taken(left(WATER, weak()), 2), 1);
    assert_eq!(taken(left(WATER, weak()), 3), 1);
}

/// 鋼ポケモンだけが守られ、追加のエネルギーがあれば相手のエネルギーもトラッシュする。
#[effect_test(
    "この対戦が終わるまで、自分の鋼ポケモン全員が、相手のポケモンから受けるワザのダメージは、すべて「-30」される。追加でエネルギーが1個ついているなら、相手のバトルポケモンについているエネルギーを、すべてトラッシュする。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_full_metal_wall_guards_metal_pokemon_for_good() {
    let text = "この対戦が終わるまで、自分の鋼ポケモン全員が、相手のポケモンから受けるワザのダメージは、すべて「-30」される。追加でエネルギーが1個ついているなら、相手のバトルポケモンについているエネルギーを、すべてトラッシュする。［対戦中、自分はGXワザを1回しか使えない。］";
    let game = |pokemon_type: EnergyType, energy: &[CardId]| {
        let user = typed(attacker(None, text), pokemon_type);
        let you = mine().active(pokemon(USER).energies(energy.iter().copied()));
        let foe = theirs().active(pokemon(FIGHTER).energies([FIRE, FIRE]));
        let mut game = scenario(user, plain_card(), you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game
    };
    let mut metal = game(EnergyType::Metal, &[]);
    assert_eq!(energies(&metal, OPPONENT), 2);
    metal.use_attack(0);
    assert_eq!(counters(&mut metal, YOU), 2);
    metal.end_turn();
    metal.use_attack(0);
    assert_eq!(counters(&mut metal, YOU), 4);

    let mut fire = game(EnergyType::Fire, &[FIRE]);
    assert_eq!(energies(&fire, OPPONENT), 0);
    fire.use_attack(0);
    assert_eq!(counters(&mut fire, YOU), 5);
}

/// 相手はずっとGXワザが使えない。ほかのポケモンのワザとして選ぶこともできない（公式 Q&A のラティオスGX
/// 「クリアビジョンGX」）。
#[effect_test(
    "この対戦が終わるまで、相手のポケモンはGXワザが使えない。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_clear_vision_stops_gx_attacks_for_good() {
    let text = "この対戦が終わるまで、相手のポケモンはGXワザが使えない。［対戦中、自分はGXワザを1回しか使えない。］";
    let mut rival = named(EXTRA, "あいて");
    let copy = "相手のバトルポケモンが持っているワザを1つ選び、このワザとして使う。";
    rival.attacks.push(attack(Some((100, None)), PARALYZE_GX));
    rival.attacks.push(attack(None, copy));
    let foe = theirs().active(EXTRA);
    let mut game = with_extra(attacker(None, text), [rival], mine().active(USER), foe);
    game.use_attack(0);
    for _ in 0..2 {
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.offered_attacks(), [0, 2]);
        game.end_turn();
        game.end_turn();
    }
    game.use_attack(2);
    let choices = game.decision().choices().to_vec();
    assert_eq!(choices.len(), 1, "{choices:?}");
}

// --- 次の番の効果 ---

/// 相手の手札にある、出せるカードの種類。
fn full_hand() -> [CardId; 5] {
    [ITEM, SUPPORTER, PLAIN, FIRE, EVOLVED]
}

/// 相手は次の番だけ、手札から何も出せない。
#[effect_test(
    "次の相手の番、相手は手札からカードを出して使えない。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_heavy_rock_stops_every_card_in_the_hand() {
    let text = "次の相手の番、相手は手札からカードを出して使えない。［対戦中、自分はGXワザを1回しか使えない。］";
    let foe = theirs().active(FIGHTER).bench(PLAIN).hand(full_hand());
    let user = attacker(None, text);
    let mut game = scenario(user, plain_card(), mine().active(USER), foe).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert!(!plays_from_hand(&mut game));
    assert_eq!(game.offered_attacks(), [0]);
    game.end_turn();
    game.end_turn();
    assert!(plays_from_hand(&mut game));
}

/// 超エネルギーが追加でついているときだけ、おたがいに引く。
#[effect_test(
    "次の相手の番、相手は手札からカードを出して使えない。追加で超エネルギーが1個ついているなら、おたがいのプレイヤーは、それぞれの手札が7枚になるように、山札を引く。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_horror_house_fills_both_hands() {
    let text = "次の相手の番、相手は手札からカードを出して使えない。追加で超エネルギーが1個ついているなら、おたがいのプレイヤーは、それぞれの手札が7枚になるように、山札を引く。［対戦中、自分はGXワザを1回しか使えない。］";
    for (energy, hands) in [(PSYCHIC_ENERGY, [7, 8]), (FIRE, [0, 6])] {
        let you = mine().active(pokemon(USER).energies([energy]));
        let foe = theirs().active(FIGHTER).hand(full_hand());
        let mut game = scenario(attacker(None, text), plain_card(), you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert!(!plays_from_hand(&mut game));
        assert_eq!(count(&game, YOU, Zone::Hand), hands[0]);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), hands[1]);
    }
}

const HEAVY_ROCK: &str = "次の相手の番、相手は手札からカードを出して使えない。［対戦中、自分はGXワザを1回しか使えない。］";

/// 手札のエネルギーをつける特性も使えない。トラッシュからつける特性は使える（公式 Q&A のゲンガー&ミミッキュGX
/// 「ホラーハウスGX」）。
#[test]
fn a_blocked_hand_cannot_feed_an_ability() {
    let from_hand = [
        "自分の番に何回でも使える。自分の手札から水エネルギーを1枚選び、ベンチの水ポケモンにつける。",
        "自分の番に何回でも使える。自分の手札から草エネルギーを1枚選び、自分のポケモン（「ルールを持つポケモン」をのぞく）につける。",
        "自分の番に1回使える。自分の手札にあるフェアリーエネルギーを1枚、自分のポケモンにつける。",
        "自分の番に1回使える。自分の手札から水エネルギーと雷エネルギーをそれぞれ1枚まで選び、自分のポケモンに好きなようにつける。",
    ];
    let from_discard = "自分の番に何回でも使える。自分のトラッシュから「基本超エネルギー」を1枚選び、自分の超ポケモンにつける。その後、つけたポケモンにダメカンを2個のせる。（きぜつするポケモンに、この特性は使えない。）";
    let offers = |text: &str, attack_index: u8| {
        let mut holder = typed(named(EXTRA, "つけるポケモン"), EnergyType::Water);
        holder.abilities.push(ability(text));
        let fairy = basic_energy(THIRD, "フェアリー", EnergyType::Fairy);
        let psychic = CardData::Pokemon(typed(named(OTHER, "ちょう"), EnergyType::Psychic));
        let extra = vec![CardData::Pokemon(holder), fairy, psychic];
        let hand = [WATER, GRASS, THIRD, LIGHTNING];
        let foe = theirs().active(EXTRA).bench(EXTRA).bench(OTHER);
        let foe = foe.hand(hand).discard([PSYCHIC_ENERGY]);
        let user = attacker(None, HEAVY_ROCK);
        let mut game = scenario_with(user, plain_card(), extra, mine().active(USER), foe).build();
        game.use_attack(attack_index);
        assert_main(&mut game, OPPONENT);
        let ability = ability_of(game.active(OPPONENT).card());
        game.offers(ability)
    };
    for text in from_hand {
        assert!(offers(text, 1), "{text}");
        assert!(!offers(text, 0), "{text}");
    }
    assert!(offers(from_discard, 0));
}

/// 手札から出せず、1 枚もつかなければ、回復もしない。
#[test]
fn energies_stuck_in_the_hand_do_not_heal() {
    let texts = [
        "のぞむなら、自分の手札にある水エネルギーを3枚まで、自分のポケモンに好きなようにつける。その後、つけたポケモンのHPを、それぞれつけた枚数×50ダメージぶん回復する。",
        "のぞむなら、自分の手札から基本エネルギーを2枚まで選び、ベンチポケモンに好きなようにつける。その後、つけたポケモンのHPをすべて回復する。",
    ];
    for text in texts {
        for (attack_index, free) in [(0, false), (1, true)] {
            let mut healer = named(EXTRA, "つけるポケモン");
            healer.attacks.push(attack(Some((50, None)), text));
            let hurt = |id| pokemon(id).counters(4);
            let foe = theirs().active(hurt(EXTRA)).bench(hurt(PLAIN));
            let foe = foe.hand([WATER, WATER]);
            let user = attacker(None, HEAVY_ROCK);
            let mut game = with_extra(user, [healer], mine().active(USER), foe);
            game.use_attack(attack_index);
            let before = counters(&mut game, OPPONENT);
            game.use_attack(1);
            while game.waiting() != (YOU, DecisionKind::MainAction) {
                let choices = game.decision().choices().to_vec();
                let pick = choices
                    .iter()
                    .find(|choice| !matches!(choice, Choice::Done));
                game.apply(*pick.unwrap_or(&choices[0]));
            }
            let left = counters(&mut game, OPPONENT) + bench_counters(&game, OPPONENT, 0);
            let attached = energies(&game, OPPONENT) + game.bench(OPPONENT, 0).energies().len();
            assert_eq!(attached, if free { 2 } else { 0 }, "{text}");
            assert_eq!(left == before + 4, !free, "{text}");
        }
    }
}

#[effect_test("次の相手の番、相手は手札から特性を持つポケモンを場に出せない。")]
fn a_chime_keeps_abilities_out_of_play() {
    let text = "次の相手の番、相手は手札から特性を持つポケモンを場に出せない。";
    let foe = theirs().active(FIGHTER).hand([GIFTED, PLAIN]);
    let user = attacker(None, text);
    let mut game = scenario(user, plain_card(), mine().active(USER), foe).build();
    game.use_attack(0);
    let [gifted, plain] = [GIFTED, PLAIN].map(|id| Choice::PlayBasic {
        card: game.in_hand(OPPONENT, id),
    });
    assert!(!game.offers(gifted));
    assert!(game.offers(plain));
    game.end_turn();
    game.end_turn();
    assert!(game.offers(gifted));
}

/// 新しく場に出したポケモンも使えない。
#[effect_test("次の自分の番、自分のポケモン全員はワザが使えない。（新しく出したポケモンも含む。）")]
fn a_giant_shake_tires_the_whole_side() {
    let text = "次の自分の番、自分のポケモン全員はワザが使えない。（新しく出したポケモンも含む。）";
    let you = mine().active(USER).hand([CARD, EXTRA]);
    let card = trainer(CARD.0, TrainerKind::Item, SWITCH);
    let extra = vec![CardData::Pokemon(named(EXTRA, "なかま"))];
    let user = attacker(Some(50), text);
    let mut game = scenario_with(user, card, extra, you, foe()).build();
    game.use_attack(0);
    next_own_turn_of(&mut game);
    assert!(game.offered_attacks().is_empty());
    let card = game.in_hand(YOU, EXTRA);
    game.apply(Choice::PlayBasic { card });
    game.play(CARD);
    settle(&mut game);
    assert!(game.offered_attacks().is_empty());
    next_own_turn(&mut game);
    assert_eq!(game.offered_attacks(), [0]);
}

/// 手札からエネルギーをつけられるだけつける。つけた枚数を返す。
fn attach_all(game: &mut Game) -> usize {
    let to = game.active(YOU).card();
    for attached in 0.. {
        let choices = game.decision().choices().to_vec();
        let attach = choices
            .into_iter()
            .find(|choice| matches!(choice, Choice::Attach { to: target, .. } if *target == to));
        let Some(attach) = attach else {
            return attached;
        };
        game.apply(attach);
    }
    unreachable!()
}

/// 特殊エネルギーもつけられる。次の番だけ（公式 Q&A のハクリュー「りゅうのいのり」）。
#[effect_test("次の自分の番、自分は、手札からエネルギーを何枚でもポケモンにつけられる。")]
fn a_prayer_allows_any_number_of_energies() {
    let text = "次の自分の番、自分は、手札からエネルギーを何枚でもポケモンにつけられる。";
    let hand = [FIRE, WATER, MIST];
    let you = mine().active(USER).hand(hand);
    let mut game = scenario(attacker(None, text), plain_card(), you, foe()).build();
    game.use_attack(0);
    next_own_turn_of(&mut game);
    // 番の初めに引いた 1 枚もつけられる。
    assert_eq!(attach_all(&mut game), 4);

    let you = mine().active(USER).hand(hand);
    let mut late = scenario(attacker(None, text), plain_card(), you, foe()).build();
    late.use_attack(0);
    next_own_turn_of(&mut late);
    next_own_turn(&mut late);
    assert_eq!(attach_all(&mut late), 1);
}

#[effect_test(
    "次の自分の番、草または炎ポケモンが使うワザに必要なエネルギーは、すべてなくなる。（新しく出したポケモンも含む。）"
)]
fn a_sun_power_frees_grass_and_fire_attacks() {
    let text = "次の自分の番、草または炎ポケモンが使うワザに必要なエネルギーは、すべてなくなる。（新しく出したポケモンも含む。）";
    let usable = |pokemon_type: EnergyType| {
        let mut user = typed(attacker(None, text), pokemon_type);
        user.attacks[1].cost = vec![EnergyType::Water; 3];
        let you = mine().active(USER);
        let mut game = scenario(user, plain_card(), you, foe()).build();
        assert_eq!(game.offered_attacks(), [0]);
        game.use_attack(0);
        next_own_turn_of(&mut game);
        let next = game.offered_attacks();
        next_own_turn(&mut game);
        assert_eq!(game.offered_attacks(), [0]);
        next.contains(&1)
    };
    assert!(usable(EnergyType::Grass));
    assert!(usable(EnergyType::Fire));
    assert!(!usable(EnergyType::Water));
}

// --- 条件で変わる、ワザを使うためのエネルギー ---

/// コストが炎エネルギー 3 個の `text` のワザ。
fn costly(text: &str) -> Pokemon {
    let mut user = attacker(Some(160), text);
    user.attacks[0].cost = vec![EnergyType::Fire; 3];
    user
}

#[effect_test("このワザは、おたがいのサイドの残り枚数の合計が6枚なら、鋼エネルギー1個で使える。")]
fn a_moon_raker_is_cheap_when_six_prizes_are_left() {
    let text = "このワザは、おたがいのサイドの残り枚数の合計が6枚なら、鋼エネルギー1個で使える。";
    let usable = |yours: usize, theirs_: usize, energy: CardId| {
        let prizes = |count: usize| Side::new().deck([FIRE; 9]).prizes(vec![FIRE; count]);
        let you = prizes(yours).active(pokemon(USER).energies([energy]));
        let foe = prizes(theirs_).active(FIGHTER);
        let extra = vec![basic_energy(EXTRA, "鋼", EnergyType::Metal)];
        let mut game = scenario_with(costly(text), plain_card(), extra, you, foe).build();
        game.offered_attacks().contains(&0)
    };
    assert!(usable(2, 4, EXTRA));
    assert!(usable(5, 1, EXTRA));
    assert!(!usable(2, 4, FIRE));
    assert!(!usable(2, 3, EXTRA));
    assert!(!usable(3, 4, EXTRA));
}

#[effect_test("このワザは、相手の場に「ウルトラビースト」がいるなら、無色エネルギー1個で使える。")]
fn a_nature_wave_is_cheap_against_ultra_beasts() {
    let text = "このワザは、相手の場に「ウルトラビースト」がいるなら、無色エネルギー1個で使える。";
    let usable = |foe: Side, energies: &[CardId]| {
        let beast = tagged(named(EXTRA, "ビースト"), &[CardTag::UltraBeast]);
        let you = mine().active(pokemon(USER).energies(energies.iter().copied()));
        let mut game = with_extra(costly(text), [beast], you, foe);
        game.offered_attacks().contains(&0)
    };
    let beast = || theirs().active(FIGHTER).bench(EXTRA);
    assert!(usable(beast(), &[WATER]));
    assert!(!usable(beast(), &[]));
    assert!(!usable(theirs().active(FIGHTER), &[WATER]));
}

#[effect_test(
    "このワザは、自分の手札が1枚もないなら、このワザに必要なエネルギーがこのポケモンについていなくても、使える。"
)]
fn an_empty_hand_makes_an_attack_free() {
    let text = "このワザは、自分の手札が1枚もないなら、このワザに必要なエネルギーがこのポケモンについていなくても、使える。";
    let usable = |hand: &[CardId]| {
        let you = mine().active(USER).hand(hand.iter().copied());
        let mut game = scenario(costly(text), plain_card(), you, foe()).build();
        game.offered_attacks().contains(&0)
    };
    assert!(usable(&[]));
    assert!(!usable(&[FIRE]));
}

/// 前の自分の番に「エビワラー」が使っていれば、入れ替わった「サワムラー」が使える。
#[effect_test(
    "このワザは、前の自分の番に「エビワラー」が「ヒット&アウェー」を使っていなければ使えない。相手のベンチポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_combo_follows_the_partners_attack() {
    let text = "このワザは、前の自分の番に「エビワラー」が「ヒット&アウェー」を使っていなければ使えない。相手のベンチポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let usable = |name: &str| {
        let mut partner = named(EXTRA, "エビワラー");
        partner.attacks[0].name = name.to_owned();
        let mut user = attacker(None, text);
        user.name = "サワムラー".to_owned();
        let you = mine().active(EXTRA).bench(USER).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Item, SWITCH);
        let extra = vec![CardData::Pokemon(partner)];
        let foe = foe().bench(EVOLVED);
        let mut game = scenario_with(user, card, extra, you, foe).build();
        game.use_attack(0);
        next_own_turn_of(&mut game);
        game.play(CARD);
        settle(&mut game);
        let usable = game.offered_attacks().contains(&0);
        if usable {
            game.use_attack(0);
            settle(&mut game);
            assert_eq!(bench_counters(&game, OPPONENT, 0), 9);
        }
        usable
    };
    assert!(usable("ヒット&アウェー"));
    assert!(!usable("ほかのワザ"));
}

#[effect_test(
    "このワザは、相手のバトルポケモンが特殊状態なら、使える。相手のベンチポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_powder_needs_a_special_condition() {
    let text = "このワザは、相手のバトルポケモンが特殊状態なら、使える。相手のベンチポケモン1匹に、90ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for condition in [None, Some(SpecialCondition::Poisoned)] {
        let target = pokemon(FIGHTER);
        let target = match condition {
            Some(condition) => target.condition(condition),
            None => target,
        };
        let foe = theirs().active(target).bench(EVOLVED);
        let you = mine().active(USER);
        let mut game = scenario(attacker(None, text), plain_card(), you, foe).build();
        assert_eq!(game.offered_attacks().contains(&0), condition.is_some());
    }
}

// --- ほかのカードのワザ ---

/// ほかのカードから使えるワザの、カードの ID。昇順。
pub(super) fn lent(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let mut ids: Vec<CardId> = choices
        .into_iter()
        .filter_map(|choice| {
            if let Choice::AttackOf { card, .. } = choice {
                Some(game.id_of(card))
            } else {
                None
            }
        })
        .collect();
    ids.sort();
    ids
}

/// 名前の違うたねポケモンの、GXワザも使える。進化ポケモンのワザは使えない（公式 Q&A のマーシャドーGX
/// 「シャドーハント」）。
#[effect_test(
    "このポケモンは、自分のトラッシュにあるたねポケモンが持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］"
)]
fn a_shadow_uses_the_attacks_of_discarded_basics() {
    let text = "このポケモンは、自分のトラッシュにあるたねポケモンが持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］";
    let mut rule = gx(named(EXTRA, "ルールGX"));
    rule.attacks = vec![attack(Some((100, None)), PARALYZE_GX)];
    let stage1 = evolves(named(OTHER, "しんかした"), Stage::Stage1, "ふつう");
    let you = mine().active(USER).bench(FIGHTER);
    let you = you.discard([EXTRA, OTHER, FIGHTER, FIRE]);
    let mut game = with_extra(gifted(text), [rule, stage1], you, foe());
    assert_eq!(lent(&mut game), [FIGHTER, EXTRA]);
    let choices = game.decision().choices().to_vec();
    let gx = choices.into_iter().find(
        |choice| matches!(choice, Choice::AttackOf { card, .. } if game.id_of(*card) == EXTRA),
    );
    game.apply(gx.unwrap());
    assert_eq!(counters(&mut game, OPPONENT), 10);
    assert!(game.state().observe(YOU).player(YOU).gx_attack_used());
}

/// 進化ポケモンのワザも使える。バトル場や相手のポケモンのワザは使えない。
#[effect_test(
    "このポケモンは、自分のベンチまたはトラッシュにある「ポケモンGX・EX」が持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］"
)]
fn a_perfect_pokemon_uses_the_attacks_of_gx_and_ex() {
    let text = "このポケモンは、自分のベンチまたはトラッシュにある「ポケモンGX・EX」が持っているワザを、すべて使える。［ワザを使うためのエネルギーは必要。］";
    let stage2 = gx(evolves(named(EXTRA, "しんかGX"), Stage::Stage2, "しんか"));
    let old = tagged(
        named(OTHER, "むかしEX"),
        &[CardTag::OldEx, CardTag::RuleBox],
    );
    let plain = named(THIRD, "ルールなし");
    let you = mine().active(USER).bench(OTHER).bench(THIRD);
    let foe = theirs().active(OTHER);
    let mut game = with_extra(
        gx(gifted(text)),
        [stage2, old, plain],
        you.discard([EXTRA, THIRD]),
        foe,
    );
    assert_eq!(lent(&mut game), [EXTRA, OTHER]);
}

// --- 受けるダメージ ---

/// 2 つのタイプの 1 つが炎でも、軽くならない（公式 Q&A のキテルグマ「もふもふ」）。
#[effect_test(
    "このポケモンが、相手のポケモン（炎ポケモンをのぞく）から受けるワザのダメージは「-30」される。"
)]
fn fluff_does_not_help_against_fire() {
    let text = "このポケモンが、相手のポケモン（炎ポケモンをのぞく）から受けるワザのダメージは「-30」される。";
    let water = typed(named(EXTRA, "みず"), EnergyType::Water);
    let mut both = water.clone();
    both.second_type = Some(EnergyType::Fire);
    assert_eq!(endured(text, water), 2);
    assert_eq!(endured(text, named(EXTRA, "ほのお")), 5);
    assert_eq!(endured(text, both), 5);
}

/// ベンチにいるときは働かず、ほかのワザは防がない。
#[effect_test(
    "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うGXワザのダメージや効果を受けない。"
)]
fn a_barrier_stops_gx_attacks_for_the_whole_side() {
    let text = "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うGXワザのダメージや効果を受けない。";
    let hit = |you: Side, attack_index: u8| {
        let mut rival = gx(named(EXTRA, "あいてGX"));
        rival.attacks.push(attack(Some((100, None)), PARALYZE_GX));
        let mut game = with_extra(gifted(text), [rival], you, theirs().active(EXTRA));
        game.end_turn();
        game.use_attack(attack_index);
        let counters = counters(&mut game, YOU);
        (counters, game.active(YOU).conditions().is_empty())
    };
    let front = || mine().active(USER);
    assert_eq!(hit(front(), 1), (0, true));
    assert_eq!(hit(front(), 0), (5, true));
    let back = mine().active(FIGHTER).bench(USER);
    assert_eq!(hit(back, 1), (10, false));
}

const CLEAR_VISION: &str = "この対戦が終わるまで、相手のポケモンはGXワザが使えない。［対戦中、自分はGXワザを1回しか使えない。］";
const BARRIER: &str = "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手のポケモンが使うGXワザのダメージや効果を受けない。";

/// [`CLEAR_VISION`] を使った GX の相手の番。`guard` の特性の [`EXTRA`] と、特性の無い [`OTHER`] がどちらも GX ワザを持つ。
fn after_a_clear_vision(guard: &str, foe: Side) -> Game {
    let rival = |id, name| {
        let mut rival = gx(named(id, name));
        rival.attacks.push(attack(Some((100, None)), PARALYZE_GX));
        rival
    };
    let mut guarded = rival(EXTRA, "まもるGX");
    guarded.abilities.push(ability(guard));
    let extra = vec![
        CardData::Pokemon(guarded),
        CardData::Pokemon(rival(OTHER, "ふつうGX")),
    ];
    let switch = trainer(CARD.0, TrainerKind::Item, SWITCH);
    let user = gx(attacker(None, CLEAR_VISION));
    let mut game = scenario_with(user, switch, extra, mine().active(USER), foe).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    game
}

/// 今のバトルポケモンが GX ワザを使えるか。
fn uses_gx(game: &mut Game) -> bool {
    game.offered_attacks().contains(&1)
}

fn switch_to(game: &mut Game, id: CardId) {
    game.play(CARD);
    choose(game, id);
    assert_main(game, OPPONENT);
}

/// 守るポケモンがバトル場をはなれると、防いでいた効果を受け始め、もどっても続く。守られている間に出したポケモンも
/// 同じ。保存してもどしても変わらない。
#[test]
fn a_barrier_only_delays_a_clear_vision() {
    let foe = theirs()
        .active(EXTRA)
        .bench(EXTRA)
        .hand([OTHER, CARD, CARD, CARD]);
    let mut game = after_a_clear_vision(BARRIER, foe);
    assert!(uses_gx(&mut game));
    let card = game.in_hand(OPPONENT, OTHER);
    game.apply(Choice::PlayBasic { card });
    // 守るポケモンどうしの入れ替えでは、守りが続く。
    switch_to(&mut game, EXTRA);
    assert!(uses_gx(&mut game));
    for viewer in [YOU, OPPONENT] {
        let view = game.state().observe(viewer);
        let effect = &view.player(OPPONENT).effects()[0];
        assert!(effect.by_gx_attack());
        assert_eq!(effect.sheltered().len(), 3);
    }
    switch_to(&mut game, OTHER);
    assert!(!uses_gx(&mut game));
    switch_to(&mut game, EXTRA);
    assert!(!uses_gx(&mut game));
}

/// 自分だけを守るポケモンは、あとから出しても受けない（公式 Q&A のケルディオGX「ホーリーハート」とラティオスGX
/// 「クリアビジョンGX」）。
#[test]
fn a_holy_heart_ignores_a_clear_vision_at_any_time() {
    let guard = "このポケモンは、相手の「ポケモンGX・EX」からワザのダメージや効果を受けない。";
    let foe = theirs()
        .active(EXTRA)
        .bench(OTHER)
        .hand([EXTRA, CARD, CARD]);
    let mut game = after_a_clear_vision(guard, foe);
    assert!(uses_gx(&mut game));
    let card = game.in_hand(OPPONENT, EXTRA);
    game.apply(Choice::PlayBasic { card });
    switch_to(&mut game, OTHER);
    assert!(!uses_gx(&mut game));
    game.play(CARD);
    game.choose(card);
    assert_main(&mut game, OPPONENT);
    assert!(uses_gx(&mut game));
}

/// ちょうど `damage` のワザを受けたときのダメカンの数。
fn hit_for(text: &str, damage: u16) -> u16 {
    let mut rival = named(EXTRA, "あいて");
    rival.attacks[0] = attack(Some((damage, None)), "");
    let mut user = gifted(text);
    user.hp = ptcg_engine::Hp(300);
    let foe = theirs().active(EXTRA);
    let mut game = with_extra(user, [rival], mine().active(USER), foe);
    game.end_turn();
    game.use_attack(0);
    counters(&mut game, YOU)
}

#[effect_test(
    "このポケモンは、相手のポケモンから「20・40・60・80・100・120・140・160・180・200・220・240・260」のワザのダメージを受けない。"
)]
fn a_pearl_barrier_stops_even_damage() {
    let text = "このポケモンは、相手のポケモンから「20・40・60・80・100・120・140・160・180・200・220・240・260」のワザのダメージを受けない。";
    for (damage, dealt) in [(10, 1), (20, 0), (50, 5), (120, 0), (260, 0), (280, 28)] {
        assert_eq!(hit_for(text, damage), dealt, "{damage}");
    }
}

#[effect_test(
    "このポケモンは、相手のポケモンから「10・30・50・70・90・110・130・150・170・190・210・230・250」のワザのダメージを受けない。"
)]
fn a_barrier_stops_odd_damage() {
    let text = "このポケモンは、相手のポケモンから「10・30・50・70・90・110・130・150・170・190・210・230・250」のワザのダメージを受けない。";
    for (damage, dealt) in [(10, 0), (20, 2), (130, 0), (250, 0), (270, 27)] {
        assert_eq!(hit_for(text, damage), dealt, "{damage}");
    }
}

/// 「レジロックEX」では働かない（公式 Q&A）。
#[effect_test(
    "自分の場に「レジロック」がいるなら、このポケモンは、相手の2進化ポケモンからワザのダメージや効果を受けない。"
)]
fn a_partner_guards_against_stage_2_pokemon() {
    let text = "自分の場に「レジロック」がいるなら、このポケモンは、相手の2進化ポケモンからワザのダメージや効果を受けない。";
    let hit = |partner: CardId, stage: Stage| {
        let rival = if stage == Stage::Basic {
            named(THIRD, "あいて")
        } else {
            evolves(named(THIRD, "あいて"), stage, "ふつう")
        };
        let extra = [
            named(EXTRA, "レジロック"),
            named(OTHER, "レジロックEX"),
            rival,
        ];
        let you = mine().active(USER).bench(partner);
        let mut game = with_extra(gifted(text), extra, you, theirs().active(THIRD));
        game.end_turn();
        game.use_attack(0);
        counters(&mut game, YOU)
    };
    assert_eq!(hit(EXTRA, Stage::Stage2), 0);
    assert_eq!(hit(EXTRA, Stage::Stage1), 5);
    assert_eq!(hit(EXTRA, Stage::Basic), 5);
    assert_eq!(hit(OTHER, Stage::Stage2), 5);
}

/// 何枚ついていても 20（公式 Q&A のコモルー「エナジーガード」）。特殊エネルギーでは働かない。
#[effect_test(
    "このポケモンに基本エネルギーがついているなら、このポケモンが受けるワザのダメージは「-20」される。"
)]
fn a_basic_energy_reduces_the_damage() {
    let text = "このポケモンに基本エネルギーがついているなら、このポケモンが受けるワザのダメージは「-20」される。";
    let hit = |energies: &[CardId]| {
        let you = mine().active(pokemon(USER).energies(energies.iter().copied()));
        let mut game = with_extra(gifted(text), [], you, foe());
        game.end_turn();
        game.use_attack(0);
        counters(&mut game, YOU)
    };
    assert_eq!(hit(&[]), 5);
    assert_eq!(hit(&[MIST]), 5);
    assert_eq!(hit(&[FIRE, WATER]), 3);
}

/// 数はダメージを計算するときに比べる。
#[effect_test(
    "自分の場のポケモンの数が、相手と同じか少ないなら、このポケモンが使うワザのダメージは「+60」され、このポケモンが受けるワザのダメージは「-30」される。"
)]
fn a_smaller_side_is_stronger() {
    let text = "自分の場のポケモンの数が、相手と同じか少ないなら、このポケモンが使うワザのダメージは「+60」され、このポケモンが受けるワザのダメージは「-30」される。";
    let hit = |yours: usize, theirs_: usize| {
        let full = |side: Side, count: usize| (0..count).fold(side, |s, _| s.bench(PLAIN));
        let you = full(mine().active(USER), yours);
        let foe = full(theirs().active(FIGHTER), theirs_);
        let mut game = with_extra(gifted(text), [], you, foe);
        game.use_attack(0);
        let dealt = counters(&mut game, OPPONENT);
        game.use_attack(0);
        (dealt, counters(&mut game, YOU))
    };
    assert_eq!(hit(1, 1), (11, 2));
    assert_eq!(hit(0, 1), (11, 2));
    assert_eq!(hit(2, 1), (5, 5));
}

/// 抵抗力のタイプは変わらず、引く量だけが変わる。抵抗力の無いポケモンには何もしない。
#[effect_test("このポケモンがいるかぎり、自分の鋼ポケモン全員の抵抗力は、すべて「-40」になる。")]
fn a_key_ring_deepens_the_resistance() {
    let metal = "このポケモンがいるかぎり、自分の鋼ポケモン全員の抵抗力は、すべて「-40」になる。";
    let fairy =
        "このポケモンがいるかぎり、自分のフェアリーポケモン全員の抵抗力は、すべて「-40」になる。";
    let hit = |text: &str, pokemon_type: EnergyType, resistance: Option<EnergyType>| {
        let mut target = typed(named(EXTRA, "うける"), pokemon_type);
        target.resistance = resistance.map(|energy_type| Resistance {
            energy_type,
            minus: 20,
        });
        let you = mine().active(EXTRA).bench(USER);
        let mut game = with_extra(gifted(text), [target], you, foe());
        game.end_turn();
        game.use_attack(0);
        counters(&mut game, YOU)
    };
    use EnergyType::{Fairy, Fire, Metal, Water};
    assert_eq!(hit(metal, Metal, Some(Fire)), 1);
    assert_eq!(hit(metal, Metal, Some(Water)), 5);
    assert_eq!(hit(metal, Metal, None), 5);
    assert_eq!(hit(metal, Water, Some(Fire)), 3);
    assert_eq!(hit(fairy, Fairy, Some(Fire)), 1);
    assert_eq!(hit(fairy, Metal, Some(Fire)), 3);
}

// --- ワザが使えない ---

#[effect_test(
    "自分のベンチに「レジロック」「レジアイス」「レジスチル」がいないなら、このポケモンはワザが使えない。"
)]
fn a_seal_needs_all_three_golems() {
    let text = "自分のベンチに「レジロック」「レジアイス」「レジスチル」がいないなら、このポケモンはワザが使えない。";
    let usable = |bench: &[CardId]| {
        let extra = [
            named(EXTRA, "レジロック"),
            named(OTHER, "レジアイス"),
            named(THIRD, "レジスチル"),
        ];
        let you = bench.iter().fold(mine().active(USER), |s, &id| s.bench(id));
        !with_extra(gifted(text), extra, you, foe())
            .offered_attacks()
            .is_empty()
    };
    assert!(usable(&[EXTRA, OTHER, THIRD]));
    assert!(!usable(&[EXTRA, OTHER]));
    assert!(!usable(&[OTHER, THIRD]));
    assert!(!usable(&[EXTRA, THIRD, THIRD]));
}

#[effect_test("このポケモンは、相手のサイドの残り枚数が2枚以下でなければ、ワザが使えない。")]
fn an_ultra_burst_waits_for_the_last_prizes() {
    let text = "このポケモンは、相手のサイドの残り枚数が2枚以下でなければ、ワザが使えない。";
    let usable = |left: usize| {
        let foe = Side::new().active(FIGHTER).deck([FIRE; 9]);
        let foe = foe.prizes(vec![FIRE; left]);
        !with_extra(gifted(text), [], mine().active(USER), foe)
            .offered_attacks()
            .is_empty()
    };
    assert!(usable(1));
    assert!(usable(2));
    assert!(!usable(3));
}

// --- にげるためのエネルギー ---

/// 後攻のプレイヤーの最初の番にも働き、その次の番には働かない。
#[effect_test("最初の自分の番、このポケモンのにげるためのエネルギーは、すべてなくなる。")]
fn a_first_turn_retreat_is_free() {
    let text = "最初の自分の番、このポケモンのにげるためのエネルギーは、すべてなくなる。";
    let you = || mine().active(USER).bench(PLAIN);
    let foe = theirs().active(USER).bench(PLAIN);
    let mut game = scenario(gifted(text), plain_card(), you(), foe)
        .turn(1)
        .build();
    let costs_of = |costs: [u8; 2]| costs.map(|cost| Some(RetreatCost(cost)));
    let costs = |game: &mut Game| {
        let can = game.offers(Choice::Retreat);
        let cost = |player| seen(game, player, |p| p.stats().unwrap().retreat_cost());
        (can, [YOU, OPPONENT].map(cost))
    };
    assert_eq!(costs(&mut game), (true, costs_of([0, 1])));
    game.end_turn();
    assert_eq!(costs(&mut game), (true, costs_of([1, 0])));
    game.end_turn();
    assert_eq!(costs(&mut game), (false, costs_of([1, 1])));
}

// --- 「イーブイ」から進化する「ポケモンGX」 ---

/// 「イーブイ」から進化した「ポケモンGX」（[`EXTRA`]）と、ルールの無い進化（[`OTHER`]）。
fn eevee_family() -> [Pokemon; 2] {
    let next = |id, name| {
        let mut next = evolves(named(id, name), Stage::Stage1, "イーブイ");
        next.attacks[0].cost = vec![EnergyType::Colorless; 2];
        next
    };
    [gx(next(EXTRA, "しんかGX")), next(OTHER, "しんか")]
}

/// `active` がバトル場、`text` の特性のポケモンが 2 匹ベンチにいる場面。
fn cheered(text: &str, active: CardId) -> Game {
    let [gx, plain] = eevee_family();
    let eevee = named(THIRD, "イーブイ");
    let you = mine().active(pokemon(active).energies([FIRE]));
    let you = you.bench(USER).bench(USER);
    with_extra(gifted(text), [gx, plain, eevee], you, foe())
}

/// 2 匹いても 1 個ぶんだけ。
#[effect_test(
    "このポケモンがいるかぎり、自分の場の「イーブイ」から進化する「ポケモンGX」が使うワザに必要なエネルギーは、それぞれ無色エネルギー1個ぶん少なくなる。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn a_thunder_cheer_lowers_the_cost_once() {
    let text = "このポケモンがいるかぎり、自分の場の「イーブイ」から進化する「ポケモンGX」が使うワザに必要なエネルギーは、それぞれ無色エネルギー1個ぶん少なくなる。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    let cost = |active| {
        let mut game = cheered(text, active);
        let usable = !game.offered_attacks().is_empty();
        let costs = seen(&game, YOU, |p| p.stats().unwrap().attack_costs().to_vec());
        (usable, costs[0])
    };
    assert_eq!(cost(EXTRA), (true, 1));
    assert_eq!(cost(OTHER), (false, 2));
}

#[effect_test(
    "このポケモンがいるかぎり、自分の場の「イーブイ」から進化する「ポケモンGX」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn a_fire_cheer_adds_damage_once() {
    let text = "このポケモンがいるかぎり、自分の場の「イーブイ」から進化する「ポケモンGX」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    let dealt = |active| {
        let [mut gx, mut plain] = eevee_family();
        gx.attacks[0].cost.clear();
        plain.attacks[0].cost.clear();
        let extra = [gx, plain, named(THIRD, "イーブイ")];
        let you = mine().active(active).bench(USER).bench(USER);
        let mut game = with_extra(gifted(text), extra, you, foe());
        game.use_attack(0);
        counters(&mut game, OPPONENT)
    };
    assert_eq!(dealt(EXTRA), 8);
    assert_eq!(dealt(OTHER), 5);
}

#[effect_test(
    "このポケモンがいるかぎり、自分の場の「イーブイ」から進化する「ポケモンGX」全員の最大HPは、それぞれ「60」大きくなる。この効果は、この特性を持つポケモンが何匹いても、重ならない。"
)]
fn a_water_cheer_adds_hp_once() {
    let text = "このポケモンがいるかぎり、自分の場の「イーブイ」から進化する「ポケモンGX」全員の最大HPは、それぞれ「60」大きくなる。この効果は、この特性を持つポケモンが何匹いても、重ならない。";
    let hp = |active| seen(&cheered(text, active), YOU, max_hp);
    assert_eq!(hp(EXTRA), 260);
    assert_eq!(hp(OTHER), 200);
}

// --- タイプ ---

/// `text` の特性のポケモンに、`name` の特殊エネルギーがついているときのタイプ。
fn types_with(text: &str, name: &str) -> Vec<EnergyType> {
    let energy = |id: CardId, name: &str| {
        CardData::SpecialEnergy(crate::data::SpecialEnergy {
            id,
            name: name.to_owned(),
            expansion: "SM7".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: String::new(),
        })
    };
    let you = mine().active(pokemon(USER).energies([EXTRA]));
    let extra = vec![energy(EXTRA, name)];
    let game = scenario_with(gifted(text), plain_card(), extra, you, foe()).build();
    types(&game, YOU)
}

#[effect_test(
    "このポケモンに「ユニットエネルギー草炎水」がついているかぎり、このポケモンは草炎水の3つのタイプになる。"
)]
fn a_unit_energy_gives_grass_fire_and_water() {
    let text = "このポケモンに「ユニットエネルギー草炎水」がついているかぎり、このポケモンは草炎水の3つのタイプになる。";
    use EnergyType::{Fire, Grass, Water};
    assert_eq!(
        types_with(text, "ユニットエネルギー草炎水"),
        [Grass, Fire, Water]
    );
}

#[effect_test(
    "このポケモンに「ユニットエネルギー闘悪妖」がついているかぎり、このポケモンは闘悪フェアリーの3つのタイプになる。"
)]
fn a_unit_energy_gives_fighting_darkness_and_fairy() {
    let text = "このポケモンに「ユニットエネルギー闘悪妖」がついているかぎり、このポケモンは闘悪フェアリーの3つのタイプになる。";
    use EnergyType::{Darkness, Fairy, Fighting};
    let expected = [Fighting, Darkness, Fairy];
    assert_eq!(
        types_with(text, "ユニットエネルギー闘悪フェアリー"),
        expected
    );
}

#[effect_test(
    "このポケモンに「ユニットエネルギー雷超鋼」がついているかぎり、このポケモンは雷超鋼の3つのタイプになる。"
)]
fn a_unit_energy_gives_lightning_psychic_and_metal() {
    let text = "このポケモンに「ユニットエネルギー雷超鋼」がついているかぎり、このポケモンは雷超鋼の3つのタイプになる。";
    use EnergyType::{Lightning, Metal, Psychic};
    let expected = [Lightning, Psychic, Metal];
    assert_eq!(types_with(text, "ユニットエネルギー雷超鋼"), expected);
}

/// 番の終わりまで、あとからつけたエネルギーも炎になり、もとのタイプではなくなる。
#[effect_test(
    "自分の番に1回使える。この番の終わりまで、自分の場のポケモンについているエネルギーは、すべて炎エネルギーとしてあつかう。（新しく場に出したカードもふくむ。）"
)]
fn a_burning_energy_turns_every_energy_to_fire() {
    let text = "自分の番に1回使える。この番の終わりまで、自分の場のポケモンについているエネルギーは、すべて炎エネルギーとしてあつかう。（新しく場に出したカードもふくむ。）";
    let mut user = gifted(text);
    user.attacks[0].cost = vec![EnergyType::Fire; 2];
    user.attacks.push(attack(Some((50, None)), ""));
    user.attacks[1].cost = vec![EnergyType::Water];
    let you = mine().active(pokemon(USER).energies([WATER])).hand([WATER]);
    let mut game = scenario(user, plain_card(), you, foe()).build();
    assert_eq!(game.offered_attacks(), [1]);
    let burn = ability_of(game.active(YOU).card());
    game.apply(burn);
    assert!(game.offered_attacks().is_empty());
    let (energy, to) = (game.in_hand(YOU, WATER), game.active(YOU).card());
    game.apply(Choice::Attach { energy, to });
    assert_eq!(game.offered_attacks(), [0]);
    assert!(!game.offers(burn));
    next_own_turn(&mut game);
    assert_eq!(game.offered_attacks(), [1]);
}

// --- どうぐ ---

/// ねむりでもにげられる。にげるエネルギーは 1 個ぶん少ない。
#[effect_test(
    "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなり、ねむりまたはマヒでも、にげられる。"
)]
fn an_escape_board_lets_a_sleeping_pokemon_retreat() {
    let text = "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなり、ねむりまたはマヒでも、にげられる。";
    let can = |cost: u8, condition: SpecialCondition, tools: &[CardId]| {
        let mut user = named(USER, "ためす");
        user.retreat = RetreatCost(cost);
        let active = pokemon(USER).tools(tools.iter().copied());
        let you = mine().active(active.condition(condition)).bench(PLAIN);
        let tool = trainer(CARD.0, TrainerKind::Tool, text);
        let mut game = scenario(user, tool, you, foe()).build();
        game.offers(Choice::Retreat)
    };
    for condition in [SpecialCondition::Asleep, SpecialCondition::Paralyzed] {
        assert!(can(1, condition, &[CARD]));
        assert!(!can(2, condition, &[CARD]));
        assert!(!can(0, condition, &[]));
    }
}

/// つけた番の次の、相手の番の終わりにトラッシュされる。
#[effect_test(
    "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。 このカードをつけている鋼ポケモンが、相手のポケモンから受けるワザのダメージは「-70」される。"
)]
fn a_metal_core_lasts_until_the_opponents_turn_ends() {
    let text = "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。 このカードをつけている鋼ポケモンが、相手のポケモンから受けるワザのダメージは「-70」される。";
    let user = named(USER, "ためす");
    let mut strong = named(EXTRA, "つよい");
    strong.attacks[0] = attack(Some((100, None)), "");
    assert_eq!(guarded(text, EnergyType::Metal, strong.clone()), 3);
    assert_eq!(guarded(text, EnergyType::Fire, strong), 10);

    let you = mine().active(pokemon(USER).tools([CARD]));
    let tool = trainer(CARD.0, TrainerKind::Tool, text);
    let mut game = scenario(user, tool, you, foe()).build();
    game.end_turn();
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.active(YOU).tools().len(), 1);
    game.end_turn();
    assert_main(&mut game, YOU);
    assert!(game.active(YOU).tools().is_empty());
    assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
}

/// `text` のどうぐが守るのは、つけているのがフェアリーポケモンで、相手が `attacker_type` の「ポケモンGX・EX」の
/// ときだけ。
fn assert_charm(text: &str, attacker_type: EnergyType) {
    use EnergyType::{Fairy, Fire};
    let rival = |attacker_type| gx(typed(named(EXTRA, "あいてGX"), attacker_type));
    assert_eq!(guarded(text, Fairy, rival(attacker_type)), 0);
    assert_eq!(guarded(text, Fairy, rival(Fire)), 5);
    assert_eq!(guarded(text, Fire, rival(attacker_type)), 5);
    let plain = typed(named(EXTRA, "あいて"), attacker_type);
    assert_eq!(guarded(text, Fairy, plain), 5);
}

#[effect_test(
    "このカードがついているフェアリーポケモンは、相手の草タイプの「ポケモンGX・EX」からワザのダメージを受けない。"
)]
fn a_fairy_charm_stops_grass_gx_and_ex() {
    assert_charm(
        "このカードがついているフェアリーポケモンは、相手の草タイプの「ポケモンGX・EX」からワザのダメージを受けない。",
        EnergyType::Grass,
    );
}

#[effect_test(
    "このカードをつけているフェアリーポケモンは、相手のドラゴンタイプの「ポケモンGX・EX」からワザのダメージを受けない。"
)]
fn a_fairy_charm_stops_gx_and_ex_of_one_type() {
    use EnergyType::{Dragon, Fighting, Lightning, Psychic};
    for (text, attacker_type) in [
        (
            "このカードをつけているフェアリーポケモンは、相手のドラゴンタイプの「ポケモンGX・EX」からワザのダメージを受けない。",
            Dragon,
        ),
        (
            "このカードをつけているフェアリーポケモンは、相手の超タイプの「ポケモンGX・EX」からワザのダメージを受けない。",
            Psychic,
        ),
        (
            "このカードをつけているフェアリーポケモンは、相手の闘タイプの「ポケモンGX・EX」からワザのダメージを受けない。",
            Fighting,
        ),
        (
            "このカードをつけているフェアリーポケモンは、相手の雷タイプの「ポケモンGX・EX」からワザのダメージを受けない。",
            Lightning,
        ),
    ] {
        assert_charm(text, attacker_type);
    }
}

#[effect_test(
    "このカードをつけているフェアリーポケモンは、相手の「ウルトラビースト」の「ポケモンGX・EX」からワザのダメージを受けない。"
)]
fn a_fairy_charm_stops_ultra_beast_gx() {
    let text = "このカードをつけているフェアリーポケモンは、相手の「ウルトラビースト」の「ポケモンGX・EX」からワザのダメージを受けない。";
    let rival = |tags: &[CardTag]| tagged(named(EXTRA, "あいて"), tags);
    let hit = |tags: &[CardTag]| guarded(text, EnergyType::Fairy, rival(tags));
    assert_eq!(
        hit(&[CardTag::Gx, CardTag::RuleBox, CardTag::UltraBeast]),
        0
    );
    assert_eq!(hit(&[CardTag::Gx, CardTag::RuleBox]), 5);
    assert_eq!(hit(&[CardTag::UltraBeast]), 5);
}

#[effect_test(
    "このカードをつけているフェアリーポケモンは、相手の特性を持つ「ポケモンGX・EX」からワザのダメージを受けない。"
)]
fn a_fairy_charm_stops_gx_with_abilities() {
    let text = "このカードをつけているフェアリーポケモンは、相手の特性を持つ「ポケモンGX・EX」からワザのダメージを受けない。";
    let rival = |with_ability: bool| {
        let mut rival = named(EXTRA, "あいて");
        if with_ability {
            rival
                .abilities
                .push(ability("自分の番に1回使える。自分の山札を1枚引く。"));
        }
        rival
    };
    let hit = |rival| guarded(text, EnergyType::Fairy, rival);
    assert_eq!(hit(gx(rival(true))), 0);
    assert_eq!(hit(gx(rival(false))), 5);
    assert_eq!(hit(rival(true)), 5);
}

/// ちょうど 4 個のときだけ。
#[effect_test(
    "このカードをつけているにげるためのエネルギーが4個のポケモンの最大HPは「50」大きくなる。"
)]
fn a_muscle_pad_helps_heavy_pokemon() {
    let text =
        "このカードをつけているにげるためのエネルギーが4個のポケモンの最大HPは「50」大きくなる。";
    for (cost, hp) in [(3, 200), (4, 250), (5, 200)] {
        let mut user = named(USER, "ためす");
        user.retreat = RetreatCost(cost);
        let you = mine().active(pokemon(USER).tools([CARD]));
        let tool = trainer(CARD.0, TrainerKind::Tool, text);
        let game = scenario(user, tool, you, foe()).build();
        assert_eq!(seen(&game, YOU, max_hp), hp, "{cost}");
    }
}

#[effect_test(
    "このカードをつけているポケモンの残りHPが「30」以下でダメカンがのっているなら、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+60」される。"
)]
fn a_hustle_belt_helps_a_nearly_knocked_out_pokemon() {
    let text = "このカードをつけているポケモンの残りHPが「30」以下でダメカンがのっているなら、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+60」される。";
    let dealt = |hp: u16, hurt: u16| {
        let mut user = named(USER, "ためす");
        user.hp = ptcg_engine::Hp(hp);
        let you = mine().active(pokemon(USER).tools([CARD]).counters(hurt));
        let tool = trainer(CARD.0, TrainerKind::Tool, text);
        let mut game = scenario(user, tool, you, foe()).build();
        game.use_attack(0);
        counters(&mut game, OPPONENT)
    };
    assert_eq!(dealt(200, 17), 11);
    assert_eq!(dealt(200, 16), 5);
    assert_eq!(dealt(30, 0), 5);
}

/// 残り HP は、ワザを使い始めたときで見る（公式 Q&A のハッスルベルトとユキメノコ「うらみのといき」）。
#[test]
fn a_hustle_belt_ignores_counters_placed_by_the_attack() {
    let belt = "このカードをつけているポケモンの残りHPが「30」以下でダメカンがのっているなら、このカードをつけているポケモンが使うワザの、相手のバトルポケモンへのダメージは「+60」される。";
    let text = "このポケモンにダメカンを7個までのせ、のせた数×20ダメージ。";
    let dealt = |hurt: u16, count: u8| {
        let mut user = named(USER, "ためす");
        user.hp = ptcg_engine::Hp(110);
        user.attacks = vec![attack(Some((20, Some(DamageMark::Times))), text)];
        let you = mine().active(pokemon(USER).tools([CARD]).counters(hurt));
        let tool = trainer(CARD.0, TrainerKind::Tool, belt);
        let mut game = scenario(user, tool, you, foe()).build();
        game.use_attack(0);
        game.choose_option(count);
        counters(&mut game, OPPONENT)
    };
    assert_eq!(dealt(1, 7), 14);
    assert_eq!(dealt(8, 1), 8);
}

/// タイプは置きかわる。名前の違うポケモンには働かない。
#[effect_test("このカードをつけている「シルヴァディGX」は、水ポケモンになる。")]
fn a_memory_changes_the_type_of_silvally() {
    use EnergyType::{Fighting, Fire, Grass, Lightning, Psychic, Water};
    for (text, memory) in [
        (
            "このカードをつけている「シルヴァディGX」は、水ポケモンになる。",
            Water,
        ),
        (
            "このカードをつけている「シルヴァディGX」は、炎ポケモンになる。",
            Fire,
        ),
        (
            "このカードをつけている「シルヴァディGX」は、草ポケモンになる。",
            Grass,
        ),
        (
            "このカードをつけている「シルヴァディGX」は、超ポケモンになる。",
            Psychic,
        ),
        (
            "このカードをつけている「シルヴァディGX」は、闘ポケモンになる。",
            Fighting,
        ),
        (
            "このカードをつけている「シルヴァディGX」は、雷ポケモンになる。",
            Lightning,
        ),
    ] {
        for (name, expected) in [
            ("シルヴァディGX", memory),
            ("ためす", EnergyType::Colorless),
        ] {
            let user = typed(named(USER, name), EnergyType::Colorless);
            let you = side().active(pokemon(USER).tools([CARD]));
            let tool = trainer(CARD.0, TrainerKind::Tool, text);
            let extra = vec![CardData::Pokemon(named(EXTRA, "シルヴァディGX"))];
            let game = scenario_with(user, tool, extra, you, foe()).build();
            assert_eq!(types(&game, YOU), [expected], "{text}");
        }
    }
}
