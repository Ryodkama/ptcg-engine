//! 手札のポケモンを上にかさねる特性（メタモン「へんしん」）と、きぜつしたときに山札へもどる特性（セレビィ
//! 「ときをかける」）が、対戦で働くことのテスト（#364）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, YOU, pokemon};
use ptcg_engine::{
    CardId, CardTag, CardTags, Choice, CoinFace, DecisionKind, GameState, SpecialCondition, Stage,
    TrainerKind, Zone,
};

use super::more_tests::{
    CARD, DARK, FIGHTER, FIRE, LIGHTNING, MIST, PLAIN, TOOL, USER, WATER, ability_of,
    active_ability, assert_main, choose, count, offered, plain_card, scenario_with,
};
use super::sun_moon_last_tests::doll;
use super::xy_mechanism_tests::{
    counters, evolves, gifted, max_hp, mine, named, seen, theirs, with_extra,
};
use crate::data::{CardData, Pokemon};
use crate::testing::{ability, attack, trainer};

const EXTRA: CardId = CardId(40);
const OTHER: CardId = CardId(41);
const DOLL: CardId = CardId(43);

const TRANSFORM: &str = "このポケモンは、自分の番に、手札からたねポケモンをこのカードの上にかさねて、そのポケモンになれる。（このポケモンについていたカード・ダメカン・特殊状態・効果などは、すべてかさねたポケモンに引きつぐ。）";
const ESCAPE: &str = "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれず、このポケモンと、ついているすべてのカードを、自分の山札にもどす。そして山札を切る。";

/// 今の状態を保存して戻しても、同じか。
fn assert_restores(game: &Game) {
    let saved = serde_json::to_value(game.state()).unwrap();
    let restored = GameState::restore(saved, game.catalog()).unwrap();
    assert_eq!(&restored, game.state());
}

/// 進化ではないので、特殊状態も残り、前の番からいたなら、その番に進化できる（公式 Q&A のメタモンとミジュマル）。
/// 進化しても、下のカードは残る。
#[effect_test(
    "このポケモンは、自分の番に、手札からたねポケモンをこのカードの上にかさねて、そのポケモンになれる。（このポケモンについていたカード・ダメカン・特殊状態・効果などは、すべてかさねたポケモンに引きつぐ。）"
)]
fn a_ditto_becomes_the_pokemon_on_top() {
    let extra = [
        named(EXTRA, "たね"),
        evolves(named(OTHER, "しんか"), Stage::Stage1, "たね"),
    ];
    let ditto = pokemon(USER)
        .energies([FIRE])
        .counters(3)
        .condition(SpecialCondition::Poisoned);
    let you = mine().active(ditto).bench(PLAIN).hand([EXTRA, OTHER, FIRE]);
    let mut game = with_extra(gifted(TRANSFORM), extra, you, theirs().active(FIGHTER));
    let ability = active_ability(&game);
    game.apply(ability);
    assert_eq!(offered(&mut game), [EXTRA], "たねポケモンだけ");
    choose(&mut game, EXTRA);
    assert_main(&mut game, YOU);
    assert_restores(&game);
    let top = game.active(YOU);
    assert_eq!(game.id_of(top.card()), EXTRA);
    assert_eq!(game.id_of(top.united_with()[0]), USER);
    assert!(top.evolved_from().is_empty());
    assert_eq!(top.energies().len(), 1);
    assert!(top.conditions().has(SpecialCondition::Poisoned));
    assert_eq!(counters(&mut game, YOU), 3);
    let again = active_ability(&game);
    assert!(!game.offers(again), "かさねたポケモンの特性だけを持つ");

    let (card, target) = (game.in_hand(YOU, OTHER), game.active(YOU).card());
    game.apply(Choice::Evolve { card, target });
    let evolved = game.active(YOU);
    assert_eq!(game.id_of(evolved.evolved_from()[0]), EXTRA);
    assert_eq!(game.id_of(evolved.united_with()[0]), USER);
    assert_restores(&game);
}

/// 最大 HP 以上のダメカンがのっていれば、きぜつし、下のカードもトラッシュする。サイドは、上のカードの枚数をとる
/// （公式 Q&A のメタモン）。
#[test]
fn a_ditto_faints_as_a_smaller_pokemon() {
    let small = Pokemon {
        hp: ptcg_engine::Hp(60),
        prizes: ptcg_engine::PrizeCount(2),
        ..named(EXTRA, "ちいさい")
    };
    let you = mine()
        .active(PLAIN)
        .bench(pokemon(USER).counters(6))
        .hand([EXTRA]);
    let mut game = with_extra(gifted(TRANSFORM), [small], you, theirs().active(FIGHTER));
    let ability = ability_of(game.bench(YOU, 0).card());
    game.apply(ability);
    choose(&mut game, EXTRA);
    let asked = DecisionKind::TakePrize { count: 2 };
    assert_eq!(game.waiting(), (OPPONENT, asked));
    let mut discard = game.ids(YOU, Zone::Discard);
    discard.sort();
    assert_eq!(discard, [USER, EXTRA]);
}

/// 出したばかりなら、かさねても、その番には進化できない。同じ特性のポケモンを、続けてかさねられる（公式 Q&A の
/// メタモン）。
#[test]
fn a_new_ditto_cannot_evolve() {
    let evolution = evolves(named(OTHER, "しんか"), Stage::Stage1, "たね");
    let extra = [named(EXTRA, "たね"), evolution];
    let you = mine().active(PLAIN).hand([USER, USER, EXTRA, OTHER]);
    let mut game = with_extra(gifted(TRANSFORM), extra, you, theirs().active(FIGHTER));
    let card = game.in_hand(YOU, USER);
    game.apply(Choice::PlayBasic { card });
    for next in [USER, EXTRA] {
        let ability = ability_of(game.bench(YOU, 0).card());
        game.apply(ability);
        choose(&mut game, next);
        assert_main(&mut game, YOU);
    }
    assert_eq!(game.bench(YOU, 0).united_with().len(), 2);
    let (card, target) = (game.in_hand(YOU, OTHER), game.bench(YOU, 0).card());
    assert!(!game.offers(Choice::Evolve { card, target }));
}

/// 特性を持つポケモンを手札から出せない番には、かさねられない（公式 Q&A のチリーン「ちんもくのすず」）。
#[test]
fn a_ditto_cannot_become_what_cannot_be_played() {
    let bell = "次の相手の番、相手は手札から特性を持つポケモンを場に出せない。";
    let mut talented = named(EXTRA, "とくせい");
    talented.abilities.push(ability(TRANSFORM));
    let mut ringer = named(OTHER, "すず");
    ringer.attacks = vec![attack(None, bell)];
    for (in_hand, usable) in [(EXTRA, false), (PLAIN, true)] {
        let you = mine().active(OTHER);
        let foe = theirs().active(USER).hand([in_hand]);
        let extra = [talented.clone(), ringer.clone()];
        let mut game = with_extra(gifted(TRANSFORM), extra, you, foe);
        game.use_attack(0);
        assert_main(&mut game, OPPONENT);
        // 番のはじめに引いたカードは、基本エネルギー。
        let ability = ability_of(game.active(OPPONENT).card());
        assert_eq!(game.offers(ability), usable);
    }
}

/// 最大 HP などは、かさねたポケモンのもの。
#[test]
fn a_ditto_takes_the_printed_values() {
    let mut big = named(EXTRA, "おおきい");
    big.hp = ptcg_engine::Hp(250);
    big.tags = CardTags::new([CardTag::OldEx, CardTag::RuleBox]).unwrap();
    let you = mine().active(USER).hand([EXTRA]);
    let mut game = with_extra(gifted(TRANSFORM), [big], you, theirs().active(FIGHTER));
    let ability = active_ability(&game);
    game.apply(ability);
    choose(&mut game, EXTRA);
    assert_main(&mut game, YOU);
    assert_eq!(seen(&game, YOU, max_hp), 250);
    game.use_attack(0);
    assert_eq!(counters(&mut game, OPPONENT), 5);
}

/// オモテなら、ついているカードごと山札にもどり、サイドはとられない。ウラなら、ふつうにきぜつする。
#[effect_test(
    "このポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、相手はサイドをとれず、このポケモンと、ついているすべてのカードを、自分の山札にもどす。そして山札を切る。"
)]
fn a_celebi_returns_to_the_deck_on_heads() {
    for face in [CoinFace::Heads, CoinFace::Tails] {
        let escaped = face == CoinFace::Heads;
        let strong = Pokemon {
            attacks: vec![attack(Some((300, None)), "")],
            ..named(EXTRA, "つよい")
        };
        let celebi = pokemon(USER).energies([FIRE, MIST]).tools([TOOL]);
        let you = mine().active(EXTRA);
        let foe = theirs().active(celebi).bench(DARK);
        let mut game = scenario_with(
            gifted(ESCAPE),
            plain_card(),
            vec![CardData::Pokemon(strong)],
            you,
            foe,
        )
        .coins([face])
        .build();
        let deck = count(&game, OPPONENT, Zone::Deck);
        game.use_attack(0);
        if !escaped {
            game.take_prize(0);
        }
        choose(&mut game, DARK);
        assert_main(&mut game, OPPONENT);
        let prizes = 6 - usize::from(!escaped);
        assert_eq!(count(&game, YOU, Zone::Prizes), prizes);
        // 相手の番のはじめに 1 枚引く。
        let returned = if escaped { 4 } else { 0 };
        assert_eq!(count(&game, OPPONENT, Zone::Deck), deck + returned - 1);
        let discarded = if escaped { 0 } else { 4 };
        assert_eq!(count(&game, OPPONENT, Zone::Discard), discarded);
    }
}

/// どうぐ「エネルギーポーチ」より、特性が先（公式 Q&A のセレビィ）。
#[test]
fn a_celebi_goes_before_its_pouch() {
    let pouch = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンについていたすべての基本エネルギーを、トラッシュせずに手札にもどす。";
    for face in [CoinFace::Heads, CoinFace::Tails] {
        let strong = Pokemon {
            attacks: vec![attack(Some((300, None)), "")],
            ..named(EXTRA, "つよい")
        };
        let celebi = pokemon(USER).energies([WATER]).tools([CARD]);
        let foe = theirs().active(celebi).bench(DARK);
        let mut game = scenario_with(
            gifted(ESCAPE),
            trainer(CARD.0, TrainerKind::Tool, pouch),
            vec![CardData::Pokemon(strong)],
            mine().active(EXTRA),
            foe,
        )
        .coins([face])
        .build();
        game.use_attack(0);
        if face == CoinFace::Tails {
            game.take_prize(0);
        }
        choose(&mut game, DARK);
        let kept = game.ids(OPPONENT, Zone::Hand).contains(&WATER);
        assert_eq!(kept, face == CoinFace::Tails);
    }
}

/// 「このカードを」ロストゾーンに置く特性では、下のカードはトラッシュする（公式 Q&A のメタモンとカプ・コケコ◇
/// 「せんじんのまい」）。
#[test]
fn a_ditto_is_discarded_when_only_the_top_card_is_lost() {
    let dance = "このポケモンがベンチにいるなら、自分の番に1回使える。自分のベンチポケモン2匹に、トラッシュにある雷エネルギーを1枚ずつつける。その後、このカードをロストゾーンに置く。（ついているカードは、すべてトラッシュする。）";
    for prism in [true, false] {
        let mut dancer = named(EXTRA, "おどる");
        dancer.abilities.push(ability(dance));
        if prism {
            dancer.tags = CardTags::new([CardTag::PrismStar]).unwrap();
        }
        let ditto = pokemon(USER).energies([FIRE]);
        let you = mine()
            .active(FIGHTER)
            .bench(ditto)
            .bench(PLAIN)
            .bench(PLAIN);
        let you = you.hand([EXTRA]).discard([LIGHTNING; 2]);
        let foe = theirs().active(FIGHTER);
        let mut game = with_extra(gifted(TRANSFORM), [dancer], you, foe);
        let transform = ability_of(game.bench(YOU, 0).card());
        game.apply(transform);
        choose(&mut game, EXTRA);
        assert_main(&mut game, YOU);
        let dance = ability_of(game.bench(YOU, 0).card());
        game.apply(dance);
        while game.decision().kind() != DecisionKind::MainAction {
            let last = *game.decision().choices().last().unwrap();
            game.apply(last);
        }
        assert_eq!(game.ids(YOU, Zone::LostZone), [EXTRA]);
        let discard = game.ids(YOU, Zone::Discard);
        assert!(discard.contains(&USER) && discard.contains(&FIRE));
        assert_restores(&game);
    }
}

/// 「へんしん」したポケモンが使ったワザも、「へんしん」したポケモンで「みようみまね」できる。
#[test]
fn a_ditto_repeats_the_attack_of_a_ditto() {
    let mimicry =
        "前の相手の番に、相手のポケモンがワザを使っていたなら、そのワザをこのワザとして使う。";
    let mut mimic = named(EXTRA, "まねる");
    mimic.attacks = vec![attack(None, mimicry)];
    let mut rival = named(OTHER, "あいて");
    let poison = "相手のバトルポケモンをどくにする。";
    rival.attacks = vec![attack(Some((30, None)), poison)];
    let you = mine().active(USER).hand([EXTRA]);
    let foe = theirs().active(USER).hand([OTHER]);
    let mut game = with_extra(gifted(TRANSFORM), [mimic, rival], you, foe);
    game.end_turn();
    for (player, top) in [(OPPONENT, OTHER), (YOU, EXTRA)] {
        assert_main(&mut game, player);
        let ability = ability_of(game.active(player).card());
        game.apply(ability);
        choose(&mut game, top);
        assert_main(&mut game, player);
        game.use_attack(0);
        assert_main(&mut game, player.opponent());
        assert_restores(&game);
    }
    let conditions = game.active(OPPONENT).conditions();
    assert!(conditions.has(SpecialCondition::Poisoned));
    // ポケモンチェックのどくの 1 個を足す。
    assert_eq!(counters(&mut game, OPPONENT), 4);
}

/// 山札にもどったあとに出すポケモンも、「ようじんぼう」があっても、コインがオモテなら相手が選ぶ。ワザの効果ではない
/// ため。人形も選べ、きぜつしてもサイドはとられない。
#[test]
fn the_opponent_picks_the_pokemon_that_follows_an_escape() {
    let pendulum = "このポケモンがいるかぎり、相手のバトルポケモンがきぜつしたとき、自分はコインを1回投げる。オモテなら、次にバトル場に出す相手のベンチポケモンは、このポケモンの持ち主が選ぶ。";
    let bodyguard = "このポケモンがいるかぎり、このカードの持ち主とその手札は、相手のポケモンが使うワザの効果を受けない。すでに受けている効果は、すべてなくなる。";
    let (heads, tails) = (CoinFace::Heads, CoinFace::Tails);
    for (picks, first) in [(heads, EXTRA), (heads, USER), (tails, EXTRA), (tails, USER)] {
        let mut strong = named(EXTRA, "つよい");
        strong.attacks = vec![attack(Some((300, None)), "")];
        strong.abilities.push(ability(pendulum));
        let mut guard = named(OTHER, "まもる");
        guard.abilities.push(ability(bodyguard));
        let extra = vec![
            CardData::Pokemon(strong),
            CardData::Pokemon(guard),
            doll(DOLL),
        ];
        let foe = theirs().active(USER).bench(OTHER).bench(DOLL);
        let you = mine().active(EXTRA);
        // どちらの特性を先に行うかは、番のプレイヤーが選ぶ。
        let coins = if first == EXTRA {
            [picks, heads, tails]
        } else {
            [heads, picks, tails]
        };
        let mut game = scenario_with(gifted(ESCAPE), plain_card(), extra, you, foe)
            .coins(coins)
            .build();
        game.use_attack(0);
        assert_eq!(offered(&mut game), [USER, EXTRA]);
        choose(&mut game, first);
        let chooser = if picks == heads { YOU } else { OPPONENT };
        let waiting = game.waiting();
        assert!(
            matches!(waiting.1, DecisionKind::NewActive { .. }),
            "{waiting:?}"
        );
        assert_eq!(waiting.0, chooser);
        assert_eq!(offered(&mut game), [OTHER, DOLL]);
        choose(&mut game, DOLL);
        assert_main(&mut game, OPPONENT);
        assert!(game.ids(OPPONENT, Zone::Discard).is_empty());
        game.end_turn();
        game.use_attack(0);
        choose(&mut game, OTHER);
        assert_main(&mut game, OPPONENT);
        assert_eq!(game.id_of(game.active(OPPONENT).card()), OTHER);
        assert_eq!(game.ids(OPPONENT, Zone::Discard), [DOLL]);
        assert_eq!(count(&game, YOU, Zone::Prizes), 6);
        assert_restores(&game);
    }
}
