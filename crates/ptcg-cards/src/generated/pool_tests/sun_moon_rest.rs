//! サン＆ムーン期のカードの、残りの 1 枚ずつの文（#344）。

use super::sun_moon::{
    NOTE, active_id, attacker, bench_ids, can_play, gifted, gx, keep_picking, lost, me,
    renamed_scene, supporter, trainer_scene, typed,
};
use super::*;

/// 名前が `name` で、`text` の特性を持つポケモン。HP 300 で、ワザは 100 ダメージ。
fn gifted_card(id: CardId, name: &str, text: &str) -> CardData {
    let mut pokemon = named(id, name, 300);
    pokemon.abilities.push(ability(text));
    CardData::Pokemon(pokemon)
}

/// ワザの名前が `attack` の、HP 300 のたねポケモン。
fn with_attack_named(id: CardId, name: &str, attack: &str) -> CardData {
    let mut pokemon = named(id, name, 300);
    attack.clone_into(&mut pokemon.attacks[0].name);
    CardData::Pokemon(pokemon)
}

fn item(text: &str, you: Side, on: Side) -> Game {
    trainer_scene(TrainerKind::Item, text, you, on).build()
}

fn prizes_left(game: &Game, player: PlayerId) -> usize {
    game.state().zones(player).prizes().len()
}

/// [`PLAIN`] から手札の [`HOLDER`] に進化した場面。
fn evolved(text: &str, more: Vec<CardData>, you: Side, on: Side) -> Game {
    let mut holder = with_ability(text);
    holder.stage = Stage::Stage1;
    holder.evolves_from = Some("ふつうのポケモン".to_owned());
    let you = you.hand([HOLDER]);
    let mut game = place(more, holder, no_card(), you, on).build();
    let (card, target) = (game.in_hand(YOU, HOLDER), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    game
}

// --- ワザのダメージ ---

#[effect_test("この番、自分の水ポケモンのHPを回復していたなら、60ダメージ追加。")]
fn healing_a_water_pokemon_adds_damage() {
    const TEXT: &str = "この番、自分の水ポケモンのHPを回復していたなら、60ダメージ追加。";
    const HEAL: &str = "自分のポケモン1匹のHPを「30」回復する。";
    let water = CardData::Pokemon(typed(FIRST, "みずポケモン", EnergyType::Water));
    for (healed, dealt) in [(Some(FIRST), 12), (Some(LEAF), 6), (None, 6)] {
        let you = me().bench(pokemon(FIRST).counters(5));
        let you = you.bench(pokemon(LEAF).counters(4)).hand([CARD]);
        let card = trainer(CARD.0, TrainerKind::Item, HEAL);
        let user = with_text(Some((60, PLUS)), TEXT);
        let mut game = place(vec![water.clone()], user, card, you, plain()).build();
        if let Some(id) = healed {
            play(&mut game);
            must_pick(&mut game, id);
            main_phase(&mut game);
        }
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test("このポケモンがどくなら、80ダメージ追加。その後、このポケモンのどくを回復する。")]
fn poison_adds_damage_and_is_cured() {
    const TEXT: &str =
        "このポケモンがどくなら、80ダメージ追加。その後、このポケモンのどくを回復する。";
    for (poisoned, dealt) in [(true, 12), (false, 4)] {
        let user = pokemon(HOLDER);
        let user = if poisoned {
            user.condition(SpecialCondition::Poisoned)
        } else {
            user
        };
        let mut game = attacker(Some((40, PLUS)), TEXT, Side::new().active(user), plain());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
        assert!(!is(&game, YOU, SpecialCondition::Poisoned));
        assert_eq!(counters(&game, YOU), 0);
    }
}

#[effect_test(
    "このポケモンに、名前に「フェアリーチャーム」とつく「ポケモンのどうぐ」がついているなら、70ダメージ追加。"
)]
fn a_charm_adds_damage() {
    const TEXT: &str = "このポケモンに、名前に「フェアリーチャーム」とつく「ポケモンのどうぐ」がついているなら、70ダメージ追加。";
    let mut charm = trainer(FIRST.0, TrainerKind::Tool, NOT_TESTED);
    if let CardData::Trainer(card) = &mut charm {
        card.name = "フェアリーチャーム草".to_owned();
    }
    for (tool, dealt) in [(FIRST, 14), (TOOL, 7)] {
        let you = Side::new().active(pokemon(HOLDER).tools([tool]));
        let user = with_text(Some((70, PLUS)), TEXT);
        let mut game = place(vec![charm.clone()], user, no_card(), you, plain()).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test("前の自分の番、自分のポケモンが「あわ」を使っていたなら、80ダメージ追加。")]
fn a_named_attack_last_turn_adds_damage() {
    const TEXT: &str = "前の自分の番、自分のポケモンが「あわ」を使っていたなら、80ダメージ追加。";
    for (first, total) in [(1, 15), (0, 8)] {
        let mut user = with_text(Some((40, PLUS)), TEXT);
        let mut bubble = attack(Some((30, None)), "");
        bubble.name = "あわ".to_owned();
        user.attacks.push(bubble);
        let deck = [FIRE; 5];
        let mut game = scenario(user, no_card(), me().deck(deck), plain()).build();
        game.use_attack(first);
        game.end_turn();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), total);
    }
}

#[effect_test("自分の場のポケモンの数が、相手より少ないなら、その少ない数×50ダメージ追加。")]
fn fewer_pokemon_add_damage() {
    const TEXT: &str =
        "自分の場のポケモンの数が、相手より少ないなら、その少ない数×50ダメージ追加。";
    let on = || plain().bench(LEAF).bench(SPARK);
    for (you, dealt) in [(me(), 15), (me().bench(LEAF).bench(LEAF).bench(LEAF), 5)] {
        let mut game = attacker(Some((50, PLUS)), TEXT, you, on());
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test("相手プレイヤーとジャンケンをし、自分が勝ったなら60ダメージ追加。")]
fn winning_rock_paper_scissors_adds_damage() {
    const TEXT: &str = "相手プレイヤーとジャンケンをし、自分が勝ったなら60ダメージ追加。";
    for (theirs, dealt) in [(HandSign::Scissors, 9), (HandSign::Paper, 3)] {
        let mut game = attacker(Some((30, PLUS)), TEXT, me(), plain());
        game.use_attack(0);
        game.apply(Choice::HandSign(HandSign::Rock));
        game.apply(Choice::HandSign(theirs));
        game.decision();
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

#[effect_test(
    "コインを2回投げ、オモテの数×30ダメージ。このポケモンに「ポケモンのどうぐ」がついているなら、このワザで投げるコインの数は6回になる。"
)]
fn a_tool_flips_more_coins() {
    const TEXT: &str = "コインを2回投げ、オモテの数×30ダメージ。このポケモンに「ポケモンのどうぐ」がついているなら、このワザで投げるコインの数は6回になる。";
    let user = pokemon(HOLDER);
    for (user, dealt) in [(user.clone(), 6), (user.tools([TOOL]), 18)] {
        let holder = with_text(Some((30, TIMES)), TEXT);
        let scene = scenario(holder, no_card(), Side::new().active(user), plain());
        let mut game = scene.coins([Heads; 6]).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), dealt);
    }
}

// --- ダメカンと特殊状態 ---

#[effect_test(
    "ダメカン4個を、相手のポケモンに好きなようにのせる。相手のサイドの残り枚数が3枚なら、のせるダメカンの数は12個になる。"
)]
fn three_prizes_left_place_more_counters() {
    const TEXT: &str = "ダメカン4個を、相手のポケモンに好きなようにのせる。相手のサイドの残り枚数が3枚なら、のせるダメカンの数は12個になる。";
    for (left, placed) in [(3, 12), (2, 4)] {
        let scene = scenario(with_text(None, TEXT), no_card(), me(), plain());
        let on = plain().prizes(vec![FIRE; left]).deck([FIRE; 3]);
        let mut game = scene.opponent(on).build();
        game.use_attack(0);
        keep_picking(&mut game, PLAIN);
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test("相手のバトルポケモンがどくなら、そのどくでのせるダメカンの数は10個になる。")]
fn the_poison_becomes_stronger() {
    const TEXT: &str = "相手のバトルポケモンがどくなら、そのどくでのせるダメカンの数は10個になる。";
    let poisoned = pokemon(PLAIN).condition(SpecialCondition::Poisoned);
    for (active, placed) in [(poisoned, 10), (pokemon(PLAIN), 0)] {
        let on = Side::new().active(active);
        let mut game = attacker(None, TEXT, me(), on);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test(
    "相手のバトルポケモンをどくとねむりにする。のぞむなら、効果を与える前に、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。（新しく出てきたポケモンをどくとねむりにする。）"
)]
fn a_called_pokemon_is_poisoned_and_asleep() {
    const TEXT: &str = "相手のバトルポケモンをどくとねむりにする。のぞむなら、効果を与える前に、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。（新しく出てきたポケモンをどくとねむりにする。）";
    let game = |call: bool| {
        let holder = with_text(None, TEXT);
        let scene = scenario(holder, no_card(), me(), plain().bench(EX));
        let mut game = scene.coins([Tails]).build();
        game.use_attack(0);
        if call {
            game.yes();
            answer(&mut game, &[EX]);
        } else {
            game.no();
        }
        game.decision();
        game
    };
    for (call, active) in [(true, EX), (false, PLAIN)] {
        let game = game(call);
        assert_eq!(active_id(&game, OPPONENT), active);
        for condition in [SpecialCondition::Poisoned, SpecialCondition::Asleep] {
            assert!(is(&game, OPPONENT, condition));
        }
    }
}

#[effect_test(
    "相手の場のポケモンについているエネルギーを1個、相手の別のポケモンにつけ替える。その後、つけ替えたポケモンにダメカンを3個のせる。"
)]
fn a_moved_energy_brings_counters() {
    const TEXT: &str = "相手の場のポケモンについているエネルギーを1個、相手の別のポケモンにつけ替える。その後、つけ替えたポケモンにダメカンを3個のせる。";
    let on = || Side::new().active(pokemon(PLAIN).energies([FIRE, GRASS]));
    let mut game = attacker(None, TEXT, me(), on().bench(EX).bench(LEAF));
    game.use_attack(0);
    must_pick(&mut game, GRASS);
    assert_eq!(offered(&mut game), [EX, LEAF]);
    must_pick(&mut game, EX);
    game.decision();
    assert_eq!(attached(&game, OPPONENT), [1, 1, 0]);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (0, vec![3, 0])
    );
    // つけ替える先がいなければ、何も起こらない。
    let mut game = attacker(None, TEXT, me(), on());
    hit(&mut game);
    assert_eq!(
        (attached(&game, OPPONENT), counters(&game, OPPONENT)),
        (vec![2], 0)
    );
}

// --- エネルギー ---

#[effect_test(
    "自分のベンチにいるワザ「ほっぺすりすり」を持つポケモン全員に、山札にある雷エネルギーを1枚ずつつける。そして山札を切る。"
)]
fn pokemon_with_the_attack_get_energies() {
    const TEXT: &str = "自分のベンチにいるワザ「ほっぺすりすり」を持つポケモン全員に、山札にある雷エネルギーを1枚ずつつける。そして山札を切る。";
    let more = || {
        vec![with_attack_named(
            FIRST,
            "ほっぺのポケモン",
            "ほっぺすりすり",
        )]
    };
    let deck = [LIGHTNING, LIGHTNING, LIGHTNING, FIRE];
    let you = me().bench(FIRST).bench(LEAF).bench(FIRST).deck(deck);
    let mut game = place(more(), with_text(None, TEXT), no_card(), you, plain()).build();
    game.use_attack(0);
    answer(&mut game, &[LIGHTNING, LIGHTNING]);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 1, 0, 1]);
    // つける先がいなければ、山札は見ない。
    let you = me().bench(LEAF).deck(deck);
    let mut game = place(more(), with_text(None, TEXT), no_card(), you, plain()).build();
    hit(&mut game);
    assert_eq!(attached(&game, YOU), [0, 0]);
}

#[effect_test(
    "このポケモンについている炎エネルギーをすべてトラッシュし、そのエネルギーの数ぶん、相手の山札をトラッシュする。"
)]
fn discarded_fire_energies_mill_the_deck() {
    const TEXT: &str = "このポケモンについている炎エネルギーをすべてトラッシュし、そのエネルギーの数ぶん、相手の山札をトラッシュする。";
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE, GRASS, FIRE]));
    let mut game = attacker(None, TEXT, you, plain());
    hit(&mut game);
    assert_eq!(discard(&game, YOU), [FIRE, FIRE]);
    assert_eq!(discard(&game, OPPONENT), [FIRE, FIRE]);
    assert_eq!(attached(&game, YOU), [1]);
}

#[effect_test(
    "コインを4回投げ、オモテの数ぶんまで、自分の山札にある雷エネルギーを、自分の「ポケモンGX・EX」1匹につける。そして山札を切る。"
)]
fn heads_attach_lightning_energies_to_a_gx() {
    const TEXT: &str = "コインを4回投げ、オモテの数ぶんまで、自分の山札にある雷エネルギーを、自分の「ポケモンGX・EX」1匹につける。そして山札を切る。";
    let you = me().bench(FIRST).bench(LEAF);
    let you = you.deck([LIGHTNING, LIGHTNING, LIGHTNING, FIRE]);
    let scene = place(
        vec![gx(FIRST)],
        with_text(None, TEXT),
        no_card(),
        you,
        plain(),
    );
    let mut game = scene.coins([Heads, Tails, Heads, Tails]).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [LIGHTNING]);
    pick(&mut game, LIGHTNING);
    pick(&mut game, LIGHTNING);
    answer(&mut game, &[]);
    game.decision();
    assert_eq!(attached(&game, YOU), [0, 2, 0]);
}

// --- 手札 ---

#[effect_test(
    "コインを2回投げる。1回でもオモテなら、相手の手札を見て、オモテの数ぶんのカードを、相手の山札にもどして切る。"
)]
fn heads_return_cards_in_hand_to_the_deck() {
    const TEXT: &str = "コインを2回投げる。1回でもオモテなら、相手の手札を見て、オモテの数ぶんのカードを、相手の山札にもどして切る。";
    for (coins, count) in [
        ([Heads, Tails], 1),
        ([Heads, Heads], 2),
        ([Tails, Tails], 0),
    ] {
        let on = plain().hand([LEAF, ITEM, SPARK]);
        let scene = scenario(with_text(None, TEXT), no_card(), me(), on);
        let mut game = scene.coins(coins).build();
        game.use_attack(0);
        for id in [ITEM, SPARK].into_iter().take(count) {
            must_pick(&mut game, id);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        // 相手は番のはじめに 1 枚引く。
        assert_eq!(hand(&game, OPPONENT).len(), 4 - count);
        assert_eq!(deck_size(&game, OPPONENT), 5 + count);
    }
}

#[effect_test(
    "相手の手札からオモテを見ないで1枚トラッシュし、相手の山札を上から1枚トラッシュし、相手のバトルポケモンについているエネルギーを、1個トラッシュする。"
)]
fn a_card_is_discarded_from_everywhere() {
    const TEXT: &str = "相手の手札からオモテを見ないで1枚トラッシュし、相手の山札を上から1枚トラッシュし、相手のバトルポケモンについているエネルギーを、1個トラッシュする。";
    for (cards, discarded) in [
        (&[ITEM][..], vec![FIRE, GRASS, ITEM]),
        // 手札が無くても、残りはトラッシュする。
        (&[], vec![FIRE, GRASS]),
    ] {
        let on = Side::new().active(pokemon(PLAIN).energies([GRASS]));
        let on = on.hand(cards.iter().copied());
        let mut game = attacker(None, TEXT, me(), on);
        game.use_attack(0);
        answer(&mut game, &[]);
        game.decision();
        assert_eq!(discard(&game, OPPONENT), discarded);
    }
}

#[effect_test(
    "相手の手札からオモテを見ないで、1枚トラッシュする。この番、このポケモンが「ニャルマー」から進化していたなら、さらに1枚トラッシュする。"
)]
fn a_new_evolution_discards_one_more_card() {
    const TEXT: &str = "相手の手札からオモテを見ないで、1枚トラッシュする。この番、このポケモンが「ニャルマー」から進化していたなら、さらに1枚トラッシュする。";
    for (evolves, count) in [(true, 2), (false, 1)] {
        let mut user = with_text(None, TEXT);
        user.stage = Stage::Stage1;
        user.evolves_from = Some("ニャルマー".to_owned());
        let you = Side::new().active(if evolves { FIRST } else { HOLDER });
        let you = you.hand([HOLDER]);
        let on = plain().hand([ITEM; 3]);
        let more = vec![named_card(FIRST, "ニャルマー")];
        let mut game = place(more, user, no_card(), you, on).build();
        if evolves {
            let (card, target) = (game.in_hand(YOU, HOLDER), game.active(YOU).card());
            game.apply(Choice::Evolve { card, target });
        }
        hit(&mut game);
        assert_eq!(discard(&game, OPPONENT), vec![ITEM; count]);
    }
}

#[effect_test("自分の手札にある「タマタマ」を好きなだけトラッシュし、その枚数×60ダメージ。")]
fn named_cards_are_discarded_for_damage() {
    const TEXT: &str =
        "自分の手札にある「タマタマ」を好きなだけトラッシュし、その枚数×60ダメージ。";
    let you = me().hand([FIRST, FIRST, FIRST, LEAF]);
    let user = with_text(Some((60, TIMES)), TEXT);
    let more = vec![named_card(FIRST, "タマタマ")];
    let mut game = place(more, user, no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    pick(&mut game, FIRST);
    game.done();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(discard(&game, YOU), [FIRST, FIRST]);
}

#[effect_test("自分の手札にある「モーモーミルク」を好きなだけ相手に見せて、その枚数×60ダメージ。")]
fn named_cards_are_shown_for_damage() {
    const TEXT: &str =
        "自分の手札にある「モーモーミルク」を好きなだけ相手に見せて、その枚数×60ダメージ。";
    let mut milk = trainer(FIRST.0, TrainerKind::Item, NOT_TESTED);
    if let CardData::Trainer(card) = &mut milk {
        card.name = "モーモーミルク".to_owned();
    }
    let you = me().hand([FIRST, FIRST, LEAF]);
    let user = with_text(Some((60, TIMES)), TEXT);
    let mut game = place(vec![milk], user, no_card(), you, plain()).build();
    game.use_attack(0);
    pick(&mut game, FIRST);
    game.done();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 6);
    assert_eq!(hand(&game, YOU), sorted(vec![FIRST, FIRST, LEAF]));
    // 相手が知るのは、見せた 1 枚だけ。
    let seen = game.state().observe(OPPONENT);
    let known = seen.player(YOU).hand().known();
    assert_eq!(
        known.iter().map(|card| card.id()).collect::<Vec<_>>(),
        [FIRST]
    );
}

#[effect_test(
    "自分の手札にある「ポケモンのどうぐ」を、1枚トラッシュする。トラッシュできないなら、このワザは失敗。"
)]
fn a_tool_in_hand_is_needed() {
    const TEXT: &str = "自分の手札にある「ポケモンのどうぐ」を、1枚トラッシュする。トラッシュできないなら、このワザは失敗。";
    for (cards, picks, dealt) in [([TOOL, ITEM], &[TOOL][..], 12), ([ITEM, ITEM], &[], 0)] {
        let you = me().hand(cards);
        let mut game = attacker(Some((120, None)), TEXT, you, plain());
        game.use_attack(0);
        answer(&mut game, picks);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), dealt);
        assert_eq!(discard(&game, YOU).len(), usize::from(dealt > 0));
    }
}

// --- 山札とトラッシュ ---

/// 見たカードのうち、相手に見えるのは、トラッシュしたカードだけ。
#[effect_test(
    "相手の山札を上から13枚見て、その中にあるポケモンを好きなだけトラッシュし、その枚数×60ダメージ。残りのカードは山札にもどして切る。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn pokemon_on_top_of_the_opponents_deck_are_discarded() {
    let text = "相手の山札を上から13枚見て、その中にあるポケモンを好きなだけトラッシュし、その枚数×60ダメージ。残りのカードは山札にもどして切る。";
    let user = with_text(Some((60, TIMES)), &format!("{text}{NOTE}"));
    let mut deck = vec![LEAF, FIRE, SPARK, LEAF];
    deck.extend([FIRE; 9]);
    deck.push(EX);
    let scene = scenario(user, no_card(), me(), plain());
    let mut game = scene.opponent(plain().prizes([FIRE; 6]).deck(deck)).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [LEAF, SPARK]);
    assert!(
        game.state()
            .observe(OPPONENT)
            .player(OPPONENT)
            .deck()
            .known()
            .is_empty()
    );
    pick(&mut game, LEAF);
    pick(&mut game, SPARK);
    game.done();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 12);
    assert_eq!(discard(&game, OPPONENT), [LEAF, SPARK]);
}

#[effect_test(
    "自分の山札を上から7枚オモテにする。その中にある水エネルギーの数×30ダメージ追加し、その水エネルギーを山札にもどして切る。残りのカードはトラッシュする。"
)]
fn water_energies_on_top_add_damage_and_stay() {
    const TEXT: &str = "自分の山札を上から7枚オモテにする。その中にある水エネルギーの数×30ダメージ追加し、その水エネルギーを山札にもどして切る。残りのカードはトラッシュする。";
    let you = me().deck([WATER, FIRE, WATER, LEAF, ITEM, FIRE, FIRE, WATER]);
    let mut game = attacker(Some((80, PLUS)), TEXT, you, plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 14);
    assert_eq!(game.ids(YOU, Zone::Deck), [WATER; 3]);
    assert_eq!(
        discard(&game, YOU),
        sorted(vec![FIRE, LEAF, ITEM, FIRE, FIRE])
    );
}

#[effect_test(
    "自分のトラッシュにある「なぞの化石」から進化するポケモンを好きなだけ、ベンチに出す。［対戦中、自分はGXワザを1回しか使えない。］"
)]
fn fossil_pokemon_come_from_the_discard_pile() {
    let text =
        "自分のトラッシュにある「なぞの化石」から進化するポケモンを好きなだけ、ベンチに出す。";
    let mut stone = trainer(FIRST.0, TrainerKind::Item, NOT_TESTED);
    if let CardData::Trainer(card) = &mut stone {
        card.name = "なぞの化石".to_owned();
        card.fossil = Some(Fossil {
            hp: Hp(60),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    let turtle = evolution(SECOND, "かせきのかめ", Stage::Stage1, "なぞの化石");
    let more = || vec![stone.clone(), CardData::Pokemon(turtle.clone())];
    let user = with_text(None, &format!("{text}{NOTE}"));
    let you = me().bench(LEAF).bench(LEAF).bench(LEAF);
    let you = you.discard([SECOND, SECOND, SECOND, STAGE1, LEAF]);
    let mut game = place(more(), user, no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [SECOND]);
    pick(&mut game, SECOND);
    pick(&mut game, SECOND);
    // ベンチの空きは 2 つ。
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(bench_ids(&game, YOU).len(), 5);
}

#[effect_test(
    "自分のトラッシュにある好きなカードを2枚選び、相手に見せてから、手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。良くないなら、選んだカードをトラッシュにもどし、相手のバトルポケモンに80ダメージ。"
)]
fn the_opponent_gives_cards_or_takes_damage() {
    const TEXT: &str = "自分のトラッシュにある好きなカードを2枚選び、相手に見せてから、手札に加えて良いかを相手にたずねる。相手が良いなら、選んだカードを手札に加える。良くないなら、選んだカードをトラッシュにもどし、相手のバトルポケモンに80ダメージ。";
    for (option, dealt) in [(0, 0), (1, 8)] {
        let you = me().discard([LEAF, ITEM, FIRE]);
        let mut game = attacker(None, TEXT, you, plain());
        game.use_attack(0);
        must_pick(&mut game, LEAF);
        must_pick(&mut game, ITEM);
        assert_eq!(game.decision().player(), OPPONENT);
        game.choose_option(option);
        game.decision();
        assert_eq!(counters(&game, OPPONENT), dealt);
        let (taken, left) = if option == 0 {
            (vec![LEAF, ITEM], vec![FIRE])
        } else {
            (Vec::new(), sorted(vec![LEAF, ITEM, FIRE]))
        };
        assert_eq!(
            (hand(&game, YOU), discard(&game, YOU)),
            (sorted(taken), left)
        );
    }
    // トラッシュが無ければ、何も起こらない。
    let mut game = attacker(None, TEXT, me(), plain());
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 0);
}

/// 進化ポケモンも、直接ベンチに出す。
#[effect_test(
    "自分の山札にある「ニョロモ」「ニョロゾ」「ニョロボン」を1枚ずつ、ベンチに出す。そして山札を切る。"
)]
fn a_whole_line_comes_to_the_bench() {
    const TEXT: &str = "自分の山札にある「ニョロモ」「ニョロゾ」「ニョロボン」を1枚ずつ、ベンチに出す。そして山札を切る。";
    let more = || {
        vec![
            named_card(FIRST, "ニョロモ"),
            CardData::Pokemon(evolution(SECOND, "ニョロゾ", Stage::Stage1, "ニョロモ")),
            CardData::Pokemon(evolution(THIRD, "ニョロボン", Stage::Stage2, "ニョロゾ")),
        ]
    };
    for (full, picks) in [(0, &[FIRST, SECOND, THIRD][..]), (4, &[FIRST])] {
        let bench = (0..full).fold(me(), |side, _| side.bench(LEAF));
        let you = bench.deck([FIRST, FIRST, SECOND, THIRD, FIRE]);
        let mut game = place(more(), with_text(None, TEXT), no_card(), you, plain()).build();
        game.use_attack(0);
        answer(&mut game, picks);
        game.decision();
        assert_eq!(bench_ids(&game, YOU).len(), full + picks.len());
        assert_eq!(deck_size(&game, YOU), 5 - picks.len());
    }
}

#[effect_test(
    "自分の山札にある「ミニリュウ」「ハクリュー」「カイリュー」を1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_whole_line_comes_to_the_hand() {
    const TEXT: &str = "自分の山札にある「ミニリュウ」「ハクリュー」「カイリュー」を1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。";
    let more = vec![
        named_card(FIRST, "ミニリュウ"),
        CardData::Pokemon(evolution(SECOND, "ハクリュー", Stage::Stage1, "ミニリュウ")),
        CardData::Pokemon(evolution(THIRD, "カイリュー", Stage::Stage2, "ハクリュー")),
    ];
    let you = me().deck([FIRST, FIRST, SECOND, THIRD, FIRE]);
    let mut game = place(more, with_text(None, TEXT), no_card(), you, plain()).build();
    game.use_attack(0);
    answer(&mut game, &[FIRST, SECOND, THIRD]);
    game.decision();
    assert_eq!(hand(&game, YOU), [FIRST, SECOND, THIRD]);
    let seen = game.state().observe(OPPONENT);
    assert_eq!(seen.player(YOU).hand().known().len(), 3);
}

// --- 特性 ---

const VINE: &str = "自分の番に、このポケモンがバトル場にいるなら、自分の手札から草エネルギーをこのポケモンにつけるたび、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";

#[effect_test(
    "自分の番に、このポケモンがバトル場にいるなら、自分の手札から草エネルギーをこのポケモンにつけるたび、1回使える。相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。"
)]
fn a_grass_energy_calls_a_benched_pokemon() {
    let on = || plain().bench(LEAF).bench(EX);
    for (energy, active, used) in [
        (GRASS, true, true),
        (FIRE, true, false),
        (GRASS, false, false),
    ] {
        let you = Side::new().hand([energy]);
        let you = if active {
            you.active(HOLDER)
        } else {
            you.active(PLAIN).bench(HOLDER)
        };
        let mut game = gifted(VINE, you, on());
        let to = if active {
            game.active(YOU).card()
        } else {
            game.bench(YOU, 0).card()
        };
        attach(&mut game, YOU, energy, to);
        assert_eq!(ability_offered(&mut game).is_some(), used);
        if used {
            activate(&mut game);
            must_pick(&mut game, EX);
            main_phase(&mut game);
            assert_eq!(active_id(&game, OPPONENT), EX);
            // つけた 1 回につき 1 回。
            assert_eq!(ability_offered(&mut game), None);
        }
    }
}

#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に1回使える。自分のベンチポケモン2匹に、トラッシュにある雷エネルギーを1枚ずつつける。その後、このカードをロストゾーンに置く。（ついているカードは、すべてトラッシュする。）"
)]
fn energies_are_shared_before_leaving() {
    const TEXT: &str = "このポケモンがベンチにいるなら、自分の番に1回使える。自分のベンチポケモン2匹に、トラッシュにある雷エネルギーを1枚ずつつける。その後、このカードをロストゾーンに置く。（ついているカードは、すべてトラッシュする。）";
    let pile = [LIGHTNING, LIGHTNING, LIGHTNING];
    let you = plain().bench(pokemon(HOLDER).tools([TOOL]));
    let you = you.bench(LEAF).bench(SPARK).discard(pile);
    let mut game = gifted(TEXT, you, plain());
    activate(&mut game);
    answer(&mut game, &[LIGHTNING, LIGHTNING, LEAF, SPARK]);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, YOU), [LEAF, SPARK]);
    assert_eq!(attached(&game, YOU), [0, 1, 1]);
    assert_eq!(lost(&game, YOU), [HOLDER]);
    assert_eq!(discard(&game, YOU), sorted(vec![LIGHTNING, TOOL]));
    // ベンチがこのポケモンだけなら、このポケモンにつけて、つけたエネルギーはトラッシュにもどる。
    let mut game = gifted(TEXT, plain().bench(HOLDER).discard(pile), plain());
    activate(&mut game);
    answer(&mut game, &[LIGHTNING]);
    main_phase(&mut game);
    assert_eq!(
        (lost(&game, YOU), discard(&game, YOU).len()),
        (vec![HOLDER], 3)
    );
    // バトル場では使えない。
    let mut game = gifted(TEXT, me().bench(LEAF).discard(pile), plain());
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "このポケモンが、バトル場で相手のワザのダメージを受けてきぜつしたとき、このポケモンについている基本エネルギーを2枚まで、自分のベンチポケモンに好きなようにつけ替える。"
)]
fn a_knocked_out_pokemon_leaves_its_energies() {
    const TEXT: &str = "このポケモンが、バトル場で相手のワザのダメージを受けてきぜつしたとき、このポケモンについている基本エネルギーを2枚まで、自分のベンチポケモンに好きなようにつけ替える。";
    let active = pokemon(HOLDER)
        .energies([FIRE, WATER, SPECIAL])
        .counters(15);
    let on = Side::new().active(active).bench(LEAF).bench(SPARK);
    let mut game = gifted(TEXT, plain(), on);
    game.use_attack(0);
    attach_everything(&mut game, OPPONENT, SPARK);
    finish_knock_outs(&mut game);
    assert_eq!(discard(&game, OPPONENT), sorted(vec![HOLDER, SPECIAL]));
    assert_eq!(attached(&game, OPPONENT).iter().sum::<usize>(), 2);
}

/// ベンチのポケモンがきぜつしても使える。
#[effect_test(
    "自分のポケモンが、相手のワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについていた基本エネルギーを1枚、このポケモンにつけ替える。"
)]
fn an_energy_is_taken_from_a_knocked_out_pokemon() {
    const TEXT: &str = "自分のポケモンが、相手のワザのダメージを受けてきぜつするたび、1回使える。きぜつしたポケモンについていた基本エネルギーを1枚、このポケモンにつけ替える。";
    let active = pokemon(PLAIN).energies([FIRE, SPECIAL]).counters(25);
    let on = Side::new().active(active).bench(HOLDER).bench(LEAF);
    let mut game = gifted(TEXT, plain(), on);
    game.use_attack(0);
    if game.waiting().1 == DecisionKind::MainAction {
        panic!("きぜつしていない");
    }
    while let (OPPONENT, DecisionKind::EffectChoice { .. }) = game.waiting() {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    finish_knock_outs(&mut game);
    assert!(discard(&game, OPPONENT).contains(&SPECIAL));
    assert!(!discard(&game, OPPONENT).contains(&FIRE));
}

#[effect_test(
    "自分の場に「ソルガレオ」がいるなら、自分の番に1回使える。自分の山札にあるエネルギーを2枚まで、自分の場の「ソルガレオ」または「ルナアーラ」に好きなようにつける。そして山札を切る。"
)]
fn the_partner_brings_energies() {
    const TEXT: &str = "自分の場に「ソルガレオ」がいるなら、自分の番に1回使える。自分の山札にあるエネルギーを2枚まで、自分の場の「ソルガレオ」または「ルナアーラ」に好きなようにつける。そして山札を切る。";
    let more = || {
        vec![
            named_card(FIRST, "ソルガレオ"),
            gifted_card(SECOND, "ルナアーラ", TEXT),
        ]
    };
    let scene = |you: Side| {
        let you = you.active(SECOND).deck([SPECIAL, FIRE, FIRE]);
        place(more(), holder(), no_card(), you, plain()).build()
    };
    let mut game = scene(Side::new().bench(FIRST).bench(LEAF));
    activate(&mut game);
    pick(&mut game, SPECIAL);
    pick(&mut game, FIRE);
    assert_eq!(offered(&mut game).len(), 2);
    attach_everything(&mut game, YOU, FIRST);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 2, 0]);
    let mut game = scene(Side::new().bench(LEAF));
    assert_eq!(ability_offered(&mut game), None);
}

#[effect_test(
    "自分の番に1回使える。自分のポケモンについているエネルギーを1個、自分の場の「デオキシス」につけ替える。"
)]
fn an_energy_moves_to_the_named_pokemon() {
    const TEXT: &str = "自分の番に1回使える。自分のポケモンについているエネルギーを1個、自分の場の「デオキシス」につけ替える。";
    let scene = |you: Side| {
        let more = vec![gifted_card(FIRST, "デオキシス", TEXT)];
        place(more, holder(), no_card(), you, plain()).build()
    };
    let user = |energies: &[CardId]| pokemon(FIRST).energies(energies.iter().copied());
    let you = Side::new().active(user(&[WATER]));
    let mut game = scene(you.bench(pokemon(LEAF).energies([GRASS])));
    activate(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [2, 0]);
    // このポケモンについているエネルギーだけなら、使えない。
    let mut game = scene(Side::new().active(user(&[WATER])).bench(LEAF));
    assert_eq!(ability_offered(&mut game), None);
    // 「デオキシス」が 2 匹いれば、このポケモンのエネルギーも動かせる。
    let mut game = scene(Side::new().active(user(&[WATER])).bench(FIRST));
    activate(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
}

#[effect_test(
    "後攻プレイヤーの最初の自分の番にだけ1回使える。自分の山札にある「コフーライ」「ビビヨン」を1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn the_second_player_searches_the_line() {
    const TEXT: &str = "後攻プレイヤーの最初の自分の番にだけ1回使える。自分の山札にある「コフーライ」「ビビヨン」を1枚ずつ、相手に見せてから、手札に加える。そして山札を切る。";
    for (turn, used) in [(2, true), (4, false), (1, false)] {
        let more = vec![
            named_card(FIRST, "コフーライ"),
            named_card(SECOND, "ビビヨン"),
        ];
        let you = me().deck([FIRST, SECOND, SECOND]);
        let scene = place(more, with_ability(TEXT), no_card(), you, plain());
        let mut game = scene.turn(turn).build();
        assert_eq!(ability_offered(&mut game).is_some(), used);
        if used {
            activate(&mut game);
            answer(&mut game, &[FIRST, SECOND]);
            main_phase(&mut game);
            assert_eq!(hand(&game, YOU), [FIRST, SECOND]);
        }
    }
}

#[effect_test(
    "自分の番に1回使える。自分の山札にあるワザ「ほっぺすりすり」を持つポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_pokemon_with_the_attack_is_searched() {
    const TEXT: &str = "自分の番に1回使える。自分の山札にあるワザ「ほっぺすりすり」を持つポケモンを1枚、相手に見せてから、手札に加える。そして山札を切る。";
    let more = vec![with_attack_named(
        FIRST,
        "ほっぺのポケモン",
        "ほっぺすりすり",
    )];
    let you = me().deck([LEAF, FIRST, FIRE]);
    let mut game = place(more, with_ability(TEXT), no_card(), you, plain()).build();
    activate(&mut game);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [FIRST]);
}

#[effect_test(
    "自分の番に1回使える。相手の手札を見て、その中にあるたねポケモンを1枚、相手のベンチに出す。その後、そのポケモンにダメカンを3個のせる。"
)]
fn a_basic_pokemon_in_the_opponents_hand_is_benched() {
    const TEXT: &str = "自分の番に1回使える。相手の手札を見て、その中にあるたねポケモンを1枚、相手のベンチに出す。その後、そのポケモンにダメカンを3個のせる。";
    let mut game = gifted(TEXT, me(), plain().hand([STAGE1, LEAF, ITEM]));
    activate(&mut game);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(bench_ids(&game, OPPONENT), [LEAF]);
    assert_eq!(on_bench(&game, OPPONENT), [3]);
    // たねポケモンが無くても、手札は見られる。
    let mut game = gifted(TEXT, me(), plain().hand([STAGE1]));
    activate(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert!(bench_ids(&game, OPPONENT).is_empty());
    let seen = game.state().observe(YOU);
    assert_eq!(seen.player(OPPONENT).hand().known().len(), 1);
    // 手札かベンチの空きが無ければ使えない。
    let full = (0..5).fold(plain().hand([LEAF]), |side, _| side.bench(LEAF));
    for on in [plain(), full] {
        assert_eq!(ability_offered(&mut gifted(TEXT, me(), on)), None);
    }
}

#[effect_test(
    "このポケモンがベンチにいるなら、自分の番に1回使える。相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。その後、このポケモンについているカードをすべてトラッシュし、このポケモンを山札の下にもどす。"
)]
fn the_opponent_switches_and_the_user_returns_to_the_deck() {
    const TEXT: &str = "このポケモンがベンチにいるなら、自分の番に1回使える。相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。その後、このポケモンについているカードをすべてトラッシュし、このポケモンを山札の下にもどす。";
    let user = pokemon(HOLDER).energies([WATER]).tools([TOOL]);
    let you = || plain().bench(user.clone()).deck([FIRE, FIRE]);
    let mut game = gifted(TEXT, you(), plain().bench(LEAF).bench(EX));
    activate(&mut game);
    pick_by(&mut game, OPPONENT, EX);
    main_phase(&mut game);
    assert_eq!(active_id(&game, OPPONENT), EX);
    assert_eq!(game.ids(YOU, Zone::Deck), [FIRE, FIRE, HOLDER]);
    assert_eq!(discard(&game, YOU), sorted(vec![WATER, TOOL]));
    assert_eq!(ability_offered(&mut gifted(TEXT, you(), plain())), None);
}

#[effect_test(
    "自分の番に1回使える（最初の自分の番と、このポケモンを場に出した番はのぞく）。このポケモンについているカードをすべてトラッシュし、このポケモンを手札にもどす。"
)]
fn a_shy_pokemon_returns_to_the_hand() {
    const TEXT: &str = "自分の番に1回使える（最初の自分の番と、このポケモンを場に出した番はのぞく）。このポケモンについているカードをすべてトラッシュし、このポケモンを手札にもどす。";
    let you = || plain().bench(pokemon(HOLDER).energies([WATER]));
    let mut game = gifted(TEXT, you(), plain());
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(
        (hand(&game, YOU), discard(&game, YOU)),
        (vec![HOLDER], vec![WATER])
    );
    // 出した番と、最初の番は使えない。
    let card = game.in_hand(YOU, HOLDER);
    game.apply(Choice::PlayBasic { card });
    assert_eq!(ability_offered(&mut game), None);
    let scene = scenario(with_ability(TEXT), no_card(), you(), plain());
    assert_eq!(ability_offered(&mut scene.turn(1).build()), None);
}

#[effect_test(
    "このポケモンがいるかぎり、ダメカンがのっている相手のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。"
)]
fn damaged_pokemon_cannot_return_to_the_hand() {
    const TEXT: &str = "このポケモンがいるかぎり、ダメカンがのっている相手のポケモンと、そのポケモンについているすべてのカードは、手札にもどせない。";
    const BACK: &str = "自分の場のたねポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、手札にもどす。";
    for (placed, active) in [(1, HOLDER), (0, LEAF)] {
        let card = trainer(CARD.0, TrainerKind::Supporter, BACK);
        let more = vec![gifted_card(FIRST, "ふうじるポケモン", TEXT)];
        let you = Side::new().active(pokemon(HOLDER).counters(placed));
        let you = you.bench(LEAF).hand([CARD]);
        let on = plain().bench(FIRST);
        let mut game = place(more, holder(), card, you, on).build();
        play(&mut game);
        let back = offered(&mut game).contains(&HOLDER);
        pick(&mut game, if back { HOLDER } else { LEAF });
        finish_knock_outs(&mut game);
        assert_eq!(active_id(&game, YOU), active);
    }
}

#[effect_test(
    "このポケモンがねむりのとき、ポケモンチェックで、このポケモンがねむりから回復しなかったなら、相手のバトルポケモンに、ダメカンを6個のせる。"
)]
fn staying_asleep_places_counters() {
    const TEXT: &str = "このポケモンがねむりのとき、ポケモンチェックで、このポケモンがねむりから回復しなかったなら、相手のバトルポケモンに、ダメカンを6個のせる。";
    for (coin, placed) in [(Tails, 6), (Heads, 0)] {
        let active = pokemon(HOLDER).condition(SpecialCondition::Asleep);
        let you = Side::new().active(active);
        let scene = scenario(with_ability(TEXT), no_card(), you, plain());
        let mut game = scene.coins([coin]).build();
        game.end_turn();
        game.decision();
        assert_eq!(counters(&game, OPPONENT), placed);
    }
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のバトルポケモンをどくとマヒにする。このどくでのせるダメカンの数は3個になる。"
)]
fn evolving_poisons_and_paralyzes() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。相手のバトルポケモンをどくとマヒにする。このどくでのせるダメカンの数は3個になる。";
    let mut game = evolved(TEXT, Vec::new(), plain(), plain());
    activate(&mut game);
    main_phase(&mut game);
    assert!(is(&game, OPPONENT, SpecialCondition::Paralyzed));
    game.end_turn();
    game.decision();
    assert_eq!(counters(&game, OPPONENT), 3);
}

#[effect_test(
    "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の場のポケモンについている雷エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。"
)]
fn evolving_moves_lightning_energies() {
    const TEXT: &str = "自分の番に、このカードを手札から出して進化させたとき、1回使える。自分の場のポケモンについている雷エネルギーを好きなだけ選び、自分のポケモンに好きなようにつけ替える。";
    let you = plain().bench(pokemon(LEAF).energies([LIGHTNING, FIRE]));
    let you = you.bench(pokemon(SPARK).energies([LIGHTNING]));
    let mut game = evolved(TEXT, Vec::new(), you, plain());
    activate(&mut game);
    assert_eq!(offered(&mut game), [LIGHTNING, LIGHTNING]);
    pick(&mut game, LIGHTNING);
    pick(&mut game, LIGHTNING);
    if game.offers(Choice::Done) {
        game.done();
    }
    attach_everything(&mut game, YOU, HOLDER);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [2, 1, 0]);
}

// --- トレーナーズ ---

#[effect_test(
    "相手の場のポケモン1匹にのっているダメカンを3個まで、相手の別のポケモン1匹にのせ替える。"
)]
fn counters_move_to_another_pokemon() {
    const TEXT: &str =
        "相手の場のポケモン1匹にのっているダメカンを3個まで、相手の別のポケモン1匹にのせ替える。";
    let on = |counters| Side::new().active(pokemon(PLAIN).counters(counters));
    let mut game = supporter(TEXT, plain(), on(5).bench(EX));
    play(&mut game);
    answer(&mut game, &[]);
    if game.waiting().1 != DecisionKind::MainAction {
        game.choose_option(2);
    }
    main_phase(&mut game);
    assert_eq!(
        (counters(&game, OPPONENT), on_bench(&game, OPPONENT)),
        (2, vec![3])
    );
    assert!(!can_play(&mut supporter(TEXT, plain(), on(5))));
    assert!(!can_play(&mut supporter(TEXT, plain(), on(0).bench(EX))));
}

#[effect_test(
    "このカードは、自分の手札にある悪ポケモンを1枚トラッシュしなければ使えない。 相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から、1枚トラッシュする。"
)]
fn a_dark_pokemon_pays_for_the_drill() {
    const TEXT: &str = "このカードは、自分の手札にある悪ポケモンを1枚トラッシュしなければ使えない。 相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から、1枚トラッシュする。";
    let scene = |hand: &[CardId], on: Side| {
        let more = vec![CardData::Pokemon(typed(
            FIRST,
            "あくポケモン",
            EnergyType::Darkness,
        ))];
        let you = plain().hand([&[CARD][..], hand].concat());
        let card = trainer(CARD.0, TrainerKind::Item, TEXT);
        place(more, holder(), card, you, on).build()
    };
    let on = || Side::new().active(pokemon(PLAIN).energies([SPECIAL, FIRE]).tools([TOOL]));
    let mut game = scene(&[FIRST, LEAF], on().stadium(FIELD));
    play(&mut game);
    answer(&mut game, &[FIRST]);
    // どうぐと特殊エネルギーか、スタジアム。どうぐか、特殊エネルギー。
    game.choose_option(0);
    game.choose_option(1);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(discard(&game, OPPONENT), [SPECIAL]);
    assert_eq!(discard(&game, YOU), sorted(vec![CARD, FIRST]));
    assert!(!can_play(&mut scene(&[LEAF], on())));
    assert!(!can_play(&mut scene(&[FIRST], plain())));
}

#[effect_test(
    "相手の場のポケモンについている特殊エネルギーを1個、相手の別のポケモンにつけ替える。"
)]
fn a_special_energy_moves_to_another_pokemon() {
    const TEXT: &str =
        "相手の場のポケモンについている特殊エネルギーを1個、相手の別のポケモンにつけ替える。";
    const UNIT: &str = "このカードは、ポケモンについているかぎり、草炎水の3つのタイプのエネルギー1個ぶんとしてはたらく。 ポケモンについていないなら、無色エネルギー1個ぶんとしてはたらく。";
    let unit = || {
        CardData::SpecialEnergy(SpecialEnergy {
            id: FIRST,
            name: "ユニットエネルギー".to_owned(),
            expansion: "SM5".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: UNIT.to_owned(),
        })
    };
    let item =
        |on| renamed_scene("いどう", TrainerKind::Item, TEXT, vec![unit()], plain(), on).build();
    let on = |energies: [CardId; 2]| Side::new().active(pokemon(PLAIN).energies(energies));
    let mut game = item(on([FIRST, FIRE]).bench(LEAF));
    play(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(attached(&game, OPPONENT), [1, 1]);
    assert!(!can_play(&mut item(on([FIRE, FIRE]).bench(LEAF))));
    assert!(!can_play(&mut item(on([FIRST, FIRE]))));
}

#[effect_test(
    "自分の場のTAG TEAMのポケモン1匹についているエネルギーを2個まで、自分の別のポケモン1匹につけ替える。"
)]
fn energies_of_a_tag_team_move() {
    const TEXT: &str = "自分の場のTAG TEAMのポケモン1匹についているエネルギーを2個まで、自分の別のポケモン1匹につけ替える。";
    let scene = |active| {
        let tags = [CardTag::Gx, CardTag::TagTeam, CardTag::RuleBox];
        let pair = tagged(named(FIRST, "ふたりのポケモンGX", 280), tags);
        let you = Side::new().active(pokemon(active).energies([FIRE, WATER, GRASS]));
        let more = vec![CardData::Pokemon(pair)];
        let you = you.bench(LEAF);
        renamed_scene("こうかん", TrainerKind::Item, TEXT, more, you, plain()).build()
    };
    let mut game = scene(FIRST);
    play(&mut game);
    answer(&mut game, &[FIRE, WATER]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [1, 2]);
    assert!(!can_play(&mut scene(PLAIN)));
}

/// 山札に基本エネルギーが無ければ、つけ替えずに山札を切る。
#[effect_test(
    "自分の山札にある基本エネルギーを1枚、自分の場のポケモンについているエネルギー1枚とつけ替え、ついていたエネルギーを山札にもどして切る。"
)]
fn an_attached_energy_is_swapped_with_one_in_the_deck() {
    const TEXT: &str = "自分の山札にある基本エネルギーを1枚、自分の場のポケモンについているエネルギー1枚とつけ替え、ついていたエネルギーを山札にもどして切る。";
    let user = || plain().bench(pokemon(LEAF).energies([SPECIAL]));
    let mut game = item(TEXT, user().deck([WATER, ITEM]), plain());
    play(&mut game);
    answer(&mut game, &[WATER]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 1]);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Deck)),
        sorted(vec![SPECIAL, ITEM])
    );
    let mut game = item(TEXT, user().deck([ITEM]), plain());
    play(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(
        (attached(&game, YOU), game.ids(YOU, Zone::Deck)),
        (vec![0, 1], vec![ITEM])
    );
}

#[effect_test(
    "自分の山札またはトラッシュのどちらかを選ぶ。 その中にある「なぞの化石」を1枚、相手に見せてから、手札に加える。山札を見たなら、山札を切る。"
)]
fn a_fossil_comes_from_the_deck_or_the_discard_pile() {
    const TEXT: &str = "自分の山札またはトラッシュのどちらかを選ぶ。 その中にある「なぞの化石」を1枚、相手に見せてから、手札に加える。山札を見たなら、山札を切る。";
    let scene = |you: Side| {
        let mut stone = trainer(FIRST.0, TrainerKind::Item, NOT_TESTED);
        if let CardData::Trainer(card) = &mut stone {
            card.name = "なぞの化石".to_owned();
        }
        renamed_scene("ちず", TrainerKind::Item, TEXT, vec![stone], you, plain()).build()
    };
    let mut game = scene(plain().deck([FIRST, FIRE]).discard([FIRST, LEAF]));
    play(&mut game);
    game.choose_option(1);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!((hand(&game, YOU), deck_size(&game, YOU)), (vec![FIRST], 2));
    // 山札だけなら、選ばずに山札を見る。
    let mut game = scene(plain().deck([FIRST, FIRE]));
    play(&mut game);
    answer(&mut game, &[FIRST]);
    main_phase(&mut game);
    assert_eq!((hand(&game, YOU), deck_size(&game, YOU)), (vec![FIRST], 1));
    assert!(!can_play(&mut scene(plain().discard([LEAF]))));
}

#[effect_test(
    "自分の山札を上から3枚見る。その中にあるポケモンまたはエネルギーを1枚、相手に見せてから、手札に加えてよい。残りのカードは、好きな順番に入れ替えて、山札の上にもどす。"
)]
fn one_of_three_cards_is_taken() {
    const TEXT: &str = "自分の山札を上から3枚見る。その中にあるポケモンまたはエネルギーを1枚、相手に見せてから、手札に加えてよい。残りのカードは、好きな順番に入れ替えて、山札の上にもどす。";
    let mut game = item(TEXT, plain().deck([ITEM, LEAF, SPECIAL, FIRE]), plain());
    play(&mut game);
    assert_eq!(offered(&mut game), sorted(vec![LEAF, SPECIAL]));
    pick(&mut game, SPECIAL);
    pick(&mut game, LEAF);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [SPECIAL]);
    let mut left = game.ids(YOU, Zone::Deck);
    assert_eq!(left.pop(), Some(FIRE));
    assert_eq!(sorted(left), sorted(vec![ITEM, LEAF]));
}

#[effect_test(
    "自分の山札を上から6枚見て、その中の基本エネルギーを1枚選び、自分のベンチのたねポケモンにつける。残りのカードは山札にもどし、山札を切る。"
)]
fn an_energy_on_top_goes_to_a_benched_basic() {
    const TEXT: &str = "自分の山札を上から6枚見て、その中の基本エネルギーを1枚選び、自分のベンチのたねポケモンにつける。残りのカードは山札にもどし、山札を切る。";
    let deck = [ITEM, SPECIAL, WATER, ITEM, ITEM, ITEM, FIRE];
    let mut game = item(TEXT, plain().bench(LEAF).bench(STAGE1).deck(deck), plain());
    play(&mut game);
    assert_eq!(offered(&mut game), [WATER]);
    answer(&mut game, &[WATER]);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [0, 1, 0]);
    // つける先がいなければ、つけない。
    let mut game = item(TEXT, plain().bench(STAGE1).deck(deck), plain());
    play(&mut game);
    answer(&mut game, &[]);
    main_phase(&mut game);
    assert_eq!(
        (attached(&game, YOU), deck_size(&game, YOU)),
        (vec![0, 0], 7)
    );
}

#[effect_test(
    "相手の手札からオモテを見ないで1枚選び、オモテを見る。そのカードがサポートなら、トラッシュする。サポートでないなら、もとの手札にもどす。"
)]
fn a_supporter_in_hand_is_discarded() {
    const TEXT: &str = "相手の手札からオモテを見ないで1枚選び、オモテを見る。そのカードがサポートなら、トラッシュする。サポートでないなら、もとの手札にもどす。";
    for (id, discarded) in [(SUPPORTER, true), (ITEM, false)] {
        let mut game = item(TEXT, plain(), plain().hand([id]));
        play(&mut game);
        main_phase(&mut game);
        assert_eq!(discard(&game, OPPONENT).contains(&id), discarded);
        assert_eq!(hand(&game, OPPONENT).contains(&id), !discarded);
    }
    assert!(!can_play(&mut item(TEXT, plain(), plain())));
}

#[effect_test(
    "相手の手札を見る。のぞむなら、相手に相手自身の手札を数えさせたあと、すべて山札にもどして切らせる。その場合、相手はもどした枚数ぶん山札を引く。"
)]
fn the_opponent_may_have_to_redraw() {
    const TEXT: &str = "相手の手札を見る。のぞむなら、相手に相手自身の手札を数えさせたあと、すべて山札にもどして切らせる。その場合、相手はもどした枚数ぶん山札を引く。";
    for redraw in [true, false] {
        let mut game = item(TEXT, plain(), plain().hand([LEAF, ITEM]));
        play(&mut game);
        if redraw {
            game.yes();
        } else {
            game.no();
        }
        main_phase(&mut game);
        let seen = game.state().observe(YOU);
        let known = seen.player(OPPONENT).hand().known().len();
        assert_eq!(known, if redraw { 0 } else { 2 });
        assert_eq!(hand(&game, OPPONENT).len(), 2);
        assert_eq!(deck_size(&game, OPPONENT), 6);
    }
    // 手札が無くても使える。
    let mut game = item(TEXT, plain(), plain());
    assert!(can_play(&mut game));
    play(&mut game);
    if game.waiting().1 != DecisionKind::MainAction {
        game.yes();
    }
    main_phase(&mut game);
    assert_eq!(prizes_left(&game, OPPONENT), 6);
}
