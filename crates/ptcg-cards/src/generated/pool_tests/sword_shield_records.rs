//! 剣盾期のカードのうち、前の番の記録やコインの結果など、ほかに無い仕組みを使う効果文の、全体の型（#314）。

use super::attaching::special;
use super::*;

const COINS: &str = "コインを2回投げ、オモテの数×70ダメージ。";
const LOST_BLOCK: &str =
    "このポケモンがいるかぎり、相手がとるサイドは、手札には加えず、ロストゾーンに置く。";

/// `player` が番を終える。
fn pass(game: &mut Game) {
    game.end_turn();
    game.decision();
}

fn count(game: &Game, player: PlayerId, zone: Zone) -> usize {
    game.ids(player, zone).len()
}

/// 山札が無くても使え、もどしたカードを引く。別のカードでも番に 1 回だけ（公式 Q&A のナマコブシ）。
#[effect_test(
    "このカードが手札にあるなら、自分の番に1回使える。このカードを山札の下にもどす。その後、自分の山札を1枚引く。この番、すでに別の「ナマコブシなげ」を使っていたなら、この特性は使えない。"
)]
fn a_card_in_hand_returns_to_the_deck_once_a_turn() {
    const TEXT: &str = "このカードが手札にあるなら、自分の番に1回使える。このカードを山札の下にもどす。その後、自分の山札を1枚引く。この番、すでに別の「ナマコブシなげ」を使っていたなら、この特性は使えない。";
    let mut holder = with_ability(TEXT);
    holder.abilities[0].name = "ナマコブシなげ".to_owned();
    let table = |deck: &[CardId]| {
        let you = plain().hand([HOLDER, HOLDER]).deck(deck.iter().copied());
        scenario(holder.clone(), no_card(), you, plain()).build()
    };
    let mut game = table(&[FIRE, GRASS]);
    activate(&mut game);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), sorted(vec![HOLDER, FIRE]));
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
    assert_eq!(ability_offered(&mut game), None);
    pass(&mut game);
    pass(&mut game);
    assert!(ability_offered(&mut game).is_some());

    let mut empty = table(&[]);
    activate(&mut empty);
    main_phase(&mut empty);
    assert_eq!(hand(&empty, YOU), [HOLDER, HOLDER]);
}

/// にげたポケモンだけ。その前の番ににげたなら数えない。
#[effect_test(
    "相手のベンチポケモン1匹に、30ダメージ。前の相手の番に、そのポケモンがバトル場からにげていたなら、このワザのダメージは「120」になる。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn a_pokemon_that_retreated_takes_more_damage() {
    const TEXT: &str = "相手のベンチポケモン1匹に、30ダメージ。前の相手の番に、そのポケモンがバトル場からにげていたなら、このワザのダメージは「120」になる。［ベンチは弱点・抵抗力を計算しない。］";
    let table = || {
        let opponent = Side::new().active(pokemon(EX).energies([FIRE]));
        let opponent = opponent.bench(PLAIN).bench(LEAF);
        let you = Side::new().deck([FIRE; 6]);
        let mut game = holder_game(with_text(None, TEXT), HOLDER.into(), you, opponent);
        pass(&mut game);
        retreat(&mut game, PLAIN);
        pass(&mut game);
        game
    };
    for (target, expected) in [(EX, 12), (LEAF, 3)] {
        let mut game = table();
        game.use_attack(0);
        pick(&mut game, target);
        game.decision();
        let dealt: u16 = on_bench(&game, OPPONENT).iter().sum();
        assert_eq!(dealt, expected);
    }
    let mut late = table();
    pass(&mut late);
    pass(&mut late);
    late.use_attack(0);
    pick(&mut late, EX);
    late.decision();
    assert_eq!(on_bench(&late, OPPONENT).iter().sum::<u16>(), 3);
}

#[effect_test(
    "前の相手の番に、相手のバトルポケモンが、ベンチからバトル場に出ていたなら、120ダメージ追加。"
)]
fn a_pokemon_that_moved_to_the_active_spot_takes_more_damage() {
    const TEXT: &str = "前の相手の番に、相手のバトルポケモンが、ベンチからバトル場に出ていたなら、120ダメージ追加。";
    let holder = with_text(Some((30, Some(DamageMark::Plus))), TEXT);
    for moves in [true, false] {
        let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE]));
        let opponent = opponent.bench(EX);
        let you = Side::new().deck([FIRE; 6]);
        let mut game = holder_game(holder.clone(), HOLDER.into(), you, opponent);
        pass(&mut game);
        if moves {
            retreat(&mut game, EX);
        }
        pass(&mut game);
        hit(&mut game);
        assert_eq!(counters(&game, OPPONENT), if moves { 15 } else { 3 });
    }
}

/// ウラが何回でも 3 枚。どうぐのついていないポケモンのワザでは引かない（公式 Q&A のからぶりほけん）。
#[effect_test(
    "このカードをつけているポケモンがワザを使ったとき、ワザのダメージや効果で自分がコインを投げてウラが出たなら、自分の番の終わりに、自分の山札を3枚引く。"
)]
fn tails_of_the_holders_attack_draw_cards() {
    const TEXT: &str = "このカードをつけているポケモンがワザを使ったとき、ワザのダメージや効果で自分がコインを投げてウラが出たなら、自分の番の終わりに、自分の山札を3枚引く。";
    let card = || trainer(CARD.0, TrainerKind::Tool, TEXT);
    for (coins, holds, drawn) in [
        ([Heads, Heads], true, 0),
        ([Heads, Tails], true, 3),
        ([Tails, Tails], true, 3),
        ([Tails, Tails], false, 0),
    ] {
        let active = pokemon(HOLDER);
        let active = if holds { active.tools([CARD]) } else { active };
        let holder = with_text(Some((70, Some(DamageMark::Times))), COINS);
        let you = Side::new().active(active).deck([FIRE; 6]);
        let table = scenario(holder, card(), you, plain()).coins(coins);
        let mut game = table.build();
        hit(&mut game);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
    }
}

const SMOKE: &str = "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンがきぜつしたことで相手がとるサイドは、手札には加えず、トラッシュする。";

/// 「もくもくスモーク」をつけた、サイドを 2 枚とられる相手のポケモンを、きぜつさせたところ。
fn smoked(bench: CardId) -> Game {
    let card = trainer(CARD.0, TrainerKind::Tool, SMOKE);
    let mut two = named(FIRST, "サイドが2枚のポケモン", 300);
    two.prizes = PrizeCount(2);
    let ex = pokemon(FIRST).tools([CARD]).counters(25);
    let opponent = Side::new().active(ex).bench(PLAIN).bench(bench);
    let more = vec![CardData::Pokemon(two)];
    let mut game = place(more, with_ability(LOST_BLOCK), card, plain(), opponent).build();
    hit(&mut game);
    game
}

/// サイドはとったことになる（公式 Q&A のもくもくスモーク）。
#[effect_test(
    "このカードをつけているポケモンが、相手のポケモンからワザのダメージを受けてきぜつしたとき、そのポケモンがきぜつしたことで相手がとるサイドは、手札には加えず、トラッシュする。"
)]
fn prizes_for_the_holder_are_discarded() {
    let mut game = smoked(LEAF);
    finish_knock_outs(&mut game);
    assert_eq!(count(&game, YOU, Zone::Prizes), 4);
    assert_eq!(discard(&game, YOU), [FIRE, FIRE]);
    assert_eq!(hand(&game, YOU), []);
}

/// サイドをロストゾーンに置く効果とは、とるプレイヤーが 1 枚ごとに選ぶ（公式 Q&A のもくもくスモークとガメノデス）。
#[test]
fn the_taker_chooses_between_discarding_and_the_lost_zone() {
    let mut game = smoked(HOLDER);
    for option in [0, 1] {
        game.take_prize(0);
        assert_eq!(game.decision().player(), YOU);
        game.choose_option(option);
    }
    finish_knock_outs(&mut game);
    assert_eq!(count(&game, YOU, Zone::Prizes), 4);
    assert_eq!(discard(&game, YOU), [FIRE]);
    assert_eq!(count(&game, YOU, Zone::LostZone), 1);
}

const QUAD: &str = "「クワッドストーン」は、1枚または4枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分のバトルポケモンのHPを「10」回復する。 ◆4枚同時に使ったなら、自分のポケモン全員のHPを、すべて回復する。（この効果は、4枚で1回はたらく。）";

fn quad(copies: usize, active: u16, bench: u16) -> Game {
    let mut card = trainer(CARD.0, TrainerKind::Item, QUAD);
    if let CardData::Trainer(card) = &mut card {
        card.name = "クワッドストーン".to_owned();
    }
    let you = Side::new().active(pokemon(PLAIN).counters(active));
    let you = you.bench(pokemon(EX).counters(bench));
    let you = you.hand(vec![CARD; copies]);
    scenario(holder(), card, you, plain()).build()
}

#[effect_test(
    "「クワッドストーン」は、1枚または4枚同時に使え、使った枚数によって効果が変わる。 ◆1枚使ったなら、自分のバトルポケモンのHPを「10」回復する。 ◆4枚同時に使ったなら、自分のポケモン全員のHPを、すべて回復する。（この効果は、4枚で1回はたらく。）"
)]
fn one_or_four_copies_are_played() {
    let together = |game: &Game| Choice::PlayTogether {
        card: game.in_hand(YOU, CARD),
    };
    let mut one = quad(4, 5, 7);
    play(&mut one);
    assert_eq!((counters(&one, YOU), on_bench(&one, YOU)), (4, vec![7]));
    assert_eq!(discard(&one, YOU), [CARD]);
    let choice = together(&one);
    assert!(!one.offers(choice));

    let mut four = quad(4, 5, 7);
    let choice = together(&four);
    four.apply(choice);
    main_phase(&mut four);
    assert_eq!((counters(&four, YOU), on_bench(&four, YOU)), (0, vec![0]));
    assert_eq!(discard(&four, YOU), [CARD; 4]);

    // バトルポケモンにダメージが無ければ、1 枚では使えない。
    let mut bench_only = quad(4, 0, 7);
    let choice = together(&bench_only);
    assert!(bench_only.offers(choice));
    assert!(!playable(&mut bench_only));
}

/// `CARD` を 1 枚で使えるか。
fn playable(game: &mut Game) -> bool {
    let card = game.in_hand(YOU, CARD);
    game.offers(Choice::Play { card })
}

const PEONY: &str = "自分のサイドを3枚まで選び、手札に加える。その後、手札から、加えた枚数ぶんのカードを選び、ウラにしてサイドとして置く。";

fn exchanging(hand: &[CardId]) -> Game {
    let card = trainer(CARD.0, TrainerKind::Supporter, PEONY);
    let you = plain().hand(hand.iter().copied().chain([CARD]));
    let you = you.prizes([WATER, LIGHTNING, PSYCHIC, FIGHTING, DARK, LEAF]);
    place(Vec::new(), holder(), card, you, plain()).build()
}

/// 必ず 1 枚は選び、選び終えるまでオモテは見られない。選んだ順に置く（公式 Q&A のシャクヤ）。
#[effect_test(
    "自分のサイドを3枚まで選び、手札に加える。その後、手札から、加えた枚数ぶんのカードを選び、ウラにしてサイドとして置く。"
)]
fn prizes_are_exchanged_with_cards_in_hand() {
    let mut game = exchanging(&[GRASS, FIRE]);
    let all = count(&game, YOU, Zone::Prizes);
    let taken: Vec<CardId> = [1, 0].map(|slot| game.ids(YOU, Zone::Prizes)[slot]).into();
    play(&mut game);
    assert!(!game.offers(Choice::Done));
    game.take_prize(1);
    assert!(!game.offers(Choice::PrizeSlot(1)));
    assert_eq!(hand(&game, YOU), sorted(vec![GRASS, FIRE]));
    game.take_prize(0);
    game.done();
    game.decision();
    let mut held = vec![GRASS, FIRE];
    held.extend(&taken);
    assert_eq!(hand(&game, YOU), sorted(held));
    must_pick(&mut game, GRASS);
    must_pick(&mut game, taken[0]);
    main_phase(&mut game);
    assert_eq!(hand(&game, YOU), sorted(vec![FIRE, taken[1]]));
    let prizes = game.ids(YOU, Zone::Prizes);
    assert_eq!(prizes.len(), all);
    assert_eq!(prizes[all - 2..], [GRASS, taken[0]]);
    assert_eq!(discard(&game, YOU), [CARD]);
}

/// サイドをとったことにはならないので、サイドをロストゾーンに置く効果は働かない（公式 Q&A のシャクヤ）。
#[test]
fn exchanged_prizes_are_not_taken() {
    let card = trainer(CARD.0, TrainerKind::Supporter, PEONY);
    let opponent = Side::new().active(HOLDER);
    let you = plain().hand([CARD]);
    let mut game = scenario(with_ability(LOST_BLOCK), card, you, opponent).build();
    play(&mut game);
    for slot in 0..3 {
        game.take_prize(slot);
    }
    answer(&mut game, &[FIRE, FIRE, FIRE]);
    main_phase(&mut game);
    assert_eq!(count(&game, YOU, Zone::LostZone), 0);
    assert_eq!(count(&game, YOU, Zone::Prizes), 6);
}

const AURORA: &str = "このカードは、手札からポケモンにつけるとき、自分の手札を1枚トラッシュしなければつけられない。 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。";

fn aurora(card: CardData, hand: &[CardId], opponent: Side) -> Game {
    let more = vec![special(FIRST, "オーロラエネルギー", AURORA)];
    let mut holder = with_text(Some((10, None)), "");
    holder.attacks[0].cost = vec![EnergyType::Water];
    let you = Side::new().active(HOLDER).hand(hand.iter().copied());
    place(more, holder, card, you, opponent).build()
}

/// 手札がこのカード 1 枚だけなら、つけられない（公式 Q&A のオーロラエネルギー）。
#[effect_test(
    "このカードは、手札からポケモンにつけるとき、自分の手札を1枚トラッシュしなければつけられない。 このカードは、ポケモンについているかぎり、すべてのタイプのエネルギー1個ぶんとしてはたらく。"
)]
fn a_card_in_hand_is_discarded_to_attach_the_energy() {
    let attach = |game: &Game| Choice::Attach {
        energy: game.in_hand(YOU, FIRST),
        to: game.active(YOU).card(),
    };
    let mut game = aurora(no_card(), &[FIRST, FIRE, GRASS], plain());
    let choice = attach(&game);
    game.apply(choice);
    assert_eq!(offered(&mut game), [FIRE, GRASS]);
    must_pick(&mut game, GRASS);
    main_phase(&mut game);
    assert_eq!(attached(&game, YOU), [1]);
    assert_eq!(hand(&game, YOU), [FIRE]);
    assert_eq!(discard(&game, YOU), [GRASS]);
    assert_eq!(game.offered_attacks(), [0]);

    let mut alone = aurora(no_card(), &[FIRST], plain());
    let choice = attach(&alone);
    assert!(!alone.offers(choice));
}

/// 効果で手札からつけるときも、トラッシュしなければつけられない（公式 Q&A のオーロラエネルギー）。
#[test]
fn an_effect_that_attaches_from_the_hand_needs_the_cost() {
    const TEXT: &str = "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。その後、自分の手札からエネルギーを1枚選び、バトルポケモンにつける。";
    for (rest, attaches) in [(vec![GRASS], 1), (vec![], 0)] {
        let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE]));
        let card = trainer(CARD.0, TrainerKind::Supporter, TEXT);
        let mut cards = vec![CARD, FIRST];
        cards.extend(&rest);
        let mut game = aurora(card, &cards, opponent);
        play(&mut game);
        while game.waiting().1 != DecisionKind::MainAction {
            let id = offered(&mut game);
            let id = if id.contains(&FIRST) { FIRST } else { id[0] };
            pick(&mut game, id);
        }
        assert_eq!(attached(&game, YOU), [attaches]);
        let left = if attaches == 1 { vec![] } else { vec![FIRST] };
        assert_eq!(hand(&game, YOU), left);
        let mut discarded = rest;
        discarded.push(CARD);
        assert_eq!(discard(&game, YOU), sorted(discarded));
    }
}

const SHIELD: &str = "このポケモンがいるかぎり、このカードの持ち主とその手札は、相手が手札からサポートを出して使ったとき、その効果を受けない。";

/// 自分が `text` のサポートを使う。相手の場には、相手のサポートの効果を受けない特性がある。
fn shielded(text: &str, you: Side, opponent: Side, coins: &[CoinFace]) -> Game {
    let card = trainer(CARD.0, TrainerKind::Supporter, text);
    let you = you.hand([CARD, GRASS]).deck([FIRE; 10]);
    let table = scenario(with_ability(SHIELD), card, you, opponent.bench(HOLDER));
    let mut game = table.coins(coins.iter().copied()).build();
    play(&mut game);
    game
}

/// 使った側だけが処理する（公式 Q&A のミロカロス「しずくのまもり」とマリィ）。
#[effect_test(
    "このポケモンがいるかぎり、このカードの持ち主とその手札は、相手が手札からサポートを出して使ったとき、その効果を受けない。"
)]
fn a_player_ignores_the_opponents_supporters() {
    const MARNIE: &str = "おたがいのプレイヤーは、それぞれ自分の手札をすべてウラにして切り、山札の下にもどす。その後、自分は5枚、相手は4枚、山札を引く。";
    let game = shielded(MARNIE, plain(), plain().hand([LEAF]), &[]);
    assert_eq!(count(&game, YOU, Zone::Hand), 5);
    assert_eq!(hand(&game, OPPONENT), [LEAF]);
}

/// 手札は見えず、手札の効果も働かない（公式 Q&A のミロカロスとネルケ、オルティガ）。
#[test]
fn the_shielded_hand_is_not_seen() {
    const NELKE: &str = "相手の手札を見て、その中にあるサポートの枚数×2枚ぶん、自分の山札を引く。";
    const ORTEGA: &str = "相手の手札を見て、その中から好きなカードを1枚選び、相手の山札の下にもどす。その後、相手はのぞむなら、山札を1枚引く。";
    for text in [NELKE, ORTEGA] {
        let mut game = shielded(text, plain(), plain().hand([CARD]), &[]);
        main_phase(&mut game);
        assert_eq!(hand(&game, YOU), [GRASS]);
        assert_eq!(hand(&game, OPPONENT), [CARD]);
        let card = game.state().zones(OPPONENT).hand()[0];
        assert!(!game.state().card(card).unwrap().is_known_by(YOU));
    }
}

/// 相手がジャンケンをしたり答えたりする効果も受けない（公式 Q&A のミロカロスとダンペイ、カツラのクイズショー）。
#[test]
fn the_shielded_player_does_not_answer() {
    const RAIHAN: &str =
        "自分の山札を2枚引く。相手プレイヤーとジャンケンをし、自分が勝ったなら、さらに2枚引く。";
    const QUIZ: &str = "自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。相手はそのポケモンのHPを答える。ウラにしたポケモンをオモテにして、正解なら、相手は山札を4枚引く。不正解なら、自分は山札を4枚引く。その後、置いたカードを自分の手札にもどす。";
    let mut game = shielded(RAIHAN, plain(), plain(), &[]);
    main_phase(&mut game);
    assert_eq!(count(&game, YOU, Zone::Hand), 3);

    let mut quiz = shielded(QUIZ, plain().hand([LEAF]), plain(), &[]);
    answer(&mut quiz, &[LEAF]);
    main_phase(&mut quiz);
    assert_eq!(hand(&quiz, YOU), sorted(vec![GRASS, LEAF]));
    assert_eq!(hand(&quiz, OPPONENT), []);
}

/// ポケモンが受ける効果は防がない（公式 Q&A のミロカロスとエール団のしたっぱ、セイボリー）。
#[test]
fn pokemon_of_the_shielded_player_are_affected() {
    const YELL: &str = "相手の場のポケモンについているエネルギーを1個選び、相手の手札にもどす。";
    const AVERY: &str = "自分の山札を3枚引く。その後、相手は相手自身のベンチポケモンが3匹になるまで、ポケモンをトラッシュする。";
    let opponent = Side::new().active(pokemon(PLAIN).energies([FIRE]));
    let mut game = shielded(YELL, plain(), opponent, &[]);
    answer(&mut game, &[FIRE]);
    assert_eq!(hand(&game, OPPONENT), [FIRE]);

    let mut benched = shielded(AVERY, plain(), full_bench(), &[]);
    main_phase(&mut benched);
    assert_eq!(count(&benched, YOU, Zone::Hand), 4);
    assert_eq!(on_bench(&benched, OPPONENT).len(), 5);
}

/// 特性のポケモンを足すと、ベンチが 5 匹になる。
fn full_bench() -> Side {
    (0..4).fold(plain(), |side, _| side.bench(LEAF))
}

const HOLD: &str = "このワザを受けたポケモンは、ワザを使うためのエネルギーが無色エネルギー2個ぶん多くなり、にげられない。この効果は、この「オトスパス」がバトル場をはなれるまで続き、重ならない。";

/// `name` のポケモンが、相手に `HOLD` のワザを `times` 回使い、相手の番になったところ。
fn held(name: &str, times: u32, energies: usize) -> Game {
    let mut octopus = with_text(None, HOLD);
    let more = vec![named_card(FIRST, "オトスパス")];
    octopus.name = name.to_owned();
    let you = Side::new().active(pokemon(HOLDER).energies([FIRE]));
    let you = you.bench(PLAIN).deck([FIRE; 6]);
    let active = pokemon(PLAIN).energies(vec![FIRE; energies]);
    let opponent = Side::new().active(active).bench(LEAF);
    let mut game = place(more, octopus, no_card(), you, opponent).build();
    for turn in 0..times {
        if turn > 0 {
            pass(&mut game);
        }
        hit(&mut game);
    }
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game
}

/// 使ったポケモンがバトル場にいるあいだ続き、重ならない。ほかの名前のポケモンが使っても働かない（公式 Q&A の
/// オトスパス）。
#[effect_test(
    "このワザを受けたポケモンは、ワザを使うためのエネルギーが無色エネルギー2個ぶん多くなり、にげられない。この効果は、この「オトスパス」がバトル場をはなれるまで続き、重ならない。"
)]
fn a_held_pokemon_stays_until_the_user_leaves_the_active_spot() {
    for (times, energies, attacks) in [(1, 1, false), (1, 2, true), (2, 2, true)] {
        let mut game = held("オトスパス", times, energies);
        assert_eq!(!game.offered_attacks().is_empty(), attacks);
        assert!(!game.offers(Choice::Retreat));
    }
    let mut game = held("オトスパス", 1, 1);
    pass(&mut game);
    retreat(&mut game, PLAIN);
    pass(&mut game);
    assert!(!game.offered_attacks().is_empty());
    assert!(game.offers(Choice::Retreat));

    let mut other = held("ほかのポケモン", 1, 1);
    assert!(!other.offered_attacks().is_empty());
    assert!(other.offers(Choice::Retreat));
}

/// 投げなおしたら、あとの結果で決める（公式 Q&A のからぶりほけんとルミナスメイズの森）。
#[test]
fn only_the_final_coins_count_as_tails() {
    const MISS: &str = "このカードをつけているポケモンがワザを使ったとき、ワザのダメージや効果で自分がコインを投げてウラが出たなら、自分の番の終わりに、自分の山札を3枚引く。";
    const WOODS: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分のポケモンのワザでコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。";
    for (again, drawn) in [(Choice::No, 3), (Choice::Yes, 0)] {
        let user = with_text(Some((70, Some(DamageMark::Times))), COINS);
        let more = vec![trainer(FIRST.0, TrainerKind::Stadium, WOODS)];
        let you = Side::new().active(pokemon(HOLDER).tools([CARD]));
        let you = you.deck([FIRE; 7]).stadium(FIRST);
        let card = trainer(CARD.0, TrainerKind::Tool, MISS);
        let table = place(more, user, card, you, plain());
        let mut game = table.coins([Heads, Tails, Heads, Heads]).build();
        hit(&mut game);
        game.apply(again);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(count(&game, YOU, Zone::Hand), drawn);
    }
}
