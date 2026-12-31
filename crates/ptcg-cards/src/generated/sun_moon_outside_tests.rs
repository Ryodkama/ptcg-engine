//! サン＆ムーン期のカードのうち、手札とトラッシュで働く特性、何枚か同時に使うグッズ、GX ワザをもう 1 回使えるように
//! するサポートの効果文（#344）が、対戦で働くことのテスト。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{CardId, Choice, EnergyType, SpecialCondition, Stage, TrainerKind, Zone};

use super::more_tests::{
    CARD, FIGHTER, FIRE, GRASS, ITEM, LIGHTNING, PLAIN, STADIUM, SUPPORTER, USER, WATER,
    ability_of, active, assert_main, bench_counters, can_play, choose, count, energies, offered,
    scenario_with, side,
};
use super::sun_moon_mechanism_tests::{gx, settle, typed};
use super::xy_mechanism_tests::{counters, gifted, mine, named, theirs, with_extra};
use crate::data::CardData;
use crate::testing::{attack, trainer};

/// 場面ごとに足すカード。
const EXTRA: CardId = CardId(40);
const GX_NOTE: &str = "［対戦中、自分はGXワザを1回しか使えない。］";

/// `name` という名前の、効果文が `text` のトレーナーズ。
fn called(name: &str, kind: TrainerKind, text: &str) -> CardData {
    let mut card = trainer(CARD.0, kind, text);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

/// 特性が `text` の [`USER`] がいて、`card` を使える場面。
fn with_card_named(text: &str, card: CardData, you: Side, foe: Side) -> Game {
    scenario_with(gifted(text), card, Vec::new(), you, foe).build()
}

// --- 自分のトレーナーズの効果でトラッシュされたとき ---

const ROXIE: &str = "自分の手札にあるポケモン（「ポケモンGX・EX」をのぞく）を2枚までトラッシュし、その枚数×3枚、自分の山札を引く。";

/// 2 枚とも働き、サポートの効果がすべて終わってからのせる（公式 Q&A のドガースとホミカ）。
#[effect_test(
    "自分の番に、このカードが「ホミカ」の効果でトラッシュされたとき、1回使える。相手のポケモン全員に、それぞれダメカンを1個のせる。（ダメカンをのせるのは「ホミカ」の効果のあと。）"
)]
fn a_bomb_discarded_by_its_supporter_hits_every_foe() {
    let text = "自分の番に、このカードが「ホミカ」の効果でトラッシュされたとき、1回使える。相手のポケモン全員に、それぞれダメカンを1個のせる。（ダメカンをのせるのは「ホミカ」の効果のあと。）";
    let start = |name: &str| {
        let you = mine().active(FIGHTER).hand([CARD, USER, USER]);
        let foe = theirs().active(FIGHTER).bench(PLAIN);
        let supporter = called(name, TrainerKind::Supporter, ROXIE);
        // 特性が指す名前のカードも要る。
        let mut roxie = trainer(EXTRA.0, TrainerKind::Supporter, ROXIE);
        if let CardData::Trainer(card) = &mut roxie {
            card.name = "ホミカ".to_owned();
        }
        let extra = if name == "ホミカ" {
            Vec::new()
        } else {
            vec![roxie]
        };
        let mut game = scenario_with(gifted(text), supporter, extra, you, foe).build();
        game.play(CARD);
        choose(&mut game, USER);
        choose(&mut game, USER);
        game
    };
    let mut both = start("ホミカ");
    both.decision();
    assert_eq!(count(&both, YOU, Zone::Hand), 6);
    settle(&mut both);
    assert_eq!(counters(&mut both, OPPONENT), 2);
    assert_eq!(bench_counters(&both, OPPONENT, 0), 2);

    let mut declined = start("ホミカ");
    // 2 枚の順番を決めてから、それぞれ使うかを答える。
    choose(&mut declined, USER);
    declined.no();
    declined.no();
    assert_main(&mut declined, YOU);
    assert_eq!(counters(&mut declined, OPPONENT), 0);

    // 名前の違うサポートでは働かない。
    let mut other = start("ほかのサポート");
    assert_main(&mut other, YOU);
    assert_eq!(counters(&mut other, OPPONENT), 0);
}

/// 相手の番に、相手の「ムサシとコジロウ」でトラッシュされても働かない（公式 Q&A）。
#[effect_test(
    "自分の番に、このカードが「ムサシとコジロウ」の効果でトラッシュされたとき、1回使える。相手は相手自身の手札を、1枚トラッシュする。（トラッシュするのは「ムサシとコジロウ」の効果のあと。）"
)]
fn a_hole_makes_the_opponent_discard_after_the_supporter() {
    let text = "自分の番に、このカードが「ムサシとコジロウ」の効果でトラッシュされたとき、1回使える。相手は相手自身の手札を、1枚トラッシュする。（トラッシュするのは「ムサシとコジロウ」の効果のあと。）";
    let jessie = || {
        called(
            "ムサシとコジロウ",
            TrainerKind::Supporter,
            "おたがいのプレイヤーは、それぞれ自分の手札を、2枚トラッシュする。（トラッシュは相手から行う。手札がないプレイヤーはトラッシュしない。）",
        )
    };
    let you = mine().active(FIGHTER).hand([CARD, USER, FIRE]);
    let foe = theirs().active(FIGHTER).hand([FIRE, GRASS, WATER, ITEM]);
    let mut game = with_card_named(text, jessie(), you, foe);
    game.play(CARD);
    settle(&mut game);
    assert_main(&mut game, YOU);
    assert_eq!(count(&game, YOU, Zone::Hand), 0);
    assert_eq!(count(&game, OPPONENT, Zone::Hand), 1);

    let you = mine().active(FIGHTER).hand([USER, FIRE]);
    let foe = theirs().active(FIGHTER).hand([CARD, FIRE, GRASS, WATER]);
    let mut theirs_used = with_card_named(text, jessie(), you, foe);
    theirs_used.end_turn();
    assert_main(&mut theirs_used, OPPONENT);
    let hand = count(&theirs_used, OPPONENT, Zone::Hand);
    let card = theirs_used.in_hand(OPPONENT, CARD);
    theirs_used.apply(Choice::Play { card });
    settle(&mut theirs_used);
    assert_eq!(count(&theirs_used, YOU, Zone::Hand), 0);
    assert_eq!(count(&theirs_used, OPPONENT, Zone::Hand), hand - 3);
}

/// 場からトラッシュされても働く。効果をなくされていると働かない（公式 Q&A のディグダ「ちかこうさく」）。
#[effect_test(
    "このポケモンが、「サカキの追放」の効果でトラッシュされたとき、相手の山札を上から1枚トラッシュする。"
)]
fn a_buried_pokemon_mills_the_opponent() {
    let text = "このポケモンが、「サカキの追放」の効果でトラッシュされたとき、相手の山札を上から1枚トラッシュする。";
    let negating = "このポケモンがバトル場にいるかぎり、相手の場のポケモンの特性（「かがくへんかガス」をのぞく）は、すべてなくなる。";
    for (foe, milled) in [(FIGHTER, 2), (EXTRA, 0)] {
        let you = mine().active(FIGHTER).bench(USER).bench(USER).hand([CARD]);
        let exile = called(
            "サカキの追放",
            TrainerKind::Supporter,
            "ダメカンがのっていない自分のベンチポケモンを2匹まで選び、選んだポケモンと、ついているすべてのカードを、トラッシュする。",
        );
        let mut gas = gifted(negating);
        gas.id = EXTRA;
        gas.name = "ガス".to_owned();
        let extra = vec![CardData::Pokemon(gas)];
        let foe = theirs().active(foe);
        let mut game = scenario_with(gifted(text), exile, extra, you, foe).build();
        game.play(CARD);
        settle(&mut game);
        assert_eq!(count(&game, YOU, Zone::Discard), 3);
        assert_eq!(count(&game, OPPONENT, Zone::Discard), milled);
    }
}

// --- 手札で使う ---

/// サポートなら、置くかどうかを選べる。相手の山札が無ければ使えない（公式 Q&A のケララッパ「やまわたり」）。
#[effect_test(
    "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをロストゾーンに置く。相手の山札を上から1枚見て、もとにもどす。そのカードがサポートの場合、のぞむなら、ロストゾーンに置く。"
)]
fn a_bird_in_hand_looks_at_the_opponents_deck() {
    let text = "このカードが手札にあるなら、自分の番に1回使えて、使ったなら、このカードをロストゾーンに置く。相手の山札を上から1枚見て、もとにもどす。そのカードがサポートの場合、のぞむなら、ロストゾーンに置く。";
    let start = |deck: Vec<CardId>| {
        let you = mine().active(FIGHTER).hand([USER]);
        with_extra(gifted(text), [], you, side().active(FIGHTER).deck(deck))
    };
    let mut empty = start(vec![]);
    let bird = empty.in_hand(YOU, USER);
    assert!(!empty.offers(ability_of(bird)));

    for (top, lost) in [(SUPPORTER, 1), (FIRE, 0)] {
        let mut game = start(vec![top, FIRE]);
        let bird = game.in_hand(YOU, USER);
        game.apply(ability_of(bird));
        assert_eq!(game.ids(YOU, Zone::LostZone), [USER]);
        if lost > 0 {
            choose(&mut game, SUPPORTER);
        }
        settle(&mut game);
        assert_main(&mut game, YOU);
        assert_eq!(count(&game, OPPONENT, Zone::LostZone), lost);
        assert_eq!(count(&game, OPPONENT, Zone::Deck), 2 - lost);
    }
}

/// ベンチを通らずにバトル場に出て、前のバトルポケモンはベンチにもどる。
#[effect_test(
    "自分の番に、このカードが手札にあり、自分のベンチに空きがあるなら、1回使える。このカードを手札から直接バトル場に出す。その場合、バトルポケモンはベンチへもどす。"
)]
fn a_star_falls_straight_into_the_active_spot() {
    let text = "自分の番に、このカードが手札にあり、自分のベンチに空きがあるなら、1回使える。このカードを手札から直接バトル場に出す。その場合、バトルポケモンはベンチへもどす。";
    let start = |benched: usize| {
        let front = pokemon(FIGHTER)
            .energies([FIRE])
            .condition(SpecialCondition::Poisoned);
        let you = mine().active(front).hand([USER]);
        let you = (0..benched).fold(you, |you, _| you.bench(PLAIN));
        with_extra(gifted(text), [], you, theirs().active(FIGHTER))
    };
    let mut full = start(5);
    let star = full.in_hand(YOU, USER);
    assert!(!full.offers(ability_of(star)));

    let mut game = start(4);
    let star = game.in_hand(YOU, USER);
    game.apply(ability_of(star));
    assert_main(&mut game, YOU);
    assert_eq!(active(&game, YOU), USER);
    let back = game.bench(YOU, 4);
    assert_eq!(game.id_of(back.card()), FIGHTER);
    assert_eq!(back.energies().len(), 1);
    assert!(!back.conditions().has(SpecialCondition::Poisoned));
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

/// 雷エネルギーが足りなければ使えない。
#[effect_test(
    "自分の番に、このカードが手札にあり、自分の場に雷エネルギーが合計4枚以上あるなら、1回使える。このカードをベンチに出す。その後、自分の場のポケモンについている雷エネルギーを好きなだけ、このカードにつけ替える。"
)]
fn an_eel_enters_the_bench_and_gathers_lightning() {
    let text = "自分の番に、このカードが手札にあり、自分の場に雷エネルギーが合計4枚以上あるなら、1回使える。このカードをベンチに出す。その後、自分の場のポケモンについている雷エネルギーを好きなだけ、このカードにつけ替える。";
    let start = |attached: usize| {
        let mut eel = gifted(text);
        eel.stage = Stage::Stage2;
        eel.evolves_from = Some("ほかのポケモン".to_owned());
        let front = pokemon(FIGHTER).energies([LIGHTNING, FIRE, LIGHTNING]);
        let back = pokemon(PLAIN).energies(vec![LIGHTNING; attached - 2]);
        let you = mine().active(front).bench(back).hand([USER]);
        with_extra(
            eel,
            [named(EXTRA, "ほかのポケモン")],
            you,
            theirs().active(FIGHTER),
        )
    };
    let mut few = start(3);
    let eel = few.in_hand(YOU, USER);
    assert!(!few.offers(ability_of(eel)));

    for moved in [1, 3] {
        let mut game = start(4);
        let eel = game.in_hand(YOU, USER);
        game.apply(ability_of(eel));
        assert_eq!(offered(&mut game), [LIGHTNING; 4]);
        for _ in 0..moved {
            choose(&mut game, LIGHTNING);
        }
        game.done();
        assert_main(&mut game, YOU);
        assert_eq!(game.id_of(game.bench(YOU, 1).card()), USER);
        assert_eq!(game.bench(YOU, 1).energies().len(), moved);
        let left = energies(&game, YOU) + game.bench(YOU, 0).energies().len();
        assert_eq!(left, 5 - moved);
    }
}

// --- 1 枚か、何枚か同時に使う ---

fn together(game: &Game) -> Choice {
    let card = game.in_hand(YOU, CARD);
    Choice::PlayTogether { card }
}

fn copies(name: &str, text: &str, you: Side, foe: Side) -> Game {
    let card = called(name, TrainerKind::Item, text);
    scenario_with(named(USER, "ためす"), card, Vec::new(), you, foe).build()
}

/// ほかの手札が 3 枚あれば 1 枚では使えず、相手のベンチがいなければ 2 枚では使えない（公式 Q&A）。
#[effect_test(
    "「カスタムキャッチャー」は、1枚または2枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分の手札が3枚になるように、山札を引く。 ◆2枚同時に使ったなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。（この効果は、2枚で1回はたらく。）"
)]
fn one_catcher_draws_and_two_catch() {
    let text = "「カスタムキャッチャー」は、1枚または2枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分の手札が3枚になるように、山札を引く。 ◆2枚同時に使ったなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。（この効果は、2枚で1回はたらく。）";
    let start = |others: usize, bench: bool| {
        let hand = [CARD, CARD].into_iter().chain(vec![FIRE; others]);
        let foe = theirs().active(FIGHTER);
        let foe = if bench { foe.bench(PLAIN) } else { foe };
        copies(
            "カスタムキャッチャー",
            text,
            mine().active(USER).hand(hand),
            foe,
        )
    };
    let mut one = start(1, true);
    one.play(CARD);
    assert_main(&mut one, YOU);
    assert_eq!(count(&one, YOU, Zone::Hand), 3);

    let mut two = start(1, true);
    two.apply(together(&two));
    settle(&mut two);
    assert_eq!(active(&two, OPPONENT), PLAIN);
    assert_eq!(two.ids(YOU, Zone::Discard), [CARD; 2]);

    let mut none = start(3, false);
    assert!(!can_play(&mut none));
    let choice = together(&none);
    assert!(!none.offers(choice));
}

/// 2 枚同時なら、ダメージか特殊状態のどちらかがあればよい（公式 Q&A のミックスハーブ）。
#[effect_test(
    "「ミックスハーブ」は、1枚または2枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分のバトルポケモンの特殊状態を1つ回復する。 ◆2枚同時に使ったなら、自分のバトルポケモンのHPを「90」回復し、特殊状態もすべて回復する。（この効果は、2枚で1回はたらく。）"
)]
fn two_herbs_heal_and_cure() {
    let text = "「ミックスハーブ」は、1枚または2枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分のバトルポケモンの特殊状態を1つ回復する。 ◆2枚同時に使ったなら、自分のバトルポケモンのHPを「90」回復し、特殊状態もすべて回復する。（この効果は、2枚で1回はたらく。）";
    let start = |hurt: u16, ill: bool| {
        let front = pokemon(USER).counters(hurt);
        let front = if ill {
            front
                .condition(SpecialCondition::Poisoned)
                .condition(SpecialCondition::Confused)
        } else {
            front
        };
        let you = mine().active(front).hand([CARD, CARD]);
        copies("ミックスハーブ", text, you, theirs().active(FIGHTER))
    };
    let ill = |game: &Game| {
        [SpecialCondition::Poisoned, SpecialCondition::Confused]
            .map(|condition| game.active(YOU).conditions().has(condition))
    };
    let mut one = start(10, true);
    one.play(CARD);
    settle(&mut one);
    assert_eq!(ill(&one).into_iter().filter(|&ill| ill).count(), 1);
    assert_eq!(counters(&mut one, YOU), 10);

    let mut two = start(10, true);
    two.apply(together(&two));
    settle(&mut two);
    assert_eq!(ill(&two), [false; 2]);
    assert_eq!(counters(&mut two, YOU), 1);

    for (hurt, ill, [one, two]) in [
        (0, true, [true, true]),
        (1, false, [false, true]),
        (0, false, [false, false]),
    ] {
        let mut game = start(hurt, ill);
        assert_eq!(can_play(&mut game), one);
        let choice = together(&game);
        assert_eq!(game.offers(choice), two);
    }
}

#[effect_test(
    "「ミッシングクローバー」は、1枚または4枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分の山札を上から1枚見て、もとにもどす。 ◆4枚同時に使ったなら、自分のサイドを1枚とる。（この効果は、4枚で1回はたらく。）"
)]
fn four_clovers_take_a_prize() {
    let text = "「ミッシングクローバー」は、1枚または4枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分の山札を上から1枚見て、もとにもどす。 ◆4枚同時に使ったなら、自分のサイドを1枚とる。（この効果は、4枚で1回はたらく。）";
    let start = |held: usize| {
        let you = mine().active(USER).hand(vec![CARD; held]);
        copies("ミッシングクローバー", text, you, theirs().active(FIGHTER))
    };
    let mut one = start(3);
    let choice = together(&one);
    assert!(!one.offers(choice));
    one.play(CARD);
    settle(&mut one);
    assert_eq!(count(&one, YOU, Zone::Deck), 9);
    assert_eq!(count(&one, YOU, Zone::Prizes), 6);

    let mut four = start(4);
    four.apply(together(&four));
    settle(&mut four);
    assert_eq!(count(&four, YOU, Zone::Prizes), 5);
    assert_eq!(count(&four, YOU, Zone::Hand), 1);
}

// --- GX ワザをもう 1 回 ---

/// 前の番に GX ワザを使った、`supporter` を使える自分の番。バトルポケモンの名前は `name`。
fn after_a_gx_attack(name: &str, supporter: &str, you: Side) -> Game {
    let mut user = gx(typed(named(USER, name), EnergyType::Water));
    user.attacks.push(attack(Some((10, None)), GX_NOTE));
    let foe = theirs().active(EXTRA).bench(EXTRA);
    // ユリーカの名前のカードも要る。
    let mut zygarde = named(CardId(41), "ジガルデGX");
    zygarde.attacks.clear();
    let extra = vec![
        CardData::Pokemon(named(EXTRA, "あいて")),
        CardData::Pokemon(zygarde),
    ];
    let card = called("ためすサポート", TrainerKind::Supporter, supporter);
    let mut game = scenario_with(user, card, extra, you.active(USER), foe).build();
    game.use_attack(1);
    settle(&mut game);
    game
}

/// 名前の合うポケモンだけが、その番だけ使える。
#[effect_test(
    "このカードは、場にスタジアムが出ていなければ使えない。 場に出ているスタジアムをトラッシュする。この番、自分の「ジガルデGX」は、自分がすでにGXワザを使っていても、GXワザが使える。"
)]
fn a_cheer_lets_one_pokemon_repeat_its_gx_attack() {
    let text = "このカードは、場にスタジアムが出ていなければ使えない。 場に出ているスタジアムをトラッシュする。この番、自分の「ジガルデGX」は、自分がすでにGXワザを使っていても、GXワザが使える。";
    for (name, again) in [("ジガルデGX", true), ("ほかのGX", false)] {
        let you = mine().hand([CARD]).stadium(STADIUM);
        let mut game = after_a_gx_attack(name, text, you);
        game.end_turn();
        assert_main(&mut game, YOU);
        assert_eq!(game.offered_attacks(), [0]);
        game.play(CARD);
        assert_main(&mut game, YOU);
        assert!(game.ids(YOU, Zone::Stadium).is_empty());
        assert_eq!(game.offered_attacks().contains(&1), again);
        if again {
            let before = counters(&mut game, OPPONENT);
            game.use_attack(1);
            assert_eq!(counters(&mut game, OPPONENT), before + 1);
            settle(&mut game);
            game.end_turn();
            assert_main(&mut game, YOU);
            assert_eq!(game.offered_attacks(), [0]);
        }
    }
    // スタジアムが無ければ使えない。
    let mut bare = after_a_gx_attack("ジガルデGX", text, mine().hand([CARD]));
    bare.end_turn();
    assert!(!can_play(&mut bare));
}

/// 払うのは、GX ワザを使ったあとだけ。払う手札は、山札から加える前に選ぶ（公式 Q&A のカスミ&カンナ）。
#[effect_test(
    "自分の山札にある水エネルギーを3枚まで、相手に見せてから、手札に加える。そして山札を切る。 追加で、このカードを使うときに、自分の手札を5枚トラッシュしてよい。その場合、この番、自分の水ポケモンは、自分がすでにGXワザを使っていても、GXワザが使える。"
)]
fn a_duo_repeats_the_gx_attack_of_water_pokemon() {
    let text = "自分の山札にある水エネルギーを3枚まで、相手に見せてから、手札に加える。そして山札を切る。 追加で、このカードを使うときに、自分の手札を5枚トラッシュしてよい。その場合、この番、自分の水ポケモンは、自分がすでにGXワザを使っていても、GXワザが使える。";
    let start = || {
        let hand = [CARD, CARD].into_iter().chain([FIRE; 9]);
        let you = side().deck([WATER; 9]).hand(hand);
        after_a_gx_attack("みずGX", text, you)
    };
    for paid in [true, false] {
        let mut game = start();
        game.end_turn();
        assert_main(&mut game, YOU);
        let hand = count(&game, YOU, Zone::Hand);
        game.play(CARD);
        if paid {
            game.yes();
            for _ in 0..5 {
                assert!(offered(&mut game).contains(&FIRE));
                choose(&mut game, FIRE);
            }
        } else {
            game.no();
        }
        for _ in 0..3 {
            choose(&mut game, WATER);
        }
        settle(&mut game);
        let cost = if paid { 5 } else { 0 };
        assert_eq!(count(&game, YOU, Zone::Hand), hand - 1 + 3 - cost);
        assert_eq!(game.offered_attacks().contains(&1), paid);
    }
    // まだ使っていなければ、払うかどうかを聞かれない。
    let you = side().active(FIGHTER).deck([WATER; 9]);
    let you = you.hand([CARD].into_iter().chain([FIRE; 9]));
    let card = called("ためすサポート", TrainerKind::Supporter, text);
    let foe = theirs().active(FIGHTER);
    let mut unused = scenario_with(named(USER, "ためす"), card, Vec::new(), you, foe).build();
    unused.play(CARD);
    assert_eq!(offered(&mut unused), [WATER]);
}
