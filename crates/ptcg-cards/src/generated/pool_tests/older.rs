//! 剣盾期のカードの、全体の型（#194）。

use super::*;

/// [`HOLDER`] が `text` のワザを使える場面。`more` は、場面で使うほかのカード。
fn attacker(
    more: Vec<CardData>,
    damage: Option<(u16, Option<DamageMark>)>,
    text: &str,
    you: Side,
    opponent: Side,
) -> Scenario {
    let you = you.active(HOLDER);
    place(more, with_text(damage, text), no_card(), you, opponent)
}

/// `text` のトレーナーズを手札に持つ場面。
fn trainer_scenario(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Scenario {
    let card = trainer(CARD.0, kind, text);
    scenario(holder(), card, you.hand([CARD]), opponent)
}

fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

fn of_tag(id: CardId, tag: CardTag) -> CardData {
    CardData::Pokemon(tagged(named(id, "くべつのあるポケモン", 300), [tag]))
}

// --- ワザ ---

#[effect_test(
    "自分の山札から超エネルギーを1枚選び、自分のポケモンにつける。そして山札を切る。後攻プレイヤーの最初の番なら、つけられる枚数は3枚までになり、自分のポケモン1匹につける。"
)]
fn the_second_player_attaches_more_energies_on_the_first_turn() {
    const TEXT: &str = "自分の山札から超エネルギーを1枚選び、自分のポケモンにつける。そして山札を切る。後攻プレイヤーの最初の番なら、つけられる枚数は3枚までになり、自分のポケモン1匹につける。";
    for (turn, count) in [(2, 3), (4, 1)] {
        let you = Side::new().bench(PLAIN).deck([PSYCHIC; 5]);
        let game = attacker(Vec::new(), None, TEXT, you, plain()).turn(turn);
        let mut game = game.build();
        game.use_attack(0);
        let mut picks = vec![PSYCHIC; count];
        picks.push(PLAIN);
        answer(&mut game, &picks);
        assert_eq!(attached(&game, YOU), [0, count]);
    }
}

#[effect_test(
    "自分の山札から草ポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。後攻プレイヤーの最初の番なら、手札に加えられる草ポケモンの枚数は3枚までになる。"
)]
fn the_second_player_searches_more_pokemon_on_the_first_turn() {
    const TEXT: &str = "自分の山札から草ポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。後攻プレイヤーの最初の番なら、手札に加えられる草ポケモンの枚数は3枚までになる。";
    for (turn, count) in [(2, 3), (4, 1)] {
        let you = Side::new().deck([LEAF, LEAF, PLAIN, LEAF, LEAF]);
        let mut game = attacker(Vec::new(), None, TEXT, you, plain())
            .turn(turn)
            .build();
        game.use_attack(0);
        answer(&mut game, &vec![LEAF; count]);
        assert_eq!(game.ids(YOU, Zone::Hand), vec![LEAF; count]);
    }
}

fn discarded_energies_add_damage(mark: Option<DamageMark>, text: &str, damage: u16) {
    let you = Side::new().discard([FIRE, GRASS, SPECIAL, PLAIN]);
    let mut game = attacker(Vec::new(), Some((20, mark)), text, you, plain()).build();
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), damage);
    assert_eq!(discard(&game, YOU), [PLAIN, SPECIAL]);
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [FIRE, GRASS]);
}

#[effect_test(
    "自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×20ダメージ追加。その後、見せたエネルギーを山札にもどして切る。"
)]
fn basic_energies_in_the_discard_pile_add_damage() {
    const TEXT: &str = "自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×20ダメージ追加。その後、見せたエネルギーを山札にもどして切る。";
    discarded_energies_add_damage(PLUS, TEXT, 6);
}

#[effect_test(
    "自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×20ダメージ。その後、見せたエネルギーを山札にもどして切る。"
)]
fn basic_energies_in_the_discard_pile_deal_damage() {
    const TEXT: &str = "自分のトラッシュにある基本エネルギーをすべて相手に見せ、その枚数×20ダメージ。その後、見せたエネルギーを山札にもどして切る。";
    discarded_energies_add_damage(TIMES, TEXT, 4);
}

/// 見せなければ、山札を切らない。
#[effect_test(
    "自分の手札から「れんげき」のカードを好きなだけ相手に見せて、その枚数×40ダメージ。その後、見せた「れんげき」のカードを山札にもどして切る。"
)]
fn revealed_rapid_strike_cards_deal_damage() {
    const TEXT: &str = "自分の手札から「れんげき」のカードを好きなだけ相手に見せて、その枚数×40ダメージ。その後、見せた「れんげき」のカードを山札にもどして切る。";
    for (shown, damage) in [(0, 0), (2, 8)] {
        let you = Side::new().hand([FIRST, FIRST, PLAIN]).deck([FIRE; 3]);
        let more = vec![of_tag(FIRST, CardTag::RapidStrike)];
        let mut game = attacker(more, Some((40, TIMES)), TEXT, you, plain()).build();
        game.use_attack(0);
        assert_eq!(offered(&mut game), [FIRST]);
        answer(&mut game, &vec![FIRST; shown]);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(deck_size(&game, YOU), 3 + shown);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 3 - shown);
    }
}

#[effect_test("相手の手札を見て、その中にエネルギーがあるなら、90ダメージ追加。")]
fn an_energy_in_the_opponents_hand_adds_damage() {
    const TEXT: &str = "相手の手札を見て、その中にエネルギーがあるなら、90ダメージ追加。";
    for (card, damage) in [(PLAIN, 3), (SPECIAL, 12), (FIRE, 12)] {
        let opponent = plain().hand([LEAF, card]);
        let mut game = attacker(Vec::new(), Some((30, PLUS)), TEXT, Side::new(), opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test("相手の手札を見て、その中にエネルギーがあるなら、相手のバトルポケモンをマヒにする。")]
fn an_energy_in_the_opponents_hand_paralyzes() {
    const TEXT: &str =
        "相手の手札を見て、その中にエネルギーがあるなら、相手のバトルポケモンをマヒにする。";
    for (card, paralyzed) in [(PLAIN, false), (SPECIAL, true)] {
        let opponent = plain().hand([card]);
        let mut game = attacker(Vec::new(), None, TEXT, Side::new(), opponent).build();
        hit(&mut game);
        assert_eq!(is(&game, OPPONENT, SpecialCondition::Paralyzed), paralyzed);
    }
}

#[effect_test(
    "自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×40ダメージ追加。"
)]
fn discarded_benched_pokemon_add_damage() {
    const TEXT: &str = "自分のベンチポケモンを好きなだけトラッシュし、トラッシュしたベンチポケモンの数×40ダメージ追加。";
    for (picks, damage) in [(vec![], 4), (vec![PLAIN, LEAF], 12)] {
        let you = Side::new().bench(pokemon(PLAIN).energies([FIRE]));
        let you = you.bench(LEAF).bench(EX);
        let mut game = attacker(Vec::new(), Some((40, PLUS)), TEXT, you, plain()).build();
        game.use_attack(0);
        answer(&mut game, &picks);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(on_bench(&game, YOU).len(), 3 - picks.len());
        // きぜつではないので、サイドはとられない
        assert_eq!(game.ids(OPPONENT, Zone::Prizes).len(), 6);
        assert_eq!(
            discard(&game, YOU).len(),
            if picks.is_empty() { 0 } else { 3 }
        );
    }
}

/// 手札に加えるか、トラッシュして引く。
fn keep_or_replace(game: &Game, kept: bool) {
    let (in_hand, discarded) = if kept {
        (GRASS, None)
    } else {
        (FIRE, Some(GRASS))
    };
    assert_eq!(game.ids(YOU, Zone::Hand), [in_hand]);
    let discard = game.ids(YOU, Zone::Discard).into_iter();
    let discard: Vec<CardId> = discard.filter(|&id| id != CARD).collect();
    assert_eq!(discard, discarded.into_iter().collect::<Vec<_>>());
}

#[effect_test(
    "自分の山札を上から1枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。"
)]
fn an_attack_keeps_or_replaces_the_top_card() {
    const TEXT: &str = "自分の山札を上から1枚見る。そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。";
    for (option, kept) in [(0, true), (1, false)] {
        let you = Side::new().deck([GRASS, FIRE, FIRE]);
        let mut game = attacker(Vec::new(), None, TEXT, you, plain()).build();
        game.use_attack(0);
        game.choose_option(option);
        game.decision();
        keep_or_replace(&game, kept);
    }
}

#[effect_test(
    "自分の山札を上から1枚見て、そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。"
)]
fn an_item_keeps_or_replaces_the_top_card() {
    const TEXT: &str = "自分の山札を上から1枚見て、そのカードを手札に加える。または、そのカードをトラッシュし、自分の山札を1枚引く。";
    for (option, kept) in [(0, true), (1, false)] {
        let you = plain().deck([GRASS, FIRE, FIRE]);
        let mut game = trainer_scenario(TrainerKind::Item, TEXT, you, plain()).build();
        game.play(CARD);
        game.choose_option(option);
        main_phase(&mut game);
        keep_or_replace(&game, kept);
    }
}

/// 公式 Q&A のガッツのつるはし：基本エネルギーなら必ずつけ、特殊エネルギーは手札に加える。ベンチにポケモンが
/// いないときと、山札が無いときは使えない。
#[effect_test(
    "自分の山札を上から1枚オモテにして、そのカードが闘エネルギーなら、自分のベンチポケモンにつける。闘エネルギーでないなら、相手に見せて、手札に加える。"
)]
fn an_item_attaches_the_top_card_if_it_is_a_basic_energy() {
    const TEXT: &str = "自分の山札を上から1枚オモテにして、そのカードが闘エネルギーなら、自分のベンチポケモンにつける。闘エネルギーでないなら、相手に見せて、手札に加える。";
    let game = |deck: &[CardId], benched: bool| {
        let you = plain().deck(deck.to_vec());
        let you = if benched { you.bench(PLAIN) } else { you };
        trainer_scenario(TrainerKind::Item, TEXT, you, plain()).build()
    };
    let mut attaches = game(&[FIGHTING, FIRE], true);
    attaches.play(CARD);
    answer(&mut attaches, &[PLAIN]);
    main_phase(&mut attaches);
    assert_eq!(attached(&attaches, YOU), [0, 1]);
    assert_eq!(hand(&attaches, YOU), []);
    for top in [SPECIAL, FIRE, PLAIN] {
        let mut takes = game(&[top, FIGHTING], true);
        takes.play(CARD);
        main_phase(&mut takes);
        assert_eq!(attached(&takes, YOU), [0, 0]);
        assert_eq!(hand(&takes, YOU), [top]);
    }
    assert!(!playable(&mut game(&[FIGHTING], false)));
    assert!(!playable(&mut game(&[], true)));
}

// --- 特性 ---

#[effect_test(
    "このポケモンは、「ポケモンのどうぐ」を4枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）"
)]
fn a_pokemon_holds_four_tools() {
    const TEXT: &str = "このポケモンは、「ポケモンのどうぐ」を4枚までつけられる。（この特性がなくなったとき、自分は「ポケモンのどうぐ」を1枚になるようにトラッシュする。）";
    let you = Side::new().active(pokemon(HOLDER).tools([TOOL; 2]));
    let you = you.bench(PLAIN).hand([TOOL; 3]);
    let mut game = scenario(with_ability(TEXT), no_card(), you, plain()).build();
    for count in 3..=4 {
        let (tool, to) = (game.in_hand(YOU, TOOL), game.active(YOU).card());
        game.apply(Choice::AttachTool { tool, to });
        main_phase(&mut game);
        assert_eq!(game.active(YOU).tools().len(), count);
    }
    let (tool, to) = (game.in_hand(YOU, TOOL), game.active(YOU).card());
    assert!(!game.offers(Choice::AttachTool { tool, to }));
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は3匹になる。相手のベンチに4匹以上いるなら、相手はベンチが3匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］"
)]
fn the_opponents_bench_shrinks() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、相手がベンチに出せるポケモンの数は3匹になる。相手のベンチに4匹以上いるなら、相手はベンチが3匹になるまでポケモンをトラッシュする。［ベンチの数を変更する効果は、少ない数が優先される。］";
    let you = Side::new()
        .active(pokemon(PLAIN).energies([FIRE]))
        .bench(HOLDER);
    let you = bench_of(you, 4);
    let mut game = scenario(with_ability(TEXT), no_card(), you, bench_of(plain(), 5)).build();
    main_phase(&mut game);
    game.apply(Choice::Retreat);
    while game.waiting() != (YOU, DecisionKind::MainAction) {
        let offered = offered(&mut game);
        let id = if offered.contains(&HOLDER) {
            HOLDER
        } else {
            offered[0]
        };
        let player = game.decision().player();
        pick_by(&mut game, player, id);
    }
    assert_eq!(on_bench(&game, YOU).len(), 5);
    assert_eq!(on_bench(&game, OPPONENT).len(), 3);
}

/// [`PLAIN`] を `count` 匹ベンチに足した `side`。
fn bench_of(side: Side, count: usize) -> Side {
    (0..count).fold(side, |side, _| side.bench(PLAIN))
}

// --- トレーナーズ ---

/// 使ったら番が終わる。手札が無くても使える。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札をすべて山札にもどして切ってよい。その場合、自分の山札を5枚引く。この効果を使ったなら、自分の番は終わる。"
)]
fn a_stadium_replaces_the_hand_and_ends_the_turn() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札をすべて山札にもどして切ってよい。その場合、自分の山札を5枚引く。この効果を使ったなら、自分の番は終わる。";
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let you = plain().stadium(CARD).hand([GRASS, GRASS]).deck([FIRE; 6]);
    let mut game = scenario(holder(), card, you, plain()).build();
    game.apply(Choice::UseStadium);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Hand).len(), 5);
    assert_eq!(deck_size(&game, YOU), 3);
}

#[effect_test(
    "相手の山札を上から5枚見て、その中からグッズを好きなだけ選び、トラッシュする。残りのカードは山札にもどして切る。"
)]
fn items_on_top_of_the_opponents_deck_are_discarded() {
    const TEXT: &str = "相手の山札を上から5枚見て、その中からグッズを好きなだけ選び、トラッシュする。残りのカードは山札にもどして切る。";
    let opponent = plain().deck([ITEM, FIRE, TOOL, ITEM, SUPPORTER, ITEM]);
    let card = trainer(CARD.0, TrainerKind::Item, TEXT);
    let scenario = scenario(holder(), card, plain().hand([CARD]), plain());
    let mut game = scenario.opponent(opponent.prizes([FIRE; 6])).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [ITEM]);
    answer(&mut game, &[ITEM, ITEM]);
    main_phase(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [ITEM, ITEM]);
    assert_eq!(deck_size(&game, OPPONENT), 4);
}

#[effect_test(
    "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。のぞむなら、出したポケモンとバトルポケモンを入れ替える。"
)]
fn a_basic_from_the_deck_may_become_active() {
    const TEXT: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。のぞむなら、出したポケモンとバトルポケモンを入れ替える。";
    let game = || {
        let you = plain().bench(PLAIN).deck([LEAF, STAGE1, FIRE]);
        let mut game = trainer_scenario(TrainerKind::Supporter, TEXT, you, plain()).build();
        game.play(CARD);
        game
    };
    for (switches, active) in [(true, LEAF), (false, PLAIN)] {
        let mut game = game();
        answer(&mut game, &[LEAF]);
        if switches {
            game.yes()
        } else {
            game.no()
        }
        main_phase(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), active);
        assert_eq!(on_bench(&game, YOU).len(), 2);
    }
    // 山札から選ばなければ、入れ替えない
    let mut none = game();
    answer(&mut none, &[]);
    main_phase(&mut none);
    assert_eq!(on_bench(&none, YOU).len(), 1);
}

#[effect_test(
    "自分の山札を3枚引く。相手は、のぞむなら、山札を1枚引く。その場合、自分は、さらに山札を1枚引く。"
)]
fn the_opponent_may_draw_too() {
    const TEXT: &str = "自分の山札を3枚引く。相手は、のぞむなら、山札を1枚引く。その場合、自分は、さらに山札を1枚引く。";
    for (accepts, mine, theirs) in [(true, 4, 1), (false, 3, 0)] {
        let you = plain().deck([FIRE; 6]);
        let mut game = trainer_scenario(TrainerKind::Supporter, TEXT, you, plain()).build();
        game.play(CARD);
        assert_eq!(game.decision().player(), OPPONENT);
        if accepts {
            game.yes()
        } else {
            game.no()
        }
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), mine);
        assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), theirs);
    }
}

#[effect_test(
    "自分の手札を1枚選び、残りの手札をすべてトラッシュする。その後、山札を4枚引く。（自分の手札がこのカード1枚だけなら、このカードは使えない。）"
)]
fn one_card_of_the_hand_is_kept() {
    const TEXT: &str = "自分の手札を1枚選び、残りの手札をすべてトラッシュする。その後、山札を4枚引く。（自分の手札がこのカード1枚だけなら、このカードは使えない。）";
    let game = |hand: Vec<CardId>| {
        let you = plain().hand(hand).deck([FIRE; 6]);
        trainer_scenario(TrainerKind::Supporter, TEXT, you, plain()).build()
    };
    let mut some = game(vec![GRASS, PLAIN, LEAF]);
    some.play(CARD);
    must_pick(&mut some, PLAIN);
    main_phase(&mut some);
    assert_eq!(hand(&some, YOU), [PLAIN, FIRE, FIRE, FIRE, FIRE]);
    assert_eq!(discard(&some, YOU), [CARD, GRASS, LEAF]);
    assert!(!playable(&mut game(Vec::new())));
    // 残りの手札が無くても、引ける
    let mut one = game(vec![GRASS]);
    one.play(CARD);
    answer(&mut one, &[]);
    assert_eq!(one.ids(YOU, Zone::Hand).len(), 5);
}

#[effect_test(
    "コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_coin_decides_which_stage_to_search() {
    const TEXT: &str = "コインを1回投げる。オモテなら進化ポケモン、ウラならたねポケモンを自分の山札から1枚選び、相手に見せて、手札に加える。そして山札を切る。";
    for (coin, found) in [(Heads, vec![STAGE1, STAGE2]), (Tails, vec![LEAF])] {
        let you = plain().deck([STAGE1, LEAF, STAGE2, FIRE]);
        let scenario = trainer_scenario(TrainerKind::Item, TEXT, you, plain());
        let mut game = scenario.coins([coin]).build();
        game.play(CARD);
        assert_eq!(offered(&mut game), found);
        answer(&mut game, &found[..1]);
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand), found[..1]);
    }
}

#[effect_test(
    "コインを1回投げる。オモテならポケモンを2枚まで、ウラならたねポケモンを1枚、自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn a_coin_decides_how_many_pokemon_to_search() {
    const TEXT: &str = "コインを1回投げる。オモテならポケモンを2枚まで、ウラならたねポケモンを1枚、自分の山札から選び、相手に見せて、手札に加える。そして山札を切る。";
    for (coin, found) in [(Heads, vec![STAGE1, LEAF]), (Tails, vec![LEAF])] {
        let you = plain().deck([STAGE1, LEAF, STAGE2, LEAF, FIRE]);
        let scenario = trainer_scenario(TrainerKind::Item, TEXT, you, plain());
        let mut game = scenario.coins([coin]).build();
        game.play(CARD);
        answer(&mut game, &found);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), sorted(found));
    }
}

/// `text` のグッズを、たねポケモンとしてベンチに出す。特殊状態になるか。
fn fossil_can_be_affected(text: &str, hp: u16) -> bool {
    let mut card = trainer(CARD.0, TrainerKind::Item, text);
    if let CardData::Trainer(card) = &mut card {
        card.fossil = Some(Fossil {
            hp: Hp(hp),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    let user = with_text(None, "相手のバトルポケモンをどくにする。");
    let you = Side::new().active(HOLDER);
    let opponent = Side::new().active(CARD).bench(PLAIN);
    let mut game = scenario(user, card, you, opponent).build();
    hit(&mut game);
    assert_eq!(game.decision().player(), OPPONENT);
    assert!(!game.offers(Choice::Retreat));
    let pokemon = game.active(OPPONENT).card();
    assert!(game.offers(Choice::DiscardFossil { pokemon }));
    is(&game, OPPONENT, SpecialCondition::Poisoned)
}

#[effect_test(
    "このカードは、HP70の無色タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、特殊状態にならず、にげられない。"
)]
fn a_fossil_without_special_conditions() {
    const TEXT: &str = "このカードは、HP70の無色タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、特殊状態にならず、にげられない。";
    assert!(!fossil_can_be_affected(TEXT, 70));
}

#[effect_test(
    "このカードは、HP60の無色タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、にげられない。"
)]
fn a_fossil_with_special_conditions() {
    const TEXT: &str = "このカードは、HP60の無色タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、にげられない。";
    assert!(fossil_can_be_affected(TEXT, 60));
}

/// ベンチが多ければ、スタジアムの持ち主から減らす。
#[effect_test(
    "おたがいのプレイヤーがベンチに出せるポケモンの数は、4匹になる。［ベンチの数を変更する効果は、少ない数が優先される。］（このカードが場に出たとき、ベンチが5匹以上いるプレイヤーは、4匹になるまでトラッシュする。トラッシュするのは、このカードの持ち主から。）"
)]
fn a_stadium_shrinks_both_benches() {
    const TEXT: &str = "おたがいのプレイヤーがベンチに出せるポケモンの数は、4匹になる。［ベンチの数を変更する効果は、少ない数が優先される。］（このカードが場に出たとき、ベンチが5匹以上いるプレイヤーは、4匹になるまでトラッシュする。トラッシュするのは、このカードの持ち主から。）";
    let you = bench_of(plain(), 5).hand([LEAF]);
    let opponent = bench_of(plain(), 5);
    let mut game = trainer_scenario(TrainerKind::Stadium, TEXT, you, opponent).build();
    game.play(CARD);
    for player in [YOU, OPPONENT] {
        let (waiting, kind) = game.waiting();
        assert_eq!(waiting, player);
        assert!(matches!(kind, DecisionKind::TrimBench { .. }), "{kind:?}");
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    main_phase(&mut game);
    for player in [YOU, OPPONENT] {
        assert_eq!(on_bench(&game, player).len(), 4);
    }
    let card = game.in_hand(YOU, LEAF);
    assert!(!game.offers(Choice::PlayBasic { card }));
}

#[effect_test(
    "おたがいのプレイヤーがベンチに出せるポケモンの数は、8匹になる。（このカードがトラッシュされたとき、ベンチに6匹以上いるプレイヤーは、ベンチが5匹になるまでポケモンをトラッシュする。トラッシュするのは、このカードの持ち主から。）"
)]
fn a_stadium_widens_both_benches() {
    const TEXT: &str = "おたがいのプレイヤーがベンチに出せるポケモンの数は、8匹になる。（このカードがトラッシュされたとき、ベンチに6匹以上いるプレイヤーは、ベンチが5匹になるまでポケモンをトラッシュする。トラッシュするのは、このカードの持ち主から。）";
    let you = bench_of(plain(), 5).hand([PLAIN; 4]).hand([OTHER_FIELD]);
    let card = trainer(CARD.0, TrainerKind::Stadium, TEXT);
    let you = you.stadium(CARD);
    let mut game = place(Vec::new(), holder(), card, you, plain()).build();
    for _ in 0..3 {
        let card = game.in_hand(YOU, PLAIN);
        game.apply(Choice::PlayBasic { card });
    }
    let card = game.in_hand(YOU, PLAIN);
    assert!(!game.offers(Choice::PlayBasic { card }));
    game.play(OTHER_FIELD);
    while let (YOU, DecisionKind::TrimBench { .. }) = game.waiting() {
        let choice = game.decision().choices()[0];
        game.apply(choice);
    }
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU).len(), 5);
}

#[effect_test(
    "自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。その後、もどした枚数ぶん、山札を引く。"
)]
fn cards_under_the_deck_are_replaced() {
    const TEXT: &str = "自分の手札を好きなだけ選び、好きな順番に入れ替えて、山札の下にもどす。その後、もどした枚数ぶん、山札を引く。";
    let you = plain().hand([GRASS, LEAF, EX]).deck([FIRE; 4]);
    let mut game = trainer_scenario(TrainerKind::Item, TEXT, you, plain()).build();
    game.play(CARD);
    answer(&mut game, &[LEAF, GRASS]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [EX, FIRE, FIRE]);
    let deck = game.ids(YOU, Zone::Deck);
    assert_eq!(sorted(deck), [FIRE, FIRE, GRASS, LEAF]);
}

#[effect_test("自分の手札を1枚選び、山札の上のカードと入れ替える。")]
fn a_card_is_swapped_with_the_top_of_the_deck() {
    const TEXT: &str = "自分の手札を1枚選び、山札の上のカードと入れ替える。";
    let you = plain().hand([GRASS, LEAF]).deck([EX, FIRE]);
    let mut game = trainer_scenario(TrainerKind::Item, TEXT, you, plain()).build();
    game.play(CARD);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), [EX, GRASS]);
    let deck = game.state().zones(YOU).deck();
    assert_eq!(game.id_of(*deck.last().unwrap()), LEAF);
}
