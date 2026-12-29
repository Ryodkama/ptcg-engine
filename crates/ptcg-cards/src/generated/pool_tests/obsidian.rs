//! SV3 から SV4 のカード（#272）。

use super::*;

const NO_COINS: &[CoinFace] = &[];
/// 「グラビティーマウンテン」と同じ効果のスタジアムの効果文。2 進化ポケモンの最大 HP を 30 減らす。
const GRAVITY: &str = "おたがいの場の2進化ポケモン全員の最大HPは、それぞれ「-30」される。";

fn fight(
    cards: Vec<CardData>,
    holder: Pokemon,
    coins: &[CoinFace],
    you: Side,
    opponent: Side,
) -> Game {
    let scenario = place(cards, holder, no_card(), you, opponent);
    scenario.coins(coins.iter().copied()).build()
}

fn use_card(
    kind: TrainerKind,
    text: &str,
    coins: &[CoinFace],
    cards: Vec<CardData>,
    you: Side,
    opponent: Side,
) -> Game {
    let card = trainer(CARD.0, kind, text);
    let scenario = place(cards, holder(), card, you.hand([CARD]), opponent);
    scenario.coins(coins.iter().copied()).build()
}

/// `text` の特性を持つ 1 進化ポケモンを、手札から出してバトルポケモンを進化させた場面。
fn evolve_into(text: &str, you: Side, opponent: Side) -> Game {
    let mut holder = with_ability(text);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = you.active(PLAIN).hand([HOLDER]);
    let mut game = fight(Vec::new(), holder, NO_COINS, you, opponent);
    let card = game.in_hand(YOU, HOLDER);
    let target = game.active(YOU).card();
    game.apply(Choice::Evolve { card, target });
    game
}

fn use_ability(game: &mut Game) {
    let ability = ability_offered(game).unwrap();
    game.apply(ability);
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn active_id(game: &Game, player: PlayerId) -> CardId {
    game.id_of(game.active(player).card())
}

fn bench_ids(game: &Game, player: PlayerId) -> Vec<CardId> {
    let bench = game.state().zones(player).bench().iter();
    bench.map(|pokemon| game.id_of(pokemon.card())).collect()
}

fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
    game.ids(player, zone).len()
}

/// 無色エネルギー 2 個ぶんの特殊エネルギー。
fn double_energy(id: CardId) -> CardData {
    CardData::SpecialEnergy(SpecialEnergy {
        id,
        name: "2個ぶんのエネルギー".to_owned(),
        expansion: "SV1S".to_owned(),
        regulations: Vec::new(),
        tags: CardTags::default(),
        text: "このカードは、ポケモンについているかぎり、無色エネルギー2個ぶんとしてはたらく。このカードをつけているポケモンが使うワザの、相手のポケモンへのダメージは「-20」される。".to_owned(),
    })
}

fn named_trainer(id: CardId, kind: TrainerKind, name: &str, text: &str) -> CardData {
    let mut card = trainer(id.0, kind, text);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

// --- ワザ ---

const SUCTION: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに60ダメージ。コインを1回投げオモテなら、そのポケモンをマヒにする。";

/// ダメージを与えてからコインを投げる（公式 Q&A のシビルドン）。
#[effect_test(
    "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンに60ダメージ。コインを1回投げオモテなら、そのポケモンをマヒにする。"
)]
fn the_new_active_pokemon_is_damaged_and_paralyzed() {
    for (coin, paralyzed) in [(Heads, true), (Tails, false)] {
        let you = Side::new().active(HOLDER);
        let opponent = plain().bench(EX);
        let holder = with_text(None, SUCTION);
        let mut game = fight(Vec::new(), holder, &[coin], you, opponent);
        game.use_attack(0);
        must_pick(&mut game, EX);
        game.decision();
        assert_eq!(active_id(&game, OPPONENT), EX);
        assert_eq!(counters(&game, OPPONENT), 6);
        assert_eq!(on_bench(&game, OPPONENT), [0]);
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), paralyzed);
    }
    // ベンチポケモンがいなければ、何も起きない。
    let you = Side::new().active(HOLDER);
    let mut game = fight(Vec::new(), with_text(None, SUCTION), &[Heads], you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(game.coins_left(), 1);
}

const MIX: &str = "自分のベンチポケモンのタイプの数×30ダメージ追加。";

/// 化石は無色ポケモン。同じタイプは 1 つと数える。
#[effect_test("自分のベンチポケモンのタイプの数×30ダメージ追加。")]
fn each_type_on_the_bench_adds_damage() {
    let bench = [LEAF, SPARK, STAGE1, STAGE2, FOSSIL];
    for (size, damage) in [(0, 5), (1, 8), (2, 11), (3, 14), (4, 14), (5, 17)] {
        let you = Side::new().active(HOLDER);
        let you = bench[..size].iter().fold(you, |you, &id| you.bench(id));
        let holder = with_text(Some((50, PLUS)), MIX);
        let mut game = fight(Vec::new(), holder, NO_COINS, you, plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage, "{size} 匹");
    }
}

const QUEEN: &str = "ダメカンがのっている相手のベンチポケモン全員に、それぞれダメカンを3個のせる。";

#[effect_test("ダメカンがのっている相手のベンチポケモン全員に、それぞれダメカンを3個のせる。")]
fn damaged_benched_pokemon_receive_counters() {
    let opponent = plain()
        .bench(pokemon(EX).counters(1))
        .bench(PLAIN)
        .bench(pokemon(EX).counters(5));
    let you = Side::new().active(HOLDER).bench(pokemon(PLAIN).counters(1));
    let holder = with_text(Some((200, None)), QUEEN);
    let mut game = fight(Vec::new(), holder, NO_COINS, you, opponent);
    hit(&mut game);
    assert_eq!(on_bench(&game, OPPONENT), [4, 0, 8]);
    assert_eq!(counters(&game, OPPONENT), 20);
    assert_eq!(on_bench(&game, YOU), [1]);
}

const DESPERATE: &str = "相手のサイドの残り枚数が4枚・2枚なら、120ダメージ追加。";

#[effect_test("相手のサイドの残り枚数が4枚・2枚なら、120ダメージ追加。")]
fn exactly_four_or_two_prizes_add_damage() {
    for (prizes, damage) in [(6, 8), (5, 8), (4, 20), (3, 8), (2, 20), (1, 8)] {
        let holder = with_text(Some((80, PLUS)), DESPERATE);
        let you = Side::new().active(HOLDER);
        let scenario = place(Vec::new(), holder, no_card(), you, plain());
        let opponent = plain().prizes(vec![FIRE; prizes]).deck([FIRE; 6]);
        let mut game = scenario.opponent(opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage, "{prizes} 枚");
    }
}

const PACK: &str = "自分のベンチの「デルビル」全員に、山札から「基本悪エネルギー」を1枚ずつつける。そして山札を切る。";

#[effect_test(
    "自分のベンチの「デルビル」全員に、山札から「基本悪エネルギー」を1枚ずつつける。そして山札を切る。"
)]
fn each_named_benched_pokemon_is_charged_from_the_deck() {
    let pack = || {
        vec![
            named_card(FIRST, "デルビル"),
            named_card(SECOND, "ヘルガー"),
        ]
    };
    let you = Side::new()
        .active(HOLDER)
        .bench(FIRST)
        .bench(SECOND)
        .bench(FIRST)
        .deck([DARK, FIRE, DARK, DARK]);
    let mut game = fight(pack(), with_text(None, PACK), NO_COINS, you, plain());
    game.use_attack(0);
    while game.waiting().0 == YOU {
        let id = offered(&mut game)[0];
        assert!([DARK, FIRST].contains(&id));
        pick(&mut game, id);
    }
    assert_eq!(attached(&game, YOU), [0, 1, 0, 1]);
    assert_eq!(count(&game, YOU, Zone::Deck), 2);
    // ベンチにいなければ、山札を見ない。
    let you = Side::new().active(HOLDER).bench(SECOND).deck([DARK; 4]);
    let mut game = fight(pack(), with_text(None, PACK), NO_COINS, you, plain());
    hit(&mut game);
    assert_eq!(attached(&game, YOU), [0, 0]);
}

const LULLABY: &str = "相手のバトルポケモンをねむりにする。このねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。";

#[effect_test(
    "相手のバトルポケモンをねむりにする。このねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。"
)]
fn two_heads_are_needed_to_wake_up() {
    for (coins, asleep) in [
        ([Heads, Heads], false),
        ([Heads, Tails], true),
        ([Tails, Heads], true),
        ([Tails, Tails], true),
    ] {
        let you = Side::new().active(HOLDER);
        let holder = with_text(Some((110, None)), LULLABY);
        let mut game = fight(Vec::new(), holder, &coins, you, plain());
        hit(&mut game);
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Asleep), asleep);
        // 1 回目がウラでも、2 回投げる。
        assert_eq!(game.coins_left(), 0);
    }
}

const SNORE: &str = "このポケモンをねむりにする。このねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。";

/// 次のポケモンチェックでも 2 回投げ、別の効果でねむりになれば 1 回にもどる。
#[effect_test(
    "このポケモンをねむりにする。このねむりで投げるコインは2回になり、すべてオモテが出ないと回復しない。"
)]
fn the_user_sleeps_until_two_heads() {
    let you = || Side::new().active(HOLDER).deck([FIRE; 3]);
    let holder = with_text(Some((180, None)), SNORE);
    let coins = [Tails, Heads, Heads, Heads];
    let mut game = fight(Vec::new(), holder, &coins, you(), plain());
    hit(&mut game);
    assert_eq!(game.active(YOU).conditions().sleep_coins(), Some(2));
    assert!(has(&game, YOU, SpecialCondition::Asleep));
    game.end_turn();
    game.decision();
    assert!(!has(&game, YOU, SpecialCondition::Asleep));
    assert_eq!(game.coins_left(), 0);
}

const SWALLOW: &str = "自分の山札を上から5枚見て、その中から基本エネルギーを好きなだけ選び、このポケモンにつける。残りのカードは山札にもどして切る。";

#[effect_test(
    "自分の山札を上から5枚見て、その中から基本エネルギーを好きなだけ選び、このポケモンにつける。残りのカードは山札にもどして切る。"
)]
fn any_number_of_basic_energies_are_attached_from_the_top() {
    let you = Side::new()
        .active(HOLDER)
        .deck([FIRE, PLAIN, SPECIAL, WATER, FIRE, DARK]);
    let mut game = fight(Vec::new(), with_text(None, SWALLOW), NO_COINS, you, plain());
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRE, WATER]);
    assert!(game.offers(Choice::Done));
    pick(&mut game, FIRE);
    pick(&mut game, WATER);
    game.done();
    game.decision();
    assert_eq!(attached(&game, YOU), [2]);
    assert_eq!(count(&game, YOU, Zone::Deck), 4);
}

const SHINE: &str =
    "自分の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードを山札の下にもどす。";

#[effect_test(
    "自分の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードを山札の下にもどす。"
)]
fn the_top_card_may_go_to_the_bottom() {
    for (moved, top) in [(true, GRASS), (false, FIRE)] {
        let you = Side::new().active(HOLDER).deck([FIRE, GRASS, WATER]);
        let mut game = fight(Vec::new(), with_text(None, SHINE), NO_COINS, you, plain());
        game.use_attack(0);
        if moved {
            game.yes();
        } else {
            game.no();
        }
        game.decision();
        game.end_turn();
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Hand), [top]);
    }
    let you = Side::new().active(HOLDER);
    let mut game = fight(Vec::new(), with_text(None, SHINE), NO_COINS, you, plain());
    hit(&mut game);
}

const NEEDLE: &str = "次の相手の番、このポケモンは特性を持つポケモン（「ヤナッキー」をのぞく）からワザのダメージを受けない。";

#[effect_test(
    "次の相手の番、このポケモンは特性を持つポケモン（「ヤナッキー」をのぞく）からワザのダメージを受けない。"
)]
fn pokemon_with_abilities_except_the_named_one_deal_no_damage() {
    let mut same = named(FIRST, "ヤナッキー", 300);
    same.abilities.push(ability(NOT_TESTED));
    for (attacker, damage) in [(GIFTED, 0), (FIRST, 10), (PLAIN, 10)] {
        let you = Side::new().active(HOLDER).deck([FIRE; 2]);
        let opponent = Side::new().active(attacker);
        let cards = vec![CardData::Pokemon(same.clone())];
        let holder = with_text(Some((10, None)), NEEDLE);
        let mut game = fight(cards, holder, NO_COINS, you, opponent);
        hit(&mut game);
        hit(&mut game);
        assert_eq!(counters(&game, YOU), damage, "{attacker:?}");
    }
}

const WHIRL: &str = "自分の山札を上から6枚オモテにして、その中にあるエネルギーの枚数×60ダメージを、相手のポケモン1匹に与える。オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。［ベンチは弱点・抵抗力を計算しない。］";

#[effect_test(
    "自分の山札を上から6枚オモテにして、その中にあるエネルギーの枚数×60ダメージを、相手のポケモン1匹に与える。オモテにしたエネルギーはトラッシュし、残りのカードは山札にもどして切る。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn revealed_energies_damage_one_pokemon() {
    let you = Side::new()
        .active(HOLDER)
        .deck([FIRE, PLAIN, SPECIAL, FIRE, TOOL, PLAIN, FIRE]);
    let opponent = plain().bench(EX);
    let holder = with_text(None, WHIRL);
    let mut game = fight(Vec::new(), holder.clone(), NO_COINS, you, opponent);
    game.use_attack(0);
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(on_bench(&game, OPPONENT), [18]);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Discard)),
        sorted(vec![FIRE, FIRE, SPECIAL])
    );
    assert_eq!(count(&game, YOU, Zone::Deck), 4);
    // エネルギーが無ければ、ダメージは無い。
    let you = Side::new().active(HOLDER).deck([PLAIN; 3]);
    let mut game = fight(Vec::new(), holder, NO_COINS, you, plain());
    game.use_attack(0);
    if game.waiting().0 == YOU {
        must_pick(&mut game, PLAIN);
    }
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(count(&game, YOU, Zone::Deck), 3);
}

const ECHO: &str = "自分はグッズまたはサポートのどちらかを選ぶ。次の相手の番、相手は選ばれたトレーナーズを手札から出して使えない。";

#[effect_test(
    "自分はグッズまたはサポートのどちらかを選ぶ。次の相手の番、相手は選ばれたトレーナーズを手札から出して使えない。"
)]
fn one_kind_of_trainers_is_forbidden_for_a_turn() {
    const DRAW: &str = "自分の山札を3枚引く。";
    let cards = || {
        vec![
            trainer(FIRST.0, TrainerKind::Item, DRAW),
            trainer(SECOND.0, TrainerKind::Supporter, DRAW),
        ]
    };
    for (option, item, supporter) in [(0, false, true), (1, true, false)] {
        let you = Side::new().active(HOLDER).deck([FIRE; 3]);
        let opponent = plain().hand([FIRST, SECOND]);
        let holder = with_text(Some((50, None)), ECHO);
        let mut game = fight(cards(), holder, NO_COINS, you, opponent);
        game.use_attack(0);
        assert_eq!(game.decision().player(), YOU);
        game.choose_option(option);
        for (id, allowed) in [(FIRST, item), (SECOND, supporter)] {
            let card = game.in_hand(OPPONENT, id);
            assert_eq!(game.offers(Choice::Play { card }), allowed);
        }
        game.end_turn();
        game.end_turn();
        for id in [FIRST, SECOND] {
            let card = game.in_hand(OPPONENT, id);
            assert!(game.offers(Choice::Play { card }));
        }
    }
}

const GLARE: &str = "ウラが出るまでコインを投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、相手の山札にもどして切る。";

/// ワザを使ったプレイヤーが選び、1 回目がウラなら山札を切らない（公式 Q&A のアメモース）。
#[effect_test(
    "ウラが出るまでコインを投げ、オモテの数ぶん、相手のバトルポケモンについているエネルギーを選び、相手の山札にもどして切る。"
)]
fn heads_return_energies_to_the_opponents_deck() {
    let opponent = || Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS, WATER]));
    let game = |coins: &[CoinFace]| {
        let you = Side::new().active(HOLDER);
        fight(Vec::new(), with_text(None, GLARE), coins, you, opponent())
    };
    let mut two = game(&[Heads, Heads, Tails]);
    two.use_attack(0);
    must_pick(&mut two, FIRE);
    must_pick(&mut two, WATER);
    two.decision();
    assert_eq!(attached(&two, OPPONENT), [1]);
    // 6 枚に 2 枚もどり、番のはじめに 1 枚引く。
    assert_eq!(count(&two, OPPONENT, Zone::Deck), 7);
    let mut none = game(&[Tails]);
    hit(&mut none);
    assert_eq!(attached(&none, OPPONENT), [3]);
}

const NEIGH: &str = "相手がすでにとったサイドの枚数ぶんまで、自分のトラッシュから「基本雷エネルギー」を選び、自分のポケモンに好きなようにつける。";

#[effect_test(
    "相手がすでにとったサイドの枚数ぶんまで、自分のトラッシュから「基本雷エネルギー」を選び、自分のポケモンに好きなようにつける。"
)]
fn prizes_taken_by_the_opponent_limit_the_energies() {
    let discard = [LIGHTNING, LIGHTNING, LIGHTNING, FIRE];
    for (left, most) in [(6, 0), (4, 2)] {
        let you = Side::new().active(HOLDER).bench(PLAIN).discard(discard);
        let holder = with_text(None, NEIGH);
        let scenario = place(Vec::new(), holder, no_card(), you, plain());
        let opponent = plain().prizes(vec![FIRE; left]).deck([FIRE; 6]);
        let mut game = scenario.opponent(opponent).build();
        game.use_attack(0);
        attach_everything(&mut game, YOU, PLAIN);
        game.decision();
        assert_eq!(attached(&game, YOU), [0, most]);
    }
}

const GATHER_CASES: [(&[CardId], u8, &[CardId], usize); 4] = [
    (&[FIRE, GRASS, WATER], 0, &[FIRE], 0),
    (&[FIRE, GRASS, WATER], 1, &[GRASS], 1),
    // 引くカードが無ければ、トラッシュだけを行う（公式 Q&A のトレッキングシューズ）。
    (&[FIRE], 1, &[], 1),
    (&[FIRE], 0, &[FIRE], 0),
];

const GATHER: &str = "自分の山札を上から1枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。";

#[effect_test(
    "自分の山札を上から1枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。"
)]
fn the_top_card_is_taken_or_replaced() {
    for (deck, option, hand, discarded) in GATHER_CASES {
        let you = Side::new().active(HOLDER).deck(deck.iter().copied());
        let holder = with_text(None, GATHER);
        let mut game = fight(Vec::new(), holder, NO_COINS, you, plain());
        game.use_attack(0);
        game.choose_option(option);
        game.decision();
        assert_eq!(game.ids(YOU, Zone::Hand), hand);
        assert_eq!(count(&game, YOU, Zone::Discard), discarded);
    }
    let you = Side::new().active(HOLDER);
    let mut game = fight(Vec::new(), with_text(None, GATHER), NO_COINS, you, plain());
    hit(&mut game);
}

const PUNK: &str = "自分の場のポケモンについている雷エネルギーを3個選び、トラッシュする。";

#[effect_test("自分の場のポケモンについている雷エネルギーを3個選び、トラッシュする。")]
fn energies_on_all_own_pokemon_pay_for_the_attack() {
    let you = Side::new()
        .active(pokemon(HOLDER).energies([LIGHTNING, FIRE]))
        .bench(pokemon(PLAIN).energies([LIGHTNING; 3]));
    let holder = with_text(Some((270, None)), PUNK);
    let mut game = fight(Vec::new(), holder, NO_COINS, you, plain());
    game.use_attack(0);
    for _ in 0..3 {
        assert_eq!(offered(&mut game)[0], LIGHTNING);
        must_pick(&mut game, LIGHTNING);
    }
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Discard), [LIGHTNING; 3]);
    assert_eq!(attached(&game, YOU).iter().sum::<usize>(), 2);
}

const BEAM: &str = "このワザは、このポケモンに「ブーストエナジー 未来」がついているなら、無色エネルギー3個で使える。";

#[effect_test(
    "このワザは、このポケモンに「ブーストエナジー 未来」がついているなら、無色エネルギー3個で使える。"
)]
fn the_named_tool_lowers_the_cost() {
    for (tool, energies, usable) in [
        (Some(FIRST), 3, true),
        (Some(FIRST), 2, false),
        (Some(TOOL), 3, false),
        (None, 3, false),
        (None, 5, true),
    ] {
        let mut holder = with_text(Some((150, None)), BEAM);
        holder.attacks[0].cost = vec![EnergyType::Colorless; 5];
        let future = named_trainer(
            FIRST,
            TrainerKind::Tool,
            "ブーストエナジー 未来",
            NOT_TESTED,
        );
        let active = pokemon(HOLDER).energies(vec![FIRE; energies]).tools(tool);
        let you = Side::new().active(active);
        let mut game = fight(vec![future], holder, NO_COINS, you, plain());
        let offered = !game.offered_attacks().is_empty();
        assert_eq!(offered, usable, "{tool:?} と {energies} 個");
    }
}

const ROLLING: &str = "のぞむなら、ダメージを与えたあとに、このポケモンについている「ブーストエナジー 未来」をトラッシュする。その場合、次の相手の番、このポケモンが受けるワザのダメージは「-150」される。";

#[effect_test(
    "のぞむなら、ダメージを与えたあとに、このポケモンについている「ブーストエナジー 未来」をトラッシュする。その場合、次の相手の番、このポケモンが受けるワザのダメージは「-150」される。"
)]
fn discarding_the_tool_reduces_the_next_damage() {
    let future = || {
        vec![named_trainer(
            FIRST,
            TrainerKind::Tool,
            "ブーストエナジー 未来",
            NOT_TESTED,
        )]
    };
    for (discarded, damage) in [(true, 0), (false, 10)] {
        let you = Side::new().active(pokemon(HOLDER).tools([FIRST]));
        let you = you.deck([FIRE; 2]);
        let holder = with_text(Some((10, None)), ROLLING);
        let mut game = fight(future(), holder, NO_COINS, you, plain());
        game.use_attack(0);
        if discarded {
            game.yes();
        } else {
            game.no();
        }
        hit(&mut game);
        assert_eq!(counters(&game, YOU), damage);
        assert_eq!(count(&game, YOU, Zone::Discard), usize::from(discarded));
    }
    // ついていなければ、選ばない。
    let you = Side::new().active(pokemon(HOLDER).tools([TOOL]));
    let holder = with_text(Some((10, None)), ROLLING);
    let mut game = fight(future(), holder, NO_COINS, you, plain());
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

const SENSE: &str = "自分の手札が5枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。";

/// 山札が無ければトラッシュできず、手札が 6 枚なら 1 枚だけはトラッシュできない（公式 Q&A のアブソル）。
#[effect_test(
    "自分の手札が5枚になるように、山札を引く。のぞむなら、山札を引く前に、自分の手札を好きなだけトラッシュする。"
)]
fn the_hand_is_discarded_before_drawing_up() {
    let game = |hand: usize, deck: usize| {
        let you = Side::new()
            .active(HOLDER)
            .hand(vec![GRASS; hand])
            .deck(vec![FIRE; deck]);
        let holder = with_text(None, SENSE);
        let mut game = fight(Vec::new(), holder, NO_COINS, you, plain());
        game.use_attack(0);
        game
    };
    let mut few = game(3, 9);
    assert!(few.offers(Choice::Done));
    pick(&mut few, GRASS);
    few.done();
    few.decision();
    assert_eq!(count(&few, YOU, Zone::Hand), 5);
    assert_eq!(count(&few, YOU, Zone::Discard), 1);

    let mut many = game(6, 9);
    many.yes();
    must_pick(&mut many, GRASS);
    must_pick(&mut many, GRASS);
    many.done();
    many.decision();
    assert_eq!(count(&many, YOU, Zone::Hand), 5);
    assert_eq!(count(&many, YOU, Zone::Discard), 2);

    let mut kept = game(6, 9);
    kept.no();
    kept.decision();
    assert_eq!(count(&kept, YOU, Zone::Hand), 6);

    let mut empty = game(6, 0);
    empty.decision();
    assert_eq!(count(&empty, YOU, Zone::Hand), 6);
}

// --- 特性 ---

const GIFT: &str = "自分の番の終わりに1回使える。自分の手札が8枚になるように、山札を引く。";

#[effect_test("自分の番の終わりに1回使える。自分の手札が8枚になるように、山札を引く。")]
fn the_hand_is_filled_at_the_end_of_the_turn() {
    for (hand, accepts, expected) in [(6, true, 8), (6, false, 6), (8, true, 8)] {
        let you = Side::new()
            .active(HOLDER)
            .hand(vec![GRASS; hand])
            .deck([FIRE; 5]);
        let mut game = fight(Vec::new(), with_ability(GIFT), NO_COINS, you, plain());
        game.end_turn();
        if hand < 8 {
            if accepts {
                game.yes();
            } else {
                game.no();
            }
        }
        game.decision();
        assert_eq!(count(&game, YOU, Zone::Hand), expected);
    }
}

const MOON: &str = "自分の場に「ソルロック」がいるなら、はたらく。このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。";

/// 相手のポケモンはスタジアムの効果を受ける。「ソルロック」がいなければ、はたらかない。
#[effect_test(
    "自分の場に「ソルロック」がいるなら、はたらく。このポケモンがいるかぎり、自分のポケモン全員は、スタジアムの効果を受けない。"
)]
fn own_pokemon_are_free_from_stadium_effects() {
    let field = || trainer(CARD.0, TrainerKind::Stadium, GRAVITY);
    for (partner, own) in [(FIRST, 300), (PLAIN, 270)] {
        let you = Side::new().active(STAGE2).bench(HOLDER).bench(partner);
        let you = you.stadium(CARD);
        let opponent = Side::new().active(STAGE2);
        let cards = vec![named_card(FIRST, "ソルロック")];
        let game = place(cards, with_ability(MOON), field(), you, opponent).build();
        let view = game.state().observe(YOU);
        for (player, hp) in [(YOU, own), (OPPONENT, 270)] {
            let active = view.player(player).active().unwrap();
            assert_eq!(active.stats().unwrap().max_hp(), Some(Hp(hp)));
        }
    }
}

/// スタジアムの、出来事に合わせて働く効果と、番に 1 回使う効果も受けない（公式 Q&A のルナトーンと危ない廃墟）。
#[test]
fn own_pokemon_are_free_from_stadium_triggers_and_uses() {
    const RUINS: &str = "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    const FANFARE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモン全員のHPを、それぞれ「10」回復してよい。その場合、自分の番は終わる。";
    let game = |text, partner| {
        let you = Side::new().active(pokemon(PLAIN).counters(3));
        let you = you.bench(HOLDER).bench(partner).hand([LEAF]);
        let field = trainer(CARD.0, TrainerKind::Stadium, text);
        let cards = vec![named_card(FIRST, "ソルロック")];
        place(cards, with_ability(MOON), field, you.stadium(CARD), plain()).build()
    };
    for (partner, placed) in [(FIRST, 0), (PLAIN, 2)] {
        let mut game = game(RUINS, partner);
        let card = game.in_hand(YOU, LEAF);
        game.apply(Choice::PlayBasic { card });
        main_phase(&mut game);
        assert_eq!(on_bench(&game, YOU), [0, 0, placed]);
    }
    for (partner, left) in [(FIRST, 3), (PLAIN, 2)] {
        let mut game = game(FANFARE, partner);
        game.apply(Choice::UseStadium);
        game.decision();
        assert_eq!(counters(&game, YOU), left);
    }
}

/// ベンチに出したときの特性と、大口の沼や危ない廃墟は、順番で結果が変わるときだけ、持ち主が順番を選ぶ（公式 Q&A の大口の沼、
/// ネオラントV、ディンルーex）。
#[test]
fn the_owner_orders_a_bench_ability_and_the_stadium() {
    const RUINS: &str = "おたがいのプレイヤーは、それぞれ、自分の番に、たねポケモン（悪ポケモンをのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    const SWAMP: &str = "おたがいのプレイヤーは、それぞれ、手札からたねポケモンをベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    const SEARCH: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。自分の山札からサポートを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    const SMASH: &str = "自分の番に、このカードを手札からベンチに出したとき、1回使える。場に出ているスタジアムをトラッシュする。";
    const CURSE: &str = "このポケモンがバトル場にいるかぎり、相手の場のダメカンがのっているポケモン（ポケモンexをのぞく）の特性は、すべてなくなる。";
    let game = |stadium, text, against| {
        let mut lock = named_card(FIRST, "ロック");
        if let CardData::Pokemon(lock) = &mut lock {
            lock.abilities.push(ability(CURSE));
        }
        let field = trainer(CARD.0, TrainerKind::Stadium, stadium);
        let you = plain().hand([HOLDER]).deck([SUPPORTER, FIRE]).stadium(CARD);
        let opponent = Side::new().active(against);
        let mut game = place(vec![lock], with_ability(text), field, you, opponent).build();
        let card = game.in_hand(YOU, HOLDER);
        game.apply(Choice::PlayBasic { card });
        game
    };
    for (stadium, text, against, asked, after) in [
        (SWAMP, SEARCH, FIRST, true, 2),
        (RUINS, SEARCH, FIRST, true, 2),
        (SWAMP, SEARCH, PLAIN, false, 2),
        (RUINS, SEARCH, PLAIN, false, 2),
        (SWAMP, SMASH, PLAIN, true, 0),
        (RUINS, SMASH, PLAIN, true, 0),
    ] {
        let mut game = game(stadium, text, against);
        let (_, kind) = game.waiting();
        assert_eq!(kind == DecisionKind::DeclaredAbility, asked);
        activate(&mut game);
        if text == SEARCH {
            answer(&mut game, &[SUPPORTER]);
            assert_eq!(game.ids(YOU, Zone::Hand), [SUPPORTER]);
        }
        main_phase(&mut game);
        assert_eq!(on_bench(&game, YOU), [after]);
    }
    // 先にのせれば、特性は使えない。
    let mut first = game(SWAMP, SEARCH, FIRST);
    first.done();
    main_phase(&mut first);
    assert_eq!(on_bench(&first, YOU), [2]);
    assert!(ability_offered(&mut first).is_none());
}

const DUST: &str = "このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は3匹になる。相手のベンチに4匹以上いるなら、相手はベンチが3匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］";

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は3匹になる。相手のベンチに4匹以上いるなら、相手はベンチが3匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］"
)]
fn the_opponents_bench_is_limited_to_three() {
    let crowd = || {
        plain()
            .bench(LEAF)
            .bench(EX)
            .bench(PLAIN)
            .bench(PLAIN)
            .bench(SPARK)
            .hand([LEAF])
            .deck([FIRE; 2])
    };
    let mut game = evolve_into(DUST, Side::new().bench(PLAIN), crowd());
    pick_by(&mut game, OPPONENT, LEAF);
    pick_by(&mut game, OPPONENT, SPARK);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, OPPONENT), [EX, PLAIN, PLAIN]);
    game.end_turn();
    let card = game.in_hand(OPPONENT, LEAF);
    assert!(!game.offers(Choice::PlayBasic { card }));
    // ベンチにいるときは、はたらかない。
    let you = plain().bench(HOLDER);
    let mut game = fight(Vec::new(), with_ability(DUST), NO_COINS, you, crowd());
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, OPPONENT).len(), 5);
}

const TUNE: &str = "このポケモンは、「ポケモンのどうぐ」を4枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）";

#[effect_test(
    "このポケモンは、「ポケモンのどうぐ」を4枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）"
)]
fn four_tools_can_be_attached() {
    let you = Side::new()
        .active(pokemon(HOLDER).tools([TOOL; 2]))
        .bench(pokemon(PLAIN).tools([TOOL]))
        .hand([TOOL; 3]);
    let mut game = fight(Vec::new(), with_ability(TUNE), NO_COINS, you, plain());
    let to = game.active(YOU).card();
    for _ in 0..2 {
        let tool = game.in_hand(YOU, TOOL);
        game.apply(Choice::AttachTool { tool, to });
        game.decision();
    }
    assert_eq!(game.active(YOU).tools().len(), 4);
    let tool = game.in_hand(YOU, TOOL);
    assert!(!game.offers(Choice::AttachTool { tool, to }));
}

const MIRROR: &str = "このポケモンが、バトル場できぜつしたとき、自分はコインを1回投げる。オモテなら、とられるサイドは1枚少なくなる。";

#[effect_test(
    "このポケモンが、バトル場できぜつしたとき、自分はコインを1回投げる。オモテなら、とられるサイドは1枚少なくなる。"
)]
fn heads_lower_the_prizes_for_the_active_pokemon() {
    for (coin, prizes) in [(Heads, 1), (Tails, 2)] {
        let mut holder = with_ability(MIRROR);
        holder.prizes = PrizeCount(2);
        let opponent = Side::new()
            .active(pokemon(HOLDER).counters(15))
            .bench(PLAIN);
        let mut game = fight(Vec::new(), holder, &[coin], plain(), opponent);
        hit(&mut game);
        finish_knock_outs(&mut game);
        assert_eq!(count(&game, YOU, Zone::Prizes), 6 - prizes);
    }
    // ベンチできぜつしたときは投げない。
    const SNIPE: &str =
        "相手のベンチポケモン1匹にも、30ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let mut sniper = named(FIRST, "ねらうポケモン", 300);
    sniper.attacks = vec![attack(Some((10, None)), SNIPE)];
    let opponent = plain().bench(pokemon(HOLDER).counters(19));
    let cards = vec![CardData::Pokemon(sniper)];
    let you = Side::new().active(FIRST);
    let mut game = fight(cards, with_ability(MIRROR), &[Heads], you, opponent);
    game.use_attack(0);
    if matches!(game.waiting(), (YOU, DecisionKind::EffectChoice { .. })) {
        must_pick(&mut game, HOLDER);
    }
    finish_knock_outs(&mut game);
    assert_eq!(count(&game, YOU, Zone::Prizes), 5);
    assert_eq!(game.coins_left(), 1);
}

const SNATCH: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを2枚選び、相手の山札にもどして切る。";

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手の手札を見て、その中からエネルギーを2枚選び、相手の山札にもどして切る。"
)]
fn two_energies_return_from_the_opponents_hand() {
    let opponent = plain().hand([FIRE, PLAIN, SPECIAL, FIRE]);
    let mut game = evolve_into(SNATCH, Side::new(), opponent);
    use_ability(&mut game);
    assert_eq!(offered(&mut game), [FIRE, SPECIAL]);
    must_pick(&mut game, SPECIAL);
    must_pick(&mut game, FIRE);
    main_phase(&mut game);
    assert_eq!(sorted(game.ids(OPPONENT, Zone::Hand)), [PLAIN, FIRE]);
    assert_eq!(count(&game, OPPONENT, Zone::Deck), 8);
}

const VEIL: &str = "このポケモンがいるかぎり、自分のベンチポケモン全員は、相手のたねポケモンが使うワザの効果で、ダメカンがのらない。";

/// ワザのダメージは受ける。
#[effect_test(
    "このポケモンがいるかぎり、自分のベンチポケモン全員は、相手のたねポケモンが使うワザの効果で、ダメカンがのらない。"
)]
fn attack_effects_of_basic_pokemon_place_no_counters_on_the_bench() {
    const PLACE: &str = "相手のポケモン全員に、それぞれダメカンを2個のせる。";
    let user = |stage| {
        let mut user = named(FIRST, "のせるポケモン", 300);
        user.stage = stage;
        if stage != Stage::Basic {
            user.evolves_from = Some("ふつうのポケモン".to_owned());
        }
        user.attacks = vec![attack(Some((10, None)), PLACE)];
        vec![CardData::Pokemon(user)]
    };
    for (stage, placed) in [(Stage::Basic, 0), (Stage::Stage1, 2)] {
        let you = Side::new().active(FIRST);
        let opponent = plain().bench(HOLDER).bench(EX);
        let mut game = fight(user(stage), with_ability(VEIL), NO_COINS, you, opponent);
        hit(&mut game);
        assert_eq!(on_bench(&game, OPPONENT), [placed; 2]);
        assert_eq!(counters(&game, OPPONENT), 3);
    }
}

/// 防ぐのはワザの効果だけで、たねポケモンの特性ではダメカンがのる。
#[test]
fn abilities_of_basic_pokemon_still_place_counters_on_the_bench() {
    const STAR: &str = "自分の番に1回使える。相手のポケモン1匹に、ダメカンを2個のせる。その後、このポケモンと、ついているすべてのカードを、トラッシュする。";
    let mut star = named(FIRST, "ほしのポケモン", 300);
    star.abilities.push(ability(STAR));
    let you = plain().bench(FIRST);
    let opponent = plain().bench(HOLDER);
    let cards = vec![CardData::Pokemon(star)];
    let mut game = fight(cards, with_ability(VEIL), NO_COINS, you, opponent);
    use_ability(&mut game);
    must_pick(&mut game, HOLDER);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, OPPONENT), [2]);
}

const COLONY: &str = "このポケモンがいるかぎり、相手のトラッシュにあるカードは、相手の特性またはトレーナーズの効果で、手札に加えられない。";

/// 効果で選ぶことはできるが、手札に加えられない（公式 Q&A のリククラゲとスーパーエネルギー回収）。
#[effect_test(
    "このポケモンがいるかぎり、相手のトラッシュにあるカードは、相手の特性またはトレーナーズの効果で、手札に加えられない。"
)]
fn cards_in_the_opponents_discard_pile_do_not_return_to_the_hand() {
    const RECOVER: &str =
        "自分のトラッシュから基本エネルギーを2枚まで選び、相手に見せて、手札に加える。";
    for (colony, returned) in [(HOLDER, 0), (PLAIN, 1)] {
        let you = plain().discard([FIRE, GRASS]);
        let opponent = plain().bench(colony);
        let card = trainer(CARD.0, TrainerKind::Item, RECOVER);
        let holder = with_ability(COLONY);
        let you = you.hand([CARD]);
        let mut game = place(Vec::new(), holder, card, you, opponent).build();
        let card = game.in_hand(YOU, CARD);
        assert!(game.offers(Choice::Play { card }));
        game.play(CARD);
        pick(&mut game, FIRE);
        game.done();
        main_phase(&mut game);
        let energies = game.ids(YOU, Zone::Hand);
        let energies = energies.iter().filter(|&&id| id != CARD).count();
        assert_eq!(energies, returned);
    }
}

const RESCUE: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。おたがいのプレイヤーは、それぞれ自分のトラッシュからたねポケモンを1枚選び、自分のベンチに出す。（ベンチに出すのは相手から行う。）";

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。おたがいのプレイヤーは、それぞれ自分のトラッシュからたねポケモンを1枚選び、自分のベンチに出す。（ベンチに出すのは相手から行う。）"
)]
fn both_players_revive_a_basic_pokemon() {
    let you = Side::new().discard([STAGE1, EX, FIRE]);
    let opponent = plain().discard([LEAF, PLAIN]);
    let mut game = evolve_into(RESCUE, you, opponent);
    use_ability(&mut game);
    pick_by(&mut game, OPPONENT, PLAIN);
    if game.waiting().1 != DecisionKind::MainAction {
        assert_eq!(offered(&mut game), [EX]);
        must_pick(&mut game, EX);
    }
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, OPPONENT), [PLAIN]);
    assert_eq!(bench_ids(&game, YOU), [EX]);
}

const FREEZE: &str =
    "このポケモンがいるかぎり、残りHPが「40」以下の相手のポケモンは、ワザが使えない。";

#[effect_test("このポケモンがいるかぎり、残りHPが「40」以下の相手のポケモンは、ワザが使えない。")]
fn weakened_opponents_cannot_attack() {
    for (damage, can_attack) in [(25, true), (26, false), (29, false)] {
        let you = Side::new().active(pokemon(PLAIN).counters(damage));
        let opponent = plain().bench(HOLDER);
        let mut game = fight(Vec::new(), with_ability(FREEZE), NO_COINS, you, opponent);
        assert_eq!(!game.offered_attacks().is_empty(), can_attack);
    }
}

const INSIGHT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージや効果を受けない。";

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。次の相手の番の終わりまで、このポケモンは、相手のポケモンからワザのダメージや効果を受けない。"
)]
fn the_evolved_pokemon_is_safe_through_the_opponents_turn() {
    let you = Side::new().deck([FIRE; 4]);
    let mut game = evolve_into(INSIGHT, you, plain());
    use_ability(&mut game);
    game.decision();
    game.end_turn();
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 0);
    game.end_turn();
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 10);
}

const BUG: &str = "自分の番に1回使える。コインを1回投げオモテなら、自分のトラッシュから基本エネルギーを4枚まで選び、このポケモンにつける。ウラなら、このポケモンについているエネルギーを1個選び、トラッシュする。";

/// どちらの面でも何も起きないなら使えない（公式 Q&A のポリゴンZ）。
#[test]
fn the_coin_charges_or_drains_this_pokemon() {
    let game = |coin, energies: usize, discard: Vec<CardId>| {
        let active = pokemon(HOLDER).energies(vec![GRASS; energies]);
        let you = Side::new().active(active).discard(discard);
        fight(Vec::new(), with_ability(BUG), &[coin], you, plain())
    };
    let mut heads = game(Heads, 0, vec![FIRE, FIRE, SPECIAL]);
    use_ability(&mut heads);
    must_pick(&mut heads, FIRE);
    heads.done();
    main_phase(&mut heads);
    assert_eq!(attached(&heads, YOU), [1]);
    assert_eq!(ability_offered(&mut heads), None);
    let mut tails = game(Tails, 2, vec![FIRE]);
    use_ability(&mut tails);
    if tails.waiting().1 != DecisionKind::MainAction {
        must_pick(&mut tails, GRASS);
    }
    main_phase(&mut tails);
    assert_eq!(attached(&tails, YOU), [1]);
    assert_eq!(ability_offered(&mut game(Heads, 0, vec![SPECIAL])), None);
    assert!(ability_offered(&mut game(Heads, 1, Vec::new())).is_some());
}

const FAMILY: &str = "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の場の「ワッカネズミ」と「イッカネズミ（『ポケモンex』をふくむ）」の数×3個ぶんのダメカンを、ワザを使ったポケモンにのせる。";

#[effect_test(
    "このポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、自分の場の「ワッカネズミ」と「イッカネズミ（『ポケモンex』をふくむ）」の数×3個ぶんのダメカンを、ワザを使ったポケモンにのせる。"
)]
fn the_family_strikes_back() {
    let family = || {
        vec![
            named_card(FIRST, "ワッカネズミ"),
            named_card(SECOND, "イッカネズミ"),
        ]
    };
    let mut holder = with_ability(FAMILY);
    holder.name = "イッカネズミex".to_owned();
    let opponent = Side::new().active(HOLDER);
    let opponent = opponent
        .bench(FIRST)
        .bench(FIRST)
        .bench(SECOND)
        .bench(PLAIN);
    let mut game = fight(family(), holder, NO_COINS, plain(), opponent);
    hit(&mut game);
    assert_eq!(counters(&game, YOU), 12);
}

const QUAKE: &str = "自分の番の終わりに、このポケモンがバトル場にいるなら、必ず1回使う。自分の山札を上から5枚トラッシュする。";

#[effect_test(
    "自分の番の終わりに、このポケモンがバトル場にいるなら、必ず1回使う。自分の山札を上から5枚トラッシュする。"
)]
fn the_active_pokemon_mills_its_own_deck() {
    for (active, bench, milled) in [(HOLDER, PLAIN, 5), (PLAIN, HOLDER, 0)] {
        let you = Side::new().active(active).bench(bench).deck([GRASS; 7]);
        let mut game = fight(Vec::new(), with_ability(QUAKE), NO_COINS, you, plain());
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(count(&game, YOU, Zone::Discard), milled);
    }
}

// --- トレーナーズ ---

const CAP: &str = "このカードをつけているポケモンがバトル場にいるかぎり、自分の山札は、相手のワザ・特性・グッズ・ポケモンのどうぐ・サポートによる、山札をトラッシュするカードの効果を受けない。";

#[effect_test(
    "このカードをつけているポケモンがバトル場にいるかぎり、自分の山札は、相手のワザ・特性・グッズ・ポケモンのどうぐ・サポートによる、山札をトラッシュするカードの効果を受けない。"
)]
fn the_deck_is_kept_from_the_opponents_effects() {
    const MILL: &str = "相手の山札を上から1枚トラッシュする。";
    let game = |active: PokemonSpec, bench: PokemonSpec| {
        let card = trainer(CARD.0, TrainerKind::Tool, CAP);
        let you = Side::new().active(HOLDER);
        let opponent = Side::new().active(active).bench(bench);
        let holder = with_text(Some((10, None)), MILL);
        let mut game = place(Vec::new(), holder, card, you, opponent).build();
        hit(&mut game);
        count(&game, OPPONENT, Zone::Discard)
    };
    let holding = || pokemon(PLAIN).tools([CARD]);
    assert_eq!(game(holding(), PLAIN.into()), 0);
    assert_eq!(game(PLAIN.into(), holding()), 1);
    // 自分の効果は防がない。
    let card = trainer(CARD.0, TrainerKind::Tool, CAP);
    let you = Side::new().active(pokemon(HOLDER).tools([CARD]));
    let holder = with_text(Some((10, None)), "自分の山札を上から1枚トラッシュする。");
    let you = you.deck([FIRE; 3]);
    let mut game = place(Vec::new(), holder, card, you, plain()).build();
    hit(&mut game);
    assert_eq!(count(&game, YOU, Zone::Discard), 1);
}

const POPPY: &str =
    "自分の場のポケモン1匹についているエネルギーを2個まで選び、自分の別のポケモン1匹につけ替える。";

/// 2 個ぶんのエネルギーは、2 枚でも、基本エネルギーと 1 枚ずつでも選べる（公式 Q&A のポピー）。
#[effect_test(
    "自分の場のポケモン1匹についているエネルギーを2個まで選び、自分の別のポケモン1匹につけ替える。"
)]
fn up_to_two_energies_move_to_another_pokemon() {
    for (first, second) in [(FIRST, FIRST), (FIRE, FIRST), (FIRE, FIRE)] {
        let you = Side::new()
            .active(pokemon(PLAIN).energies([FIRE, FIRST, FIRST, FIRE]))
            .bench(EX)
            .bench(LEAF);
        let cards = vec![double_energy(FIRST)];
        let mut game = use_card(TrainerKind::Supporter, POPPY, NO_COINS, cards, you, plain());
        game.play(CARD);
        if offered(&mut game) == [PLAIN] {
            must_pick(&mut game, PLAIN);
        }
        must_pick(&mut game, first);
        assert!(game.offers(Choice::Done));
        pick(&mut game, second);
        assert_eq!(offered(&mut game), sorted(vec![EX, LEAF]));
        must_pick(&mut game, EX);
        main_phase(&mut game);
        assert_eq!(attached(&game, YOU), [2, 2, 0]);
    }
    let alone = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let bare = plain().bench(EX);
    for you in [alone, bare] {
        let kind = TrainerKind::Supporter;
        let mut game = use_card(kind, POPPY, NO_COINS, Vec::new(), you, plain());
        let card = game.in_hand(YOU, CARD);
        assert!(!game.offers(Choice::Play { card }));
    }
}

const ROPE: &str = "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）";

#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手から行う。ベンチがいないプレイヤーは入れ替えをしない。）"
)]
fn both_players_switch_from_the_opponent() {
    let kind = TrainerKind::Item;
    let you = plain().bench(EX).bench(LEAF);
    let opponent = plain().bench(SPARK).bench(LEAF);
    let mut game = use_card(kind, ROPE, NO_COINS, Vec::new(), you, opponent);
    game.play(CARD);
    pick_by(&mut game, OPPONENT, SPARK);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(active_id(&game, OPPONENT), SPARK);
    assert_eq!(active_id(&game, YOU), LEAF);
    // 片方だけにベンチがいれば、そのプレイヤーだけが入れ替える。
    let mut game = use_card(kind, ROPE, NO_COINS, Vec::new(), plain().bench(EX), plain());
    game.play(CARD);
    if game.waiting().1 != DecisionKind::MainAction {
        must_pick(&mut game, EX);
    }
    main_phase(&mut game);
    assert_eq!(active_id(&game, YOU), EX);
    assert_eq!(active_id(&game, OPPONENT), PLAIN);
    let mut game = use_card(kind, ROPE, NO_COINS, Vec::new(), plain(), plain());
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card }));
}

const COLOGNE: &str = "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。（新しくバトル場に出したポケモンもふくむ。）";

/// 新しいバトルポケモンの特性もなくなり、同じ番に 2 枚は使えない（公式 Q&A のキャンセルコロン）。
#[effect_test(
    "この番の終わりまで、相手のバトルポケモンの特性は、すべてなくなる。（新しくバトル場に出したポケモンもふくむ。）"
)]
fn abilities_of_the_opponents_active_pokemon_are_lost_for_the_turn() {
    const SHELL: &str = "このポケモンが受けるワザのダメージは「-30」される。";
    for (used, damage) in [(true, 10), (false, 7)] {
        let mut shell = named(FIRST, "まもるポケモン", 300);
        shell.abilities.push(ability(SHELL));
        let you = plain().hand([CARD]);
        let opponent = Side::new().active(FIRST);
        let cards = vec![CardData::Pokemon(shell)];
        let kind = TrainerKind::Item;
        let mut game = use_card(kind, COLOGNE, NO_COINS, cards, you, opponent);
        if used {
            play(&mut game);
            let card = game.in_hand(YOU, CARD);
            assert!(!game.offers(Choice::Play { card }));
        }
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

/// すでにバトル場にいて、グッズの効果を受けないポケモンの特性はなくならない。使ったあとにバトル場に出たなら、
/// なくなる（公式 Q&A のキャンセルコロンとキバゴ）。
#[test]
fn a_pokemon_immune_to_items_keeps_its_ability_only_if_already_active() {
    const TENSE: &str = "このポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
    const SHELL: &str = "このポケモンが受けるワザのダメージは「-30」される。";
    let game = |opponent| {
        let mut tense = named(FIRST, "きんちょうポケモン", 300);
        tense.abilities.extend([ability(TENSE), ability(SHELL)]);
        let card = trainer(CARD.0, TrainerKind::Item, COLOGNE);
        let you = Side::new().active(HOLDER).hand([CARD, CARD]);
        let holder = with_text(None, SUCTION);
        let cards = vec![CardData::Pokemon(tense)];
        let scenario = place(cards, holder, card, you, opponent);
        let mut game = scenario.coins([Tails]).build();
        play(&mut game);
        let card = game.in_hand(YOU, CARD);
        assert!(!game.offers(Choice::Play { card }));
        game
    };
    let active = |game: &Game| {
        let view = game.state().observe(YOU);
        let pokemon = view.player(OPPONENT).active().unwrap();
        pokemon.stats().unwrap().abilities_active()
    };
    assert!(active(&game(Side::new().active(FIRST))));
    let mut enters = game(plain().bench(FIRST));
    assert!(!active(&enters));
    enters.use_attack(0);
    must_pick(&mut enters, FIRST);
    enters.decision();
    assert_eq!(counters(&enters, OPPONENT), 6);
}

/// どくのポケモンのうち、サポートの効果を受けないものは、にげられる。
#[test]
fn a_poisoned_pokemon_immune_to_supporters_can_retreat() {
    const TOXIC: &str = "次の相手の番、相手のどくのポケモンは、にげられない。（新しくどくにしたポケモンもふくむ。）";
    const TENSE: &str = "このポケモンは、相手が手札からグッズまたはサポートを出して使ったとき、その効果を受けない。";
    for immune in [true, false] {
        let mut tense = named(FIRST, "きんちょうポケモン", 300);
        if immune {
            tense.abilities.push(ability(TENSE));
        }
        let cards = vec![CardData::Pokemon(tense)];
        let poisoned = pokemon(FIRST)
            .energies([FIRE])
            .condition(SpecialCondition::Poisoned);
        let opponent = Side::new().active(poisoned).bench(PLAIN).deck([FIRE; 3]);
        let mut game = use_card(
            TrainerKind::Supporter,
            TOXIC,
            NO_COINS,
            cards,
            plain(),
            opponent,
        );
        play(&mut game);
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.offers(Choice::Retreat), immune);
    }
}

const SHOES: &str = "自分の山札を上から1枚見て、そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。";

#[effect_test(
    "自分の山札を上から1枚見て、そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。"
)]
fn a_card_takes_or_replaces_the_top_card() {
    for (deck, option, hand, discarded) in GATHER_CASES {
        let you = plain().deck(deck.iter().copied());
        let kind = TrainerKind::Item;
        let mut game = use_card(kind, SHOES, NO_COINS, Vec::new(), you, plain());
        game.play(CARD);
        game.choose_option(option);
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), hand);
        // 使ったカードもトラッシュにある。
        assert_eq!(count(&game, YOU, Zone::Discard), discarded + 1);
    }
}

const AVERY: &str = "自分の山札を3枚引く。その後、相手は相手自身のベンチポケモンが3匹になるまで、ポケモンをトラッシュする。";

/// 相手のポケモンが効果を受けなくても、相手プレイヤーにかかる効果なのでトラッシュする（公式 Q&A のセイボリー）。
#[effect_test(
    "自分の山札を3枚引く。その後、相手は相手自身のベンチポケモンが3匹になるまで、ポケモンをトラッシュする。"
)]
fn the_opponent_discards_down_to_three_benched_pokemon() {
    let kind = TrainerKind::Supporter;
    let opponent = plain()
        .bench(pokemon(EX).energies([FIRE]))
        .bench(LEAF)
        .bench(HIDER)
        .bench(HIDER)
        .bench(SPARK);
    let you = plain().deck([FIRE; 4]);
    let mut game = use_card(kind, AVERY, NO_COINS, Vec::new(), you, opponent);
    game.play(CARD);
    pick_by(&mut game, OPPONENT, HIDER);
    pick_by(&mut game, OPPONENT, EX);
    main_phase(&mut game);
    assert_eq!(count(&game, YOU, Zone::Hand), 3);
    assert_eq!(bench_ids(&game, OPPONENT), [LEAF, HIDER, SPARK]);
    assert_eq!(
        sorted(game.ids(OPPONENT, Zone::Discard)),
        sorted(vec![HIDER, EX, FIRE])
    );
    // トラッシュはきぜつではない。
    assert_eq!(count(&game, YOU, Zone::Prizes), 6);
    let you = plain().deck([FIRE; 4]);
    let few = plain().bench(LEAF).bench(LEAF);
    let mut game = use_card(kind, AVERY, NO_COINS, Vec::new(), you, few);
    game.play(CARD);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, OPPONENT).len(), 2);
}

const LARRY: &str = "コインを1回投げる。オモテならポケモンを2枚まで、ウラならたねポケモンを1枚、自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。";

#[effect_test(
    "コインを1回投げる。オモテならポケモンを2枚まで、ウラならたねポケモンを1枚、自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn the_coin_decides_which_pokemon_are_searched() {
    let deck = [PLAIN, STAGE1, STAGE1, FIRE];
    let game = |coin| {
        let you = plain().deck(deck);
        let kind = TrainerKind::Supporter;
        let mut game = use_card(kind, LARRY, &[coin], Vec::new(), you, plain());
        game.play(CARD);
        game
    };
    let mut heads = game(Heads);
    assert_eq!(offered(&mut heads), [PLAIN, STAGE1]);
    pick(&mut heads, STAGE1);
    pick(&mut heads, STAGE1);
    main_phase(&mut heads);
    assert_eq!(heads.ids(YOU, Zone::Hand), [STAGE1; 2]);
    let mut tails = game(Tails);
    assert_eq!(offered(&mut tails), [PLAIN]);
    pick(&mut tails, PLAIN);
    main_phase(&mut tails);
    assert_eq!(tails.ids(YOU, Zone::Hand), [PLAIN]);
}

const AROMA: &str = "コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。";

#[effect_test(
    "コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn the_coin_decides_the_stage_of_the_pokemon() {
    for (coin, found) in [(Heads, vec![STAGE1, STAGE2]), (Tails, vec![PLAIN, EX])] {
        let you = plain().deck([PLAIN, STAGE1, STAGE2, EX, FIRE]);
        let kind = TrainerKind::Item;
        let mut game = use_card(kind, AROMA, &[coin], Vec::new(), you, plain());
        game.play(CARD);
        assert_eq!(offered(&mut game), sorted(found.clone()));
        pick(&mut game, found[0]);
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), [found[0]]);
    }
}

fn doll() -> CardData {
    let mut card = trainer(CARD.0, TrainerKind::Item, DOLL);
    if let CardData::Trainer(card) = &mut card {
        card.fossil = Some(Fossil {
            hp: Hp(120),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    card
}

const DOLL: &str = "対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、このカードをHP120の無色タイプのたねポケモンとして、ウラにして場に出してよい。（このカードは、対戦準備以外では場に出せない。）自分の番の中でなら、場に出ているこのカードをトラッシュできる。このカードは、特殊状態にならず、にげられない。このカードがきぜつしても、相手はサイドをとれない。";

/// 準備ではバトル場にもベンチにも出せ、たねポケモンがほかに無くても、出さずに引き直せる（公式 Q&A の
/// カビゴンドール）。
#[effect_test(
    "対戦準備でポケモンを場に出すとき、このカードが手札にあるなら、このカードをHP120の無色タイプのたねポケモンとして、ウラにして場に出してよい。（このカードは、対戦準備以外では場に出せない。）自分の番の中でなら、場に出ているこのカードをトラッシュできる。このカードは、特殊状態にならず、にげられない。このカードがきぜつしても、相手はサイドをとれない。"
)]
fn the_doll_enters_play_only_during_setup() {
    let deck: Vec<CardId> = [vec![CARD; 50], vec![PLAIN; 10]].concat();
    let catalog = place(Vec::new(), holder(), doll(), plain(), plain())
        .build()
        .catalog();
    let (mut asked, mut active, mut bench) = (0, 0, 0);
    for seed in 0..20 {
        let decks = [deck.clone(), deck.clone()];
        let state = ptcg_engine::GameState::new(catalog.clone(), decks, [seed; 32]);
        let mut state = state.unwrap();
        while let ptcg_engine::StepResult::Decision(decision) = state.step() {
            let kind = decision.kind();
            if kind == DecisionKind::MainAction {
                break;
            }
            asked += u32::from(kind == DecisionKind::Mulligan);
            let doll = decision.choices().iter().copied().find(|choice| {
                matches!(choice, Choice::Card(card) if state.card(*card).unwrap().id() == CARD)
            });
            let offered = u32::from(doll.is_some());
            active += offered * u32::from(kind == DecisionKind::SetupActive);
            bench += offered * u32::from(kind == DecisionKind::SetupBench);
            let first = decision.choices()[0];
            state.apply(doll.unwrap_or(first)).unwrap();
        }
        assert_eq!(state.check_invariants(), Ok(()));
    }
    assert!(
        asked > 0 && active > 20 && bench > 20,
        "{asked} {active} {bench}"
    );
}

/// 「古びた」とつくグッズを山札からベンチに出す効果でも、名前を持つだけでは出せない。
#[test]
fn the_doll_is_not_benched_from_the_deck() {
    const DIG: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札から、名前に「古びた」とつくグッズを2枚まで選び、ベンチに出してよい。そして山札を切る。";
    let CardData::Trainer(mut old) = doll() else {
        unreachable!()
    };
    old.id = FIRST;
    old.name = "古びた人形".to_owned();
    let field = trainer(CARD.0, TrainerKind::Stadium, DIG);
    let you = plain().deck([FIRST, LEAF, FOSSIL]).stadium(CARD);
    let cards = vec![CardData::Trainer(old)];
    let mut game = place(cards, holder(), field, you, plain()).build();
    game.apply(Choice::UseStadium);
    assert_eq!(offered(&mut game), [FOSSIL]);
}

/// 相手がウラにして出したベンチポケモンが、この人形かもしれない。たねポケモンだけでは足りなくても、
/// 相手の見えないカードを決め直せる。
#[test]
fn hidden_bench_pokemon_may_be_dolls_when_sampled() {
    let deck: Vec<CardId> = [vec![CARD; 58], vec![PLAIN; 2]].concat();
    let catalog = place(Vec::new(), holder(), doll(), plain(), plain())
        .build()
        .catalog();
    let mut sampled = 0;
    for seed in 0..5 {
        let decks = [deck.clone(), deck.clone()];
        let state = ptcg_engine::GameState::new(catalog.clone(), decks, [seed; 32]);
        let mut state = state.unwrap();
        while let ptcg_engine::StepResult::Decision(decision) = state.step() {
            if decision.kind() == DecisionKind::MainAction {
                break;
            }
            let me = decision.player();
            if state.zones(me.opponent()).bench().len() > 2
                && let Ok(info) = state.information_set(me)
            {
                let mut rng = ptcg_engine::GameRng::from_seed([seed; 32]);
                let built = info.determinize(&deck, &mut rng).unwrap();
                assert_eq!(built.check_invariants(), Ok(()));
                sampled += 1;
            }
            let doll = decision.choices().iter().copied().find(|choice| {
                matches!(choice, Choice::Card(card) if state.card(*card).unwrap().id() == CARD)
            });
            let first = decision.choices()[0];
            state.apply(doll.unwrap_or(first)).unwrap();
        }
    }
    assert!(sampled > 0);
}

/// 手札からは出せず、グッズとしても使えない。場ではたねポケモンで、きぜつしてもサイドはとられない。
#[test]
fn the_doll_in_play_is_a_basic_pokemon_without_prizes() {
    let you = Side::new()
        .active(PLAIN)
        .bench(CARD)
        .hand([CARD, TOOL])
        .deck([CARD, FIRE]);
    let opponent = Side::new().active(pokemon(CARD).counters(11)).bench(PLAIN);
    let mut game = place(Vec::new(), holder(), doll(), you, opponent).build();
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::PlayBasic { card }));
    assert!(!game.offers(Choice::Play { card }));
    let (tool, pokemon) = (game.in_hand(YOU, TOOL), game.bench(YOU, 0).card());
    assert!(game.offers(Choice::AttachTool { tool, to: pokemon }));
    assert!(game.offers(Choice::DiscardFossil { pokemon }));
    hit(&mut game);
    finish_knock_outs(&mut game);
    assert_eq!(active_id(&game, OPPONENT), PLAIN);
    assert_eq!(count(&game, YOU, Zone::Prizes), 6);
}

/// コインがウラなら、ワザは失敗し、決まった数のダメカンがのる。
#[effect_test(
    "相手のバトルポケモンをこんらんにする。このこんらんでのせるダメカンの数は6個になる。"
)]
fn confusion_places_six_counters() {
    const TEXT: &str =
        "相手のバトルポケモンをこんらんにする。このこんらんでのせるダメカンの数は6個になる。";
    let you = Side::new().active(HOLDER).deck([FIRE; 2]);
    let holder = with_text(None, TEXT);
    let mut game = fight(Vec::new(), holder, &[CoinFace::Tails], you, plain());
    hit(&mut game);
    assert!(has(&game, OPPONENT, SpecialCondition::Confused));
    hit(&mut game);
    assert_eq!((counters(&game, OPPONENT), counters(&game, YOU)), (6, 0));
}
