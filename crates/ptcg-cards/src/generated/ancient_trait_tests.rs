//! 古代能力と 2 つのタイプ（#330）が、カードの効果文どおりに対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, YOU, pokemon};
use ptcg_engine::{
    CardCatalog, CardId, CardTag, CardTags, Choice, DecisionKind, EnergyType, Resistance, Stage,
    TrainerKind, Weakness, WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, FIGHTER, FIRE, GRASS, GRASS_POKEMON, ITEM, PLAIN, TOOL, USER, WATER, active,
    active_ability, assert_main, bench_counters, can_play, choose, count, energies, foe, offered,
    plain_card, scenario, scenario_with, side, user, with_attack,
};
use crate::data::{AncientTrait, CardData, Pokemon, SpecialEnergy};
use crate::testing::{ability, attack, basic, db, trainer};

const DELTA_EVOLUTION: &str =
    "このカードは、最初の自分の番や出したばかりのポケモンからでも、手札から進化できる。";
const DELTA_PLUS: &str =
    "このポケモンが、ワザのダメージで相手のポケモンをきぜつさせたなら、サイドを1枚多くとる。";
const DELTA_WILD: &str =
    "このポケモンが、相手の草炎水雷ポケモンから受けるワザのダメージは、「-20」される。";
const THETA_STOP: &str = "このポケモンは、相手のポケモンからの特性の効果を受けない。";
const THETA_DOUBLE: &str = "このポケモンは、「ポケモンのどうぐ」を2枚までつけられる。";
const THETA_MAX: &str = "このポケモンになったとき、このポケモンのHPをすべて回復する。";
const OMEGA_BARRIER: &str = "このポケモンは、相手が使うトレーナーズの効果を受けない。（ポケモンのどうぐ・スタジアムはのぞく。）";
const OMEGA_BARRAGE: &str = "このポケモンは、ワザを2回連続で使える。（1回目で相手のバトルポケモンがきぜつしたなら、次のポケモンが出た後、2回目を使う。）";
const ALPHA_GROWTH: &str = "このポケモンに、手札からエネルギーをつけるとき、同時に2枚までつけられる。（ワザ・特性・トレーナーズでつける場合はのぞく。）";
const ALPHA_RECOVERY: &str = "このポケモンのHPが回復するとき、その回復する量は2倍になる。";

/// おたがいの場の特性をなくす。
const NEGATES: &str = "このポケモンに「ポケモンのどうぐ」がついているなら、おたがいの場・手札・トラッシュのカードに書かれている特性（「ダストオキシン」をのぞく）は、すべてなくなる。";
const HEALS_60: &str =
    "自分のポケモンを1匹選び、そのポケモンのHPを「60」回復し、特殊状態もすべて回復する。";
const GUST: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";
const DISCARDING_ENERGY: &str = "このカードは、手札からポケモンにつけるとき、自分の手札を1枚トラッシュしなければつけられない。このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。";

const BASE: CardId = CardId(101);
const OTHER: CardId = CardId(102);

/// `text` の古代能力と、50 ダメージのワザを持つ [`USER`]。
fn traited(text: &str) -> Pokemon {
    let mut user = user();
    user.ancient_trait = Some(AncientTrait {
        name: "古代能力".to_owned(),
        text: text.to_owned(),
    });
    user.tags = CardTags::new([CardTag::AncientTrait]).unwrap();
    user.attacks.push(attack(Some((50, None)), ""));
    user
}

/// 「ふつう」から進化する `pokemon`。
fn from_plain(mut pokemon: Pokemon) -> Pokemon {
    pokemon.stage = Stage::Stage1;
    pokemon.evolves_from = Some("ふつう".to_owned());
    pokemon
}

fn gifted(id: CardId, text: &str) -> CardData {
    let mut pokemon = basic(id.0, "もちぬし", 200);
    pokemon.abilities.push(ability(text));
    pokemon.attacks.push(attack(Some((50, None)), ""));
    CardData::Pokemon(pokemon)
}

fn evolution(game: &Game) -> Choice {
    Choice::Evolve {
        card: game.in_hand(YOU, USER),
        target: game.active(YOU).card(),
    }
}

fn attach(game: &mut Game, id: CardId) {
    let energy = game.in_hand(YOU, id);
    let to = game.active(YOU).card();
    game.apply(Choice::Attach { energy, to });
}

/// 最初の自分の番でも、出したばかりのポケモンからでも、手札から進化できる。
#[test]
fn delta_evolution_does_not_wait() {
    for (text, works) in [(DELTA_EVOLUTION, true), (THETA_MAX, false)] {
        for turn in [1, 2] {
            let you = side().active(PLAIN).hand([USER]).deck([FIRE; 5]);
            let game = scenario(from_plain(traited(text)), plain_card(), you, foe());
            let mut game = game.turn(turn).build();
            if game.waiting().0 != YOU {
                continue;
            }
            assert_eq!(game.offers(evolution(&game)), works, "{turn}");
        }
        let you = side().active(FIGHTER).hand([PLAIN, USER]).deck([FIRE; 5]);
        let mut game = scenario(from_plain(traited(text)), plain_card(), you, foe()).build();
        let card = game.in_hand(YOU, PLAIN);
        game.apply(Choice::PlayBasic { card });
        let choice = Choice::Evolve {
            card: game.in_hand(YOU, USER),
            target: game.bench(YOU, 0).card(),
        };
        assert_eq!(game.offers(choice), works);
    }
}

/// ベンチポケモンをきぜつさせても、1 枚多くとる。
#[test]
fn delta_plus_takes_one_more_prize() {
    let spread = "相手のベンチポケモン1匹にも、50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    for (text, taken) in [(DELTA_PLUS, 4), (THETA_MAX, 2)] {
        let mut user = traited(text);
        user.attacks.push(attack(Some((50, None)), spread));
        let hurt = |id, counters| pokemon(id).counters(counters);
        let foe = side()
            .active(hurt(FIGHTER, 15))
            .bench(hurt(PLAIN, 5))
            .bench(PLAIN)
            .deck([FIRE; 9]);
        let you = side().active(USER).deck([FIRE; 9]);
        let mut game = scenario(user, plain_card(), you, foe).build();
        game.use_attack(1);
        let target = game.bench(OPPONENT, 0).card();
        game.choose(target);
        // きぜつしたポケモンの代わりと、とるサイドを、どれも最初の選択肢で決める。
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(count(&game, YOU, Zone::Prizes), 6 - taken);
    }
}

/// 決めた 4 つのタイプのポケモンからだけ。2 つのタイプがどちらも当てはまっても、1 回だけ減る（公式 Q&A の
/// ボルケニオンEX）。
#[test]
fn delta_wild_weakens_four_types_once() {
    use EnergyType as T;
    for (first, second, counters) in [
        (T::Fire, None, 3),
        (T::Fire, Some(T::Water), 3),
        (T::Darkness, Some(T::Grass), 3),
        (T::Darkness, None, 5),
    ] {
        let mut attacker = basic(OTHER.0, "こうげき", 200);
        (attacker.pokemon_type, attacker.second_type) = (first, second);
        attacker.attacks.push(attack(Some((50, None)), ""));
        let extra = vec![CardData::Pokemon(attacker)];
        let foe = side().active(USER).deck([FIRE; 5]);
        let you = side().active(OTHER);
        let mut game = scenario_with(traited(DELTA_WILD), plain_card(), extra, you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(OPPONENT).0, counters);
    }
}

/// 相手の特性の効果だけを受けない。自分の特性の効果と、ワザを使う相手のポケモンへの効果は受ける。
#[test]
fn theta_stop_ignores_the_opponents_abilities() {
    let pollen = "このポケモンがバトル場にいるかぎり、相手のたねポケモンはワザが使えない。";
    for (text, usable) in [(THETA_STOP, true), (THETA_DOUBLE, false)] {
        let extra = vec![gifted(OTHER, pollen)];
        let foe = side().active(OTHER).deck([FIRE; 5]);
        let you = side().active(USER);
        let mut game = scenario_with(traited(text), plain_card(), extra, you, foe).build();
        assert_eq!(!game.offered_attacks().is_empty(), usable);
    }
    // バトルポケモンを入れ替える特性でも、入れ替わらない（公式 Q&A のスイクン「いてつくすいりゅう」）。
    let gust = "このポケモンがバトル場にいるなら、自分の番に1回使える。相手のバトルポケモンをベンチポケモンと入れ替える。［バトル場に出すポケモンは相手が選ぶ。］";
    for (text, now_active) in [(THETA_STOP, USER), (THETA_DOUBLE, PLAIN)] {
        let extra = vec![gifted(OTHER, gust)];
        let foe = side().active(USER).bench(PLAIN).deck([FIRE; 5]);
        let you = side().active(OTHER);
        let mut game = scenario_with(traited(text), plain_card(), extra, you, foe).build();
        game.apply(active_ability(&game));
        choose(&mut game, PLAIN);
        assert_main(&mut game, YOU);
        assert_eq!(active(&game, OPPONENT), now_active);
    }
}

/// 古代能力は特性ではないので、特性をなくす効果を受けない（公式 Q&A のゴルーグ「ダブルタイプ」とダストオキシン）。
#[test]
fn ancient_traits_are_not_abilities() {
    let extra = || vec![gifted(OTHER, NEGATES)];
    let dual = "このポケモンは、「ポケモンのどうぐ」を2枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）";
    let mut by_ability = user();
    by_ability.abilities.push(ability(dual));
    for (user, works) in [(traited(THETA_DOUBLE), true), (by_ability, false)] {
        let you = side().active(pokemon(USER).tools([TOOL])).hand([TOOL]);
        let foe = side().active(pokemon(OTHER).tools([TOOL])).deck([FIRE; 5]);
        let mut game = scenario_with(user, plain_card(), extra(), you, foe).build();
        let tool = game.in_hand(YOU, TOOL);
        let to = game.active(YOU).card();
        assert_eq!(game.offers(Choice::AttachTool { tool, to }), works);
    }
    let cards = vec![CardData::Pokemon(traited(THETA_DOUBLE))];
    let db = db(cards);
    assert!(db.is_supported(USER));
    assert!(CardCatalog::abilities(&*db, USER).is_empty());
    assert_eq!(CardCatalog::ancient_trait(&*db, USER).len(), 1);
}

/// 進化したときに、ダメカンがすべて取れる。回復できないポケモンでは取れない。
#[test]
fn theta_max_heals_on_evolving() {
    let no_heal = "このポケモンがいるかぎり、おたがいのポケモン全員のHPは、回復しない。";
    for (text, active, left) in [
        (THETA_MAX, FIGHTER, 0),
        (THETA_MAX, OTHER, 7),
        (DELTA_EVOLUTION, FIGHTER, 7),
    ] {
        let you = side()
            .active(pokemon(PLAIN).counters(7))
            .hand([USER])
            .deck([FIRE; 5]);
        let foe = side().active(active).deck([FIRE; 5]);
        let extra = vec![gifted(OTHER, no_heal)];
        let user = from_plain(traited(text));
        let mut game = scenario_with(user, plain_card(), extra, you, foe).build();
        let choice = evolution(&game);
        game.apply(choice);
        assert_main(&mut game, YOU);
        assert_eq!(game.damage_counters(YOU).0, left);
    }
}

/// 相手のサポートとグッズの効果だけを受けない（公式 Q&A のフラダリとクラッシュハンマー）。選んでも、何も起きない。
#[test]
fn omega_barrier_ignores_items_and_supporters() {
    for (text, now_active) in [(OMEGA_BARRIER, FIGHTER), (THETA_DOUBLE, USER)] {
        let foe = side()
            .active(FIGHTER)
            .bench(USER)
            .bench(PLAIN)
            .deck([FIRE; 5]);
        let you = side().active(FIGHTER).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Supporter, GUST);
        let mut game = scenario(traited(text), card, you, foe).build();
        game.play(CARD);
        choose(&mut game, USER);
        assert_main(&mut game, YOU);
        assert_eq!(active(&game, OPPONENT), now_active);
    }
    // 自分のサポートの効果は受ける。
    let you = side().active(pokemon(USER).counters(10)).hand([CARD]);
    let card = trainer(CARD.0, TrainerKind::Supporter, HEALS_60);
    let mut game = scenario(traited(OMEGA_BARRIER), card, you, foe()).build();
    assert!(can_play(&mut game));
}

/// 1 回目のあと、もう 1 回使うかを選べる。
#[test]
fn omega_barrage_attacks_twice() {
    let you = side().active(USER);
    let mut game = scenario(traited(OMEGA_BARRAGE), plain_card(), you, foe()).build();
    game.use_attack(0);
    assert_eq!(game.waiting().0, YOU);
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 10);
}

/// 同時に 2 枚までつけられ、1 枚だけでもよい。番に 1 回なのは変わらない。
#[test]
fn alpha_growth_attaches_two_energies_at_once() {
    for (second, attached, left) in [(Some(WATER), 2, 1), (None, 1, 2)] {
        let you = side()
            .active(USER)
            .hand([FIRE, WATER, FIRE])
            .deck([FIRE; 5]);
        let mut game = scenario(traited(ALPHA_GROWTH), plain_card(), you, foe()).build();
        attach(&mut game, FIRE);
        assert_eq!(offered(&mut game), [FIRE, WATER]);
        if let Some(second) = second {
            choose(&mut game, second);
        } else {
            game.done();
        }
        assert_main(&mut game, YOU);
        assert_eq!(energies(&game, YOU), attached);
        assert_eq!(count(&game, YOU, Zone::Hand), left);
        let energy = game.in_hand(YOU, FIRE);
        let to = game.active(YOU).card();
        assert!(!game.offers(Choice::Attach { energy, to }));
    }
    // ほかのポケモンには 1 枚だけ。
    let you = side().active(PLAIN).bench(USER).hand([FIRE, WATER]);
    let mut game = scenario(traited(ALPHA_GROWTH), plain_card(), you, foe()).build();
    attach(&mut game, FIRE);
    assert_main(&mut game, YOU);
    assert_eq!(energies(&game, YOU), 1);
}

/// つけるためのコストは、つける 2 枚からは払えない。払えないなら、同時につけられない。
#[test]
fn alpha_growth_pays_for_each_energy() {
    let aurora = CardData::SpecialEnergy(SpecialEnergy {
        id: CARD,
        name: "オーロラエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: DISCARDING_ENERGY.to_owned(),
    });
    let game = |hand: Vec<CardId>| {
        let you = side().active(USER).hand(hand).deck([FIRE; 5]);
        scenario(traited(ALPHA_GROWTH), aurora.clone(), you, foe()).build()
    };
    let mut both = game(vec![CARD, FIRE, ITEM]);
    attach(&mut both, CARD);
    choose(&mut both, FIRE);
    // 残りはグッズだけ。1 枚しかなければ、選ばずに払ってもよい。
    while both.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(&mut both), [ITEM]);
        choose(&mut both, ITEM);
    }
    assert_eq!(energies(&both, YOU), 2);
    assert_eq!(both.ids(YOU, Zone::Discard), [ITEM]);

    let mut one = game(vec![CARD, FIRE]);
    attach(&mut one, CARD);
    while one.waiting().1 != DecisionKind::MainAction {
        choose(&mut one, FIRE);
    }
    assert_eq!(energies(&one, YOU), 1);
    assert_eq!(one.ids(YOU, Zone::Discard), [FIRE]);
}

/// 回復する量が 2 倍になる。
#[test]
fn alpha_recovery_doubles_healing() {
    for (text, left) in [(ALPHA_RECOVERY, 3), (THETA_MAX, 9)] {
        let you = side().active(pokemon(USER).counters(15)).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Supporter, HEALS_60);
        let mut game = scenario(traited(text), card, you, foe()).build();
        game.play(CARD);
        while game.waiting().1 != DecisionKind::MainAction {
            choose(&mut game, USER);
        }
        assert_eq!(game.damage_counters(YOU).0, left);
    }
}

/// ゲンシカイキも M進化ポケモンなので、なると番が終わる。そのポケモンのソウルリンクがついていれば続く。古代能力の
/// 回復は、番が終わる前に働く。
#[test]
fn primal_reversion_ends_the_turn() {
    let link =
        "このカードをつけているポケモンが「ゲンシグラードンEX」になっても、自分の番は終わらない。";
    let text =
        "場にスタジアムが出ているなら、100ダメージを追加。その後、そのスタジアムをトラッシュする。";
    for (tools, player) in [(vec![CARD], YOU), (vec![], OPPONENT)] {
        let old_ex = [CardTag::OldEx, CardTag::RuleBox];
        let mut base = basic(BASE.0, "グラードンEX", 180);
        base.pokemon_type = EnergyType::Fighting;
        base.tags = CardTags::new(old_ex).unwrap();
        let mut primal = traited(THETA_MAX);
        primal.name = "ゲンシグラードンEX".to_owned();
        primal.pokemon_type = EnergyType::Fighting;
        primal.stage = Stage::Mega;
        primal.evolves_from = Some("グラードンEX".to_owned());
        primal.tags = CardTags::new(old_ex.into_iter().chain([
            CardTag::MegaEvolution,
            CardTag::Primal,
            CardTag::AncientTrait,
        ]))
        .unwrap();
        primal.attacks = vec![attack(Some((100, super::more_tests::PLUS)), text)];
        let you = side()
            .active(pokemon(BASE).tools(tools).counters(4))
            .hand([USER])
            .deck([FIRE; 5]);
        let tool = trainer(CARD.0, TrainerKind::Tool, link);
        let extra = vec![CardData::Pokemon(base)];
        let mut game = scenario_with(primal, tool, extra, you, foe()).build();
        let choice = evolution(&game);
        game.apply(choice);
        assert_main(&mut game, player);
        assert_eq!(active(&game, YOU), USER);
        assert_eq!(game.damage_counters(YOU).0, 0);
    }
}

// --- 2 つのタイプ ---

/// 炎と水の [`USER`]。
fn fire_and_water() -> Pokemon {
    let mut user = user();
    user.second_type = Some(EnergyType::Water);
    user.attacks.push(attack(Some((50, None)), ""));
    user
}

/// どちらのタイプでも、弱点と抵抗力を計算する（公式 Q&A のエンテイ&ライコウLEGEND）。
#[test]
fn either_type_meets_weakness_and_resistance() {
    use EnergyType as T;
    for (weak, resisted, counters) in [
        (Some(T::Fire), None, 10),
        (Some(T::Water), None, 10),
        (Some(T::Grass), None, 5),
        (None, Some(T::Fire), 3),
        (None, Some(T::Water), 3),
        (Some(T::Water), Some(T::Fire), 8),
    ] {
        let mut target = basic(OTHER.0, "まと", 200);
        target.weakness = weak.map(|energy_type| Weakness {
            energy_type,
            modifier: WeaknessModifier::Times(2),
        });
        target.resistance = resisted.map(|energy_type| Resistance {
            energy_type,
            minus: 20,
        });
        let extra = vec![CardData::Pokemon(target)];
        let foe = side().active(OTHER).deck([FIRE; 5]);
        let you = side().active(USER);
        let mut game = scenario_with(fire_and_water(), plain_card(), extra, you, foe).build();
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(OPPONENT).0, counters);
    }
}

/// 場でも山札でも、どちらのタイプのポケモンとしてもあつかう（公式 Q&A のシャンデラ「ソウルバーナー」と
/// ロイヤルマスク）。
#[test]
fn both_types_count_in_and_out_of_play() {
    let search =
        "自分の山札から水ポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。";
    let you = side()
        .active(FIGHTER)
        .hand([CARD])
        .deck([USER, GRASS_POKEMON, FIRE]);
    let card = trainer(CARD.0, TrainerKind::Item, search);
    let mut game = scenario(fire_and_water(), card, you, foe()).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [USER]);

    // 観測でも、カードに並んでいる順の 2 つ。
    let you = side().active(USER);
    let game = scenario(fire_and_water(), plain_card(), you, foe()).build();
    let seen = game.state().observe(OPPONENT);
    let stats = seen.player(YOU).active().unwrap().stats().unwrap();
    assert_eq!(stats.types(), [EnergyType::Fire, EnergyType::Water]);
}

/// タイプの数は、2 つと数える（公式 Q&A のカクレオン「カラフルウィップ」）。
#[test]
fn both_types_are_counted() {
    let shown =
        "自分の手札からポケモンを好きなだけ相手に見せて、見せたポケモンのタイプの数×30ダメージ。";
    let times = Some(ptcg_engine::DamageMark::Times);
    let mut showing = basic(OTHER.0, "みせる", 200);
    showing.attacks.push(attack(Some((30, times)), shown));
    let extra = vec![CardData::Pokemon(showing)];
    let you = side().active(OTHER).hand([USER]);
    let mut game = scenario_with(fire_and_water(), plain_card(), extra, you, foe()).build();
    game.use_attack(0);
    choose(&mut game, USER);
    if game.waiting().0 == YOU {
        game.done();
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 6);
}

/// 「それぞれちがうタイプ」では、どちらかのタイプが重なるポケモンを一緒に選べない（公式 Q&A のサニーゴ「みんなあつまれ」）。
#[test]
fn a_shared_type_is_not_a_different_type() {
    let search = "自分の山札から、それぞれちがうタイプのポケモンを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let mut searching = basic(OTHER.0, "さがす", 200);
    searching.attacks.push(attack(None, search));
    let extra = vec![CardData::Pokemon(searching)];
    let deck = [USER, PLAIN, GRASS_POKEMON, FIRE];
    let you = side().active(OTHER).deck(deck);
    let mut game = scenario_with(fire_and_water(), plain_card(), extra, you, foe()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [USER, PLAIN, GRASS_POKEMON]);
    choose(&mut game, USER);
    assert_eq!(offered(&mut game), [GRASS_POKEMON]);
}

// --- 古代能力と 2 つのタイプのポケモンが持つワザ ---

/// 自分のベンチポケモンに好きなようにつけ、つけたポケモンだけを回復する。
#[effect_test(
    "のぞむなら、自分の手札から草エネルギーを2枚まで選び、ベンチポケモンに好きなようにつけてよい。その後、つけたポケモンのHPをすべて回復する。"
)]
fn attaching_from_the_hand_heals_the_receivers() {
    let text = "のぞむなら、自分の手札から草エネルギーを2枚まで選び、ベンチポケモンに好きなようにつけてよい。その後、つけたポケモンのHPをすべて回復する。";
    let you = side()
        .active(USER)
        .bench(pokemon(PLAIN).counters(5))
        .bench(pokemon(GRASS_POKEMON).counters(4))
        .hand([GRASS, FIRE, GRASS]);
    let mut game = with_attack(Some((50, None)), text, you, foe()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [GRASS]);
    choose(&mut game, GRASS);
    game.done();
    choose(&mut game, GRASS);
    let receiver = game.bench(YOU, 1).card();
    game.choose(receiver);
    assert_main(&mut game, OPPONENT);
    assert_eq!(bench_counters(&game, YOU, 0), 5);
    assert_eq!(bench_counters(&game, YOU, 1), 0);
    assert_eq!(game.bench(YOU, 1).energies().len(), 1);
}

/// ベンチポケモンでも、弱点と抵抗力を計算する。
#[effect_test(
    "相手のベンチポケモンを2匹選び、それぞれに30ダメージ。このワザのダメージは、ベンチポケモンに与えても、弱点・抵抗力の計算をする。"
)]
fn weakness_applies_to_two_benched_pokemon() {
    let text = "相手のベンチポケモンを2匹選び、それぞれに30ダメージ。このワザのダメージは、ベンチポケモンに与えても、弱点・抵抗力の計算をする。";
    let mut user = user();
    user.attacks.push(attack(None, text));
    let mut weak = basic(OTHER.0, "よわい", 200);
    weak.weakness = Some(Weakness {
        energy_type: EnergyType::Fire,
        modifier: WeaknessModifier::Times(2),
    });
    let mut sturdy = basic(BASE.0, "かたい", 200);
    sturdy.resistance = Some(Resistance {
        energy_type: EnergyType::Fire,
        minus: 20,
    });
    let extra = vec![CardData::Pokemon(weak), CardData::Pokemon(sturdy)];
    let foe = side()
        .active(FIGHTER)
        .bench(OTHER)
        .bench(BASE)
        .deck([FIRE; 5]);
    let you = side().active(USER);
    let mut game = scenario_with(user, plain_card(), extra, you, foe).build();
    game.use_attack(0);
    choose(&mut game, OTHER);
    if game.waiting().0 == YOU {
        choose(&mut game, BASE);
    }
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 0);
    assert_eq!(bench_counters(&game, OPPONENT, 0), 6);
    assert_eq!(bench_counters(&game, OPPONENT, 1), 1);
}

/// ベンチの「ポケモンEX」だけがダメージを受け、エネルギーは 1 匹にまとめてつけ替える。
#[effect_test(
    "このポケモンについているエネルギーを2個選び、自分のベンチポケモン1匹につけ替える。相手のベンチの「ポケモンEX」全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力の計算をしない。］"
)]
fn a_tidal_storm_moves_energies_and_hits_benched_ex() {
    let text = "このポケモンについているエネルギーを2個選び、自分のベンチポケモン1匹につけ替える。相手のベンチの「ポケモンEX」全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力の計算をしない。］";
    let mut user = user();
    user.attacks.push(attack(Some((150, None)), text));
    let mut old_ex = basic(OTHER.0, "イーエックス", 200);
    old_ex.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    let extra = vec![CardData::Pokemon(old_ex)];
    let foe = side()
        .active(FIGHTER)
        .bench(OTHER)
        .bench(PLAIN)
        .bench(OTHER)
        .deck([FIRE; 5]);
    let you = side()
        .active(pokemon(USER).energies([WATER; 4]))
        .bench(PLAIN)
        .bench(PLAIN);
    let mut game = scenario_with(user, plain_card(), extra, you, foe).build();
    game.use_attack(0);
    for _ in 0..2 {
        choose(&mut game, WATER);
    }
    let receiver = game.bench(YOU, 1).card();
    game.choose(receiver);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(OPPONENT).0, 15);
    assert_eq!(
        [0, 1, 2].map(|i| bench_counters(&game, OPPONENT, i)),
        [3, 0, 3]
    );
    assert_eq!(energies(&game, YOU), 2);
    assert_eq!(game.bench(YOU, 1).energies().len(), 2);
}
