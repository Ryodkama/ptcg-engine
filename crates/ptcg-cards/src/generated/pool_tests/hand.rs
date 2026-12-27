//! 手札から使う特性、手札のトレーナーズを使う前のコイン、メガシンカexのワザのダメージ。

use super::*;

const WITH_COLORLESS_MEGA: &str = "自分の番に、このカードが手札にあり、自分の場に無色タイプの「メガシンカex」がいるなら、1回使える。このカードをベンチに出す。";
const AGAINST_STAGE2: &str = "自分の番に、このカードが手札にあり、相手の場に2進化ポケモンがいるなら、1回使える。このカードをベンチに出す。";
const COINS: &str = "次の相手の番、相手は手札からトレーナーズを出して使うたび、使う前にコインを1回投げる。ウラなら、そのカードは使ったことにならず、トラッシュする。";
const DRAW: &str = "自分の山札を3枚引く。";
const ULTRA_BALL: &str = "このカードは、自分の手札を2枚トラッシュしなければ使えない。自分の山札からポケモンを1枚選び、相手に見せて、手札に加える。そして山札を切る。";
const PRISM: &str = "このカードは、ポケモンについているかぎり、無色エネルギー1個ぶんとしてはたらく。たねポケモンについているなら、すべてのタイプのエネルギー1個ぶんとしてはたらく。";

/// `text` の特性を持つ 2 進化ポケモン。
fn stage2_with(text: &str) -> Pokemon {
    let mut holder = with_ability(text);
    holder.stage = Stage::Stage2;
    holder.evolves_from = Some("いちしんか".to_owned());
    holder
}

fn benchable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, HOLDER);
    game.offers(Choice::PlayBasic { card })
}

/// 出したあとも 2 進化ポケモンで、出したカードはもう手札に無い。
#[effect_test(
    "自分の番に、このカードが手札にあり、自分の場に無色タイプの「メガシンカex」がいるなら、1回使える。このカードをベンチに出す。"
)]
fn a_colorless_mega_evolution_lets_this_card_onto_the_bench() {
    let game = |mega_type, you: Side| {
        let mega = [CardTag::Ex, CardTag::MegaEx, CardTag::RuleBox];
        let mut first = tagged(named(FIRST, "メガつよいポケモンex", 300), mega);
        first.pokemon_type = mega_type;
        let you = you.hand([HOLDER]);
        let cards = vec![CardData::Pokemon(first)];
        let holder = stage2_with(WITH_COLORLESS_MEGA);
        place(cards, holder, no_card(), you, plain()).build()
    };
    let mut usable = game(EnergyType::Colorless, plain().bench(FIRST));
    assert!(benchable(&mut usable));
    let card = usable.in_hand(YOU, HOLDER);
    usable.apply(Choice::PlayBasic { card });
    main_phase(&mut usable);
    assert_eq!(usable.bench(YOU, 1).card(), card);
    assert!(usable.ids(YOU, Zone::Hand).is_empty());
    assert_eq!(usable.state().check_invariants(), Ok(()));

    assert!(!benchable(&mut game(
        EnergyType::Fire,
        plain().bench(FIRST)
    )));
    assert!(!benchable(&mut game(EnergyType::Colorless, plain())));
    let full = (0..4).fold(plain().bench(FIRST), |side, _| side.bench(LEAF));
    assert!(!benchable(&mut game(EnergyType::Colorless, full)));
}

#[effect_test(
    "自分の番に、このカードが手札にあり、相手の場に2進化ポケモンがいるなら、1回使える。このカードをベンチに出す。"
)]
fn an_opponents_stage_2_pokemon_lets_this_card_onto_the_bench() {
    for (theirs, usable) in [(STAGE2, true), (STAGE1, false)] {
        let you = plain().bench(STAGE2).hand([HOLDER]);
        let opponent = plain().bench(theirs);
        let holder = stage2_with(AGAINST_STAGE2);
        let mut game = scenario(holder, no_card(), you, opponent).build();
        assert_eq!(benchable(&mut game), usable);
    }
}

#[effect_test(
    "自分の番に、このカードが手札にあり、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、1回使える。このカードをベンチに出す。"
)]
fn trailing_in_prizes_lets_this_card_onto_the_bench() {
    const TEXT: &str = "自分の番に、このカードが手札にあり、自分のサイドの残り枚数が、相手のサイドの残り枚数より多いなら、1回使える。このカードをベンチに出す。";
    for (left, usable) in [(5, true), (6, false)] {
        let you = plain().hand([HOLDER]);
        let opponent = plain().prizes(vec![FIRE; left]).deck([FIRE; 6]);
        let scenario = scenario(stage2_with(TEXT), no_card(), you, plain());
        let mut game = scenario.opponent(opponent).build();
        assert_eq!(benchable(&mut game), usable);
    }
}

/// 炎と雷の両方として働くエネルギーは、1 個と数える（公式 Q&A のメガレックウザex）。
#[effect_test("自分のポケモン全員についている炎と雷エネルギーの数×50ダメージ。")]
fn energies_of_two_types_are_counted_once_each() {
    const TEXT: &str = "自分のポケモン全員についている炎と雷エネルギーの数×50ダメージ。";
    let damage = |active: &[CardId], bench: &[CardId]| {
        let prism = CardData::SpecialEnergy(SpecialEnergy {
            id: FIRST,
            name: "プリズムエネルギー".to_owned(),
            expansion: "SV1S".to_owned(),
            regulations: Vec::new(),
            tags: CardTags::default(),
            text: PRISM.to_owned(),
        });
        let you = Side::new()
            .active(pokemon(HOLDER).energies(active.iter().copied()))
            .bench(pokemon(LEAF).energies(bench.iter().copied()));
        let holder = with_text(Some((50, TIMES)), TEXT);
        let mut game = place(vec![prism], holder, no_card(), you, plain()).build();
        hit(&mut game);
        counters(&game, OPPONENT)
    };
    assert_eq!(damage(&[FIRST, FIRST, FIRST], &[]), 15);
    assert_eq!(damage(&[FIRE, WATER, LIGHTNING], &[LIGHTNING, GRASS]), 15);
    assert_eq!(damage(&[WATER], &[]), 0);
}

/// 数えるのはダメージ計算のときのサイドで、使ったあとに出した「メガシンカex」も受ける（公式 Q&A の
/// 「コルニの本気」）。
#[effect_test(
    "この番、自分の「メガシンカex」が使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+20」される。"
)]
fn mega_evolutions_deal_more_for_each_prize_the_opponent_took() {
    const TEXT: &str = "この番、自分の「メガシンカex」が使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+20」される。";
    for (user, taken, expected) in [(MEGA, 0, 10), (MEGA, 2, 14), (PLAIN, 2, 10)] {
        let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
        let you = Side::new().active(user).hand([CARD]);
        let opponent = plain().prizes(vec![FIRE; 6 - taken]).deck([FIRE; 6]);
        let scenario = place(Vec::new(), holder(), card, you, plain());
        let mut game = scenario.opponent(opponent).build();
        play(&mut game);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), expected);
    }
}

#[test]
fn prizes_taken_after_the_supporter_count_too() {
    const TEXT: &str = "この番、自分の「メガシンカex」が使うワザの、相手のバトルポケモンへのダメージは、相手がすでにとったサイド1枚につき「+20」される。";
    let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
    let you = Side::new().active(MEGA).bench(LEAF).hand([CARD]);
    let mut game = place(Vec::new(), holder(), card, you, plain()).build();
    play(&mut game);
    let target = game.bench(YOU, 0).card();
    game.place_damage_counters(target, 30);
    game.resolve(ptcg_engine::Effect::seq([]));
    finish_knock_outs(&mut game);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 12);
}

/// 相手の番に、相手が `hand` を持ち、`coins` の面が出る場面。`card` は [`CARD`]。
fn shaken(card: CardData, coins: &[CoinFace], opponent: Side) -> Game {
    let you = Side::new().active(HOLDER);
    let opponent = opponent.active(PLAIN).deck([FIRE; 6]);
    let user = with_text(Some((60, None)), COINS);
    let scenario = scenario(user, card, you, opponent);
    let mut game = scenario.coins(coins.iter().copied()).build();
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game
}

fn use_card(game: &mut Game, id: CardId) {
    let card = game.in_hand(OPPONENT, id);
    game.apply(Choice::Play { card });
    game.decision();
}

fn discard(game: &Game) -> Vec<CardId> {
    game.ids(OPPONENT, Zone::Discard)
}

/// ウラならサポートを使ったことにならないので、もう一度サポートを使え、またコインを投げる（公式 Q&A の
/// ガマゲロゲ）。
#[effect_test(
    "次の相手の番、相手は手札からトレーナーズを出して使うたび、使う前にコインを1回投げる。ウラなら、そのカードは使ったことにならず、トラッシュする。"
)]
fn trainers_need_heads_in_the_opponents_next_turn() {
    let card = trainer(CARD.0, TrainerKind::Supporter, DRAW);
    let hand = Side::new().hand([CARD, CARD, CARD]);
    let mut game = shaken(card, &[Tails, Heads], hand);
    let deck = game.ids(OPPONENT, Zone::Deck).len();
    use_card(&mut game, CARD);
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), deck);
    assert_eq!(discard(&game), [CARD]);
    use_card(&mut game, CARD);
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), deck - 3);
    assert_eq!(discard(&game), [CARD, CARD]);
    let card = game.in_hand(OPPONENT, CARD);
    assert!(!game.offers(Choice::Play { card }));
    assert_eq!(game.coins_left(), 0);
}

/// 効果は次の相手の番だけで、ワザを使ったプレイヤーは投げない。
#[test]
fn the_coins_stop_after_the_opponents_turn() {
    let card = trainer(CARD.0, TrainerKind::Item, DRAW);
    let you = Side::new().active(HOLDER).hand([CARD]).deck([FIRE; 6]);
    let user = with_text(Some((60, None)), COINS);
    let mut game = scenario(user, card, you, plain().deck([FIRE; 6]))
        .coins([Tails])
        .build();
    hit(&mut game);
    game.end_turn();
    play(&mut game);
    assert_eq!(game.coins_left(), 1);
}

/// コストは、コインがオモテのときだけ払う（公式 Q&A のハイパーボール）。
#[test]
fn the_coin_comes_before_the_cost() {
    for face in [Heads, Tails] {
        let card = trainer(CARD.0, TrainerKind::Item, ULTRA_BALL);
        let hand = Side::new().hand([CARD, FIRE, FIRE]);
        let mut game = shaken(card, &[face], hand);
        use_card(&mut game, CARD);
        if face == Heads {
            assert!(matches!(game.waiting().1, DecisionKind::UseCost { .. }));
        } else {
            assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
            assert_eq!(discard(&game), [CARD]);
            // 番の最初に 1 枚引いている。
            assert_eq!(game.ids(OPPONENT, Zone::Hand).len(), 3);
        }
    }
}

/// ウラなら、場のスタジアムはトラッシュせず、続けて別のスタジアムを出せる（公式 Q&A のミアレシティ）。
#[test]
fn a_stadium_in_play_stays_on_tails() {
    let card = trainer(CARD.0, TrainerKind::Stadium, NOT_TESTED);
    let side = Side::new().stadium(FIELD).hand([CARD, OTHER_FIELD]);
    let mut game = shaken(card, &[Tails, Heads], side);
    use_card(&mut game, CARD);
    assert_eq!(game.ids(OPPONENT, Zone::Stadium), [FIELD]);
    use_card(&mut game, OTHER_FIELD);
    assert_eq!(game.ids(OPPONENT, Zone::Stadium), [OTHER_FIELD]);
    assert_eq!(discard(&game), [CARD, FIELD]);
}

/// どうぐと化石もトレーナーズなので、コインを投げる。ポケモンとエネルギーでは投げない。
#[test]
fn tools_and_fossils_need_heads_too() {
    for face in [Heads, Tails] {
        let hand = Side::new().hand([TOOL, FOSSIL, LEAF, FIRE]);
        let mut game = shaken(no_card(), &[face, face], hand);
        let to = game.active(OPPONENT).card();
        attach(&mut game, OPPONENT, FIRE, to);
        let card = game.in_hand(OPPONENT, LEAF);
        game.apply(Choice::PlayBasic { card });
        assert_eq!(game.coins_left(), 2);
        let tool = game.in_hand(OPPONENT, TOOL);
        game.apply(Choice::AttachTool { tool, to });
        let card = game.in_hand(OPPONENT, FOSSIL);
        game.apply(Choice::PlayBasic { card });
        game.decision();
        let used = face == Heads;
        assert_eq!(game.active(OPPONENT).tools().len(), usize::from(used));
        assert_eq!(on_bench(&game, OPPONENT).len(), 1 + usize::from(used));
        assert_eq!(discard(&game).len(), if used { 0 } else { 2 });
        assert_eq!(game.state().check_invariants(), Ok(()));
    }
}
