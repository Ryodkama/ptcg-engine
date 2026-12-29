//! BW 期のカードで足した効果文（#328）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    Choice, CoinFace, CoinFace::Heads, CoinFace::Tails, DamageMark, DecisionKind, Event,
    SpecialCondition, TrainerKind, Zone,
};

use super::more_tests::{
    CARD, EVOLVED, FIGHTER, FIRE, ITEM, LIGHTNING, PLAIN, PSYCHIC, SUPPORTER, USER, WATER,
    ability_of, active, assert_main, bench_counters, can_play, choose, count, foe, item, offered,
    scenario, side, supporter, user, with_ability, with_attack, with_card,
};
use crate::testing::{attack, trainer};

/// 残りの判断を、どれも最初の選択肢で終える。
fn finish(game: &mut Game) {
    while game.waiting().1 != DecisionKind::MainAction {
        let first = game.decision().choices()[0];
        game.apply(first);
    }
}

fn counters(game: &mut Game) -> u16 {
    game.decision();
    game.damage_counters(OPPONENT).0
}

const PLUS: Option<DamageMark> = Some(DamageMark::Plus);

// --- グッズ ---

/// 最初のサポートだけを加える。1 枚も無くても使える（公式 Q&A のランダムレシーバー）。
#[effect_test(
    "自分の山札を上から1枚ずつオモテにして、最初に出た「サポート」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。"
)]
fn the_first_supporter_of_the_deck_is_taken() {
    let text = "自分の山札を上から1枚ずつオモテにして、最初に出た「サポート」を、相手に見せてから手札に加える。その後、オモテにしたカードをすべて山札にもどし、山札を切る。";
    for (deck, hand) in [
        (
            vec![FIRE, ITEM, SUPPORTER, FIRE, SUPPORTER],
            vec![SUPPORTER],
        ),
        (vec![SUPPORTER, FIRE], vec![SUPPORTER]),
        (vec![FIRE; 4], vec![]),
    ] {
        let size = deck.len();
        let mut game = item(text, side().active(FIGHTER).hand([CARD]).deck(deck)).build();
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert_eq!(game.ids(YOU, Zone::Hand), hand);
        assert_eq!(count(&game, YOU, Zone::Deck), size - hand.len());
    }
}

/// 相手から入れ替える。自分のベンチにポケモンがいなくても、相手だけが入れ替える（公式 Q&A のあなぬけのヒモ）。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手からおこない、ベンチがいないプレイヤーは、入れ替えをしない。）"
)]
fn both_players_switch_and_the_opponent_goes_first() {
    let text = "おたがいのプレイヤーは、それぞれ、自分のバトルポケモンをベンチポケモンと入れ替える。（入れ替えは相手からおこない、ベンチがいないプレイヤーは、入れ替えをしない。）";
    let game = |you: Side, foe: Side| {
        let you = you.active(FIGHTER).hand([CARD]).deck([FIRE; 5]);
        with_card(TrainerKind::Item, text, you, foe).build()
    };
    let two = || foe().bench(PLAIN).bench(PSYCHIC);
    let mut both = game(side().bench(PLAIN).bench(PSYCHIC), two());
    both.play(CARD);
    assert_eq!(both.waiting().0, OPPONENT);
    choose(&mut both, PSYCHIC);
    assert_eq!(both.waiting().0, YOU);
    choose(&mut both, PLAIN);
    assert_main(&mut both, YOU);
    assert_eq!([OPPONENT, YOU].map(|p| active(&both, p)), [PSYCHIC, PLAIN]);

    let mut theirs = game(side(), two());
    theirs.play(CARD);
    choose(&mut theirs, PLAIN);
    assert_main(&mut theirs, YOU);
    assert_eq!(
        [OPPONENT, YOU].map(|p| active(&theirs, p)),
        [PLAIN, FIGHTER]
    );
    assert!(!can_play(&mut game(side(), foe())));
}

/// 退化したポケモンは、その番に進化できない。
#[effect_test(
    "進化している自分のポケモンを1匹選び、そのポケモンの上から「進化カード」を1枚はがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］"
)]
fn a_pokemon_is_devolved_into_the_hand() {
    let text = "進化している自分のポケモンを1匹選び、そのポケモンの上から「進化カード」を1枚はがして退化させる。はがしたカードは、手札にもどす。［退化したポケモンは、その番に進化できない。］";
    let you = side().active(FIGHTER).bench(PLAIN).hand([CARD, EVOLVED]);
    let mut game = item(text, you.deck([FIRE; 5])).build();
    assert!(!can_play(&mut game), "進化しているポケモンがいない");
    let evolve = |game: &Game| Choice::Evolve {
        card: game.in_hand(YOU, EVOLVED),
        target: game.bench(YOU, 0).card(),
    };
    game.apply(evolve(&game));
    game.play(CARD);
    finish(&mut game);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), PLAIN);
    let again = evolve(&game);
    assert!(!game.offers(again));
}

/// もどすポケモンが無ければ使えない。もどしたポケモンも選べる。
#[effect_test(
    "自分の手札からポケモンを1枚選び、相手に見せてから、山札にもどす。もどした場合、自分の山札からポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。"
)]
fn a_pokemon_in_the_hand_is_traded_for_one_in_the_deck() {
    let text = "自分の手札からポケモンを1枚選び、相手に見せてから、山札にもどす。もどした場合、自分の山札からポケモンを1枚選び、相手に見せてから、手札に加える。そして山札を切る。";
    let you = |hand: [ptcg_engine::CardId; 2]| {
        side()
            .active(FIGHTER)
            .hand(hand)
            .deck([FIRE, PSYCHIC, ITEM])
    };
    assert!(!can_play(&mut item(text, you([CARD, ITEM])).build()));
    let mut game = item(text, you([CARD, PLAIN])).build();
    game.play(CARD);
    choose(&mut game, PLAIN);
    assert_eq!(offered(&mut game), [PLAIN, PSYCHIC]);
    choose(&mut game, PSYCHIC);
    assert_main(&mut game, YOU);
    assert_eq!(game.ids(YOU, Zone::Hand), [PSYCHIC]);
    assert_eq!(count(&game, YOU, Zone::Deck), 3);
}

/// 基本エネルギーでなければ、山札の上にもどす。
#[effect_test(
    "自分の山札を上から1枚オモテにして、そのカードが基本エネルギーなら、自分のポケモンにつける。基本エネルギーでないなら、もとにもどす。"
)]
fn a_basic_energy_on_top_of_the_deck_is_attached() {
    let text = "自分の山札を上から1枚オモテにして、そのカードが基本エネルギーなら、自分のポケモンにつける。基本エネルギーでないなら、もとにもどす。";
    for (top, attached) in [(FIRE, 1), (ITEM, 0)] {
        let you = side().active(FIGHTER).hand([CARD]).deck([top, WATER]);
        let mut game = item(text, you).build();
        game.play(CARD);
        finish(&mut game);
        assert_eq!(game.active(YOU).energies().len(), attached);
        assert_eq!(count(&game, YOU, Zone::Deck), 2 - attached);
        if attached == 0 {
            assert_eq!(game.ids(YOU, Zone::Deck), [ITEM, WATER]);
        }
    }
}

// --- サポート ---

/// 多いプレイヤーはトラッシュし、少ないプレイヤーは引く。相手から行う。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の手札を5枚にする。（多いなら手札をトラッシュし、少ないなら山札を引く。5枚にするのは相手から。）"
)]
fn both_hands_become_five_cards() {
    let text = "おたがいのプレイヤーは、それぞれ、自分の手札を5枚にする。（多いなら手札をトラッシュし、少ないなら山札を引く。5枚にするのは相手から。）";
    let you = side().active(FIGHTER).hand([CARD, ITEM]).deck([FIRE; 9]);
    let mut game = supporter(text, you, foe().hand([WATER; 7])).build();
    game.play(CARD);
    assert_eq!(game.waiting().0, OPPONENT);
    finish(&mut game);
    assert_eq!([YOU, OPPONENT].map(|p| count(&game, p, Zone::Hand)), [5, 5]);
    assert_eq!(count(&game, OPPONENT, Zone::Discard), 2);
}

/// もどしたグッズの枚数だけ引く。サポートやエネルギーは残る。
#[effect_test(
    "相手の手札を見て、その中の「グッズ」をすべて相手の山札にもどし、山札を切る。その後、もどしたカードの枚数ぶん、このカードの持ち主は山札を引く。"
)]
fn items_in_the_opponents_hand_go_back_to_the_deck() {
    let text = "相手の手札を見て、その中の「グッズ」をすべて相手の山札にもどし、山札を切る。その後、もどしたカードの枚数ぶん、このカードの持ち主は山札を引く。";
    for (hand, items) in [
        (vec![ITEM, SUPPORTER, ITEM, WATER], 2),
        (vec![SUPPORTER, WATER], 0),
    ] {
        let you = side().active(FIGHTER).hand([CARD]).deck([FIRE; 9]);
        let mut game = supporter(text, you, foe().hand(hand)).build();
        game.play(CARD);
        finish(&mut game);
        assert_eq!(count(&game, YOU, Zone::Hand), items);
        assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
        assert!(!game.ids(OPPONENT, Zone::Hand).contains(&ITEM));
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 9 + items);
        let log = game.state_mut().take_events();
        let shuffled: Vec<_> = log
            .events()
            .filter_map(|event| {
                if let Event::DeckShuffled { player, .. } = event {
                    Some(player)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(shuffled, [OPPONENT], "グッズ {items} 枚");
    }
}

// --- スタジアム ---

/// オモテなら引く。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の番ごとにコインを1回投げてよい。オモテなら、自分の山札を1枚引く。"
)]
fn a_stadium_draws_on_heads() {
    let text = "おたがいのプレイヤーは、それぞれ、自分の番ごとにコインを1回投げてよい。オモテなら、自分の山札を1枚引く。";
    for (face, hand) in [(Heads, 1), (Tails, 0)] {
        let you = side().active(FIGHTER).deck([FIRE; 9]).stadium(CARD);
        let mut game = with_card(TrainerKind::Stadium, text, you, foe())
            .coins([face])
            .build();
        game.apply(Choice::UseStadium);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, YOU, Zone::Hand), hand);
        assert!(!game.offers(Choice::UseStadium));
    }
}

// --- ポケモンのどうぐ ---

/// ワザのダメージできぜつしたポケモンだけが手札にもどり、ついていたカードはトラッシュする。
#[effect_test(
    "このカードをつけているポケモンは、ワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。［ポケモン以外のカードは、すべてトラッシュする。］"
)]
fn a_knocked_out_pokemon_returns_to_the_hand() {
    let text = "このカードをつけているポケモンは、ワザのダメージを受けてきぜつしたとき、トラッシュせずに手札にもどす。［ポケモン以外のカードは、すべてトラッシュする。］";
    let holder = pokemon(PLAIN).energies([FIRE]).tools([CARD]).counters(8);
    let foe = side().active(holder).bench(FIGHTER).deck([FIRE; 9]);
    let you = side().active(FIGHTER).deck([FIRE; 9]);
    let mut game = with_card(TrainerKind::Tool, text, you, foe).build();
    game.use_attack(0);
    game.take_prize(0);
    choose(&mut game, FIGHTER);
    assert!(game.ids(OPPONENT, Zone::Hand).contains(&PLAIN));
    let mut discarded = game.ids(OPPONENT, Zone::Discard);
    discarded.sort();
    assert_eq!(discarded, [CARD, FIRE]);
}

// --- ワザ ---

/// 投げなければ、ダメージは増えず、失敗もしない。
#[effect_test(
    "のぞむなら、ダメージを与える前に、コインを1回投げてよい。オモテなら、60ダメージを追加。ウラなら、このワザは失敗。"
)]
fn the_coin_before_the_damage_is_optional() {
    let text = "のぞむなら、ダメージを与える前に、コインを1回投げてよい。オモテなら、60ダメージを追加。ウラなら、このワザは失敗。";
    let game = |coins: &[CoinFace]| {
        with_attack(Some((30, PLUS)), text, side().active(USER), foe())
            .coins(coins.iter().copied())
            .build()
    };
    for (coins, expected) in [(&[Heads][..], 9), (&[Tails], 0), (&[], 3)] {
        let mut game = game(coins);
        game.use_attack(0);
        if coins.is_empty() {
            game.no();
        } else {
            game.yes();
        }
        assert_eq!(counters(&mut game), expected, "{coins:?}");
    }
}

/// オモテの数で、ダメージが決まる。
#[effect_test(
    "コインを3回投げる。オモテの数が1回なら10ダメージ、オモテの数が2回なら30ダメージ、すべてオモテなら60ダメージを、相手のバトルポケモンに与える。"
)]
fn the_number_of_heads_decides_the_damage() {
    let text = "コインを3回投げる。オモテの数が1回なら10ダメージ、オモテの数が2回なら30ダメージ、すべてオモテなら60ダメージを、相手のバトルポケモンに与える。";
    for (heads, expected) in [(0, 0), (1, 1), (2, 3), (3, 6)] {
        let mut coins = vec![Heads; heads];
        coins.resize(3, Tails);
        let mut game = with_attack(None, text, side().active(USER), foe())
            .coins(coins)
            .build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{heads}");
    }
}

/// すべてオモテならマヒ、すべてウラなら失敗、そのほかはダメージだけ。
#[effect_test(
    "コインを2回投げ、すべてオモテなら、相手のバトルポケモンをマヒにする。すべてウラなら、このワザは失敗。"
)]
fn all_tails_fails_the_attack() {
    let text = "コインを2回投げ、すべてオモテなら、相手のバトルポケモンをマヒにする。すべてウラなら、このワザは失敗。";
    for (coins, expected, paralyzed) in [
        ([Heads, Heads], 4, true),
        ([Heads, Tails], 4, false),
        ([Tails, Tails], 0, false),
    ] {
        let mut game = with_attack(Some((40, None)), text, side().active(USER), foe())
            .coins(coins)
            .build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected, "{coins:?}");
        let conditions = game.active(OPPONENT).conditions();
        let paralysis = SpecialCondition::Paralyzed;
        assert_eq!(conditions.has(paralysis), paralyzed, "{coins:?}");
    }
}

/// 選んだ 2 つのタイプのエネルギーだけを数えて、山札にもどす。
#[effect_test(
    "自分のトラッシュにある水エネルギーと雷エネルギーをすべて相手に見せて、そのエネルギーの枚数×20ダメージ。その後、見せたエネルギーを山札にもどし、山札を切る。"
)]
fn discarded_energies_are_counted_and_shuffled_back() {
    let text = "自分のトラッシュにある水エネルギーと雷エネルギーをすべて相手に見せて、そのエネルギーの枚数×20ダメージ。その後、見せたエネルギーを山札にもどし、山札を切る。";
    let you = side().active(USER).deck([FIRE; 3]);
    let you = you.discard([WATER, LIGHTNING, FIRE, WATER, ITEM]);
    let times = Some((20, Some(DamageMark::Times)));
    let mut game = with_attack(times, text, you, foe()).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game), 6);
    assert_eq!(count(&game, YOU, Zone::Deck), 6);
    assert_eq!(count(&game, YOU, Zone::Discard), 2);
}

/// トラッシュしたカードが基本エネルギーのときだけつける。
#[effect_test(
    "自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。"
)]
fn a_discarded_basic_energy_is_attached() {
    let text = "自分の山札を上から1枚トラッシュし、そのカードが基本エネルギーなら、自分のポケモンにつける。";
    for (top, attached) in [(FIRE, 1), (ITEM, 0)] {
        let you = side().active(USER).bench(PLAIN).deck([top, WATER]);
        let mut game = with_attack(Some((40, None)), text, you, foe()).build();
        game.use_attack(0);
        if attached == 1 {
            choose(&mut game, PLAIN);
        }
        assert_eq!(counters(&mut game), 4);
        assert_eq!(game.bench(YOU, 0).energies().len(), attached);
        assert_eq!(count(&game, YOU, Zone::Discard), 1 - attached);
        assert_eq!(bench_counters(&game, YOU, 0), 0);
    }
}

// --- 特性 ---

/// ダメカンがのっているか、特殊状態なら使える（公式 Q&A のタブンネ「せわやき」）。使ったカードはトラッシュする。
#[effect_test(
    "この特性は、このカードが手札にあるなら、自分の番に1回使える。自分のバトルポケモンのHPを「10」回復し、特殊状態も1つ回復する。その後、このカードをトラッシュする。"
)]
fn a_pokemon_in_the_hand_heals_and_is_discarded() {
    let text = "この特性は、このカードが手札にあるなら、自分の番に1回使える。自分のバトルポケモンのHPを「10」回復し、特殊状態も1つ回復する。その後、このカードをトラッシュする。";
    let asleep = SpecialCondition::Asleep;
    for (holder, usable) in [
        (pokemon(FIGHTER), false),
        (pokemon(FIGHTER).counters(3), true),
        (pokemon(FIGHTER).condition(asleep), true),
    ] {
        let you = side().active(holder).hand([USER]);
        let mut game = with_ability(text, you, foe()).build();
        let choice = ability_of(game.in_hand(YOU, USER));
        assert_eq!(game.offers(choice), usable);
        if usable {
            let before = game.damage_counters(YOU).0;
            game.apply(choice);
            assert_main(&mut game, YOU);
            assert_eq!(game.damage_counters(YOU).0, before.saturating_sub(1));
            assert!(!game.active(YOU).conditions().has(asleep));
            assert_eq!(game.ids(YOU, Zone::Discard), [USER]);
        }
    }
}

/// つけたポケモンにダメカンをのせる。
#[effect_test(
    "自分の山札から炎エネルギーを1枚選び、自分のポケモンにつける。その後、つけたポケモンにダメカンを1個のせる。そして山札を切る。この特性は、自分の番に1回使える。"
)]
fn an_energy_from_the_deck_hurts_the_pokemon() {
    let text = "自分の山札から炎エネルギーを1枚選び、自分のポケモンにつける。その後、つけたポケモンにダメカンを1個のせる。そして山札を切る。この特性は、自分の番に1回使える。";
    let you = side().active(USER).bench(PLAIN).deck([WATER, FIRE, ITEM]);
    let mut game = with_ability(text, you, foe()).build();
    let choice = ability_of(game.active(YOU).card());
    game.apply(choice);
    assert_eq!(offered(&mut game), [FIRE]);
    choose(&mut game, FIRE);
    choose(&mut game, PLAIN);
    assert_main(&mut game, YOU);
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);
    assert_eq!(bench_counters(&game, YOU, 0), 1);
    assert!(!game.offers(choice));
}

// --- 残りのワザ ---

/// ウラなら 0 ダメージ。水エネルギーだけを数える。
#[effect_test("コインを1回投げオモテなら、このポケモンについている水エネルギーの数×30ダメージ。")]
fn heads_counts_the_attached_energies() {
    let text = "コインを1回投げオモテなら、このポケモンについている水エネルギーの数×30ダメージ。";
    for (face, expected) in [(Heads, 6), (Tails, 0)] {
        let you = side().active(pokemon(USER).energies([WATER, FIRE, WATER]));
        let mut game = with_attack(Some((30, Some(DamageMark::Times))), text, you, foe())
            .coins([face])
            .build();
        game.use_attack(0);
        assert_eq!(counters(&mut game), expected);
    }
}

/// 入れ替えるポケモンは自分が選ぶ。ベンチにいなければ、前からのバトルポケモンはどくにならない。
#[effect_test(
    "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをどくにする。"
)]
fn a_dragged_out_pokemon_is_poisoned() {
    let text = "コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをどくにする。";
    for (benched, poisoned) in [(true, true), (false, false)] {
        let mut foe = foe();
        if benched {
            foe = foe.bench(PLAIN).bench(PSYCHIC);
        }
        let mut game = with_attack(None, text, side().active(USER), foe)
            .coins([Heads])
            .build();
        game.use_attack(0);
        if benched {
            assert_eq!(game.waiting().0, YOU);
            choose(&mut game, PSYCHIC);
            game.decision();
            assert_eq!(active(&game, OPPONENT), PSYCHIC);
        }
        game.decision();
        let conditions = game.active(OPPONENT).conditions();
        assert_eq!(conditions.has(SpecialCondition::Poisoned), poisoned);
    }
}

/// 前の相手の番に受けた 50 ダメージを返す。受けていなければ 0 ダメージ。
#[effect_test(
    "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージを、相手のバトルポケモンに与える。"
)]
fn the_damage_taken_last_turn_is_returned() {
    let text = "前の相手の番に、このポケモンが受けたワザのダメージと同じダメージを、相手のバトルポケモンに与える。";
    let you = side().active(USER).deck([FIRE; 9]);
    let mut game = with_attack(None, text, you, foe()).build();
    game.use_attack(0);
    assert_eq!(counters(&mut game), 0);
    game.use_attack(0);
    game.decision();
    game.use_attack(0);
    assert_eq!(counters(&mut game), 5);
}

/// ついていたエネルギーももどす。サイドはとれない。
#[effect_test("相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。")]
fn the_opponents_active_pokemon_returns_to_the_hand() {
    let text = "相手のバトルポケモンと、ついているすべてのカードを、相手の手札にもどす。";
    let foe = side()
        .active(pokemon(FIGHTER).energies([WATER]))
        .bench(PLAIN)
        .deck([FIRE; 9]);
    let mut game = with_attack(None, text, side().active(USER), foe).build();
    game.use_attack(0);
    choose(&mut game, PLAIN);
    let hand = game.ids(OPPONENT, Zone::Hand);
    assert!(hand.contains(&FIGHTER) && hand.contains(&WATER));
    assert_eq!(active(&game, OPPONENT), PLAIN);
    assert_eq!(count(&game, YOU, Zone::Prizes), 6);
}

/// トラッシュしたサポートの効果を、自分が使う。
#[effect_test(
    "相手の手札を見て、その中から「サポート」を1枚選び、トラッシュする。その後、そのカードの効果を、このワザの効果として使う。"
)]
fn a_discarded_supporter_is_used() {
    let text = "相手の手札を見て、その中から「サポート」を1枚選び、トラッシュする。その後、そのカードの効果を、このワザの効果として使う。";
    let mut attacker = user();
    attacker.attacks.push(attack(None, text));
    let card = trainer(CARD.0, TrainerKind::Supporter, "自分の山札を3枚引く。");
    let you = side().active(USER).deck([FIRE; 9]);
    let mut game = scenario(attacker, card, you, foe().hand([ITEM, CARD])).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [CARD]);
    choose(&mut game, CARD);
    game.decision();
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [CARD]);
    assert_eq!(count(&game, YOU, Zone::Hand), 3);
}

/// 相手がカードを引く。次の番のはじめに引くぶんも手札にある。
#[effect_test("相手は山札を1枚引く。")]
fn the_opponent_draws() {
    let you = side().active(USER);
    let mut game = with_attack(Some((30, None)), "相手は山札を1枚引く。", you, foe()).build();
    game.use_attack(0);
    assert_main(&mut game, OPPONENT);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 2);
}

/// 「」のポケモンがベンチにいるときだけ、さらに引く。
#[effect_test(
    "自分の手札をすべて山札にもどし、山札を切る。その後、山札を4枚引く。自分のベンチに「マイナン」がいるなら、さらに4枚引く。"
)]
fn a_benched_friend_draws_more() {
    let text = "自分の手札をすべて山札にもどし、山札を切る。その後、山札を4枚引く。自分のベンチに「ふつう」がいるなら、さらに4枚引く。";
    for (benched, hand) in [(PLAIN, 8), (PSYCHIC, 4)] {
        let you = side().active(USER).bench(benched).hand([ITEM; 2]);
        let mut game = with_attack(None, text, you.deck([FIRE; 9]), foe()).build();
        game.use_attack(0);
        game.decision();
        assert_eq!(count(&game, YOU, Zone::Hand), hand);
        assert_eq!(count(&game, YOU, Zone::Deck), 11 - hand);
    }
}

/// 出したポケモンにエネルギーをつける。
#[effect_test(
    "自分のトラッシュから「ヒメグマ」を1枚選び、ベンチに出す。その後、自分のトラッシュからエネルギーを1枚選び、そのポケモンにつける。"
)]
fn a_discarded_pokemon_comes_back_with_an_energy() {
    let text = "自分のトラッシュから「ふつう」を1枚選び、ベンチに出す。その後、自分のトラッシュからエネルギーを1枚選び、そのポケモンにつける。";
    let you = |pile: Vec<ptcg_engine::CardId>| side().active(USER).discard(pile);
    let mut game = with_attack(None, text, you(vec![PSYCHIC, PLAIN, FIRE, ITEM]), foe()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [PLAIN]);
    choose(&mut game, PLAIN);
    assert_eq!(offered(&mut game), [FIRE]);
    choose(&mut game, FIRE);
    game.decision();
    assert_eq!(game.bench(YOU, 0).energies().len(), 1);

    // ポケモンを出せなければ、エネルギーも選ばない。
    let mut none = with_attack(None, text, you(vec![PSYCHIC, FIRE]), foe()).build();
    none.use_attack(0);
    none.decision();
    assert_eq!(count(&none, YOU, Zone::Discard), 2);
}

/// すべてオモテになるので、2 枚目は使えない。
#[effect_test("自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）")]
fn all_prizes_are_turned_face_up() {
    let text = "自分のサイドをすべてオモテにする。（対戦が終わるまで、そのサイドはオモテのまま。）";
    let you = side().active(FIGHTER).hand([CARD, CARD]).deck([FIRE; 5]);
    let mut game = item(text, you).build();
    game.play(CARD);
    finish(&mut game);
    assert!(!can_play(&mut game));
    assert_eq!(count(&game, YOU, Zone::Prizes), 6);
}
