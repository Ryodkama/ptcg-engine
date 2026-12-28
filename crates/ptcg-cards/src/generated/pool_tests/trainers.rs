//! トレーナーズ。

use ptcg_engine::{CardFilter, CardZone, Destination, Effect, Expr, Selection, Var};

use super::*;

/// `text` のトレーナーズを手札に持つ場面。
fn game_with(
    cards: Vec<CardData>,
    kind: TrainerKind,
    text: &str,
    you: Side,
    opponent: Side,
) -> Game {
    let card = trainer(CARD.0, kind, text);
    place(cards, holder(), card, you.hand([CARD]), opponent).build()
}

fn item(text: &str, you: Side, opponent: Side) -> Game {
    game_with(Vec::new(), TrainerKind::Item, text, you, opponent)
}

fn supporter(text: &str, you: Side, opponent: Side) -> Game {
    game_with(Vec::new(), TrainerKind::Supporter, text, you, opponent)
}

/// `text` のスタジアムが出ている場面。
fn with_stadium(cards: Vec<CardData>, text: &str, you: Side) -> Game {
    let card = trainer(CARD.0, TrainerKind::Stadium, text);
    place(cards, holder(), card, you.stadium(CARD), plain()).build()
}

fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

/// `mine` で、`text` のどうぐをつけた `target` を攻撃したあとの場面。
fn hit_tool_holder(
    cards: Vec<CardData>,
    user: Pokemon,
    text: &str,
    mine: CardId,
    target: impl Into<PokemonSpec>,
) -> Game {
    let card = trainer(CARD.0, TrainerKind::Tool, text);
    let opponent = Side::new().active(target.into().tools([CARD]));
    let you = Side::new().active(mine);
    let mut game = place(cards, user, card, you, opponent)
        .coins([Tails])
        .build();
    hit(&mut game);
    game
}

fn of_type(id: CardId, name: &str, energy_type: EnergyType) -> CardData {
    let mut pokemon = named(id, name, 300);
    pokemon.pokemon_type = energy_type;
    CardData::Pokemon(pokemon)
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

fn top_of_deck(game: &Game, count: usize) -> Vec<CardId> {
    let deck = game.state().zones(YOU).deck().iter().rev();
    deck.take(count).map(|&card| game.id_of(card)).collect()
}

// --- グッズとサポート ---

#[effect_test(
    "「おたがいのプレイヤーは、それぞれサイドを1枚とる。」をのぞむか、相手にたずねる。相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを1枚とる。のぞまないなら、自分は山札を4枚引く。"
)]
fn the_opponent_accepts_or_refuses_a_trade_of_prizes() {
    const TEXT: &str = "「おたがいのプレイヤーは、それぞれサイドを1枚とる。」をのぞむか、相手にたずねる。相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを1枚とる。のぞまないなら、自分は山札を4枚引く。";
    let game = || supporter(TEXT, plain().deck([GRASS; 5]), plain());
    let mut accepted = game();
    accepted.play(CARD);
    assert_eq!(accepted.decision().player(), OPPONENT);
    accepted.choose_option(0);
    finish_knock_outs(&mut accepted);
    main_phase(&mut accepted);
    for player in [YOU, OPPONENT] {
        assert_eq!(accepted.ids(player, Zone::Prizes).len(), 5);
    }
    let mut refused = game();
    refused.play(CARD);
    refused.choose_option(1);
    main_phase(&mut refused);
    assert_eq!(refused.ids(YOU, Zone::Hand), [GRASS; 4]);
}

/// おたがいに最後のサイドをとれば、引き分け（公式 Q&A のマチスの取引）。
#[test]
fn both_players_can_take_their_last_prizes() {
    let card = trainer(
        CARD.0,
        TrainerKind::Supporter,
        "「おたがいのプレイヤーは、それぞれサイドを1枚とる。」をのぞむか、相手にたずねる。相手がのぞむなら、おたがいのプレイヤーは、それぞれサイドを1枚とる。のぞまないなら、自分は山札を4枚引く。",
    );
    let side = || plain().prizes([FIRE]);
    let scenario = scenario(holder(), card, Side::new(), Side::new());
    let scenario = scenario.you(side().hand([CARD])).opponent(side());
    let mut game = scenario.build();
    game.play(CARD);
    game.choose_option(0);
    for _ in 0..2 {
        if let (_, DecisionKind::TakePrize { .. }) = game.waiting() {
            game.take_prize(0);
        }
    }
    assert_eq!(game.outcome(), Outcome::Draw);
}

#[effect_test("おたがいのバトルポケモン（悪ポケモンをのぞく）を、それぞれこんらんにする。")]
fn both_active_pokemon_are_confused_except_dark_ones() {
    const TEXT: &str = "おたがいのバトルポケモン（悪ポケモンをのぞく）を、それぞれこんらんにする。";
    let dark = || vec![of_type(FIRST, "あく", EnergyType::Darkness)];
    let game = |mine: PokemonSpec, theirs: PokemonSpec| {
        let (you, opponent) = (Side::new().active(mine), Side::new().active(theirs));
        game_with(dark(), TrainerKind::Item, TEXT, you, opponent)
    };
    for (mine, confused) in [(PLAIN, true), (FIRST, false)] {
        let mut game = game(mine.into(), PLAIN.into());
        play(&mut game);
        assert_eq!(has(&game, YOU, SpecialCondition::Confused), confused);
        assert!(has(&game, OPPONENT, SpecialCondition::Confused));
    }
    // どちらもこんらんにできなければ使えない（公式 Q&A）。
    assert!(!playable(&mut game(FIRST.into(), FIRST.into())));
    let confused = || pokemon(PLAIN).condition(SpecialCondition::Confused);
    assert!(!playable(&mut game(confused(), confused())));
}

#[effect_test(
    "このカードは、自分の手札から「基本炎エネルギー」を1枚トラッシュしなければ使えない。相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から1枚選び、トラッシュする。"
)]
fn an_energy_burns_one_of_three_kinds_of_cards() {
    const TEXT: &str = "このカードは、自分の手札から「基本炎エネルギー」を1枚トラッシュしなければ使えない。相手の場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」と場に出ている「スタジアム」の中から1枚選び、トラッシュする。";
    let opponent = || {
        let active = pokemon(PLAIN).tools([TOOL]);
        let opponent = Side::new().active(active);
        let opponent = opponent.bench(pokemon(LEAF).tools([TOOL]));
        opponent
            .bench(pokemon(EX).energies([SPECIAL, SPECIAL]))
            .stadium(FIELD)
    };
    for (option, discarded) in [(0, TOOL), (1, SPECIAL), (2, FIELD)] {
        let mut game = item(TEXT, plain().hand([FIRE, GRASS]), opponent());
        game.play(CARD);
        if let (_, DecisionKind::UseCost { .. }) = game.waiting() {
            pick(&mut game, FIRE);
        }
        game.choose_option(option);
        must_pick(&mut game, discarded);
        main_phase(&mut game);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [discarded]);
        assert_eq!(sorted(game.ids(YOU, Zone::Discard)), [CARD, FIRE]);
    }
    // どうぐ 1 枚だけでも使える。
    let tool = Side::new().active(pokemon(PLAIN).tools([TOOL]));
    let mut one = item(TEXT, plain().hand([FIRE]), tool);
    one.play(CARD);
    if let (_, DecisionKind::UseCost { .. }) = one.waiting() {
        pick(&mut one, FIRE);
    }
    must_pick(&mut one, TOOL);
    main_phase(&mut one);
    assert_eq!(one.ids(OPPONENT, Zone::Discard), [TOOL]);
    assert!(!playable(&mut item(
        TEXT,
        plain().hand([GRASS]),
        opponent()
    )));
    assert!(!playable(&mut item(TEXT, plain().hand([FIRE]), plain())));
}

/// どちらかだけがついているポケモンも選べる（公式 Q&A）。
#[effect_test(
    "相手のポケモンを1匹選び、そのポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を1枚ずつトラッシュする。"
)]
fn a_tool_and_a_special_energy_are_discarded_from_one_pokemon() {
    const TEXT: &str = "相手のポケモンを1匹選び、そのポケモンについている「ポケモンのどうぐ」と「特殊エネルギー」を1枚ずつトラッシュする。";
    let opponent = || {
        let both = pokemon(EX).tools([TOOL]).energies([SPECIAL, FIRE]);
        let opponent = Side::new().active(both).bench(TERA);
        opponent.bench(pokemon(LEAF).tools([TOOL]))
    };
    for (chosen, discarded) in [(EX, vec![SPECIAL, TOOL]), (LEAF, vec![TOOL])] {
        let mut game = supporter(TEXT, plain(), opponent());
        game.play(CARD);
        assert_eq!(offered(&mut game), [EX, LEAF]);
        must_pick(&mut game, chosen);
        for &id in discarded.iter().rev() {
            must_pick(&mut game, id);
        }
        main_phase(&mut game);
        assert_eq!(sorted(game.ids(OPPONENT, Zone::Discard)), discarded);
    }
    assert!(!playable(&mut supporter(
        TEXT,
        plain(),
        plain().bench(LEAF)
    )));
}

#[effect_test(
    "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」と、場に出ている「スタジアム」を、すべてトラッシュする。"
)]
fn everything_extra_is_blown_away() {
    const TEXT: &str = "相手のポケモン全員についている「ポケモンのどうぐ」と「特殊エネルギー」と、場に出ている「スタジアム」を、すべてトラッシュする。";
    let opponent = Side::new()
        .active(pokemon(EX).tools([TOOL]).energies([SPECIAL, FIRE]))
        .bench(pokemon(LEAF).energies([SPECIAL]))
        .stadium(FIELD);
    let mut game = item(TEXT, plain(), opponent);
    play(&mut game);
    let discard = sorted(game.ids(OPPONENT, Zone::Discard));
    assert_eq!(discard, [FIELD, SPECIAL, SPECIAL, TOOL]);
    // スタジアムだけでも使える（公式 Q&A）。
    assert!(playable(&mut item(TEXT, plain(), plain().stadium(FIELD))));
    assert!(!playable(&mut item(TEXT, plain(), plain())));
}

/// ベンチに空きが無ければ使えず、1 枚も選ばなくてもよい（公式 Q&A）。
#[effect_test(
    "相手の山札を上から5枚オモテにして、その中からたねポケモンを好きなだけ選び、相手のベンチに出す。残りのカードは山札にもどして切る。"
)]
fn basics_on_top_of_the_opponents_deck_are_called() {
    const TEXT: &str = "相手の山札を上から5枚オモテにして、その中からたねポケモンを好きなだけ選び、相手のベンチに出す。残りのカードは山札にもどして切る。";
    let opponent = |bench: usize| {
        let opponent = (0..bench).fold(plain(), |side, _| side.bench(PLAIN));
        opponent.deck([LEAF, STAGE1, FIRE, EX, FOSSIL, TERA])
    };
    let game = |bench| {
        let card = trainer(CARD.0, TrainerKind::Item, TEXT);
        let scenario = scenario(holder(), card, plain().hand([CARD]), plain());
        scenario.opponent(opponent(bench).prizes([FIRE; 6])).build()
    };
    let mut one = game(4);
    one.play(CARD);
    assert_eq!(offered(&mut one), [EX, LEAF]);
    pick(&mut one, LEAF);
    main_phase(&mut one);
    assert_eq!(on_bench(&one, OPPONENT).len(), 5);
    assert_eq!(one.ids(OPPONENT, Zone::Deck).len(), 5);
    let mut none = game(0);
    none.play(CARD);
    none.done();
    main_phase(&mut none);
    assert!(!playable(&mut game(5)));
}

#[effect_test(
    "相手は相手自身の手札を数えたあと、すべてウラにして切り、山札の下にもどす。その後、相手はもどした枚数ぶん、山札を引く。"
)]
fn the_opponents_hand_is_replaced() {
    const TEXT: &str = "相手は相手自身の手札を数えたあと、すべてウラにして切り、山札の下にもどす。その後、相手はもどした枚数ぶん、山札を引く。";
    let mut game = item(TEXT, plain(), plain().hand([LEAF; 3]));
    play(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Hand), [FIRE; 3]);
    assert!(!playable(&mut item(TEXT, plain(), plain())));
}

#[effect_test(
    "自分のトラッシュから水ポケモンと「基本水エネルギー」をそれぞれ3枚まで選び、相手に見せて、山札にもどして切る。"
)]
fn water_cards_in_the_discard_return_to_the_deck() {
    const TEXT: &str = "自分のトラッシュから水ポケモンと「基本水エネルギー」をそれぞれ3枚まで選び、相手に見せて、山札にもどして切る。";
    let water = vec![of_type(FIRST, "みず", EnergyType::Water)];
    let you = plain().discard([FIRST, LEAF, FIRE, WATER, WATER, WATER, WATER]);
    let mut game = game_with(water, TrainerKind::Item, TEXT, you, plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    for _ in 0..3 {
        assert_eq!(offered(&mut game), [WATER]);
        pick(&mut game, WATER);
    }
    main_phase(&mut game);
    let deck = sorted(game.ids(YOU, Zone::Deck));
    assert_eq!(deck, [WATER, WATER, WATER, FIRST]);
}

#[effect_test(
    "自分のトラッシュから、名前に「オーガポン」とつく「ポケモンex」を1枚選び、自分の場の、名前に「オーガポン」とつく「ポケモンex」1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。"
)]
fn a_masked_pokemon_changes_places_with_one_in_the_discard() {
    const TEXT: &str = "自分のトラッシュから、名前に「オーガポン」とつく「ポケモンex」を1枚選び、自分の場の、名前に「オーガポン」とつく「ポケモンex」1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。";
    let masks = || {
        [
            (FIRST, "オーガポン みどりのめんex"),
            (SECOND, "オーガポン いどのめんex"),
        ]
        .map(|(id, name)| {
            let ex = [CardTag::Ex, CardTag::RuleBox];
            CardData::Pokemon(tagged(named(id, name, 210), ex))
        })
        .to_vec()
    };
    let active = pokemon(FIRST).energies([GRASS]).counters(3);
    let active = active.condition(SpecialCondition::Poisoned);
    let you = Side::new().active(active).discard([SECOND, EX]);
    let mut game = game_with(masks(), TrainerKind::Item, TEXT, you, plain());
    game.play(CARD);
    while game.waiting() != (YOU, DecisionKind::MainAction) {
        let ids = offered(&mut game);
        assert_eq!(ids.len(), 1);
        pick(&mut game, ids[0]);
    }
    assert_eq!(game.id_of(game.active(YOU).card()), SECOND);
    assert_eq!((attached(&game, YOU), counters(&game, YOU)), (vec![1], 3));
    assert!(has(&game, YOU, SpecialCondition::Poisoned));
    assert_eq!(sorted(game.ids(YOU, Zone::Discard)), [EX, CARD, FIRST]);
    for (active, discard) in [(PLAIN, SECOND), (FIRST, EX)] {
        let you = Side::new().active(active).discard([discard]);
        let mut game = game_with(masks(), TrainerKind::Item, TEXT, you, plain());
        assert!(!playable(&mut game));
    }
}

#[effect_test("自分のバトルポケモンのHPを「20」回復し、特殊状態も1つ回復する。")]
fn the_active_pokemon_recovers_from_one_condition() {
    const TEXT: &str = "自分のバトルポケモンのHPを「20」回復し、特殊状態も1つ回復する。";
    let active = pokemon(PLAIN)
        .counters(5)
        .condition(SpecialCondition::Burned)
        .condition(SpecialCondition::Confused);
    let mut game = item(TEXT, Side::new().active(active), plain());
    game.play(CARD);
    game.choose_option(0);
    main_phase(&mut game);
    assert_eq!(counters(&game, YOU), 3);
    let left = [SpecialCondition::Burned, SpecialCondition::Confused];
    assert_eq!(left.into_iter().filter(|&c| has(&game, YOU, c)).count(), 1);
}

#[effect_test(
    "自分のポケモン1匹のHPを「150」回復する。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。"
)]
fn a_heal_that_stays_in_the_discard() {
    const TEXT: &str = "自分のポケモン1匹のHPを「150」回復する。このカードは、トラッシュにあるかぎり、手札に加えられず、山札にもどせない。";
    let you = Side::new()
        .active(pokemon(PLAIN).counters(20))
        .bench(pokemon(EX).counters(1))
        .bench(LEAF)
        .discard([ITEM]);
    let mut game = item(TEXT, you, plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [PLAIN, EX]);
    must_pick(&mut game, PLAIN);
    main_phase(&mut game);
    assert_eq!(
        (counters(&game, YOU), on_bench(&game, YOU)),
        (5, vec![1, 0])
    );
    let one = Selection::Exactly(Expr::Const(1));
    let (from, to) = (CardZone::Discard, Destination::Hand);
    game.resolve(Effect::take_cards(from, CardFilter::Any, one, to, Var(0)));
    assert_eq!(offered(&mut game), [ITEM]);
}

#[effect_test(
    "自分の場の水ポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。"
)]
fn a_water_pokemon_goes_back_to_the_deck() {
    const TEXT: &str = "自分の場の水ポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどして切る。";
    let water = || vec![of_type(FIRST, "みず", EnergyType::Water)];
    let game = |you| game_with(water(), TrainerKind::Supporter, TEXT, you, plain());
    let bench = pokemon(FIRST).energies([WATER]);
    let mut benched = game(plain().bench(bench).bench(LEAF));
    benched.play(CARD);
    assert_eq!(offered(&mut benched), [FIRST]);
    must_pick(&mut benched, FIRST);
    main_phase(&mut benched);
    assert_eq!(sorted(benched.ids(YOU, Zone::Deck)), [WATER, FIRST]);
    assert!(!playable(&mut game(plain().bench(LEAF))));
}

#[effect_test(
    "自分の場のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）"
)]
fn a_pokemon_goes_back_to_the_hand() {
    const TEXT: &str = "自分の場のポケモンを1匹選び、手札にもどす。（ポケモン以外のカードは、すべてトラッシュする。）";
    let you = plain().bench(pokemon(LEAF).energies([GRASS]).tools([TOOL]));
    let mut game = supporter(TEXT, you, plain());
    game.play(CARD);
    must_pick(&mut game, LEAF);
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Hand), [LEAF]);
    assert_eq!(sorted(game.ids(YOU, Zone::Discard)), [CARD, GRASS, TOOL]);
}

#[effect_test("自分の山札を2枚引く。場に自分のスタジアムが出ているなら、さらに2枚引く。")]
fn an_own_stadium_draws_more() {
    const TEXT: &str = "自分の山札を2枚引く。場に自分のスタジアムが出ているなら、さらに2枚引く。";
    let you = || plain().deck([FIRE; 6]);
    for (you, opponent, drawn) in [
        (you().stadium(FIELD), plain(), 4),
        (you(), plain().stadium(FIELD), 2),
        (you(), plain(), 2),
    ] {
        let mut game = supporter(TEXT, you, opponent);
        play(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), drawn);
    }
}

/// 進化ポケモンも出せる（公式 Q&A）。
#[effect_test(
    "自分の山札を上から7枚見て、その中から悪ポケモンを1枚選び、ベンチに出す。残りのカードはすべてウラにして切り、山札の下にもどす。（最初の自分の番には使えない。）"
)]
fn a_dark_pokemon_near_the_top_is_benched() {
    const TEXT: &str = "自分の山札を上から7枚見て、その中から悪ポケモンを1枚選び、ベンチに出す。残りのカードはすべてウラにして切り、山札の下にもどす。（最初の自分の番には使えない。）";
    let dark = || {
        let mut dark = evolution(FIRST, "あくしんか", Stage::Stage1, "ふつうのポケモン");
        dark.pokemon_type = EnergyType::Darkness;
        vec![CardData::Pokemon(dark)]
    };
    let you = || plain().deck([LEAF, FIRST, FIRE, FIRE, FIRE, FIRE, FIRE, FIRST, GRASS]);
    let kind = TrainerKind::Supporter;
    let mut game = game_with(dark(), kind, TEXT, you(), plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIRST]);
    pick(&mut game, FIRST);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU).len(), 1);
    assert_eq!(top_of_deck(&game, 2), [FIRST, GRASS]);
    let full = (0..5).fold(you(), |side, _| side.bench(LEAF));
    assert!(!playable(&mut game_with(dark(), kind, TEXT, full, plain())));
    let card = trainer(CARD.0, kind, TEXT);
    let first = place(dark(), holder(), card, you().hand([CARD]), plain()).turn(2);
    assert!(!playable(&mut first.build()));
}

#[effect_test(
    "自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。または、そのカードをすべてウラにして切り、山札の下にもどす。"
)]
fn the_top_of_the_deck_is_reordered_or_hidden() {
    const TEXT: &str = "自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。または、そのカードをすべてウラにして切り、山札の下にもどす。";
    let game = || item(TEXT, plain().deck([FIRE, GRASS, LEAF, EX]), plain());
    let mut ordered = game();
    ordered.play(CARD);
    ordered.choose_option(0);
    let first = [LEAF, FIRE, GRASS];
    for id in first {
        if ordered.waiting() != (YOU, DecisionKind::MainAction) {
            pick(&mut ordered, id);
        }
    }
    main_phase(&mut ordered);
    assert_eq!(top_of_deck(&ordered, 4), [GRASS, FIRE, LEAF, EX]);
    let mut hidden = game();
    hidden.play(CARD);
    hidden.choose_option(1);
    main_phase(&mut hidden);
    assert_eq!(top_of_deck(&hidden, 1), [EX]);
    assert_eq!(hidden.ids(YOU, Zone::Deck).len(), 4);
    assert!(!playable(&mut item(TEXT, plain(), plain())));
}

#[effect_test(
    "自分の手札からポケモンを2枚まで選び、相手に見せて、山札にもどす。その後、もどした枚数ぶんまで、自分の山札からポケモンを選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn pokemon_in_hand_are_traded_for_ones_in_the_deck() {
    const TEXT: &str = "自分の手札からポケモンを2枚まで選び、相手に見せて、山札にもどす。その後、もどした枚数ぶんまで、自分の山札からポケモンを選び、相手に見せて、手札に加える。そして山札を切る。";
    let you = plain().hand([LEAF, EX, FIRE]).deck([STAGE1, TERA, FIRE]);
    let mut game = supporter(TEXT, you, plain());
    game.play(CARD);
    assert_eq!(offered(&mut game), [EX, LEAF]);
    pick(&mut game, LEAF);
    game.done();
    assert_eq!(offered(&mut game), [TERA, STAGE1, LEAF]);
    pick(&mut game, TERA);
    main_phase(&mut game);
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [EX, TERA, FIRE]);
    assert!(!playable(&mut supporter(
        TEXT,
        plain().deck([LEAF]),
        plain()
    )));
}

// --- スタジアム ---

#[effect_test("おたがいのこんらんのポケモンは、進化・退化してもこんらんが回復しない。")]
fn confusion_stays_after_evolving() {
    const TEXT: &str = "おたがいのこんらんのポケモンは、進化・退化してもこんらんが回復しない。";
    let active = pokemon(PLAIN)
        .condition(SpecialCondition::Confused)
        .condition(SpecialCondition::Poisoned);
    let you = Side::new().active(active).hand([STAGE1]);
    let mut game = with_stadium(Vec::new(), TEXT, you);
    let (card, target) = (game.in_hand(YOU, STAGE1), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    main_phase(&mut game);
    assert!(has(&game, YOU, SpecialCondition::Confused));
    assert!(!has(&game, YOU, SpecialCondition::Poisoned));
}

#[effect_test(
    "おたがいのどくのポケモン（悪ポケモンをのぞく）全員は、どくでのせるダメカンの数がそれぞれ2個多くなる。"
)]
fn poison_hurts_more_except_dark_pokemon() {
    const TEXT: &str = "おたがいのどくのポケモン（悪ポケモンをのぞく）全員は、どくでのせるダメカンの数がそれぞれ2個多くなる。";
    for (id, hurt) in [(PLAIN, 3), (FIRST, 1)] {
        let dark = vec![of_type(FIRST, "あく", EnergyType::Darkness)];
        let active = pokemon(id).condition(SpecialCondition::Poisoned);
        let mut game = with_stadium(dark, TEXT, Side::new().active(active));
        game.end_turn();
        game.decision();
        assert_eq!(counters(&game, YOU), hurt);
    }
}

#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札から、名前に「古びた」とつくグッズを2枚まで選び、ベンチに出してよい。そして山札を切る。"
)]
fn fossils_are_dug_up_onto_the_bench() {
    const TEXT: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の山札から、名前に「古びた」とつくグッズを2枚まで選び、ベンチに出してよい。そして山札を切る。";
    let you = || plain().deck([FOSSIL, LEAF, FOSSIL, FOSSIL]);
    let mut game = with_stadium(Vec::new(), TEXT, you());
    game.apply(Choice::UseStadium);
    assert_eq!(offered(&mut game), [FOSSIL]);
    pick(&mut game, FOSSIL);
    pick(&mut game, FOSSIL);
    main_phase(&mut game);
    assert_eq!(on_bench(&game, YOU).len(), 2);
    let full = (0..5).fold(you(), |side, _| side.bench(LEAF));
    assert!(!with_stadium(Vec::new(), TEXT, full).offers(Choice::UseStadium));
}

// --- ポケモンのどうぐ ---

#[effect_test(
    "このカードをつけている「ロケット団のポケモン」が、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをねむりにする。"
)]
fn the_attacker_of_a_team_rocket_pokemon_falls_asleep() {
    const TEXT: &str = "このカードをつけている「ロケット団のポケモン」が、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンをねむりにする。";
    for (target, asleep) in [(FIRST, true), (PLAIN, false)] {
        let rocket = vec![named_card(FIRST, "ロケット団のねずみ")];
        let game = hit_tool_holder(rocket, holder(), TEXT, PLAIN, target);
        assert_eq!(has(&game, YOU, SpecialCondition::Asleep), asleep);
    }
}

#[effect_test(
    "このカードをつけている悪ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを4個のせる。"
)]
fn the_attacker_of_a_dark_pokemon_is_hurt() {
    const TEXT: &str = "このカードをつけている悪ポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを4個のせる。";
    for (target, hurt) in [(FIRST, 4), (PLAIN, 0)] {
        let dark = vec![of_type(FIRST, "あく", EnergyType::Darkness)];
        let game = hit_tool_holder(dark, holder(), TEXT, PLAIN, target);
        assert_eq!(counters(&game, YOU), hurt);
    }
}

#[effect_test(
    "このカードをつけているドラゴンポケモンが、相手の草炎水雷ポケモンから受けるワザのダメージは「-50」される。"
)]
fn a_dragon_takes_less_from_four_types() {
    const TEXT: &str = "このカードをつけているドラゴンポケモンが、相手の草炎水雷ポケモンから受けるワザのダメージは「-50」される。";
    for (attacker, target, damage) in [
        (PLAIN, FIRST, 5),
        (LEAF, FIRST, 5),
        (SPARK, FIRST, 5),
        (STAGE1, FIRST, 10),
        (PLAIN, PLAIN, 10),
    ] {
        let dragon = vec![of_type(FIRST, "りゅう", EnergyType::Dragon)];
        let game = hit_tool_holder(dragon, holder(), TEXT, attacker, target);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このカードをつけている「ピカチュウex」が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+50」される。"
)]
fn a_named_pokemon_deals_more_to_an_active_ex() {
    const TEXT: &str = "このカードをつけている「ピカチュウex」が使うワザの、相手のバトル場の「ポケモンex」へのダメージは「+50」される。";
    for (attacker, target, damage) in [(FIRST, EX, 15), (FIRST, PLAIN, 10), (PLAIN, EX, 10)] {
        let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
        let cards = vec![named_card(FIRST, "ピカチュウex")];
        let you = Side::new().active(pokemon(attacker).tools([CARD]));
        let opponent = Side::new().active(target);
        let mut game = place(cards, holder(), card, you, opponent).build();
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), damage);
    }
}

#[effect_test(
    "このカードをつけているポケモンが、相手の超ポケモンからワザのダメージを受けるとき、そのダメージは「-60」され、このカードをトラッシュする。"
)]
fn a_berry_softens_one_attack() {
    const TEXT: &str = "このカードをつけているポケモンが、相手の超ポケモンからワザのダメージを受けるとき、そのダメージは「-60」され、このカードをトラッシュする。";
    for (attacker, damage, used) in [(STAGE1, 4, true), (PLAIN, 10, false)] {
        let game = hit_tool_holder(Vec::new(), holder(), TEXT, attacker, EX);
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(game.ids(OPPONENT, Zone::Discard).len(), usize::from(used));
    }
}

/// 何枚でも重なる（公式 Q&A の重力玉）。
#[effect_test(
    "このカードをつけているポケモンがバトル場にいるかぎり、おたがいのバトルポケモンのにげるためのエネルギーは、それぞれ1個ぶん多くなる。"
)]
fn both_active_pokemon_become_heavier() {
    const TEXT: &str = "このカードをつけているポケモンがバトル場にいるかぎり、おたがいのバトルポケモンのにげるためのエネルギーは、それぞれ1個ぶん多くなる。";
    for (mine, theirs, benched, energies, possible) in [
        (false, true, false, 1, false),
        (false, true, false, 2, true),
        (true, true, false, 2, false),
        (true, true, false, 3, true),
        (false, false, true, 1, true),
    ] {
        let card = trainer(CARD.0, TrainerKind::Tool, TEXT);
        let with_tool = |id, tool: bool| {
            if tool {
                pokemon(id).tools([CARD])
            } else {
                pokemon(id)
            }
        };
        let active = with_tool(PLAIN, mine).energies(vec![FIRE; energies]);
        let you = Side::new().active(active).bench(LEAF);
        let opponent = Side::new().active(with_tool(PLAIN, theirs));
        let opponent = opponent.bench(with_tool(EX, benched));
        let mut game = scenario(holder(), card, you, opponent).build();
        assert_eq!(game.offers(Choice::Retreat), possible);
    }
}

#[effect_test(
    "このカードをつけているポケモン（「メガシンカex」をのぞく）が、バトル場で相手の「メガシンカex」から「240」以上のワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを12個のせる。その後、このカードをトラッシュする。"
)]
fn heavy_damage_from_a_mega_is_answered_once() {
    const TEXT: &str = "このカードをつけているポケモン（「メガシンカex」をのぞく）が、バトル場で相手の「メガシンカex」から「240」以上のワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを12個のせる。その後、このカードをトラッシュする。";
    for (damage, target, hurt) in [(240, EX, 12), (230, EX, 0), (240, MEGA, 0)] {
        let mega = [CardTag::Ex, CardTag::MegaEx, CardTag::RuleBox];
        let user = tagged(with_text(Some((damage, None)), ""), mega);
        let game = hit_tool_holder(Vec::new(), user, TEXT, HOLDER, target);
        assert_eq!(counters(&game, YOU), hurt);
        assert_eq!(
            game.ids(OPPONENT, Zone::Discard).len(),
            usize::from(hurt > 0)
        );
    }
}
