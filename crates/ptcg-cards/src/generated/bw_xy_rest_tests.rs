//! BW 期と XY 期の残りのカードの効果文（#364）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace, CoinFace::Heads, CoinFace::Tails, DecisionKind,
    EnergyType, PlayerId, Resistance, RetreatCost, SpecialCondition, Stage, TrainerKind, Weakness,
    WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, DARK, FIGHTER, FIRE, ITEM, PLAIN, PSYCHIC, STADIUM, TOOL, USER, WATER, active,
    active_ability, assert_main, bench_counters, choose, count, foe, next_own_turn, offered,
    plain_card, scenario, scenario_with, side, user,
};
use super::xy_mechanism_tests::{
    attacker, counters, evolves, gifted, max_hp, mine, named, seen, theirs, with_extra,
};
use crate::data::{CardData, Pokemon, PokemonAttack};
use crate::testing::{NOT_TESTED, ability, attack, trainer};

/// 場面ごとに足すカード。
const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const THIRD: CardId = CardId(42);

const POISON: &str = "相手のバトルポケモンをどくにする。";
const BENCH_HIT: &str =
    "相手のベンチポケモン1匹にも、50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
const VALLEY: &str = "このカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる鋼ポケモンが、相手のポケモンから受けるワザのダメージは「-10」される。\nこのカードは、上下の向きを選んでから場に出す。こちら側のプレイヤーの場にいる悪ポケモンが使うワザの、相手のバトルポケモンへのダメージは「+10」される。";
const SASH: &str = "このカードをつけている闘ポケモンのHPがまんたんの状態で、相手のワザのダメージを受けてきぜつする場合、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。";
const ITEM_BOX: &str = "このポケモンは、「ポケモンのどうぐ」を4枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）";
const HEAD_GEAR: &str = "このカードをつけているポケモンが使うワザに必要なエネルギーは、無色エネルギー1個ぶん多くなる。\n［このカードがポケモンからはがれたら、このカードを持ち主のトラッシュにおく。］";

/// `cost` のエネルギーが要る、名前が `name` のワザ。
fn costly(name: &str, cost: &[EnergyType], damage: Option<u16>, text: &str) -> PokemonAttack {
    let mut costly = attack(damage.map(|damage| (damage, None)), text);
    name.clone_into(&mut costly.name);
    costly.cost = cost.to_vec();
    costly
}

fn typed(mut pokemon: Pokemon, pokemon_type: EnergyType) -> Pokemon {
    pokemon.pokemon_type = pokemon_type;
    pokemon
}

fn old_ex(mut pokemon: Pokemon) -> Pokemon {
    pokemon.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    pokemon
}

/// `energy_type` に弱い（×2）。
fn weak_to(mut pokemon: Pokemon, energy_type: EnergyType) -> Pokemon {
    let modifier = WeaknessModifier::Times(2);
    pokemon.weakness = Some(Weakness {
        energy_type,
        modifier,
    });
    pokemon
}

/// `id` のカードの、`index` 番目のワザを選ぶ。
fn pick_attack(game: &mut Game, id: CardId, index: usize) {
    let choices = game.decision().choices().to_vec();
    let attacks = choices.into_iter().filter(
        |choice| matches!(choice, Choice::AttackOf { card, .. } if game.id_of(*card) == id),
    );
    let attacks: Vec<Choice> = attacks.collect();
    game.apply(attacks[index]);
}

fn types(game: &Game, player: PlayerId) -> Vec<EnergyType> {
    seen(game, player, |p| p.stats().unwrap().types().to_vec())
}

fn hand_size(game: &Game, player: PlayerId) -> usize {
    count(game, player, Zone::Hand)
}

// --- 選んだワザ ---

/// 選ばれなかったワザだけが使えない。にげることはできる（公式 Q&A のエルフーン「アンコール」）。
#[effect_test(
    "相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けた相手のバトルポケモンは、選ばれたワザしか使えない。"
)]
fn an_encore_leaves_only_the_chosen_attack() {
    let text = "相手のバトルポケモンが持っているワザを1つ選ぶ。次の相手の番、このワザを受けた相手のバトルポケモンは、選ばれたワザしか使えない。";
    let mut target = named(EXTRA, "ねらわれる");
    let names = ["ひとつめ", "ふたつめ", "みっつめ"];
    target.attacks = names.map(|name| costly(name, &[], Some(10), "")).to_vec();
    let foe = theirs()
        .active(pokemon(EXTRA).energies([FIRE]))
        .bench(PLAIN);
    let you = mine().active(USER);
    let mut game = with_extra(attacker(Some(20), text), [target], you, foe);
    game.use_attack(0);
    pick_attack(&mut game, EXTRA, 1);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.offered_attacks(), [1]);
    assert!(game.offers(Choice::Retreat));
    next_turn_of(&mut game, OPPONENT);
    assert_eq!(game.offered_attacks(), [0, 1, 2]);
}

/// 今の番を終え、次の `player` の番まで進める。
fn next_turn_of(game: &mut Game, player: PlayerId) {
    game.end_turn();
    game.end_turn();
    assert_main(game, player);
}

/// 必要なエネルギーがついていなければ、選んでも何も起きない（公式 Q&A のカクレオン「コピる」）。
#[effect_test(
    "相手のバトルポケモンが持っているワザを1つ選ぶ。選んだワザに必要なエネルギーが、このポケモンについているなら、選んだワザをこのワザとして使う。"
)]
fn a_copied_attack_needs_its_energy() {
    let text = "相手のバトルポケモンが持っているワザを1つ選ぶ。選んだワザに必要なエネルギーが、このポケモンについているなら、選んだワザをこのワザとして使う。";
    for (energy, dealt) in [(WATER, 7), (FIRE, 0)] {
        let mut target = named(EXTRA, "うつされる");
        target.attacks = vec![costly("みず", &[EnergyType::Water], Some(70), "")];
        let you = mine().active(pokemon(USER).energies([energy]));
        let foe = theirs().active(EXTRA).bench(FIGHTER);
        let mut game = with_extra(attacker(None, text), [target], you, foe);
        game.use_attack(0);
        pick_attack(&mut game, EXTRA, 0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

/// ベンチポケモンのワザも選べる（公式 Q&A のメタモン「どこでもコピー」）。
#[effect_test(
    "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。選んだワザに必要なエネルギーがこのポケモンについていなければ、このワザは失敗。"
)]
fn a_copy_from_the_bench_needs_its_energy() {
    let text = "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。選んだワザに必要なエネルギーがこのポケモンについていなければ、このワザは失敗。";
    for (energy, dealt) in [(WATER, 7), (FIRE, 0)] {
        let mut target = named(EXTRA, "うつされる");
        target.attacks = vec![costly("みず", &[EnergyType::Water], Some(70), "")];
        let you = mine().active(pokemon(USER).energies([energy]));
        let foe = theirs().active(FIGHTER).bench(EXTRA);
        let mut game = with_extra(attacker(None, text), [target], you, foe);
        game.use_attack(0);
        pick_attack(&mut game, EXTRA, 0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(counters(&mut game, OPPONENT), dealt);
    }
}

/// 効果文の条件でエネルギーが要らないワザは、写すときも要らない（公式 Q&A のメタモンとヤドキング「まるごし」）。
#[test]
fn a_copied_attack_may_be_free_by_its_own_text() {
    let copies = [
        "相手のバトルポケモンが持っているワザを1つ選ぶ。選んだワザに必要なエネルギーが、このポケモンについているなら、選んだワザをこのワザとして使う。",
        "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。選んだワザに必要なエネルギーがこのポケモンについていなければ、このワザは失敗。",
    ];
    let empty_hand = "このワザは、自分の手札が1枚もないなら、このワザに必要なエネルギーがこのポケモンについていなくても、使える。";
    let in_condition = "このワザは、このポケモンが特殊状態なら、このワザを使うためのエネルギーがこのポケモンについていなくても、使える。";
    let poisoned = || pokemon(USER).condition(SpecialCondition::Poisoned);
    let dealt = |copy: &str, free: &str, you: Side| {
        let mut target = named(EXTRA, "うつされる");
        target.attacks = vec![costly("みず", &[EnergyType::Water; 3], Some(110), free)];
        let foe = theirs().active(EXTRA).bench(FIGHTER);
        let mut game = with_extra(attacker(None, copy), [target], you, foe);
        game.use_attack(0);
        pick_attack(&mut game, EXTRA, 0);
        assert_main(&mut game, OPPONENT);
        counters(&mut game, OPPONENT)
    };
    for copy in copies {
        assert_eq!(dealt(copy, empty_hand, mine().active(USER)), 11);
        assert_eq!(dealt(copy, empty_hand, mine().active(USER).hand([FIRE])), 0);
        // 見るのは、写すポケモンの様子。
        assert_eq!(dealt(copy, in_condition, mine().active(poisoned())), 11);
        assert_eq!(dealt(copy, in_condition, mine().active(USER)), 0);
    }
}

/// 選んだ GX ワザは、GX ワザを使ったことになる。すでに使っていれば選べない（公式 Q&A のメタモン「どこでもコピー」）。
#[test]
fn a_copied_gx_attack_counts_as_a_gx_attack() {
    let text = "相手の場のポケモンが持っているワザを1つ選び、このワザとして使う。選んだワザに必要なエネルギーがこのポケモンについていなければ、このワザは失敗。";
    let gx = "相手のバトルポケモンをマヒにする。［対戦中、自分はGXワザを1回しか使えない。］";
    let mut target = named(EXTRA, "ルールGX");
    target.tags = CardTags::new([CardTag::Gx, CardTag::RuleBox]).unwrap();
    target.attacks = vec![attack(Some((10, None)), gx)];
    let foe = theirs().active(FIGHTER).bench(EXTRA);
    let mut game = with_extra(attacker(None, text), [target], mine().active(USER), foe);
    game.use_attack(0);
    pick_attack(&mut game, EXTRA, 0);
    assert_main(&mut game, OPPONENT);
    assert!(game.state().observe(YOU).player(YOU).gx_attack_used());
    game.end_turn();
    game.use_attack(0);
    let choices = game.decision().choices().to_vec();
    let gone = choices.into_iter().all(
        |choice| !matches!(choice, Choice::AttackOf { card, .. } if game.id_of(card) == EXTRA),
    );
    assert!(gone);
}

/// バトル場にいる間だけ、必要なエネルギーがついているワザを使える。
#[effect_test(
    "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンが持っているワザを使える。［ワザを使うためのエネルギーは必要。］"
)]
fn a_gene_borrows_the_attacks_of_the_opponent() {
    let text = "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンが持っているワザを使える。［ワザを使うためのエネルギーは必要。］";
    let mut target = named(EXTRA, "うつされる");
    target.attacks = vec![
        costly("みず", &[EnergyType::Water], Some(70), ""),
        costly("くさ", &[EnergyType::Grass], Some(90), ""),
    ];
    let you = mine().active(pokemon(USER).energies([WATER]));
    let foe = theirs().active(EXTRA).bench(FIGHTER);
    let mut game = with_extra(gifted(text), [target], you, foe);
    let choices = game.decision().choices().to_vec();
    let lent = choices
        .into_iter()
        .filter(|choice| matches!(choice, Choice::AttackOf { .. }));
    assert_eq!(lent.count(), 1);
    pick_attack(&mut game, EXTRA, 0);
    assert_eq!(counters(&mut game, OPPONENT), 7);
}

// --- タイプ ---

/// 同じ特性どうしなら、もとのタイプのまま（公式 Q&A のカクレオン「へんしょく」）。
#[effect_test("このポケモンは、バトル場にいるかぎり、相手のバトルポケモンと同じタイプになる。")]
fn a_color_change_follows_the_opponents_active() {
    let text = "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンと同じタイプになる。";
    let game = |foe| {
        let changer = typed(gifted(text), EnergyType::Colorless);
        let you = mine().active(USER);
        with_extra(changer, [], you, theirs().active(foe))
    };
    assert_eq!(types(&game(DARK), YOU), [EnergyType::Darkness]);
    let mirror = game(USER);
    assert_eq!(types(&mirror, YOU), [EnergyType::Colorless]);
    assert_eq!(types(&mirror, OPPONENT), [EnergyType::Colorless]);
}

/// 同じ特性どうしでも、ワザで決まったタイプは写す（公式の記述なし。「タイプスイッチ」のアルセウスの公式 Q&A から）。
#[test]
fn a_color_change_follows_a_type_set_by_an_attack() {
    let text = "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンと同じタイプになる。";
    let switch = "草炎水雷超闘悪鋼フェアリードラゴンの中からタイプを1つ選ぶ。次の自分の番の終わりまで、このポケモンは選ばれたタイプになる。";
    let mut changer = typed(gifted(text), EnergyType::Colorless);
    changer.attacks = vec![attack(None, switch)];
    let (you, foe) = (mine().active(USER), theirs().active(USER));
    let mut game = with_extra(changer, [], you, foe);
    game.use_attack(0);
    game.choose_option(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(types(&game, YOU), [EnergyType::Grass]);
    assert_eq!(types(&game, OPPONENT), [EnergyType::Grass]);
    // どちらもワザで決まれば、それぞれのタイプのまま。
    game.use_attack(0);
    game.choose_option(1);
    assert_main(&mut game, YOU);
    assert_eq!(types(&game, YOU), [EnergyType::Grass]);
    assert_eq!(types(&game, OPPONENT), [EnergyType::Fire]);
    // 自分の効果が先に終わり、相手の決まったタイプに合わせる。
    game.end_turn();
    assert_main(&mut game, OPPONENT);
    assert_eq!(types(&game, YOU), [EnergyType::Fire]);
}

/// ダメージの計算は、入れ替わったあとの相手のタイプで行う（公式 Q&A のカクレオンとシビルドン）。
#[test]
fn a_color_change_uses_the_new_active_for_the_damage() {
    let text = "このポケモンは、バトル場にいるかぎり、相手のバトルポケモンと同じタイプになる。";
    let drag = "ダメージを与える前に、相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］";
    let target = weak_to(
        typed(named(EXTRA, "よわい"), EnergyType::Grass),
        EnergyType::Darkness,
    );
    let mut changer = typed(gifted(text), EnergyType::Colorless);
    changer.attacks = vec![attack(Some((50, None)), drag)];
    let foe = theirs().active(DARK).bench(EXTRA);
    let mut game = with_extra(changer, [target], mine().active(USER), foe);
    assert_eq!(types(&game, YOU), [EnergyType::Darkness]);
    game.use_attack(0);
    choose(&mut game, EXTRA);
    assert_eq!(counters(&mut game, OPPONENT), 5);
    assert_eq!(types(&game, YOU), [EnergyType::Grass]);
}

// --- 番のはじめに引く枚数 ---

const BELT: &str = "このカードをつけているポケモンがバトル場にいるかぎり、自分の番のはじめに引く山札の枚数は2枚になる。";
const WINK: &str = "コインを1回投げオモテなら、次の相手の番のはじめに、相手は山札を引けない。";

/// 2 匹につけても 2 枚で、山札が 1 枚なら 1 枚引く（公式 Q&A の「殿堂ベルト」）。
#[effect_test(
    "このカードをつけているポケモンがバトル場にいるかぎり、自分の番のはじめに引く山札の枚数は2枚になる。"
)]
fn a_belt_draws_two_cards_at_the_start_of_the_turn() {
    let drawn = |active: &[CardId], bench: &[CardId], deck: usize| {
        let belt = trainer(CARD.0, TrainerKind::Tool, BELT);
        let you = side()
            .active(pokemon(FIGHTER).tools(active.iter().copied()))
            .bench(pokemon(PLAIN).tools(bench.iter().copied()))
            .deck(vec![FIRE; deck]);
        let mut game = scenario(user(), belt, you, foe()).build();
        next_own_turn(&mut game);
        hand_size(&game, YOU)
    };
    assert_eq!(drawn(&[], &[], 9), 1);
    assert_eq!(drawn(&[CARD], &[], 9), 2);
    assert_eq!(drawn(&[CARD], &[CARD], 9), 2);
    assert_eq!(drawn(&[], &[CARD], 9), 1);
    assert_eq!(drawn(&[CARD], &[], 1), 1);
}

/// 引いた 2 枚とも、引いたときに使える（公式 Q&A の「殿堂ベルト」と「きんのたま」）。
#[test]
fn both_cards_drawn_by_a_belt_can_be_used() {
    let gold = "このカードは、自分の番のはじめに、山札からこのカードを引いたとき、手札に加える前に使う。\n自分の山札を3枚引く。";
    let belt = trainer(CARD.0, TrainerKind::Tool, BELT);
    let gold = trainer(EXTRA.0, TrainerKind::Item, gold);
    let mut deck = vec![EXTRA, EXTRA];
    deck.extend([FIRE; 9]);
    let you = side().active(pokemon(FIGHTER).tools([CARD])).deck(deck);
    let mut game = scenario_with(user(), belt, vec![gold], you, foe()).build();
    game.end_turn();
    game.end_turn();
    for left in [1, 0] {
        assert_ne!(game.waiting(), (YOU, DecisionKind::MainAction));
        let use_it = game.decision().choices()[0];
        game.apply(use_it);
        game.decision();
        let held = game.ids(YOU, Zone::Hand);
        assert_eq!(held.iter().filter(|&&id| id == EXTRA).count(), left);
    }
    assert_main(&mut game, YOU);
    assert_eq!(hand_size(&game, YOU), 6);
}

/// 「殿堂ベルト」がついていても引けない（公式 Q&A）。山札が無くても負けない。
#[effect_test("コインを1回投げオモテなら、次の相手の番のはじめに、相手は山札を引けない。")]
fn a_wink_stops_the_opponents_draw() {
    let drawn = |coin: CoinFace, tools: &[CardId], deck: usize| {
        let belt = trainer(CARD.0, TrainerKind::Tool, BELT);
        let foe = side()
            .active(pokemon(FIGHTER).tools(tools.iter().copied()))
            .deck(vec![FIRE; deck]);
        let user = attacker(None, WINK);
        let game = scenario(user, belt, mine().active(USER), foe);
        let mut game = game.coins([coin]).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        let first = hand_size(&game, OPPONENT);
        if deck > 0 {
            next_turn_of(&mut game, OPPONENT);
        }
        [first, hand_size(&game, OPPONENT) - first]
    };
    assert_eq!(drawn(Heads, &[], 9), [0, 1]);
    assert_eq!(drawn(Tails, &[], 9), [1, 1]);
    assert_eq!(drawn(Heads, &[CARD], 9), [0, 2]);
    assert_eq!(drawn(Heads, &[], 0), [0, 0]);
}

// --- コイン ---

/// 次の自分の番だけ、6 回投げる。
#[effect_test("次の自分の番、このポケモンが「チクチクニードル」で投げるコインの数は6回になる。")]
fn an_exciting_shake_throws_six_coins() {
    let text = "次の自分の番、このポケモンが「チクチクニードル」で投げるコインの数は6回になる。";
    let needle = "コインを2回投げ、オモテの数×20ダメージ。";
    let mut user = attacker(None, text);
    let mut needle = attack(Some((20, Some(ptcg_engine::DamageMark::Times))), needle);
    "チクチクニードル".clone_into(&mut needle.name);
    user.attacks = vec![user.attacks[0].clone(), needle];
    let game = scenario(user, plain_card(), mine().active(USER), foe());
    let mut game = game.coins([Heads; 8]).build();
    game.use_attack(0);
    game.end_turn();
    game.use_attack(1);
    assert_eq!(counters(&mut game, OPPONENT), 12);
    game.end_turn();
    game.use_attack(1);
    assert_eq!(counters(&mut game, OPPONENT), 16);
}

/// 6 回とも投げなおせる（公式 Q&A のマラカッチとビクティニ「しょうりのほし」）。
#[test]
fn six_coins_are_thrown_again() {
    let text = "次の自分の番、このポケモンが「チクチクニードル」で投げるコインの数は6回になる。";
    let needle = "コインを2回投げ、オモテの数×20ダメージ。";
    let star = "自分のポケモンのワザでコインを投げたとき使える。そのコインの結果をすべてなくし、はじめからコインを投げなおす。ビクティニが何匹いても、「しょうりのほし」は自分の番に1回しか使えない。";
    let mut user = attacker(None, text);
    let mut needle = attack(Some((20, Some(ptcg_engine::DamageMark::Times))), needle);
    "チクチクニードル".clone_into(&mut needle.name);
    user.attacks = vec![user.attacks[0].clone(), needle];
    let mut victory = named(EXTRA, "ビクティニ");
    victory.abilities.push(ability(star));
    let extra = vec![CardData::Pokemon(victory)];
    let you = mine().active(USER).bench(EXTRA);
    let game = scenario_with(user, plain_card(), extra, you, foe());
    let coins = [Tails; 6].into_iter().chain([Heads; 6]);
    let mut game = game.coins(coins).build();
    game.use_attack(0);
    game.end_turn();
    game.use_attack(1);
    game.yes();
    assert_eq!(counters(&mut game, OPPONENT), 12);
}

/// 相手が自分の番に投げるコインだけ。ポケモンチェックのねむりのコインは変えない（公式 Q&A のカラマネロ
/// 「あまのじゃく」）。
#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手の番に、相手が投げるコインは、すべてウラとしてあつかう。"
)]
fn a_contrary_pokemon_turns_the_opponents_coins_to_tails() {
    let text = "このポケモンがバトル場にいるかぎり、相手の番に、相手が投げるコインは、すべてウラとしてあつかう。";
    let coin = "コインを1回投げオモテなら、50ダメージ追加。";
    let game = |condition: Option<SpecialCondition>| {
        let mut thrower = named(EXTRA, "なげる");
        let plus = Some(ptcg_engine::DamageMark::Plus);
        thrower.attacks = vec![attack(Some((50, plus)), coin)];
        let target = pokemon(EXTRA);
        let target = condition
            .into_iter()
            .fold(target, |target, ill| target.condition(ill));
        let foe = theirs().active(target);
        let extra = vec![CardData::Pokemon(thrower)];
        let you = mine().active(USER);
        scenario_with(gifted(text), plain_card(), extra, you, foe)
    };
    let mut hit = game(None).coins([Heads]).build();
    hit.end_turn();
    hit.use_attack(0);
    assert_eq!(counters(&mut hit, YOU), 5);
    let mut asleep = game(Some(SpecialCondition::Asleep)).coins([Heads]).build();
    asleep.end_turn();
    assert_main(&mut asleep, OPPONENT);
    assert!(asleep.active(OPPONENT).conditions().is_empty());
}

// --- スタジアムとどうぐ ---

const TELEPORT: &str = "場に出ているスタジアムをトラッシュする。その後、自分のトラッシュから別の名前のスタジアムを1枚選び、場に出す。この特性は、自分の番に1回使える。";

/// 場にスタジアムが無ければ使えない。同じ名前のスタジアムは選べず、手札のスタジアムも出せる（公式 Q&A の
/// ゴチルゼル「テレポートルーム」）。
#[effect_test(
    "場に出ているスタジアムをトラッシュする。その後、自分のトラッシュから別の名前のスタジアムを1枚選び、場に出す。この特性は、自分の番に1回使える。"
)]
fn a_teleport_room_replaces_the_stadium() {
    let game = |in_play: bool| {
        let valley = trainer(CARD.0, TrainerKind::Stadium, VALLEY);
        let other = trainer(EXTRA.0, TrainerKind::Stadium, NOT_TESTED);
        let you = mine().active(USER).bench(PLAIN).hand([EXTRA]);
        let you = you.discard([STADIUM, CARD, ITEM]);
        let you = if in_play { you.stadium(STADIUM) } else { you };
        scenario_with(gifted(TELEPORT), valley, vec![other], you, foe()).build()
    };
    let mut none = game(false);
    let teleport = active_ability(&none);
    assert!(!none.offers(teleport));

    let mut game = game(true);
    game.apply(teleport);
    assert_eq!(offered(&mut game), [CARD]);
    choose(&mut game, CARD);
    // 上下の向きを選んで出す。
    game.choose_option(1);
    assert_main(&mut game, YOU);
    let view = game.state().observe(YOU);
    assert!(view.player(YOU).stadium().is_some_and(|c| c.id() == CARD));
    assert!(view.player(YOU).stadium_turned());
    assert_eq!(count(&game, YOU, Zone::Discard), 3);
    assert!(!game.offers(teleport));
    game.play(EXTRA);
    assert_main(&mut game, YOU);
}

/// ベンチポケモンだけに、1 枚ずつつける。どうぐがついているポケモンと、相手につけるどうぐは選べない（公式 Q&A の
/// ハハコモリ「コーディネート」）。
#[effect_test(
    "「ポケモンのどうぐ」がついていない自分のベンチポケモンを2匹まで選ぶ。その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、選んだポケモンそれぞれにつける。そして山札を切る。"
)]
fn a_coordination_equips_two_benched_pokemon() {
    let text = "「ポケモンのどうぐ」がついていない自分のベンチポケモンを2匹まで選ぶ。その後、選んだ数ぶんまでの「ポケモンのどうぐ」を自分の山札から選び、選んだポケモンそれぞれにつける。そして山札を切る。";
    let mut boxed = named(EXTRA, "はこ");
    boxed.abilities.push(ability(ITEM_BOX));
    let mut gear = trainer(CARD.0, TrainerKind::Tool, HEAD_GEAR);
    if let CardData::Trainer(gear) = &mut gear {
        gear.tags = CardTags::new([CardTag::FlareGear]).unwrap();
    }
    let you = side()
        .active(USER)
        .bench(PLAIN)
        .bench(pokemon(EXTRA).tools([TOOL]))
        .bench(PSYCHIC)
        .deck([CARD, TOOL, FIRE, TOOL]);
    let extra = vec![CardData::Pokemon(boxed)];
    let mut game = scenario_with(attacker(None, text), gear, extra, you, foe()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [PLAIN, PSYCHIC]);
    choose(&mut game, PLAIN);
    choose(&mut game, PSYCHIC);
    // 同じカードは、1 つの選択肢にまとまる。
    assert_eq!(offered(&mut game), [TOOL]);
    choose(&mut game, TOOL);
    assert_eq!(offered(&mut game), [TOOL]);
    choose(&mut game, TOOL);
    assert_main(&mut game, OPPONENT);
    let tools = [0, 1, 2].map(|index| game.bench(YOU, index).tools().len());
    assert_eq!(tools, [1, 1, 1]);
    assert_eq!(count(&game, YOU, Zone::Deck), 2);
}

const TRICK: &str = "自分または相手の場のポケモンについている「ポケモンのどうぐ」を1枚選び、選んだ側の場のポケモンにつけ替える。（選んだ「ポケモンのどうぐ」をつけられるポケモンがいない場合、このワザは失敗。）";

/// 同じ側の、どうぐのついていないポケモンにつけ替える。
#[effect_test(
    "自分または相手の場のポケモンについている「ポケモンのどうぐ」を1枚選び、選んだ側の場のポケモンにつけ替える。（選んだ「ポケモンのどうぐ」をつけられるポケモンがいない場合、このワザは失敗。）"
)]
fn a_trick_moves_a_tool_on_the_same_side() {
    let equipped = |id| pokemon(id).tools([TOOL]);
    let foe = theirs()
        .active(equipped(FIGHTER))
        .bench(PLAIN)
        .bench(equipped(PSYCHIC))
        .bench(EXTRA);
    let you = mine().active(USER).bench(DARK);
    let mut boxed = named(EXTRA, "はこ");
    boxed.abilities.push(ability(ITEM_BOX));
    let mut game = with_extra(attacker(None, TRICK), [boxed], you, foe);
    game.use_attack(0);
    let tool = game.active(OPPONENT).tools()[0];
    game.choose(tool);
    assert_eq!(offered(&mut game), [PLAIN, EXTRA]);
    choose(&mut game, PLAIN);
    assert_main(&mut game, OPPONENT);
    assert!(game.active(OPPONENT).tools().is_empty());
    assert_eq!(game.bench(OPPONENT, 0).tools(), [tool]);
}

/// 「アイテムボックス」のポケモンには 2 枚目もつけられる。「ポケモンのどうぐF」は、別の「ポケモンEX」にだけつけ替え
/// られる（公式 Q&A のバリヤード「トリック」）。
#[test]
fn a_trick_respects_what_the_receiver_can_hold() {
    let mut boxed = named(EXTRA, "はこ");
    boxed.abilities.push(ability(ITEM_BOX));
    let moved = |flare: bool, ex_on_bench: bool| {
        let mut gear = trainer(CARD.0, TrainerKind::Tool, HEAD_GEAR);
        if let CardData::Trainer(gear) = &mut gear {
            gear.tags = CardTags::new([CardTag::FlareGear]).unwrap();
        }
        let tools = if flare { vec![] } else { vec![TOOL] };
        let foe = theirs()
            .active(pokemon(OTHER).tools(tools))
            .bench(pokemon(EXTRA).tools([TOOL]));
        let foe = if ex_on_bench { foe.bench(OTHER) } else { foe };
        let extra = [boxed.clone(), old_ex(named(OTHER, "たねEX"))];
        let extra = extra.map(CardData::Pokemon).to_vec();
        let you = mine().active(USER).hand([CARD]);
        let mut game = scenario_with(attacker(None, TRICK), gear, extra, you, foe).build();
        if flare {
            let (tool, to) = (game.in_hand(YOU, CARD), game.active(OPPONENT).card());
            game.apply(Choice::AttachTool { tool, to });
        }
        game.use_attack(0);
        let tool = game.active(OPPONENT).tools()[0];
        game.choose(tool);
        if game.waiting().1 == DecisionKind::MainAction {
            assert_eq!(game.active(OPPONENT).tools(), [tool]);
            Vec::new()
        } else {
            offered(&mut game)
        }
    };
    assert_eq!(moved(false, false), [EXTRA]);
    assert_eq!(moved(true, false), []);
    assert_eq!(moved(true, true), [OTHER]);
}

/// ワザの、相手のベンチポケモンへのダメージだけ。
#[effect_test(
    "このカードをつけているポケモンが使うワザの、相手のベンチポケモンへのダメージは、弱点・抵抗力の計算をする。"
)]
fn a_lens_applies_weakness_to_the_bench() {
    let text = "このカードをつけているポケモンが使うワザの、相手のベンチポケモンへのダメージは、弱点・抵抗力の計算をする。";
    let dealt = |tools: &[CardId], target: CardId| {
        let weak = weak_to(named(EXTRA, "よわい"), EnergyType::Fire);
        let mut tough = named(OTHER, "つよい");
        tough.resistance = Some(Resistance {
            energy_type: EnergyType::Fire,
            minus: 20,
        });
        let lens = trainer(CARD.0, TrainerKind::Tool, text);
        let you = mine().active(pokemon(USER).tools(tools.iter().copied()));
        let foe = foe().bench(target);
        let extra = vec![CardData::Pokemon(weak), CardData::Pokemon(tough)];
        let user = attacker(Some(20), BENCH_HIT);
        let mut game = scenario_with(user, lens, extra, you, foe).build();
        game.use_attack(0);
        choose(&mut game, target);
        assert_eq!(counters(&mut game, OPPONENT), 2);
        bench_counters(&game, OPPONENT, 0)
    };
    assert_eq!(dealt(&[], EXTRA), 5);
    assert_eq!(dealt(&[CARD], EXTRA), 10);
    assert_eq!(dealt(&[], OTHER), 5);
    assert_eq!(dealt(&[CARD], OTHER), 3);
}

/// 3 個以上のときだけ。
#[effect_test(
    "このカードをつけているポケモンのにげるために必要なエネルギーの数が「3」以上なら、そのポケモンの最大HPは「20」大きくなり、こんらんにならない。（受けているこんらんは回復する。）"
)]
fn heavy_boots_help_heavy_pokemon() {
    let text = "このカードをつけているポケモンのにげるために必要なエネルギーの数が「3」以上なら、そのポケモンの最大HPは「20」大きくなり、こんらんにならない。（受けているこんらんは回復する。）";
    for (cost, hp, confused) in [(2, 200, true), (3, 220, false), (4, 220, false)] {
        let mut user = named(USER, "ためす");
        user.retreat = RetreatCost(cost);
        let holder = pokemon(USER).condition(SpecialCondition::Confused);
        let you = mine().active(holder).hand([CARD]);
        let tool = trainer(CARD.0, TrainerKind::Tool, text);
        let mut game = scenario(user, tool, you, foe()).build();
        let (tool, pokemon) = (game.in_hand(YOU, CARD), game.active(YOU).card());
        game.apply(Choice::AttachTool { tool, to: pokemon });
        assert_main(&mut game, YOU);
        assert_eq!(seen(&game, YOU, max_hp), hp, "{cost}");
        assert_eq!(!game.active(YOU).conditions().is_empty(), confused);
    }
}

// --- 効果がなくなるどうぐとスタジアム ---

const WICKED: &str = "次の相手の番の終わりまで、おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、すべてなくなる。（新しく場に出したカードもふくむ。）";
const HEAVY_PAD: &str =
    "このカードをつけているにげるためのエネルギーが4個のポケモンの最大HPは「50」大きくなる。";

/// どうぐは、次の相手の番が終わるともどる。その間に手札からつけたどうぐも働かない。
#[effect_test(
    "次の相手の番の終わりまで、おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、すべてなくなる。（新しく場に出したカードもふくむ。）"
)]
fn a_wicked_wind_negates_every_tool() {
    let mut heavy = named(EXTRA, "おもい");
    heavy.retreat = RetreatCost(4);
    let pad = trainer(CARD.0, TrainerKind::Tool, HEAVY_PAD);
    let you = mine().active(USER).bench(PLAIN);
    let foe = theirs()
        .active(pokemon(EXTRA).tools([CARD]))
        .bench(EXTRA)
        .hand([CARD]);
    let extra = vec![CardData::Pokemon(heavy)];
    let mut game = scenario_with(attacker(Some(40), WICKED), pad, extra, you, foe).build();
    let bench_hp = |game: &Game| {
        let view = game.state().observe(YOU);
        max_hp(&view.player(OPPONENT).bench()[0])
    };
    assert_eq!(seen(&game, OPPONENT, max_hp), 250);
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(seen(&game, OPPONENT, max_hp), 200);
    let (tool, pokemon) = (game.in_hand(OPPONENT, CARD), game.bench(OPPONENT, 0).card());
    game.apply(Choice::AttachTool { tool, to: pokemon });
    assert_main(&mut game, OPPONENT);
    assert_eq!(bench_hp(&game), 200);
    game.end_turn();
    assert_main(&mut game, YOU);
    assert_eq!(seen(&game, OPPONENT, max_hp), 250);
    assert_eq!(bench_hp(&game), 250);
}

/// スタジアムの効果は、ワザのダメージには働き、そのあとなくなる。同じ名前のスタジアムは出せないまま（公式 Q&A の
/// ダーテング「よこしまなかぜ」）。
#[test]
fn a_wicked_wind_negates_the_stadium() {
    let valley = trainer(CARD.0, TrainerKind::Stadium, VALLEY);
    let user = typed(attacker(Some(40), WICKED), EnergyType::Darkness);
    let extra = typed(named(EXTRA, "あくのてき"), EnergyType::Darkness);
    let you = mine().active(USER).hand([CARD, CARD]);
    let foe = theirs().active(EXTRA).hand([CARD]);
    let extra = vec![CardData::Pokemon(extra)];
    let mut game = scenario_with(user, valley, extra, you, foe).build();
    let card = game.in_hand(YOU, CARD);
    game.apply(Choice::PlayTurned { card });
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
    let card = game.in_hand(OPPONENT, CARD);
    assert!(!game.offers(Choice::Play { card }));
    game.end_turn();
    // 相手の番が終わると、また働く。
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 10);
}

/// 上下の向きが相手に向いたスタジアムの効果も、相手の番の間なくなる。
#[test]
fn a_wicked_wind_weakens_the_next_attack() {
    let dealt = |text: &str| {
        let valley = trainer(CARD.0, TrainerKind::Stadium, VALLEY);
        let user = typed(attacker(Some(40), text), EnergyType::Metal);
        let you = mine().active(USER).hand([CARD]);
        let mut game = scenario(user, valley, you, foe()).build();
        game.play(CARD);
        game.use_attack(0);
        game.use_attack(0);
        counters(&mut game, YOU)
    };
    assert_eq!(dealt(""), 4);
    assert_eq!(dealt(WICKED), 5);
}

/// 「きあいのタスキ」は、このワザのダメージから守れない（公式 Q&A のダーテング「よこしまなかぜ」）。
#[test]
fn a_wicked_wind_ignores_a_focus_sash() {
    let survived = |text: &str| {
        let sash = trainer(CARD.0, TrainerKind::Tool, SASH);
        let mut target = typed(named(EXTRA, "かくとう"), EnergyType::Fighting);
        target.hp = ptcg_engine::Hp(30);
        let foe = theirs().active(pokemon(EXTRA).tools([CARD])).bench(PLAIN);
        let extra = vec![CardData::Pokemon(target)];
        let user = attacker(Some(40), text);
        let you = mine().active(USER);
        let mut game = scenario_with(user, sash, extra, you, foe).build();
        game.use_attack(0);
        game.waiting().1 == DecisionKind::MainAction
    };
    assert!(survived(""));
    assert!(!survived(WICKED));
}

/// きぜつしたときのどうぐの効果も、もう働かない（公式 Q&A のダーテングと「しあわせタマゴ」）。
#[test]
fn a_wicked_wind_stops_a_lucky_egg() {
    let egg = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、自分の手札が7枚になるように、山札を引く。";
    let drawn = |text: &str| {
        let egg = trainer(CARD.0, TrainerKind::Tool, egg);
        let mut target = named(EXTRA, "もろい");
        target.hp = ptcg_engine::Hp(30);
        let foe = theirs().active(pokemon(EXTRA).tools([CARD])).bench(PLAIN);
        let extra = vec![CardData::Pokemon(target)];
        let user = attacker(Some(40), text);
        let you = mine().active(USER);
        let mut game = scenario_with(user, egg, extra, you, foe).build();
        game.use_attack(0);
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        hand_size(&game, OPPONENT)
    };
    // 番のはじめに引く 1 枚を含む。
    assert_eq!(drawn(""), 8);
    assert_eq!(drawn(WICKED), 1);
}

/// ベンチが 5 匹になるまでトラッシュするのは、次のバトルポケモンを出す前（公式 Q&A のダーテングと
/// 「スカイフィールド」）。
#[test]
fn a_wicked_wind_trims_the_bench_before_the_next_active() {
    let sky = "おたがいのプレイヤーがベンチに出せるポケモンの数は、8匹になる。\n（このカードがトラッシュされたとき、ベンチに6匹以上いるプレイヤーは、ベンチが5匹になるまでポケモンをトラッシュする。トラッシュするのは、このカードの持ち主から。）";
    let sky = trainer(CARD.0, TrainerKind::Stadium, sky);
    let mut target = named(EXTRA, "もろい");
    target.hp = ptcg_engine::Hp(30);
    let foe = (0..8).fold(theirs().active(EXTRA), |foe, _| foe.bench(PLAIN));
    let extra = vec![CardData::Pokemon(target)];
    let you = mine().active(USER).stadium(CARD);
    let mut game = scenario_with(attacker(Some(40), WICKED), sky, extra, you, foe).build();
    game.use_attack(0);
    for _ in 0..3 {
        let (player, kind) = game.waiting();
        assert_eq!(player, OPPONENT);
        assert!(matches!(kind, DecisionKind::TrimBench { .. }), "{kind:?}");
        choose(&mut game, PLAIN);
    }
    while matches!(game.waiting().1, DecisionKind::TakePrize { .. }) {
        game.take_prize(0);
    }
    assert!(matches!(game.waiting().1, DecisionKind::NewActive { .. }));
}

/// 相手の番のあとのポケモンチェックでは、また働く（公式 Q&A のダーテングと「色の消えた町」）。
#[test]
fn a_faded_town_works_again_after_the_opponents_turn() {
    let town =
        "ポケモンチェックのたび、おたがいのＭ進化ポケモン全員に、ダメカンをそれぞれ2個ずつのせる。";
    let town = trainer(CARD.0, TrainerKind::Stadium, town);
    let mega = evolves(named(EXTRA, "MためすEX"), Stage::Mega, "ためす");
    let foe = theirs().active(FIGHTER).bench(EXTRA);
    let you = mine().active(USER).stadium(CARD);
    let extra = vec![CardData::Pokemon(mega)];
    let mut game = scenario_with(attacker(Some(40), WICKED), town, extra, you, foe).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 0);
    game.end_turn();
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
    assert_eq!(bench_counters(&game, OPPONENT, 0), 2);
}

/// 相手の番の終わりにトラッシュする効果も、働かない（公式 Q&A のダーテングと「炸裂バルーン」）。
#[test]
fn a_bursting_balloon_stays_through_a_wicked_wind() {
    let balloon = "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。\nこのカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを6個のせる。";
    let left = |text: &str| {
        let balloon = trainer(CARD.0, TrainerKind::Tool, balloon);
        let you = mine().active(pokemon(USER).tools([CARD]));
        let mut game = scenario(attacker(Some(40), text), balloon, you, foe()).build();
        game.use_attack(0);
        game.end_turn();
        assert_main(&mut game, YOU);
        game.active(YOU).tools().len()
    };
    assert_eq!(left(""), 0);
    assert_eq!(left(WICKED), 1);
}

/// 「ねじれたスプーン」のポケモンのどうぐは、働き続ける。スタジアムの効果はなくなる（公式 Q&A のダーテング
/// 「よこしまなかぜ」）。
#[test]
fn a_twisted_spoon_keeps_working_in_a_wicked_wind() {
    let spoon = "このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。(すでに受けている効果はなくならない。)";
    let mut boxed = named(OTHER, "はこ");
    boxed.abilities.push(ability(ITEM_BOX));
    boxed.retreat = RetreatCost(4);
    let extra = vec![
        CardData::Pokemon(boxed),
        trainer(EXTRA.0, TrainerKind::Tool, spoon),
        trainer(THIRD.0, TrainerKind::Tool, HEAVY_PAD),
    ];
    let valley = trainer(CARD.0, TrainerKind::Stadium, VALLEY);
    let user = typed(attacker(Some(40), WICKED), EnergyType::Metal);
    let you = mine().active(USER).hand([CARD]);
    let foe = theirs().active(pokemon(OTHER).tools([EXTRA, THIRD]));
    let mut game = scenario_with(user, valley, extra, you, foe).build();
    game.play(CARD);
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(seen(&game, OPPONENT, max_hp), 250);
    game.use_attack(0);
    assert_eq!(counters(&mut game, YOU), 5);
}

// --- ダメカン ---

const STAB: &str = "このワザを受けたポケモンがどくなら、ポケモンチェックのとき、そのどくでのせるダメカンの数が3個多くなる。（この効果は重なる。）";

/// 重なる。どくでなければ何も起きず、もう 1 度どくにすると 1 個にもどる。
#[effect_test(
    "このワザを受けたポケモンがどくなら、ポケモンチェックのとき、そのどくでのせるダメカンの数が3個多くなる。（この効果は重なる。）"
)]
fn a_poison_stab_deepens_the_poison() {
    let mut user = attacker(None, STAB);
    user.attacks[1] = attack(None, POISON);
    let mut target = named(EXTRA, "たえる");
    target.hp = ptcg_engine::Hp(400);
    let foe = theirs().active(EXTRA);
    let mut game = with_extra(user, [target], mine().active(USER), foe);
    // どくでないので、何も起きない。
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 0);
    game.end_turn();
    let mut placed = Vec::new();
    let mut before = 0;
    for attack in [1, 0, 0, 1] {
        game.use_attack(attack);
        let now = counters(&mut game, OPPONENT);
        placed.push(now - before);
        game.end_turn();
        // 相手の番のあとのポケモンチェックでも、同じ数をのせる。
        before = counters(&mut game, OPPONENT);
    }
    assert_eq!(placed, [1, 4, 7, 1]);
}

/// 相手のバトルポケモンのにげるためのエネルギーの数ぶん。
#[effect_test(
    "このポケモンが、相手のポケモンから受けるワザのダメージは、相手のバトルポケモンのにげるために必要なエネルギーの数×10ダメージぶん、小さくなる。"
)]
fn a_heavy_bumper_softens_heavy_attackers() {
    let text = "このポケモンが、相手のポケモンから受けるワザのダメージは、相手のバトルポケモンのにげるために必要なエネルギーの数×10ダメージぶん、小さくなる。";
    for (cost, taken) in [(0, 5), (1, 4), (4, 1)] {
        let mut heavy = named(EXTRA, "おもい");
        heavy.retreat = RetreatCost(cost);
        let foe = theirs().active(EXTRA);
        let mut game = with_extra(gifted(text), [heavy], mine().active(USER), foe);
        game.end_turn();
        game.use_attack(0);
        assert_eq!(counters(&mut game, YOU), taken);
    }
}

/// ベンチのダメカンだけを、バトルポケモンにもベンチポケモンにものせ替えられる。
#[effect_test(
    "相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。"
)]
fn a_playful_hurt_moves_counters_from_the_bench() {
    let text = "相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手の場のポケモンに好きなようにのせ替える。";
    let foe = theirs()
        .active(pokemon(FIGHTER).counters(1))
        .bench(pokemon(PLAIN).counters(2))
        .bench(PSYCHIC);
    let you = mine().active(USER);
    let mut game = scenario(attacker(None, text), plain_card(), you, foe).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [PLAIN]);
    choose(&mut game, PLAIN);
    assert_eq!(offered(&mut game), [FIGHTER, PSYCHIC]);
    choose(&mut game, FIGHTER);
    choose(&mut game, PLAIN);
    choose(&mut game, PSYCHIC);
    if game.waiting().1 != DecisionKind::MainAction {
        game.done();
    }
    assert_eq!(counters(&mut game, OPPONENT), 2);
    let bench = [0, 1].map(|index| bench_counters(&game, OPPONENT, index));
    assert_eq!(bench, [0, 1]);
}

/// にげられないのは、呼び出したポケモンだけ。
#[effect_test(
    "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。次の相手の番、このワザを受けたポケモンは、にげられない。"
)]
fn a_lured_pokemon_cannot_retreat() {
    let text = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。次の相手の番、このワザを受けたポケモンは、にげられない。";
    let foe = theirs()
        .active(FIGHTER)
        .bench(pokemon(PLAIN).energies([FIRE]))
        .bench(PSYCHIC);
    let you = mine().active(USER);
    let mut game = scenario(attacker(None, text), plain_card(), you, foe).build();
    game.use_attack(0);
    choose(&mut game, PLAIN);
    assert_main(&mut game, OPPONENT);
    assert_eq!(active(&game, OPPONENT), PLAIN);
    assert!(!game.offers(Choice::Retreat));
    next_turn_of(&mut game, OPPONENT);
    assert!(game.offers(Choice::Retreat));
}
