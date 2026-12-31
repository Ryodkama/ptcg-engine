//! XY 期のトレーナーズで足した効果文（#329）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace::Heads, CoinFace::Tails, DecisionKind, EnergyType,
    Hp, RetreatCost, SpecialCondition, Stage, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, EVOLVED, FIGHTER, FIGHTING, FIRE, ITEM, MIST, PLAIN, PSYCHIC, SUPPORTER, TOOL, USER,
    WATER, active, assert_main, bench_counters, can_play, choose, count, energies, foe, item,
    offered, scenario, scenario_with, side, supporter, user, with_card,
};
use crate::data::{CardData, Fossil, Pokemon};
use crate::testing::{attack, basic, trainer};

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

fn sorted(mut ids: Vec<CardId>) -> Vec<CardId> {
    ids.sort();
    ids
}

/// 名前が `name` のポケモン。
fn named(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = basic(id.0, name, 200);
    pokemon.attacks.push(attack(Some((50, None)), ""));
    pokemon
}

/// 「ポケモンEX」。
fn old_ex(id: CardId, name: &str) -> Pokemon {
    let mut pokemon = named(id, name);
    pokemon.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    pokemon
}

/// `kind` の [`CARD`] と、その場面だけのポケモン `user` がいる場面。
fn with_pokemon(user: Pokemon, kind: TrainerKind, text: &str, you: Side, foe: Side) -> Game {
    scenario(user, trainer(CARD.0, kind, text), you, foe).build()
}

/// `text` のどうぐをつけた [`PLAIN`] が相手のバトル場にいて、自分が 50 ダメージのワザを使ったあと。
fn attacked_holder(text: &str, before: u16, attached: [CardId; 2]) -> Game {
    let holder = pokemon(PLAIN)
        .energies(attached)
        .tools([CARD])
        .counters(before);
    let foe = side().active(holder).bench(FIGHTER).deck([FIRE; 9]);
    let you = side().active(FIGHTER).deck([FIRE; 9]);
    let mut game = with_card(TrainerKind::Tool, text, you, foe).build();
    game.use_attack(0);
    game
}

// --- グッズ ---

/// 1 枚なら山札の並べ替え、2 枚ならトラッシュの 2 枚。使った「時のパズル」は選べない。
#[effect_test(
    "「時のパズル」は同時に2枚まで使え、使った枚数によって効果が変わる。◆1枚使ったなら、自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。◆2枚使ったなら、自分のトラッシュから好きなカードを2枚選び、相手に見せてから、手札に加える。（この効果は、2枚で1回はたらく。）"
)]
fn a_puzzle_does_more_when_two_are_played() {
    puzzle(
        "「時のパズル」は同時に2枚まで使え、使った枚数によって効果が変わる。◆1枚使ったなら、自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。◆2枚使ったなら、自分のトラッシュから好きなカードを2枚選び、相手に見せてから、手札に加える。（この効果は、2枚で1回はたらく。）",
    );
}

/// 別の刷りの書き方。
#[effect_test(
    "「時のパズル」は同時に2枚まで使え、使った枚数によって効果が変わる。・1枚使ったなら、自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。・2枚使ったなら、自分のトラッシュから好きなカードを2枚選び、相手に見せてから、手札に加える。（この効果は、2枚で1回はたらく。）"
)]
fn a_reprinted_puzzle_does_the_same() {
    puzzle(
        "「時のパズル」は同時に2枚まで使え、使った枚数によって効果が変わる。・1枚使ったなら、自分の山札を上から3枚見て、好きな順番に入れ替えて、山札の上にもどす。・2枚使ったなら、自分のトラッシュから好きなカードを2枚選び、相手に見せてから、手札に加える。（この効果は、2枚で1回はたらく。）",
    );
}

fn puzzle(text: &str) {
    let game = |discard: Vec<CardId>| {
        let mut puzzle = trainer(CARD.0, TrainerKind::Item, text);
        if let CardData::Trainer(puzzle) = &mut puzzle {
            puzzle.name = "時のパズル".to_owned();
        }
        let you = side()
            .active(FIGHTER)
            .hand([CARD, CARD])
            .deck([FIRE, WATER, ITEM, PSYCHIC])
            .discard(discard);
        scenario(user(), puzzle, you, foe()).build()
    };
    let mut one = game(vec![]);
    one.play(CARD);
    choose(&mut one, ITEM);
    finish(&mut one);
    let deck = one.ids(YOU, Zone::Deck);
    assert_eq!(count(&one, YOU, Zone::Hand), 1);
    assert_eq!(deck.len(), 4);
    assert_eq!(deck[3], PSYCHIC, "上から 3 枚だけ");

    let mut two = game(vec![PLAIN, WATER, SUPPORTER]);
    let card = two.in_hand(YOU, CARD);
    two.apply(Choice::PlayTogether { card });
    assert_eq!(offered(&mut two), [PLAIN, WATER, SUPPORTER]);
    choose(&mut two, PLAIN);
    choose(&mut two, SUPPORTER);
    assert_main(&mut two, YOU);
    assert_eq!(sorted(two.ids(YOU, Zone::Hand)), [PLAIN, SUPPORTER]);
    assert_eq!(count(&two, YOU, Zone::Discard), 3);

    let mut empty = game(vec![]);
    let card = empty.in_hand(YOU, CARD);
    assert!(!empty.offers(Choice::PlayTogether { card }));
}

/// にげられず、きぜつしてもサイドをとられない。「化石」とちがって、特殊状態にはなる。
#[effect_test(
    "このカードは、HP30の無色タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。"
)]
fn a_dummy_is_put_out_as_a_basic_pokemon() {
    let text = "このカードは、HP30の無色タイプのたねポケモンとして、場に出すことができる。自分の番の中でなら、場に出ているこのカードをトラッシュしてよい。このカードは、にげられない。このカードがきぜつしても、相手はサイドをとれない。";
    let game = |you: Side| {
        let mut robo = trainer(CARD.0, TrainerKind::Item, text);
        if let CardData::Trainer(robo) = &mut robo {
            robo.name = "みがわりロボ".to_owned();
            robo.fossil = Some(Fossil {
                hp: Hp(30),
                pokemon_type: EnergyType::Colorless,
                abilities: Vec::new(),
            });
        }
        scenario(user(), robo, you, foe()).build()
    };
    let mut played = game(side().active(FIGHTER).hand([CARD]));
    let card = played.in_hand(YOU, CARD);
    played.apply(Choice::PlayBasic { card });
    let robo = played.bench(YOU, 0).card();
    assert!(played.offers(Choice::DiscardFossil { pokemon: robo }));

    let front = side().active(pokemon(CARD).energies([FIRE]));
    let mut front = game(front.bench(FIGHTER).deck([FIRE; 9]));
    assert!(!front.offers(Choice::Retreat));
    front.resolve(ptcg_engine::Effect::apply_condition(
        ptcg_engine::Target::Active(ptcg_engine::PlayerSpec::You),
        SpecialCondition::Asleep,
    ));
    assert_main(&mut front, YOU);
    assert!(front.active(YOU).conditions().has(SpecialCondition::Asleep));
    front.end_turn();
    front.use_attack(0);
    choose(&mut front, FIGHTER);
    assert_main(&mut front, YOU);
    assert_eq!(count(&front, OPPONENT, Zone::Prizes), 6);
}

/// 自分の場のポケモンから進化するカードだけを選べる。出したばかりのポケモンには使えない。
#[effect_test(
    "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番と、この番出したばかりのポケモンには使えない。）"
)]
fn a_pokemon_evolves_from_the_deck() {
    let text = "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番と、この番出したばかりのポケモンには使えない。）";
    let you = side()
        .active(FIGHTER)
        .bench(pokemon(PLAIN).energies([FIRE]))
        .hand([CARD])
        .deck([USER, EVOLVED, FIRE]);
    let mut game = item(text, you).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [EVOLVED]);
    choose(&mut game, EVOLVED);
    finish(&mut game);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), EVOLVED);
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);

    let you = side()
        .active(PLAIN)
        .hand([CARD])
        .deck([EVOLVED, FIRE, FIRE]);
    let mut first = item(text, you).turn(1).build();
    assert!(!can_play(&mut first), "最初の自分の番");
}

/// にげるためのエネルギーが 3 個以上のポケモンだけを選べる。
#[effect_test(
    "自分の山札から、にげるために必要なエネルギーの数が「3」以上のポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_heavy_pokemon_is_searched() {
    let text = "自分の山札から、にげるために必要なエネルギーの数が「3」以上のポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。";
    let mut heavy = named(USER, "おもい");
    heavy.retreat = RetreatCost(3);
    let you = side()
        .active(FIGHTER)
        .hand([CARD])
        .deck([PLAIN, USER, ITEM, FIRE]);
    let mut game = with_pokemon(heavy, TrainerKind::Item, text, you, foe());
    game.play(CARD);
    assert_eq!(offered(&mut game), [USER]);
    choose(&mut game, USER);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [USER]);
}

/// 2 枚もどせなければ使えない。
#[effect_test(
    "自分の手札を2枚選び、山札にもどす。そして山札を切る。その後、自分の山札を1枚引く。（自分の手札を2枚もどせないなら、このカードは使えない。）"
)]
fn two_cards_go_back_to_draw_one() {
    let text = "自分の手札を2枚選び、山札にもどす。そして山札を切る。その後、自分の山札を1枚引く。（自分の手札を2枚もどせないなら、このカードは使えない。）";
    let game = |hand: Vec<CardId>| {
        let you = side().active(FIGHTER).hand(hand).deck([FIRE; 4]);
        item(text, you).build()
    };
    let mut two = game(vec![CARD, ITEM, WATER, PLAIN]);
    two.play(CARD);
    choose(&mut two, ITEM);
    choose(&mut two, WATER);
    assert_main(&mut two, YOU);
    assert_eq!(count(&two, YOU, Zone::Hand), 2);
    assert_eq!(count(&two, YOU, Zone::Deck), 5);
    assert!(!can_play(&mut game(vec![CARD, ITEM])));
}

/// 使うかどうかは選べる（公式 Q&A）。使ったカードはトラッシュする。
#[effect_test(
    "このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。コインを1回投げオモテなら、さらにサイドを1枚とる。"
)]
fn a_prize_taken_from_the_prizes_may_take_another() {
    let text = "このカードは、ウラになっている自分のサイドからこのカードをとったとき、手札に加える前に使う。コインを1回投げオモテなら、さらにサイドを1枚とる。";
    for (coin, left) in [(Heads, 4), (Tails, 5)] {
        let foe = side()
            .active(pokemon(FIGHTER).counters(15))
            .bench(PLAIN)
            .deck([FIRE; 9]);
        let you = Side::new()
            .active(FIGHTER)
            .prizes([CARD, FIRE, FIRE, FIRE, FIRE, FIRE])
            .deck([FIRE; 9]);
        let mut game = with_card(TrainerKind::Item, text, you, foe)
            .coins([coin])
            .build();
        game.use_attack(0);
        game.take_prize(0);
        assert_eq!(game.waiting(), (YOU, DecisionKind::TakenPrizes));
        finish(&mut game);
        assert_eq!(count(&game, YOU, Zone::Prizes), left);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }
}

/// 相手から選ぶ。片方のトラッシュにだけポケモンがいても使える（公式 Q&A）。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分のトラッシュからポケモンを1枚選び、相手に見せてから、手札に加える。（選ぶのは相手から行う。）"
)]
fn both_players_take_back_a_pokemon() {
    let text = "おたがいのプレイヤーは、それぞれ、自分のトラッシュからポケモンを1枚選び、相手に見せてから、手札に加える。（選ぶのは相手から行う。）";
    let game = |mine: Vec<CardId>, theirs: Vec<CardId>| {
        let you = side().active(FIGHTER).hand([CARD]).discard(mine);
        with_card(TrainerKind::Item, text, you, foe().discard(theirs)).build()
    };
    let mut both = game(vec![PLAIN, FIRE], vec![PSYCHIC, FIRE]);
    both.play(CARD);
    assert_eq!(both.waiting().0, OPPONENT);
    choose(&mut both, PSYCHIC);
    choose(&mut both, PLAIN);
    assert_main(&mut both, YOU);
    assert_eq!(both.ids(YOU, Zone::Hand), [PLAIN]);
    assert!(both.ids(OPPONENT, Zone::Hand).contains(&PSYCHIC));
    assert!(can_play(&mut game(vec![FIRE], vec![PSYCHIC])));
    assert!(!can_play(&mut game(vec![FIRE], vec![FIRE])));
}

/// 入れ替えると、見たサイドが山札の上に来る。
#[effect_test(
    "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。のぞむなら、そのサイドを、自分の山札の一番上のカードと入れ替えてよい。"
)]
fn a_prize_is_swapped_with_the_top_of_the_deck() {
    let text = "ウラになっている自分のサイドを1枚選び、そのサイドのオモテを見て、もとにもどす。のぞむなら、そのサイドを、自分の山札の一番上のカードと入れ替えてよい。";
    for (yes, top) in [(true, ITEM), (false, WATER)] {
        let you = Side::new()
            .active(FIGHTER)
            .prizes([ITEM; 6])
            .hand([CARD])
            .deck([WATER, FIRE]);
        let mut game = item(text, you).build();
        game.play(CARD);
        game.take_prize(4);
        if yes {
            game.yes()
        } else {
            game.no()
        }
        assert_main(&mut game, YOU);
        assert_eq!(game.ids(YOU, Zone::Deck), [top, FIRE]);
        assert_eq!(game.ids(YOU, Zone::Prizes).contains(&WATER), yes);
    }
}

/// 名前の書かれたカードだけを、2 枚まで選べる。
#[effect_test(
    "自分のトラッシュから「かいの化石オムナイト」「こうらの化石カブト」「ひみつのコハクプテラ」を合計2枚選び、相手に見せてから、手札に加える。"
)]
fn fossils_are_taken_from_the_discard() {
    let text = "自分のトラッシュから「かいの化石オムナイト」「こうらの化石カブト」「ひみつのコハクプテラ」を合計2枚選び、相手に見せてから、手札に加える。";
    let fossil = named(USER, "ひみつのコハク プテラ");
    let you = side()
        .active(FIGHTER)
        .hand([CARD])
        .discard([USER, PLAIN, USER, ITEM, USER]);
    let others = ["かいの化石 オムナイト", "こうらの化石 カブト"];
    let others = others.into_iter().zip(101..);
    let others = others.map(|(name, id)| CardData::Pokemon(named(CardId(id), name)));
    let card = trainer(CARD.0, TrainerKind::Item, text);
    let mut game = scenario_with(fossil, card, others.collect(), you, foe()).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [USER]);
    choose(&mut game, USER);
    choose(&mut game, USER);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [USER, USER]);
}

/// ついているカードも山札にもどる。
#[effect_test(
    "自分のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどす。そして山札を切る。"
)]
fn a_pokemon_and_its_cards_return_to_the_deck() {
    let text = "自分のポケモンを1匹選び、そのポケモンと、ついているすべてのカードを、山札にもどす。そして山札を切る。";
    let you = side()
        .active(FIGHTER)
        .bench(pokemon(PLAIN).energies([FIRE, WATER]).tools([TOOL]))
        .hand([CARD])
        .deck([ITEM]);
    let mut game = item(text, you).build();
    game.play(CARD);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Deck)),
        [PLAIN, ITEM, FIRE, WATER, TOOL]
    );
}

/// 自分の場にいるポケモンと同じ名前だけを選べる。
#[effect_test(
    "自分の山札から、自分の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_namesake_of_an_own_pokemon_is_searched() {
    let text = "自分の山札から、自分の場のポケモンと同じ名前のポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。";
    let you = side()
        .active(FIGHTER)
        .bench(PLAIN)
        .hand([CARD])
        .deck([PSYCHIC, PLAIN, FIGHTER, ITEM]);
    let mut game = item(text, you).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIGHTER, PLAIN]);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [PLAIN]);
}

/// どちらの山札でも選べる。トラッシュしなければ、上に残る。
#[effect_test(
    "自分または相手の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードをトラッシュしてよい。"
)]
fn the_top_card_of_either_deck_may_be_discarded() {
    let text = "自分または相手の山札を上から1枚見て、もとにもどす。のぞむなら、そのカードをトラッシュしてよい。";
    for (option, player) in [(0, YOU), (1, OPPONENT)] {
        for yes in [true, false] {
            let you = side().active(FIGHTER).hand([CARD]).deck([WATER, FIRE]);
            let mut game = item(text, you).build();
            game.play(CARD);
            game.choose_option(option);
            let before = count(&game, player, Zone::Deck);
            if yes {
                game.yes()
            } else {
                game.no()
            }
            assert_main(&mut game, YOU);
            let after = count(&game, player, Zone::Deck);
            assert_eq!(before - after, usize::from(yes));
        }
    }
}

// --- サポート ---

/// 相手の手札のほうが多いときだけ引く。
#[effect_test("自分の手札が、相手の手札と同じ枚数になるように、自分の山札を引く。")]
fn cards_are_drawn_to_match_the_opponents_hand() {
    let text = "自分の手札が、相手の手札と同じ枚数になるように、自分の山札を引く。";
    for (theirs, expected) in [(4, 4), (1, 2)] {
        let you = side()
            .active(FIGHTER)
            .hand([CARD, ITEM, ITEM])
            .deck([FIRE; 9]);
        let mut game = supporter(text, you, foe().hand(vec![FIRE; theirs])).build();
        if expected == 2 {
            // 引く枚数が無ければ、使えない。
            assert!(!can_play(&mut game));
            continue;
        }
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), expected);
    }
}

/// どちらの場からも 1 枚だけ。基本エネルギーは選べない。
#[effect_test(
    "おたがいの場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」のうち1枚を選び、トラッシュする。"
)]
fn a_tool_or_a_special_energy_is_discarded() {
    let text = "おたがいの場のポケモンについている「ポケモンのどうぐ」「特殊エネルギー」のうち1枚を選び、トラッシュする。";
    let game = |attached: CardId, tool: bool| {
        let you = side()
            .active(pokemon(FIGHTER).energies([FIRE]))
            .hand([CARD]);
        let mut holder = pokemon(FIGHTER).energies([attached]);
        if tool {
            holder = holder.tools([TOOL]);
        }
        supporter(text, you, side().active(holder).deck([FIRE; 9])).build()
    };
    for (option, discarded) in [(0, TOOL), (1, MIST)] {
        let mut both = game(MIST, true);
        both.play(CARD);
        both.choose_option(option);
        finish(&mut both);
        assert_eq!(both.ids(OPPONENT, Zone::Discard), [discarded]);
    }
    assert!(!can_play(&mut game(FIRE, false)));
}

/// 「ポケモンEX」なら 1 枚だけ。選ばなければ、ほかのたねポケモンを 3 枚まで選べる。
#[effect_test(
    "自分の山札から、たねポケモンの「ポケモンEX」を1枚、またはたねポケモン（「ポケモンEX」をのぞく）を3枚まで選び、ベンチに出す。そして山札を切る。"
)]
fn one_old_ex_or_three_basics_are_put_on_the_bench() {
    let text = "自分の山札から、たねポケモンの「ポケモンEX」を1枚、またはたねポケモン（「ポケモンEX」をのぞく）を3枚まで選び、ベンチに出す。そして山札を切る。";
    let game = || {
        let you = side()
            .active(FIGHTER)
            .hand([CARD])
            .deck([USER, USER, PLAIN, PSYCHIC, EVOLVED, PLAIN, PLAIN]);
        let user = old_ex(USER, "ためすEX");
        with_pokemon(user, TrainerKind::Supporter, text, you, foe())
    };
    let mut ex = game();
    ex.play(CARD);
    assert_eq!(offered(&mut ex), [USER]);
    choose(&mut ex, USER);
    assert_main(&mut ex, YOU);
    assert_eq!(ex.state().zones(YOU).bench().len(), 1);

    let mut others = game();
    others.play(CARD);
    others.done();
    assert_eq!(offered(&mut others), [PLAIN, PSYCHIC]);
    for id in [PLAIN, PSYCHIC, PLAIN] {
        choose(&mut others, id);
    }
    assert_main(&mut others, YOU);
    assert_eq!(others.state().zones(YOU).bench().len(), 3);
}

/// 片方のトラッシュにだけポケモンがいても使える（公式 Q&A）。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるポケモンをすべて山札にもどす。そして山札を切る。"
)]
fn all_discarded_pokemon_return_to_the_decks() {
    let text = "おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるポケモンをすべて山札にもどす。そして山札を切る。";
    let game = |mine: Vec<CardId>, theirs: Vec<CardId>| {
        let you = side().active(FIGHTER).hand([CARD]).discard(mine);
        supporter(text, you, foe().discard(theirs)).build()
    };
    let mut both = game(vec![FIRE], vec![PLAIN, EVOLVED, ITEM]);
    both.play(CARD);
    assert_main(&mut both, YOU);
    assert_eq!(sorted(both.ids(YOU, Zone::Discard)), [CARD, FIRE]);
    assert_eq!(both.ids(OPPONENT, Zone::Discard), [ITEM]);
    assert_eq!(count(&both, OPPONENT, Zone::Deck), 11);
    assert!(!can_play(&mut game(vec![FIRE], vec![ITEM])));
}

/// 同じ名前のカードだけは、トラッシュに残る。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるすべてのカード（「フラダリの奥の手」をのぞく）を山札にもどす。そして山札を切る。"
)]
fn everything_but_the_card_itself_returns_to_the_decks() {
    let text = "おたがいのプレイヤーは、それぞれ、自分のトラッシュにあるすべてのカード（「フラダリの奥の手」をのぞく）を山札にもどす。そして山札を切る。";
    let mut card = trainer(CARD.0, TrainerKind::Supporter, text);
    if let CardData::Trainer(card) = &mut card {
        card.name = "フラダリの奥の手".to_owned();
    }
    let you = side()
        .active(FIGHTER)
        .hand([CARD])
        .discard([CARD, FIRE, ITEM]);
    let foe = foe().discard([CARD, PLAIN]);
    let mut game = scenario(user(), card, you, foe).build();
    game.play(CARD);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Discard), [CARD, CARD]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
    assert_eq!(count(&game, YOU, Zone::Deck), 2);
}

/// ダメカンもエネルギーも引きつぎ、もとのポケモンは山札にもどる。
#[effect_test(
    "自分の場のたねポケモンを1匹選ぶ。その後、自分の山札からたねポケモンを1枚選び、そのポケモンと入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。そして、入れ替えたポケモンを山札にもどし、山札を切る。"
)]
fn a_basic_trades_places_with_one_in_the_deck() {
    let text = "自分の場のたねポケモンを1匹選ぶ。その後、自分の山札からたねポケモンを1枚選び、そのポケモンと入れ替える（ついているカード・ダメカン・特殊状態・かかっている効果などは、すべて引きつぐ）。そして、入れ替えたポケモンを山札にもどし、山札を切る。";
    let you = side()
        .active(pokemon(FIGHTER).energies([FIRE]).counters(3))
        .hand([CARD])
        .deck([EVOLVED, PLAIN, FIRE]);
    let mut game = supporter(text, you, foe()).build();
    game.play(CARD);
    choose(&mut game, FIGHTER);
    assert_eq!(offered(&mut game), [PLAIN]);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, YOU), PLAIN);
    assert_eq!(game.damage_counters(YOU).0, 3);
    assert_eq!(energies(&game, YOU), 1);
    assert_eq!(sorted(game.ids(YOU, Zone::Deck)), [FIGHTER, EVOLVED, FIRE]);
}

/// 引く枚数は、コインで決まる。
#[effect_test(
    "自分の手札をすべて山札にもどし、山札を切る。コインを1回投げ、オモテなら7枚、ウラなら4枚、自分の山札を引く。"
)]
fn the_coin_decides_the_size_of_the_new_hand() {
    let text = "自分の手札をすべて山札にもどし、山札を切る。コインを1回投げ、オモテなら7枚、ウラなら4枚、自分の山札を引く。";
    for (coin, hand) in [(Heads, 7), (Tails, 4)] {
        let you = side().active(FIGHTER).hand([CARD, ITEM]).deck([FIRE; 9]);
        let mut game = supporter(text, you, foe()).coins([coin]).build();
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), hand);
    }
}

/// ほかの手札が 5 枚以上なら、引くほうは選べない（公式 Q&A）。
#[effect_test(
    "このカードは、2つの効果から1つを選んで使う。◆自分の手札が5枚になるように、山札を引く。◆この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。"
)]
fn a_scheme_draws_or_strengthens() {
    scheme(
        "このカードは、2つの効果から1つを選んで使う。◆自分の手札が5枚になるように、山札を引く。◆この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。",
    );
}

/// 別の刷りの書き方。
#[effect_test(
    "このカードは、2つの効果から1つを選んで使う。・自分の手札が5枚になるように、山札を引く。・この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。"
)]
fn a_reprinted_scheme_does_the_same() {
    scheme(
        "このカードは、2つの効果から1つを選んで使う。・自分の手札が5枚になるように、山札を引く。・この番、自分のポケモンが使うワザの、相手のバトルポケモンへのダメージは「+20」される。",
    );
}

fn scheme(text: &str) {
    let game = |others: usize| {
        let mut hand = vec![ITEM; others];
        hand.push(CARD);
        let you = side().active(FIGHTER).hand(hand).deck([FIRE; 9]);
        supporter(text, you, foe()).build()
    };
    let mut draws = game(1);
    draws.play(CARD);
    draws.choose_option(0);
    assert_main(&mut draws, YOU);
    assert_eq!(count(&draws, YOU, Zone::Hand), 5);

    let mut stronger = game(1);
    stronger.play(CARD);
    stronger.choose_option(1);
    stronger.use_attack(0);
    assert_eq!(counters(&mut stronger), 7);

    let mut full = game(5);
    full.play(CARD);
    assert_main(&mut full, YOU);
    assert_eq!(count(&full, YOU, Zone::Hand), 5);
    full.use_attack(0);
    assert_eq!(counters(&mut full), 7);
}

/// おたがいに 4 枚になる。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。その後、それぞれの山札を4枚引く。"
)]
fn both_players_draw_four_cards() {
    let text = "おたがいのプレイヤーは、それぞれ、手札をすべて山札にもどし、山札を切る。その後、それぞれの山札を4枚引く。";
    let you = side().active(FIGHTER).hand([CARD, ITEM]).deck([FIRE; 9]);
    let mut game = supporter(text, you, foe().hand([ITEM; 6])).build();
    game.play(CARD);
    assert_main(&mut game, YOU);
    assert_eq!([YOU, OPPONENT].map(|p| count(&game, p, Zone::Hand)), [4, 4]);
}

/// おたがいのサイドがすべてオモテなら、もう使えない。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）"
)]
fn both_players_turn_all_prizes_face_up() {
    let text = "おたがいのプレイヤーは、それぞれ、自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）";
    let you = side().active(FIGHTER).hand([CARD, CARD]).deck([FIRE; 9]);
    let mut game = supporter(text, you, foe()).build();
    game.play(CARD);
    finish(&mut game);
    game.end_turn();
    game.end_turn();
    assert!(!can_play(&mut game));
}

/// トラッシュしたのが「アクア団」のポケモンなら 4 枚、ほかなら 3 枚引く。ほかの手札が無ければ使えない。
#[effect_test(
    "自分の手札を1枚選び、トラッシュする。その後、自分の山札を3枚引く。トラッシュしたカードが「アクア団」のポケモンなら、さらに1枚引く。"
)]
fn discarding_an_aqua_member_draws_one_more() {
    grunt(
        "自分の手札を1枚選び、トラッシュする。その後、自分の山札を3枚引く。トラッシュしたカードが「アクア団」のポケモンなら、さらに1枚引く。",
        ["アクア団のポチエナ", "マグマ団のポチエナ"],
    );
}

/// 「マグマ団」のポケモンなら 4 枚引く。
#[effect_test(
    "自分の手札を1枚選び、トラッシュする。その後、自分の山札を3枚引く。トラッシュしたカードが「マグマ団」のポケモンなら、さらに1枚引く。"
)]
fn discarding_a_magma_member_draws_one_more() {
    grunt(
        "自分の手札を1枚選び、トラッシュする。その後、自分の山札を3枚引く。トラッシュしたカードが「マグマ団」のポケモンなら、さらに1枚引く。",
        ["マグマ団のポチエナ", "アクア団のポチエナ"],
    );
}

/// `names` の 1 つ目をトラッシュすると 4 枚、2 つ目をトラッシュすると 3 枚引く。
fn grunt(text: &str, names: [&str; 2]) {
    for (name, drawn) in names.into_iter().zip([4, 3]) {
        let game = |hand: Vec<CardId>| {
            let you = side().active(FIGHTER).hand(hand).deck([FIRE; 9]);
            let user = named(USER, name);
            with_pokemon(user, TrainerKind::Supporter, text, you, foe())
        };
        let mut paid = game(vec![CARD, USER]);
        paid.play(CARD);
        finish(&mut paid);
        assert_eq!(count(&paid, YOU, Zone::Hand), drawn, "{name}");
        assert!(!can_play(&mut game(vec![CARD])));
    }
}

/// バトルポケモンが「アクア団」でなければ使えない。
#[effect_test(
    "自分のトラッシュから基本エネルギーを1枚選び、自分のバトル場にいる「アクア団」のポケモンにつける。"
)]
fn an_energy_is_attached_to_an_active_team_member() {
    let text = "自分のトラッシュから基本エネルギーを1枚選び、自分のバトル場にいる「アクア団」のポケモンにつける。";
    let game = |front: CardId| {
        let you = side()
            .active(front)
            .bench(USER)
            .hand([CARD])
            .discard([MIST, WATER]);
        let user = named(USER, "アクア団のポチエナ");
        with_pokemon(user, TrainerKind::Supporter, text, you, foe())
    };
    let mut member = game(USER);
    member.play(CARD);
    assert_eq!(offered(&mut member), [WATER]);
    choose(&mut member, WATER);
    assert_main(&mut member, YOU);
    assert_eq!(energies(&member, YOU), 1);
    assert!(!can_play(&mut game(FIGHTER)));
}

/// 回復するのは、ベンチに入ったポケモン。
#[effect_test(
    "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「30」回復する。"
)]
fn the_switched_out_pokemon_is_healed() {
    let text = "自分のバトルポケモンをベンチポケモンと入れ替える。その後、ベンチに入れ替えたポケモンのHPを「30」回復する。";
    let you = side()
        .active(pokemon(FIGHTER).counters(5))
        .bench(pokemon(PLAIN).counters(5))
        .hand([CARD]);
    let mut game = supporter(text, you, foe()).build();
    game.play(CARD);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, YOU), PLAIN);
    assert_eq!(game.damage_counters(YOU).0, 5);
    assert_eq!(bench_counters(&game, YOU, 0), 2);
}

// --- スタジアム ---

/// 山札が無くても、トラッシュできる（公式 Q&A）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札から炎エネルギーまたは闘エネルギーを1枚選び、トラッシュしてよい。トラッシュした場合、自分の山札を2枚引く。"
)]
fn a_stadium_trades_an_energy_for_two_cards() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、自分の手札から炎エネルギーまたは闘エネルギーを1枚選び、トラッシュしてよい。トラッシュした場合、自分の山札を2枚引く。";
    for (deck, hand) in [(vec![ITEM; 5], 3), (vec![], 1)] {
        let you = side()
            .active(FIGHTER)
            .hand([WATER, FIGHTING])
            .deck(deck)
            .stadium(CARD);
        let mut game = with_card(TrainerKind::Stadium, text, you, foe()).build();
        game.apply(Choice::UseStadium);
        finish(&mut game);
        assert_eq!(game.ids(YOU, Zone::Discard), [FIGHTING]);
        assert_eq!(count(&game, YOU, Zone::Hand), hand);
        assert!(!game.offers(Choice::UseStadium));
    }
    let you = side().active(FIGHTER).hand([WATER]).stadium(CARD);
    let mut none = with_card(TrainerKind::Stadium, text, you, foe()).build();
    assert!(!none.offers(Choice::UseStadium));
}

/// たねポケモンも M進化ポケモンも、HP は変わらない。
#[effect_test("おたがいの1進化と2進化ポケモン全員の最大HPは、それぞれ「30」大きくなる。")]
fn a_stadium_raises_the_hp_of_stage_one_and_two() {
    let text = "おたがいの1進化と2進化ポケモン全員の最大HPは、それぞれ「30」大きくなる。";
    let hp = |stage: Stage| {
        let mut target = old_ex(USER, "ためすEX");
        target.stage = stage;
        target.evolves_from = (stage != Stage::Basic).then(|| "ふつう".to_owned());
        let you = side().active(USER).stadium(CARD);
        let game = with_pokemon(target, TrainerKind::Stadium, text, you, foe());
        let card = game.active(YOU).card();
        game.state().max_hp(card).unwrap()
    };
    assert_eq!(hp(Stage::Basic), Hp(200));
    assert_eq!(hp(Stage::Stage1), Hp(230));
    assert_eq!(hp(Stage::Stage2), Hp(230));
    assert_eq!(hp(Stage::Mega), Hp(200));
}

/// 手札から出した「マグマ団」でないたねポケモンにだけのせる。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、手札からたねポケモン（「マグマ団」をのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。"
)]
fn a_stadium_hurts_basics_that_are_not_team_members() {
    let text = "おたがいのプレイヤーは、それぞれ、手札からたねポケモン（「マグマ団」をのぞく）をベンチに出すたび、そのポケモンにダメカンを2個のせる。";
    for (id, name, expected) in [
        (USER, "マグマ団のポチエナ", 0),
        (PLAIN, "マグマ団のポチエナ", 2),
    ] {
        let you = side().active(FIGHTER).hand([id]).stadium(CARD);
        let user = named(USER, name);
        let mut game = with_pokemon(user, TrainerKind::Stadium, text, you, foe());
        let card = game.in_hand(YOU, id);
        game.apply(Choice::PlayBasic { card });
        assert_main(&mut game, YOU);
        assert_eq!(bench_counters(&game, YOU, 0), expected);
    }
}

/// HP がまんたんでも回復できる。ねむりでなければ使えない（公式 Q&A）。
#[effect_test(
    "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトルポケモンのねむりを回復してよい。その場合、回復したポケモンのHPを「30」回復する。"
)]
fn a_stadium_wakes_and_heals() {
    let text = "おたがいのプレイヤーは、自分の番ごとに1回、自分のバトルポケモンのねむりを回復してよい。その場合、回復したポケモンのHPを「30」回復する。";
    let game = |holder: ptcg_engine::testing::PokemonSpec| {
        let you = side().active(holder).stadium(CARD);
        with_card(TrainerKind::Stadium, text, you, foe()).build()
    };
    let asleep = SpecialCondition::Asleep;
    for (before, after) in [(5, 2), (0, 0)] {
        let mut game = game(pokemon(FIGHTER).condition(asleep).counters(before));
        game.apply(Choice::UseStadium);
        assert_main(&mut game, YOU);
        assert!(!game.active(YOU).conditions().has(asleep));
        assert_eq!(game.damage_counters(YOU).0, after);
    }
    let mut awake = game(pokemon(FIGHTER).counters(5));
    assert!(!awake.offers(Choice::UseStadium));
}

/// 進化したあとも、進化前のワザを使える。
#[effect_test(
    "おたがいの場の進化しているポケモンは、進化前に持っていたすべてのワザを使える。（ワザを使うためのエネルギーは必要。）"
)]
fn a_stadium_lends_the_attacks_of_the_previous_stage() {
    let text = "おたがいの場の進化しているポケモンは、進化前に持っていたすべてのワザを使える。（ワザを使うためのエネルギーは必要。）";
    for (stadium, attacks) in [(true, 2), (false, 1)] {
        let mut evolved = named(USER, "ためす");
        evolved.stage = Stage::Stage1;
        evolved.evolves_from = Some("たたかう".to_owned());
        let you = side().active(FIGHTER).hand([USER]).deck([FIRE; 9]);
        let you = if stadium { you.stadium(CARD) } else { you };
        let mut game = with_pokemon(evolved, TrainerKind::Stadium, text, you, foe());
        let card = game.in_hand(YOU, USER);
        let target = game.active(YOU).card();
        game.apply(Choice::Evolve { card, target });
        let choices = game.decision().choices().to_vec();
        let used = choices
            .iter()
            .filter(|choice| matches!(choice, Choice::Attack { .. } | Choice::AttackOf { .. }));
        assert_eq!(used.count(), attacks);
    }
}

// --- ポケモンのどうぐ ---

/// 相手の番の終わりにトラッシュする。
#[effect_test(
    "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを6個のせる。"
)]
fn a_balloon_hurts_the_attacker_and_is_discarded() {
    let text = "ポケモンについているこのカードは、相手の番の終わりにトラッシュする。このカードをつけているポケモンが、バトル場で相手のポケモンからワザのダメージを受けたとき、ワザを使ったポケモンにダメカンを6個のせる。";
    let mut game = attacked_holder(text, 0, [FIRE; 2]);
    assert_main(&mut game, OPPONENT);
    assert_eq!(game.damage_counters(YOU).0, 6);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);

    // 持ち主の番の終わりには、トラッシュしない。
    let you = side()
        .active(pokemon(FIGHTER).tools([CARD]))
        .deck([FIRE; 9]);
    let mut own = with_card(TrainerKind::Tool, text, you, foe()).build();
    own.end_turn();
    assert_main(&mut own, OPPONENT);
    assert!(own.ids(YOU, Zone::Discard).is_empty());
    own.end_turn();
    assert_main(&mut own, YOU);
    assert_eq!(own.ids(YOU, Zone::Discard), [CARD]);
}

/// きぜつしても引ける。
#[effect_test(
    "このカードをつけているポケモンが、バトル場で相手のワザのダメージを受けるたび、自分の山札を2枚引く。"
)]
fn a_damaged_holder_draws_two_cards() {
    let text = "このカードをつけているポケモンが、バトル場で相手のワザのダメージを受けるたび、自分の山札を2枚引く。";
    for (before, hand) in [(0, 3), (9, 3)] {
        let mut game = attacked_holder(text, before, [FIRE; 2]);
        finish(&mut game);
        // 2 枚と、番のはじめの 1 枚。
        assert_eq!(count(&game, OPPONENT, Zone::Hand), hand);
    }
}

/// 基本エネルギーだけが手札にもどる。
#[effect_test(
    "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。"
)]
fn basic_energies_of_a_knocked_out_holder_return_to_the_hand() {
    let text = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。";
    let mut game = attacked_holder(text, 9, [WATER, MIST]);
    finish(&mut game);
    assert!(game.ids(OPPONENT, Zone::Hand).contains(&WATER));
    assert_eq!(
        sorted(game.ids(OPPONENT, Zone::Discard)),
        [CARD, PLAIN, MIST]
    );
}

/// ワザのダメージのほかできぜつしたときは、エネルギーもトラッシュする。
#[test]
fn basic_energies_are_discarded_after_other_knock_outs() {
    let text = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。";
    let holder = pokemon(PLAIN)
        .energies([WATER])
        .tools([CARD])
        .counters(9)
        .condition(SpecialCondition::Poisoned);
    let you = side().active(FIGHTER).deck([FIRE; 9]);
    let foe = side().active(holder).bench(FIGHTER).deck([FIRE; 9]);
    let mut game = with_card(TrainerKind::Tool, text, you, foe).build();
    game.end_turn();
    finish(&mut game);
    assert!(!game.ids(OPPONENT, Zone::Hand).contains(&WATER));
    let discard = sorted(game.ids(OPPONENT, Zone::Discard));
    assert_eq!(discard, [CARD, PLAIN, WATER]);
}

/// ベンチにいても、手札からつけたときに回復する。
#[effect_test(
    "このカードをつけているポケモンに、手札からエネルギーをつけるたび、そのポケモンのHPを「20」回復する。"
)]
fn an_energy_from_the_hand_heals_the_holder() {
    let text = "このカードをつけているポケモンに、手札からエネルギーをつけるたび、そのポケモンのHPを「20」回復する。";
    let you = side()
        .active(FIGHTER)
        .bench(pokemon(PLAIN).counters(5).tools([CARD]))
        .hand([FIRE]);
    let mut game = with_card(TrainerKind::Tool, text, you, foe()).build();
    let energy = game.in_hand(YOU, FIRE);
    let to = game.bench(YOU, 0).card();
    game.apply(Choice::Attach { energy, to });
    assert_main(&mut game, YOU);
    assert_eq!(bench_counters(&game, YOU, 0), 3);
}

/// ダメージは受けるが、特殊状態にはならない。
#[effect_test(
    "このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。(すでに受けている効果はなくならない。)"
)]
fn attack_effects_do_not_reach_the_holder() {
    let text = "このカードをつけているポケモンは、相手のポケモンが使うワザの効果を受けない。(すでに受けている効果はなくならない。)";
    for (tools, poisoned) in [(vec![CARD], false), (vec![], true)] {
        let mut user = user();
        user.attacks.push(attack(
            Some((50, None)),
            "相手のバトルポケモンをどくにする。",
        ));
        let foe = side().active(pokemon(FIGHTER).tools(tools)).deck([FIRE; 9]);
        let you = side().active(USER);
        let mut game = with_pokemon(user, TrainerKind::Tool, text, you, foe);
        game.use_attack(0);
        assert_eq!(counters(&mut game), 5 + u16::from(poisoned));
        let conditions = game.active(OPPONENT).conditions();
        assert_eq!(conditions.has(SpecialCondition::Poisoned), poisoned);
    }
}

/// 自分の番の終わりには回復しない。たねポケモンだけを回復する。
#[effect_test("相手の番の終わりに、このカードをつけているたねポケモンのHPを「20」回復する。")]
fn a_basic_holder_heals_at_the_end_of_the_opponents_turn() {
    let text = "相手の番の終わりに、このカードをつけているたねポケモンのHPを「20」回復する。";
    for (id, after) in [(PLAIN, 3), (EVOLVED, 5)] {
        let you = side()
            .active(pokemon(id).counters(5).tools([CARD]))
            .deck([FIRE; 9]);
        let mut game = with_card(TrainerKind::Tool, text, you, foe()).build();
        game.end_turn();
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.damage_counters(YOU).0, 5);
        game.end_turn();
        assert_main(&mut game, YOU);
        assert_eq!(game.damage_counters(YOU).0, after);
    }
}

/// HP がまんたんの闘ポケモンだけが、10 残る。
#[effect_test(
    "このカードをつけている闘ポケモンのHPがまんたんの状態で、相手のワザのダメージを受けてきぜつする場合、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。"
)]
fn a_full_hp_fighting_holder_survives_once() {
    let text = "このカードをつけている闘ポケモンのHPがまんたんの状態で、相手のワザのダメージを受けてきぜつする場合、そのポケモンはきぜつせず、残りHPが「10」の状態で場に残る。その後、このカードをトラッシュする。";
    for (kind, before, survives) in [
        (EnergyType::Fighting, 0, true),
        (EnergyType::Fighting, 1, false),
        (EnergyType::Fire, 0, false),
    ] {
        let mut target = basic(USER.0, "ためす", 50);
        target.pokemon_type = kind;
        let holder = pokemon(USER).counters(before).tools([CARD]);
        let foe = side().active(holder).bench(PLAIN).deck([FIRE; 9]);
        let you = side().active(FIGHTER);
        let mut game = with_pokemon(target, TrainerKind::Tool, text, you, foe);
        game.use_attack(0);
        assert_eq!(game.waiting().0 == OPPONENT, survives);
        if survives {
            assert_eq!(counters(&mut game), 4);
            assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
        }
    }
}
