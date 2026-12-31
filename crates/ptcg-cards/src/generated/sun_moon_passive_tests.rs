//! サン＆ムーン期の、場にあるかぎり働くカードと、次の番まで続くワザの効果（#344）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace::Heads, CoinFace::Tails, DecisionKind, EnergyType,
    PlayerId, RetreatCost, SpecialCondition, Stage, TrainerKind, TriggerTiming, Weakness,
    WeaknessModifier, Zone,
};

use super::more_tests::{
    CARD, DARKNESS, FIGHTER, FIRE, PLAIN, TOOL, USER, WATER, ability_of, assert_main,
    bench_counters, choose, count, energies, foe, offered, plain_card, scenario, scenario_with,
    side,
};
use super::sun_moon_mechanism_tests::{gx, lent, next_own_turn_of, settle, tagged, typed};
use super::xy_mechanism_tests::{
    attacker, counters, evolves, gifted, mine, named, theirs, with_extra,
};
use crate::data::{CardData, Pokemon, SpecialEnergy};
use crate::testing::{ability, attack, trainer};

/// 場面ごとに足すカード。
const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const THIRD: CardId = CardId(42);

const DRAW_TWO: &str = "自分の山札を2枚引く。";
const DRAW: &str = "自分の番に1回使える。自分の山札を1枚引く。";
const BLOWER: &str = "場にある「ポケモンのどうぐ」または「スタジアム」を、2枚までトラッシュする。";
const NO_TOOLS: &str = "おたがいの場にある「ポケモンのどうぐ」の効果は、すべてなくなる。";
const HEAL: &str = "自分のポケモン1匹のHPを「30」回復する。";
const KNOCK_OUT: &str = "相手のバトルポケモンをきぜつさせる。";
const BREAK_STADIUM: &str = "場に出ているスタジアムをトラッシュする。";

const HEAT_FACTORY: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札にある炎エネルギーを、1枚トラッシュしてよい。トラッシュした場合、自分の山札を3枚引く。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
const LIFE_FOREST: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の草ポケモン1匹のHPを「60」回復し、特殊状態もすべて回復してよい。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
const WONDER_LABYRINTH: &str = "おたがいの場のポケモン（フェアリーポケモンをのぞく）が使うワザに必要なエネルギーは、それぞれ無色エネルギー1個ぶん多くなる。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
const THUNDER_MOUNTAIN: &str = "おたがいの場の雷ポケモンが使うワザに必要なエネルギーは、それぞれ雷エネルギー1個ぶん少なくなる。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
const BLACK_MARKET: &str = "おたがいの悪エネルギーがついている悪ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";

/// 山札を 2 枚引く、名前が `name` のグッズ。
fn item(id: CardId, name: &str) -> CardData {
    let mut card = trainer(id.0, TrainerKind::Item, DRAW_TWO);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

/// `text` のスタジアムを自分が出している場面。
fn on_stadium(text: &str, user: Pokemon, extra: Vec<CardData>, you: Side, foe: Side) -> Game {
    let card = trainer(CARD.0, TrainerKind::Stadium, text);
    scenario_with(user, card, extra, you.stadium(CARD), foe).build()
}

fn weak_to(mut pokemon: Pokemon, energy_type: EnergyType) -> Pokemon {
    pokemon.weakness = Some(Weakness {
        energy_type,
        modifier: WeaknessModifier::Times(2),
    });
    pokemon
}

fn stadiums(game: &Game) -> usize {
    PlayerId::ALL
        .into_iter()
        .map(|player| count(game, player, Zone::Stadium))
        .sum()
}

/// とったサイドの枚数。
fn taken(game: &mut Game) -> usize {
    settle(game);
    6 - count(game, YOU, Zone::Prizes)
}

// --- グッズとサポートの効果を受けない ◇ のスタジアム ---

/// グッズもサポートも使えるが、スタジアムはトラッシュされない。ワザの効果は受ける（公式 Q&A）。
#[test]
fn a_prism_stadium_ignores_items_and_supporters_only() {
    for text in [
        HEAT_FACTORY,
        LIFE_FOREST,
        WONDER_LABYRINTH,
        THUNDER_MOUNTAIN,
        BLACK_MARKET,
    ] {
        for kind in [TrainerKind::Item, TrainerKind::Supporter] {
            let blower = trainer(EXTRA.0, kind, BLOWER);
            let you = mine().active(USER).hand([EXTRA]);
            let foe = theirs().active(pokemon(FIGHTER).tools([TOOL]));
            let user = attacker(Some(50), BREAK_STADIUM);
            let mut game = on_stadium(text, user, vec![blower], you, foe);
            game.play(EXTRA);
            choose(&mut game, TOOL);
            choose(&mut game, CARD);
            assert_main(&mut game, YOU);
            assert_eq!(stadiums(&game), 1);
            assert_eq!(count(&game, OPPONENT, Zone::Discard), 1);
        }
        let mut user = attacker(Some(50), BREAK_STADIUM);
        user.pokemon_type = EnergyType::Fairy;
        let mut game = on_stadium(text, user, Vec::new(), mine().active(USER), foe());
        game.use_attack(0);
        game.decision();
        assert_eq!(stadiums(&game), 0);
    }
}

/// スタジアムの効果がなくなっているあいだは、グッズでトラッシュされる（公式 Q&A に答えなし。#364）。
#[test]
fn a_negated_prism_stadium_is_discarded_by_an_item() {
    const NEGATE: &str = "次の相手の番の終わりまで、おたがいの場の「ポケモンのどうぐ」「スタジアム」の効果は、すべてなくなる。（新しく場に出したカードもふくむ。）";
    for (text, left) in [("", 1), (NEGATE, 0)] {
        let blower = trainer(EXTRA.0, TrainerKind::Item, BLOWER);
        let foe = theirs()
            .active(pokemon(FIGHTER).tools([TOOL]))
            .hand([EXTRA]);
        let user = attacker(Some(10), text);
        let mut game = on_stadium(HEAT_FACTORY, user, vec![blower], mine().active(USER), foe);
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        game.play(EXTRA);
        choose(&mut game, TOOL);
        choose(&mut game, CARD);
        assert_main(&mut game, OPPONENT);
        assert_eq!(stadiums(&game), left);
    }
}

/// 山札が無くても使える（公式 Q&A のヒートファクトリー◇）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札にある炎エネルギーを、1枚トラッシュしてよい。トラッシュした場合、自分の山札を3枚引く。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。"
)]
fn a_heat_factory_turns_fire_energy_into_cards() {
    let game = |hand: CardId, deck: usize| {
        let you = side().active(USER).hand([hand]).deck(vec![WATER; deck]);
        on_stadium(HEAT_FACTORY, named(USER, "ためす"), Vec::new(), you, foe())
    };
    for (deck, drawn) in [(9, 3), (0, 0)] {
        let mut game = game(FIRE, deck);
        game.apply(Choice::UseStadium);
        choose(&mut game, FIRE);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
        assert_eq!(game.ids(YOU, Zone::Discard), [FIRE]);
        assert!(!game.offers(Choice::UseStadium));
    }
    assert!(!game(WATER, 9).offers(Choice::UseStadium));
}

/// HP がまんたんでも、特殊状態なら選べる（公式 Q&A のライフフォレスト◇）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の草ポケモン1匹のHPを「60」回復し、特殊状態もすべて回復してよい。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。"
)]
fn a_life_forest_heals_a_grass_pokemon() {
    let asleep = SpecialCondition::Asleep;
    let game = |pokemon_type: EnergyType, hurt: u16, sleeping: bool| {
        let active = pokemon(USER).counters(hurt);
        let active = if sleeping {
            active.condition(asleep)
        } else {
            active
        };
        let user = typed(named(USER, "ためす"), pokemon_type);
        let you = mine().active(active).bench(pokemon(PLAIN).counters(3));
        on_stadium(LIFE_FOREST, user, Vec::new(), you, foe())
    };
    for (hurt, sleeping, left) in [(9, true, 3), (2, false, 0), (0, true, 0)] {
        let mut game = game(EnergyType::Grass, hurt, sleeping);
        game.apply(Choice::UseStadium);
        settle(&mut game);
        assert_eq!(counters(&mut game, YOU), left);
        assert_eq!(bench_counters(&game, YOU, 0), 3);
        assert!(!game.active(YOU).conditions().has(asleep));
    }
    assert!(!game(EnergyType::Grass, 0, false).offers(Choice::UseStadium));
    assert!(!game(EnergyType::Fire, 9, true).offers(Choice::UseStadium));
}

/// `energies` がついた `pokemon_type` のポケモンの、コストが `cost` のワザを、どちらの番でも使えるか。
fn payable(text: &str, pokemon_type: EnergyType, cost: &[EnergyType], energies: &[CardId]) -> bool {
    let mut user = typed(named(USER, "ためす"), pokemon_type);
    user.attacks[0].cost = cost.to_vec();
    let active = || pokemon(USER).energies(energies.iter().copied());
    let you = mine().active(active());
    let mut game = on_stadium(text, user, Vec::new(), you, theirs().active(active()));
    let yours = game.offered_attacks().contains(&0);
    game.end_turn();
    assert_eq!(game.offered_attacks().contains(&0), yours);
    yours
}

#[effect_test(
    "おたがいの場のポケモン（フェアリーポケモンをのぞく）が使うワザに必要なエネルギーは、それぞれ無色エネルギー1個ぶん多くなる。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。"
)]
fn a_labyrinth_makes_attacks_cost_more_except_for_fairies() {
    use EnergyType::{Fairy, Fire};
    let usable = |pokemon_type, energies: &[CardId]| {
        payable(WONDER_LABYRINTH, pokemon_type, &[Fire], energies)
    };
    assert!(!usable(Fire, &[FIRE]));
    assert!(usable(Fire, &[FIRE, WATER]));
    assert!(usable(Fairy, &[FIRE]));
}

#[effect_test(
    "おたがいの場の雷ポケモンが使うワザに必要なエネルギーは、それぞれ雷エネルギー1個ぶん少なくなる。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。"
)]
fn a_thunder_mountain_saves_a_lightning_energy() {
    use EnergyType::{Colorless, Fire, Lightning};
    let usable =
        |pokemon_type, cost: &[EnergyType]| payable(THUNDER_MOUNTAIN, pokemon_type, cost, &[FIRE]);
    assert!(usable(Lightning, &[Lightning, Colorless]));
    assert!(!usable(Lightning, &[Colorless, Colorless]));
    assert!(!usable(Fire, &[Lightning, Colorless]));
}

/// ワザのダメージできぜつしたときだけ。ワザの効果でスタジアムがトラッシュされていれば、少なくならない（公式 Q&A の
/// ブラックマーケット◇）。
#[effect_test(
    "おたがいの悪エネルギーがついている悪ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、とられるサイドは1枚少なくなる。 このスタジアムは、場に出ているかぎり、おたがいのプレイヤーが手札からグッズまたはサポートを出して使ったとき、その効果を受けない。"
)]
fn a_black_market_costs_a_prize() {
    use EnergyType::{Darkness, Fire};
    let prizes = |text: &str, pokemon_type: EnergyType, energy: CardId, index: u8| {
        let target = typed(named(EXTRA, "うける"), pokemon_type);
        let mut user = attacker(Some(50), text);
        user.attacks.push(attack(None, KNOCK_OUT));
        let weak = pokemon(EXTRA).counters(17).energies([energy]);
        let foe = theirs().active(weak).bench(PLAIN);
        let extra = vec![CardData::Pokemon(target)];
        let you = mine().active(USER);
        let mut game = on_stadium(BLACK_MARKET, user, extra, you, foe);
        game.use_attack(index);
        taken(&mut game)
    };
    assert_eq!(prizes("", Darkness, DARKNESS, 0), 0);
    assert_eq!(prizes("", Darkness, FIRE, 0), 1);
    assert_eq!(prizes("", Fire, DARKNESS, 0), 1);
    assert_eq!(prizes("", Darkness, DARKNESS, 2), 1);
    assert_eq!(prizes(BREAK_STADIUM, Darkness, DARKNESS, 0), 1);
}

// --- 次の相手の番まで続くワザの効果 ---

/// ワザを受けた「イシツブテ」が、手札の `card` を使えるようになったところ。`index` が 1 なら、効果の無いワザを使う。
fn trapped(index: u8, kind: TrainerKind, card: &str) -> Game {
    let user = attacker(
        Some(10),
        "次の相手の番、このワザを受けたポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。",
    );
    let you = mine().active(USER).bench(PLAIN);
    let hurt = |id| pokemon(id).counters(5);
    let foe = theirs().active(hurt(EXTRA)).bench(hurt(PLAIN));
    let foe = foe.hand([CARD, FIRE]);
    let extra = vec![CardData::Pokemon(named(EXTRA, "イシツブテ"))];
    let card = trainer(CARD.0, kind, card);
    let mut game = scenario_with(user, card, extra, you, foe).build();
    game.use_attack(index);
    assert_main(&mut game, OPPONENT);
    game
}

/// トレーナーズは使えるが、受けたポケモンは回復しない。次の番まで（公式 Q&A のアリアドス「トラップスレッド」）。
#[effect_test(
    "次の相手の番、このワザを受けたポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。"
)]
fn a_trapped_pokemon_is_not_healed_by_trainers() {
    let healed = |index: u8, kind: TrainerKind, target: CardId| {
        let mut game = trapped(index, kind, HEAL);
        let sum = |game: &mut Game| counters(game, OPPONENT) + bench_counters(game, OPPONENT, 0);
        let before = sum(&mut game);
        game.play(CARD);
        choose(&mut game, target);
        assert_main(&mut game, OPPONENT);
        before - sum(&mut game)
    };
    for kind in [TrainerKind::Item, TrainerKind::Supporter] {
        assert_eq!(healed(0, kind, EXTRA), 0);
        assert_eq!(healed(0, kind, PLAIN), 3);
        assert_eq!(healed(1, kind, EXTRA), 3);
    }
    let mut later = trapped(0, TrainerKind::Item, HEAL);
    later.end_turn();
    later.end_turn();
    later.play(CARD);
    choose(&mut later, EXTRA);
    assert_eq!(counters(&mut later, OPPONENT), 3);
}

/// つけるはずのエネルギーはトラッシュし、つけていないので山札は引けない（公式 Q&A のアリアドス「トラップスレッド」と
/// 溶接工）。
#[test]
fn no_cards_are_drawn_for_a_trapped_pokemon() {
    let weld = "自分の手札にある炎エネルギーを2枚まで、自分のポケモン1匹につける。その後、自分の山札を3枚引く。";
    let after = |target: CardId| {
        let mut game = trapped(0, TrainerKind::Supporter, weld);
        let hand = count(&game, OPPONENT, Zone::Hand);
        game.play(CARD);
        let mut picks = vec![FIRE, target];
        while game.waiting().1 != DecisionKind::MainAction {
            let offers = offered(&mut game);
            match picks.iter().position(|id| offers.contains(id)) {
                Some(next) => choose(&mut game, picks.remove(next)),
                None => game.done(),
            }
        }
        let kept = count(&game, OPPONENT, Zone::Hand) + 2 - hand;
        (energies(&game, OPPONENT), bench_energies(&game), kept)
    };
    assert_eq!(after(EXTRA), (0, 0, 0));
    assert_eq!(after(PLAIN), (0, 1, 3));
}

fn bench_energies(game: &Game) -> usize {
    game.bench(OPPONENT, 0).energies().len()
}

/// 山札から選んだ進化カードはトラッシュし、進化していないので、エネルギーもつけない（公式 Q&A のアリアドス
/// 「トラップスレッド」と、やみのいし、レッド&グリーン）。
#[test]
fn a_trapped_pokemon_is_not_evolved_from_the_deck() {
    let stone = "自分の場に「ムウマージ」「ドンカラス」「シャンデラ」「ギルガルド」（GXをふくむ）に進化できるポケモンがいるなら、その進化カードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンにも使える。）";
    let red = "自分の場のポケモン1匹から進化する「ポケモンGX」を、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。） 追加で、このカードを使うときに、自分の手札を2枚トラッシュしてよい。その場合、進化させたポケモンに、自分の山札にある基本エネルギーを2枚までつける。";
    let game = |index: u8, kind: TrainerKind, text: &str| {
        let trap = "次の相手の番、このワザを受けたポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
        let evolved = |id, name| evolves(named(id, name), Stage::Stage1, "ムウマ");
        let extra = [
            named(EXTRA, "ムウマ"),
            evolved(OTHER, "ムウマージ"),
            gx(evolved(THIRD, "ムウマージGX")),
            named(CardId(43), "ドンカラス"),
            named(CardId(44), "シャンデラ"),
            named(CardId(45), "ギルガルド"),
        ];
        let extra = extra.map(CardData::Pokemon).to_vec();
        let foe = theirs().active(EXTRA).bench(PLAIN);
        let foe = foe
            .hand([CARD, TOOL, TOOL])
            .deck([OTHER, THIRD, FIRE, FIRE]);
        let card = trainer(CARD.0, kind, text);
        let user = attacker(Some(10), trap);
        let mut game = scenario_with(user, card, extra, mine().active(USER), foe).build();
        game.use_attack(index);
        game.play(CARD);
        game
    };
    for (index, top) in [(0, EXTRA), (1, OTHER)] {
        let mut used = game(index, TrainerKind::Item, stone);
        choose(&mut used, OTHER);
        settle(&mut used);
        assert_eq!(used.id_of(used.active(OPPONENT).card()), top);
        assert!(!used.ids(OPPONENT, Zone::Deck).contains(&OTHER));
        let discarded = used.ids(OPPONENT, Zone::Discard).contains(&OTHER);
        assert_eq!(discarded, index == 0);
    }
    for (index, top, attached) in [(0, EXTRA, 0), (1, THIRD, 2)] {
        let mut used = game(index, TrainerKind::Supporter, red);
        used.yes();
        choose(&mut used, TOOL);
        choose(&mut used, TOOL);
        settle(&mut used);
        assert_eq!(used.id_of(used.active(OPPONENT).card()), top);
        assert_eq!(energies(&used, OPPONENT), attached);
        let discard = used.ids(OPPONENT, Zone::Discard);
        assert_eq!(discard.contains(&THIRD), index == 0);
        assert!(!discard.contains(&FIRE));
    }
}

/// 入れ替わらず、つけるはずのエネルギーはトラッシュする。相手のポケモンへの部分は行う（公式 Q&A）。
#[test]
fn a_trapped_pokemon_is_neither_switched_nor_fed() {
    let mut switched = trapped(
        0,
        TrainerKind::Supporter,
        "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、自分のバトルポケモンをベンチポケモンと入れ替える。",
    );
    switched.play(CARD);
    settle(&mut switched);
    assert_eq!(switched.id_of(switched.active(OPPONENT).card()), EXTRA);
    assert_eq!(switched.id_of(switched.active(YOU).card()), PLAIN);

    let mut fed = trapped(
        0,
        TrainerKind::Item,
        "自分の手札にあるエネルギーを1枚、自分の「イシツブテ」「ゴローン」「ゴローニャ」「イワークGX」「カラカラ」「サイホーン」「サイドン」「ウソッキー」の中から1匹につける。",
    );
    fed.play(CARD);
    settle(&mut fed);
    assert_eq!(energies(&fed, OPPONENT), 0);
    let mut discarded = fed.ids(OPPONENT, Zone::Discard);
    discarded.sort();
    assert_eq!(discarded, [CARD, FIRE]);
}

#[effect_test(
    "この番、手札から「キョウの罠」を出して使っていたなら、90ダメージ追加。「アンズ」を出して使っていたなら、次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。"
)]
fn a_ninja_art_follows_the_cards_played_this_turn() {
    let text = "この番、手札から「キョウの罠」を出して使っていたなら、90ダメージ追加。「アンズ」を出して使っていたなら、次の相手の番、このポケモンはたねポケモンからワザのダメージを受けない。";
    let game = |played: &[CardId], rival: Pokemon| {
        let extra = vec![
            item(EXTRA, "キョウの罠"),
            item(OTHER, "アンズ"),
            CardData::Pokemon(rival),
        ];
        let you = mine().active(USER).hand([EXTRA, OTHER]);
        let foe = theirs().active(THIRD);
        let user = attacker(Some(10), text);
        let mut game = scenario_with(user, plain_card(), extra, you, foe).build();
        for &card in played {
            game.play(card);
        }
        game.use_attack(0);
        let dealt = counters(&mut game, OPPONENT);
        game.use_attack(0);
        [dealt, counters(&mut game, YOU)]
    };
    let basic = || named(THIRD, "あいて");
    let evolved = || evolves(basic(), Stage::Stage1, "ふつう");
    assert_eq!(game(&[], basic()), [1, 5]);
    assert_eq!(game(&[EXTRA], basic()), [10, 5]);
    assert_eq!(game(&[OTHER], basic()), [1, 0]);
    assert_eq!(game(&[EXTRA, OTHER], basic()), [10, 0]);
    assert_eq!(game(&[OTHER], evolved()), [1, 5]);
}

/// ベンチのポケモンも、効果も受けない。次の相手の番だけ。
#[effect_test(
    "追加でこの番、手札から「リーリエの全力」を出して使っていたなら、次の相手の番、自分のポケモン全員は、ワザのダメージや効果を受けない。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_light_shelters_the_whole_side() {
    let text = "追加でこの番、手札から「リーリエの全力」を出して使っていたなら、次の相手の番、自分のポケモン全員は、ワザのダメージや効果を受けない。［対戦中、自分はGXワザを1回しか使えない。］";
    let confused = SpecialCondition::Confused;
    let game = |played: bool, index: u8| {
        let mut rival = named(EXTRA, "あいて");
        let confuse = "相手のバトルポケモンをこんらんにする。";
        let splash = "相手のベンチポケモン全員にも、それぞれ20ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
        rival.attacks = vec![
            attack(Some((50, None)), confuse),
            attack(Some((50, None)), splash),
        ];
        let extra = vec![item(OTHER, "リーリエの全力"), CardData::Pokemon(rival)];
        let you = mine().active(USER).bench(PLAIN).hand([OTHER]);
        let foe = theirs().active(EXTRA);
        let mut user = named(USER, "ためす");
        user.attacks.insert(0, attack(Some((100, None)), text));
        let mut game = scenario_with(user, plain_card(), extra, you, foe).build();
        if played {
            game.play(OTHER);
        }
        game.use_attack(0);
        game.use_attack(index);
        assert_main(&mut game, YOU);
        game
    };
    let hurt = |game: &mut Game| [counters(game, YOU), bench_counters(game, YOU, 0)];
    let mut safe = game(true, 1);
    assert_eq!(hurt(&mut safe), [0, 0]);
    safe.end_turn();
    safe.use_attack(1);
    assert_eq!(hurt(&mut safe), [5, 2]);
    assert_eq!(hurt(&mut game(false, 1)), [5, 2]);
    for played in [true, false] {
        let game = game(played, 0);
        assert_eq!(game.active(YOU).conditions().has(confused), !played);
    }
}

// --- ロストゾーンに置く ---

/// 進化前のカードも、ついているカードもロストゾーンに置く。
#[effect_test(
    "相手のポケモン2匹に、弱点・抵抗力を計算せず、それぞれ50ダメージ。このワザのダメージできぜつしたポケモンと、ついているすべてのカードはトラッシュせず、ロストゾーンに置く。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn a_boomerang_sends_its_victims_to_the_lost_zone() {
    let text = "相手のポケモン2匹に、弱点・抵抗力を計算せず、それぞれ50ダメージ。このワザのダメージできぜつしたポケモンと、ついているすべてのカードはトラッシュせず、ロストゾーンに置く。［対戦中、自分はGXワザを1回しか使えない。］";
    let target = evolves(named(EXTRA, "うける"), Stage::Stage1, "ふつう");
    let weak = pokemon(EXTRA).evolved_from([PLAIN]).counters(16);
    let weak = weak.energies([FIRE]).tools([TOOL]);
    let foe = theirs().active(FIGHTER).bench(weak).bench(PLAIN);
    let you = mine().active(USER);
    let mut game = with_extra(attacker(None, text), [target], you, foe);
    game.use_attack(0);
    for id in [FIGHTER, EXTRA] {
        choose(&mut game, id);
    }
    assert_eq!(taken(&mut game), 1);
    assert_eq!(counters(&mut game, OPPONENT), 5);
    let mut lost = game.ids(OPPONENT, Zone::LostZone);
    lost.sort();
    assert_eq!(lost, [PLAIN, FIRE, TOOL, EXTRA]);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 0);
}

const ON_KNOCK_OUT: DecisionKind = DecisionKind::TriggerOrder {
    timing: TriggerTiming::OnKnockOut,
};
const BOMB: &str = "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。 このカードをつけているポケモンが、バトル場で相手のポケモンから「180」以上のワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを10個のせる。";
const LOST_OUT: &str = "このポケモンのワザのダメージで、相手のポケモンがきぜつしたなら、そのポケモンと、ついているすべてのカードはトラッシュせず、ロストゾーンに置く。";

/// エネルギーが 1 枚ついた相手のバトルポケモンをきぜつさせたあとの、ロストゾーンとトラッシュの枚数。
fn lost_after(stadium: &str, index: u8) -> [usize; 2] {
    let mut user = gifted(LOST_OUT);
    user.attacks.push(attack(None, KNOCK_OUT));
    let weak = pokemon(PLAIN).counters(6).energies([FIRE]);
    let foe = theirs().active(weak).bench(FIGHTER);
    let mut game = on_stadium(stadium, user, Vec::new(), mine().active(USER), foe);
    game.use_attack(index);
    settle(&mut game);
    [Zone::LostZone, Zone::Discard].map(|zone| count(&game, OPPONENT, zone))
}

/// ワザの効果できぜつしたときは、トラッシュする。
#[effect_test(
    "このポケモンのワザのダメージで、相手のポケモンがきぜつしたなら、そのポケモンと、ついているすべてのカードはトラッシュせず、ロストゾーンに置く。"
)]
fn a_lost_out_removes_the_knocked_out_pokemon_for_good() {
    assert_eq!(lost_after(NO_TOOLS, 0), [2, 0]);
    assert_eq!(lost_after(NO_TOOLS, 1), [0, 2]);
}

/// どちらを先に行うかは、きぜつしたポケモンの持ち主が選ぶ（公式 Q&A のロストシティ）。
#[test]
fn the_owner_orders_a_lost_city_and_a_lost_out() {
    let city = "おたがいのポケモンがきぜつするたび、そのポケモンはトラッシュせずに、ロストゾーンに置く。（ポケモン以外のカードは、すべてトラッシュする。）";
    let after = |energies: usize, first: CardId| {
        let mut user = gifted(LOST_OUT);
        user.attacks.push(attack(None, KNOCK_OUT));
        let weak = pokemon(PLAIN).counters(6).energies(vec![FIRE; energies]);
        let foe = theirs().active(weak).bench(FIGHTER);
        let mut game = on_stadium(city, user, Vec::new(), mine().active(USER), foe);
        game.use_attack(0);
        if energies > 0 {
            assert_eq!(game.waiting(), (OPPONENT, ON_KNOCK_OUT));
            assert_eq!(offered(&mut game), [USER, CARD]);
            choose(&mut game, first);
        }
        assert_ne!(game.waiting().1, ON_KNOCK_OUT);
        settle(&mut game);
        [Zone::LostZone, Zone::Discard].map(|zone| count(&game, OPPONENT, zone))
    };
    assert_eq!(after(1, CARD), [1, 1]);
    assert_eq!(after(1, USER), [2, 0]);
    // ついているカードが無ければ、結果が同じなので聞かない。
    assert_eq!(after(0, CARD), [1, 0]);
}

// --- 特性 ---

/// ベンチにいるあいだだけ、おたがいの ◇ のポケモンに働く。
#[effect_test(
    "このポケモンがベンチにいるかぎり、おたがいの場の（プリズムスター）のポケモンは、ワザが使えず、特性もすべてなくなる。"
)]
fn a_shade_tail_silences_prism_star_pokemon() {
    let text = "このポケモンがベンチにいるかぎり、おたがいの場の（プリズムスター）のポケモンは、ワザが使えず、特性もすべてなくなる。";
    let game = |you: Side, tags: &[CardTag]| {
        let mut prism = tagged(named(EXTRA, "きらきら"), tags);
        prism.abilities.push(ability(DRAW));
        let mut game = with_extra(gifted(text), [prism], you, theirs().active(EXTRA));
        [YOU, OPPONENT].map(|player| {
            let used = ability_of(game.active(player).card());
            let usable = [game.offers(used), !game.offered_attacks().is_empty()];
            game.end_turn();
            usable
        })
    };
    let back = || mine().active(EXTRA).bench(USER);
    assert_eq!(game(back(), &[CardTag::PrismStar]), [[false; 2]; 2]);
    assert_eq!(game(back(), &[]), [[true; 2]; 2]);
    let front = mine().active(USER).bench(EXTRA);
    assert_eq!(game(front, &[CardTag::PrismStar])[1], [true; 2]);
}

/// 同じ数なら使える（公式 Q&A のオムスター「かせきのしがらみ」）。
#[effect_test(
    "このポケモンがいるかぎり、自分の場のポケモンの数が、相手より少ないなら、相手は手札からグッズを出して使えない。"
)]
fn a_fossil_bind_stops_items_while_outnumbered() {
    let text = "このポケモンがいるかぎり、自分の場のポケモンの数が、相手より少ないなら、相手は手札からグッズを出して使えない。";
    let usable = |bench: usize, active: CardId| {
        let you = (0..bench).fold(mine().active(active), |side, _| side.bench(PLAIN));
        let foe = foe().bench(PLAIN).bench(PLAIN).hand([CARD, EXTRA]);
        let supporter = trainer(EXTRA.0, TrainerKind::Supporter, DRAW_TWO);
        let item = trainer(CARD.0, TrainerKind::Item, DRAW_TWO);
        let extra = vec![supporter];
        let mut game = scenario_with(gifted(text), item, extra, you, foe).build();
        game.end_turn();
        let [item, supporter] = [CARD, EXTRA].map(|id| Choice::Play {
            card: game.in_hand(OPPONENT, id),
        });
        assert!(game.offers(supporter));
        game.offers(item)
    };
    assert!(!usable(1, USER));
    assert!(usable(2, USER));
    assert!(usable(1, FIGHTER));
}

/// 弱点のタイプを変える効果のあとの弱点で決める（公式 Q&A のジラーチGX「サイキックゾーン」）。
#[effect_test(
    "このポケモンがいるかぎり、おたがいの場の超タイプの弱点を持つポケモンが、ワザのダメージを受けるとき、弱点を計算しない。"
)]
fn a_psychic_zone_hides_psychic_weakness() {
    let text = "このポケモンがいるかぎり、おたがいの場の超タイプの弱点を持つポケモンが、ワザのダメージを受けるとき、弱点を計算しない。";
    let dealt = |ability_text: &str, weakness: EnergyType, pokemon_type: EnergyType| {
        let target = weak_to(named(EXTRA, "うける"), weakness);
        let striker = typed(named(OTHER, "たたく"), pokemon_type);
        let you = mine().active(OTHER).bench(USER);
        let foe = theirs().active(EXTRA);
        let mut game = with_extra(gifted(ability_text), [target, striker], you, foe);
        game.use_attack(0);
        counters(&mut game, OPPONENT)
    };
    use EnergyType::{Fire, Psychic};
    assert_eq!(dealt(text, Psychic, Psychic), 5);
    assert_eq!(dealt(text, Fire, Fire), 10);
    assert_eq!(dealt(DRAW, Psychic, Psychic), 10);

    let change = "次の自分の番の終わりまで、このワザを受けたポケモンの弱点は超タイプになる。［弱点は「×2」でダメージ計算をする。］";
    let mut user = typed(attacker(None, change), EnergyType::Psychic);
    user.abilities.push(ability(text));
    let foe = theirs().active(EXTRA);
    let target = weak_to(named(EXTRA, "うける"), Fire);
    let mut game = with_extra(user, [target], mine().active(USER), foe);
    game.use_attack(0);
    next_own_turn_of(&mut game);
    game.use_attack(1);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

// --- ポケモンのどうぐ ---

/// ワザの名前が合うポケモンだけが使える。エネルギーは要り、対戦で 1 回だけ。
#[effect_test(
    "このカードをつけている、ワザ「たいあたり」を持つポケモンは、このカードに書かれているGXワザを使える。［ワザを使うためのエネルギーは必要。］"
)]
fn a_z_crystal_lends_its_gx_attack() {
    for (text, name) in [
        (
            "このカードをつけている、ワザ「たいあたり」を持つポケモンは、このカードに書かれているGXワザを使える。［ワザを使うためのエネルギーは必要。］",
            "たいあたり",
        ),
        (
            "このカードをつけている、ワザ「エアスラッシュ」を持つポケモンは、このカードに書かれているGXワザを使える。［ワザを使うためのエネルギーは必要。］",
            "エアスラッシュ",
        ),
        (
            "このカードをつけている、ワザ「ドラゴンクロー」を持つポケモンは、このカードに書かれているGXワザを使える。［ワザを使うためのエネルギーは必要。］",
            "ドラゴンクロー",
        ),
    ] {
        let game = |own: &str, energies: &[CardId]| {
            let mut user = named(USER, "ためす");
            user.attacks[0].name = own.to_owned();
            let mut tool = trainer(CARD.0, TrainerKind::Tool, text);
            if let CardData::Trainer(tool) = &mut tool {
                let note = "［対戦中、自分はGXワザを1回しか使えない。］";
                let mut written = attack(Some((100, None)), note);
                written.name = "ためすGX".to_owned();
                written.cost = vec![EnergyType::Colorless; 2];
                tool.attacks.push(written);
            }
            let active = pokemon(USER).energies(energies.iter().copied());
            let you = mine().active(active.tools([CARD]));
            scenario(user, tool, you, foe()).build()
        };
        let mut lending = game(name, &[FIRE, WATER]);
        assert_eq!(lent(&mut lending), [CARD], "{name}");
        let choices = lending.decision().choices().to_vec();
        let mut lent_attacks = choices
            .into_iter()
            .filter(|choice| matches!(choice, Choice::AttackOf { .. }));
        lending.apply(lent_attacks.next().unwrap());
        assert_eq!(counters(&mut lending, OPPONENT), 10);
        next_own_turn_of(&mut lending);
        assert!(lent(&mut lending).is_empty(), "{name}");
        assert!(lent(&mut game(name, &[FIRE])).is_empty(), "{name}");
        assert!(lent(&mut game("ワザ", &[FIRE, WATER])).is_empty(), "{name}");
    }
}

/// 残りがちょうど 6 枚のときだけ。ベンチのポケモンのきぜつでは増えない（公式 Q&A のビーストブリンガー）。
#[effect_test(
    "自分のサイドの残り枚数が6枚のとき、このカードをつけている「ウルトラビースト」のワザのダメージで、相手のバトル場の「ポケモンGX・EX」がきぜつしたなら、サイドを1枚多くとる。"
)]
fn a_beast_bringer_takes_an_extra_prize_at_the_start() {
    let text = "自分のサイドの残り枚数が6枚のとき、このカードをつけている「ウルトラビースト」のワザのダメージで、相手のバトル場の「ポケモンGX・EX」がきぜつしたなら、サイドを1枚多くとる。";
    let splash = "相手のベンチポケモン1匹にも、50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let prizes = |user_tags: &[CardTag], target_gx: bool, left: usize, front: bool| {
        let user = tagged(attacker(Some(50), splash), user_tags);
        let target = named(EXTRA, "うける");
        let target = if target_gx { gx(target) } else { target };
        let weak = pokemon(EXTRA).counters(17);
        let foe = if front {
            theirs().active(weak).bench(FIGHTER)
        } else {
            theirs().active(FIGHTER).bench(weak)
        };
        let you = Side::new().deck([FIRE; 9]).prizes(vec![FIRE; left]);
        let you = you.active(pokemon(USER).tools([CARD]));
        let tool = trainer(CARD.0, TrainerKind::Tool, text);
        let extra = vec![CardData::Pokemon(target)];
        let mut game = scenario_with(user, tool, extra, you, foe).build();
        game.use_attack(0);
        settle(&mut game);
        left - count(&game, YOU, Zone::Prizes)
    };
    let beast = &[CardTag::UltraBeast];
    assert_eq!(prizes(beast, true, 6, true), 2);
    assert_eq!(prizes(beast, true, 5, true), 1);
    assert_eq!(prizes(beast, true, 7, true), 1);
    assert_eq!(prizes(&[], true, 6, true), 1);
    assert_eq!(prizes(beast, false, 6, true), 1);
    assert_eq!(prizes(beast, true, 6, false), 1);
}

/// 弱点を計算したあとのダメージで見る。相手の番の終わりにトラッシュする。
#[effect_test(
    "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。 このカードをつけているポケモンが、バトル場で相手のポケモンから「180」以上のワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを10個のせる。"
)]
fn a_giant_bomb_punishes_a_heavy_hit() {
    for (damage, weak, placed) in [(180, false, 10), (170, false, 0), (90, true, 10)] {
        let mut rival = named(EXTRA, "あいて");
        rival.attacks = vec![attack(Some((damage, None)), "")];
        let user = named(USER, "ためす");
        let user = if weak {
            weak_to(user, EnergyType::Fire)
        } else {
            user
        };
        let card = trainer(CARD.0, TrainerKind::Tool, BOMB);
        let you = mine().active(pokemon(USER).tools([CARD]));
        let extra = vec![CardData::Pokemon(rival)];
        let foe = theirs().active(EXTRA);
        let mut game = scenario_with(user, card, extra, you, foe).build();
        game.end_turn();
        assert_eq!(game.active(YOU).tools().len(), 1);
        game.use_attack(0);
        assert_eq!(counters(&mut game, OPPONENT), placed, "{damage}");
        assert_main(&mut game, YOU);
        assert!(game.active(YOU).tools().is_empty());
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }
}

const BOARD: &str = "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなる。 このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。";

/// 必ず手札にもどる。効果がなくなっていれば、同時にスタジアムをトラッシュしても、もどらない（公式 Q&A の
/// Uターンボード）。
#[effect_test(
    "このカードをつけているポケモンは、にげるためのエネルギーが1個ぶん少なくなる。 このカードは、場からトラッシュされるとき、トラッシュせず、手札にもどす。"
)]
fn a_u_turn_board_comes_back_to_the_hand() {
    let game = |stadium: bool| {
        let mut user = named(USER, "ためす");
        user.retreat = RetreatCost(1);
        let card = trainer(CARD.0, TrainerKind::Tool, BOARD);
        let extra = vec![
            trainer(EXTRA.0, TrainerKind::Item, BLOWER),
            trainer(OTHER.0, TrainerKind::Stadium, NO_TOOLS),
        ];
        let active = pokemon(USER).tools([CARD]).counters(17);
        let you = mine().active(active).bench(PLAIN).hand([EXTRA]);
        let you = if stadium { you.stadium(OTHER) } else { you };
        scenario_with(user, card, extra, you, foe()).build()
    };
    let mut blown = game(false);
    assert!(blown.offers(Choice::Retreat));
    blown.play(EXTRA);
    choose(&mut blown, CARD);
    assert_main(&mut blown, YOU);
    assert_eq!(blown.ids(YOU, Zone::Hand), [CARD]);

    let mut fainted = game(false);
    fainted.end_turn();
    fainted.use_attack(0);
    fainted.decision();
    assert!(fainted.ids(YOU, Zone::Hand).contains(&CARD));
    assert_eq!(fainted.ids(YOU, Zone::Discard), [USER]);

    let mut negated = game(true);
    assert!(!negated.offers(Choice::Retreat));
    negated.play(EXTRA);
    for id in [CARD, OTHER] {
        choose(&mut negated, id);
    }
    assert_main(&mut negated, YOU);
    assert!(negated.ids(YOU, Zone::Hand).is_empty());
    assert_eq!(count(&negated, YOU, Zone::Discard), 3);
}

/// どちらを先に行うかは、きぜつしたポケモンの持ち主が選ぶ（公式 Q&A の Uターンボードと「ロストアウト」）。
#[test]
fn the_owner_orders_a_u_turn_board_and_a_lost_out() {
    let after = |first: CardId| {
        let mut rival = gifted(LOST_OUT);
        rival.id = EXTRA;
        let active = pokemon(USER).tools([CARD]).counters(17).energies([FIRE]);
        let you = mine().active(active).bench(PLAIN);
        let card = trainer(CARD.0, TrainerKind::Tool, BOARD);
        let extra = vec![CardData::Pokemon(rival)];
        let foe = theirs().active(EXTRA);
        let mut game = scenario_with(named(USER, "うける"), card, extra, you, foe).build();
        game.end_turn();
        game.use_attack(0);
        assert_eq!(game.waiting(), (YOU, ON_KNOCK_OUT));
        assert_eq!(offered(&mut game), [CARD, EXTRA]);
        choose(&mut game, first);
        assert_ne!(game.waiting().1, ON_KNOCK_OUT);
        settle(&mut game);
        assert_eq!(count(&game, YOU, Zone::Discard), 0);
        let returned = game.ids(YOU, Zone::Hand).contains(&CARD);
        (returned, count(&game, YOU, Zone::LostZone))
    };
    assert_eq!(after(CARD), (true, 2));
    assert_eq!(after(EXTRA), (false, 3));
}

const POUCH: &str = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。";

/// エネルギーポーチとの順番も、持ち主が選ぶ（Uターンボードの公式 Q&A からの類推）。基本エネルギーが無ければ聞かない。
#[test]
fn the_owner_orders_a_pouch_and_a_lost_out() {
    let after = |first: Option<CardId>| {
        let mut rival = gifted(LOST_OUT);
        rival.id = EXTRA;
        let active = pokemon(USER).tools([CARD]).counters(17);
        let energies = first.map(|_| WATER);
        let you = mine().active(active.energies(energies)).bench(PLAIN);
        let card = trainer(CARD.0, TrainerKind::Tool, POUCH);
        let extra = vec![CardData::Pokemon(rival)];
        let foe = theirs().active(EXTRA);
        let mut game = scenario_with(named(USER, "うける"), card, extra, you, foe).build();
        game.end_turn();
        game.use_attack(0);
        if let Some(first) = first {
            assert_eq!(game.waiting(), (YOU, ON_KNOCK_OUT));
            assert_eq!(offered(&mut game), [CARD, EXTRA]);
            choose(&mut game, first);
        }
        assert_ne!(game.waiting().1, ON_KNOCK_OUT);
        settle(&mut game);
        assert_eq!(count(&game, YOU, Zone::Discard), 0);
        let returned = game.ids(YOU, Zone::Hand).contains(&WATER);
        (returned, count(&game, YOU, Zone::LostZone))
    };
    assert_eq!(after(Some(CARD)), (true, 2));
    assert_eq!(after(Some(EXTRA)), (false, 3));
    assert_eq!(after(None).1, 2);
}

/// ポケモンを手札にもどす効果を「ロストアウト」より先に行えば、ポケモンは手札にもどり、残りのカードだけがロスト
/// ゾーンに置かれる（公式 Q&A のスプラッシュエネルギーとバンギラスGX）。
#[test]
fn a_pokemon_returned_first_escapes_a_lost_out() {
    let splash = "このカードは水ポケモンにしかつけられず、ついているかぎり水エネルギー1個ぶんとしてはたらく。 このカードをつけている水ポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。） （このカードが水ポケモン以外についているなら、トラッシュする。）";
    let undying = "このポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、トラッシュせず、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）";
    // 選ぶ順番ごとの、手札とロストゾーンのカード。
    let after = |tool: &str, by_energy: bool, order: &[CardId]| {
        let mut rival = gifted(LOST_OUT);
        rival.id = EXTRA;
        let mut weak = if by_energy {
            named(USER, "うける")
        } else {
            gifted(undying)
        };
        weak.pokemon_type = EnergyType::Water;
        let energies = [WATER].into_iter().chain(by_energy.then_some(OTHER));
        let active = pokemon(USER).tools([CARD]).counters(17);
        let you = mine().active(active.energies(energies)).bench(PLAIN);
        let card = trainer(CARD.0, TrainerKind::Tool, tool);
        let extra = vec![CardData::Pokemon(rival), special(OTHER, splash)];
        let foe = theirs().active(EXTRA);
        let mut game = scenario_with(weak, card, extra, you, foe).build();
        game.end_turn();
        game.use_attack(0);
        for &id in order {
            assert_eq!(game.waiting(), (YOU, ON_KNOCK_OUT));
            choose(&mut game, id);
        }
        assert_ne!(game.waiting().1, ON_KNOCK_OUT);
        settle(&mut game);
        assert_eq!(count(&game, YOU, Zone::Discard), 0);
        [Zone::Hand, Zone::LostZone].map(|zone| {
            let mut ids = game.ids(YOU, zone);
            // 炎エネルギーは、番のはじめに引いたカード。
            ids.retain(|&id| id != FIRE);
            ids.sort();
            ids
        })
    };
    // どうぐの効果で手札にもどるのは、Uターンボードはそのカード、エネルギーポーチは基本エネルギー。
    for (tool, returned) in [(BOARD, CARD), (POUCH, WATER)] {
        for by_energy in [true, false] {
            let mut all = vec![USER, CARD, WATER];
            all.extend(by_energy.then_some(OTHER));
            all.sort();
            for (order, hand) in [
                (vec![EXTRA], vec![]),
                (vec![USER, EXTRA], vec![USER]),
                (vec![USER, CARD], vec![USER, returned]),
                (vec![CARD, USER], vec![USER, returned]),
                (vec![CARD, EXTRA], vec![returned]),
            ] {
                let (mut back, lost): (Vec<_>, Vec<_>) =
                    all.iter().partition(|&id| hand.contains(id));
                back.sort();
                assert_eq!(after(tool, by_energy, &order), [back, lost], "{order:?}");
            }
        }
    }
}

/// 「ときをかける」のコインが先で、オモテなら、ロストゾーンには置かない（公式 Q&A の「ときをかける」とエネルギー
/// ポーチ、「ロストアウト」と「しのせんこく」からの類推）。
#[test]
fn an_escape_through_time_comes_before_a_lost_out() {
    let escape = "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれず、このポケモンと、ついているすべてのカードを、自分の山札にもどす。そして山札を切る。";
    for (coin, lost) in [(Heads, 0), (Tails, 2)] {
        let mut rival = gifted(LOST_OUT);
        rival.id = EXTRA;
        let active = pokemon(USER).counters(17).energies([FIRE]);
        let you = mine().active(active).bench(PLAIN);
        let card = trainer(CARD.0, TrainerKind::Tool, BOARD);
        let extra = vec![CardData::Pokemon(rival)];
        let foe = theirs().active(EXTRA);
        let scene = scenario_with(gifted(escape), card, extra, you, foe);
        let mut game = scene.coins([coin]).build();
        game.end_turn();
        game.use_attack(0);
        settle(&mut game);
        assert_eq!(count(&game, YOU, Zone::LostZone), lost);
        assert_eq!(count(&game, YOU, Zone::Discard), 0);
    }
}

/// 番の終わりの効果がどちらも 1 匹のポケモンのものなら、その持ち主が順番を選ぶ（公式 Q&A のヨワシ「ちりぢり」と
/// ジャイアントボム）。
#[test]
fn the_owner_orders_the_effects_at_the_end_of_the_opponents_turn() {
    let scatter = "このポケモンにダメカンがのっているなら、相手の番の終わりに、コインを1回投げる。ウラなら、このポケモンと、ついているすべてのカードを、自分の山札にもどして切る。";
    let discarded = |first: CardId| {
        let active = pokemon(USER).tools([CARD]).counters(1);
        let you = mine().active(active).bench(PLAIN);
        let card = trainer(CARD.0, TrainerKind::Tool, BOMB);
        let scene = scenario_with(gifted(scatter), card, Vec::new(), you, foe());
        let mut game = scene.coins([Tails]).build();
        game.end_turn();
        game.end_turn();
        let timing = TriggerTiming::EndOfTurn;
        let order = DecisionKind::TriggerOrder { timing };
        assert_eq!(game.waiting(), (YOU, order));
        choose(&mut game, first);
        settle(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), PLAIN);
        count(&game, YOU, Zone::Discard)
    };
    assert_eq!(discarded(CARD), 1);
    assert_eq!(discarded(USER), 0);
}

// --- 特殊エネルギー ---

fn special(id: CardId, text: &str) -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id,
        name: "ためすエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: text.to_owned(),
    })
}

#[effect_test(
    "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、自分の「ウルトラビースト」についているとき、すべてのタイプのエネルギー1個ぶんとしてはたらき、このカードをつけている「ウルトラビースト」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。"
)]
fn a_beast_energy_powers_ultra_beasts_only() {
    let text = "このカードは無色エネルギー1個ぶんとしてはたらく。 このカードは、自分の「ウルトラビースト」についているとき、すべてのタイプのエネルギー1個ぶんとしてはたらき、このカードをつけている「ウルトラビースト」が使うワザの、相手のバトルポケモンへのダメージは「+30」される。";
    let game = |tags: &[CardTag]| {
        let mut user = tagged(attacker(Some(50), ""), tags);
        user.attacks[1].cost = vec![EnergyType::Water];
        let you = mine().active(pokemon(USER).energies([EXTRA]));
        let extra = vec![special(EXTRA, text)];
        scenario_with(user, plain_card(), extra, you, foe()).build()
    };
    let mut beast = game(&[CardTag::UltraBeast]);
    assert_eq!(beast.offered_attacks(), [0, 1]);
    beast.use_attack(1);
    assert_eq!(counters(&mut beast, OPPONENT), 8);
    let mut other = game(&[]);
    assert_eq!(other.offered_attacks(), [0]);
    other.use_attack(0);
    assert_eq!(counters(&mut other, OPPONENT), 5);
}

/// 進化前のポケモンのワザを使うのにも、エネルギーは要る。
#[effect_test(
    "このカードは、無色エネルギー1個ぶんとしてはたらく。 このカードをつけているポケモンは、進化前に持っていたワザを、すべて使える。［ワザを使うためのエネルギーは必要。］"
)]
fn a_memory_energy_recalls_earlier_attacks() {
    let text = "このカードは、無色エネルギー1個ぶんとしてはたらく。 このカードをつけているポケモンは、進化前に持っていたワザを、すべて使える。［ワザを使うためのエネルギーは必要。］";
    let recalled = |cost: usize, energy: CardId| {
        let mut before = named(EXTRA, "まえ");
        before.attacks[0].cost = vec![EnergyType::Colorless; cost];
        let user = evolves(named(USER, "ためす"), Stage::Stage1, "まえ");
        let active = pokemon(USER).evolved_from([EXTRA]).energies([energy]);
        let extra = vec![CardData::Pokemon(before), special(OTHER, text)];
        let you = mine().active(active);
        let mut game = scenario_with(user, plain_card(), extra, you, foe()).build();
        lent(&mut game)
    };
    assert_eq!(recalled(1, OTHER), [EXTRA]);
    assert!(recalled(2, OTHER).is_empty());
    assert!(recalled(1, FIRE).is_empty());
}
