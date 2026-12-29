//! 1 枚のために足した仕組み（#226）。

use ptcg_engine::{EffectPeriod, EffectPrompt, TriggerTiming};

use super::rulings::mist;
use super::*;

/// `cards` と `card` を使う場面。
fn game_with(cards: Vec<CardData>, card: CardData, you: Side, opponent: Side) -> Game {
    place(cards, holder(), card, you, opponent).build()
}

// --- 使った番の終わりに働く効果 ---

const DRAW_THEN_LOSE: &str = "自分の山札を4枚引く。このカードを使った番の終わりに、自分の手札が5枚以上あるなら、自分の手札をすべてトラッシュする。";

/// `hand` 枚の草エネルギーと、4 枚引くサポートを持つ場面。
fn drawing(hand: usize, you: Side, cards: Vec<CardData>) -> Game {
    let card = trainer(CARD.0, TrainerKind::Supporter, DRAW_THEN_LOSE);
    let you = you.hand([CARD]).hand(vec![GRASS; hand]).deck([FIRE; 6]);
    game_with(cards, card, you, plain())
}

#[effect_test(
    "自分の山札を4枚引く。このカードを使った番の終わりに、自分の手札が5枚以上あるなら、自分の手札をすべてトラッシュする。"
)]
fn a_large_hand_is_lost_at_the_end_of_the_turn() {
    for (hand, left) in [(0, 4), (1, 0)] {
        let mut game = drawing(hand, plain(), Vec::new());
        play(&mut game);
        main_phase(&mut game);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), hand + 4);
        let listeners = game.state().observe(OPPONENT);
        let listener = &listeners.player(YOU).listeners()[0];
        assert_eq!(listener.period(), EffectPeriod::DuringTurn(3));
        game.end_turn();
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), left);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), 1 + hand + 4 - left);
        assert!(game.state().observe(YOU).player(YOU).listeners().is_empty());
    }
}

/// 番の終わりに働くほかの効果との順番は、自分が選ぶ（公式 Q&A）。
#[test]
fn the_order_with_another_effect_at_the_end_of_the_turn_is_chosen() {
    const TEXT: &str = "自分の番の終わりに、このカードをつけているポケモンがバトル場にいるなら、自分のトラッシュから基本エネルギーを1枚選び、そのポケモンにつけてよい。";
    for (first, attached) in [(CARD, true), (FIRST, false)] {
        let tool = trainer(FIRST.0, TrainerKind::Tool, TEXT);
        let you = Side::new().active(pokemon(PLAIN).tools([FIRST]));
        let mut game = drawing(1, you, vec![tool]);
        play(&mut game);
        game.end_turn();
        let timing = TriggerTiming::EndOfTurn;
        assert_eq!(game.waiting(), (YOU, DecisionKind::TriggerOrder { timing }));
        pick(&mut game, first);
        if attached {
            pick(&mut game, FIRE);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.active(YOU).energies().len(), usize::from(attached));
        assert!(game.ids(YOU, Zone::Hand).is_empty());
    }
}

// --- トレーナーズの効果を使うワザ ---

const BORROW: &str = "自分の山札を上から1枚トラッシュし、そのカードがサポートなら、その効果を、このワザの効果として使う。";
const GUST: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";

/// 山札の上に、`text` の `kind` がある場面。
fn borrowing(kind: TrainerKind, text: &str, you: Side, opponent: Side) -> Game {
    let you = you
        .active(HOLDER)
        .deck([CARD, FIRE, FIRE, FIRE, FIRE, FIRE]);
    let user = with_text(None, BORROW);
    place(
        vec![mist()],
        user,
        trainer(CARD.0, kind, text),
        you,
        opponent,
    )
    .build()
}

#[effect_test(
    "自分の山札を上から1枚トラッシュし、そのカードがサポートなら、その効果を、このワザの効果として使う。"
)]
fn a_supporter_from_the_deck_is_used_by_an_attack() {
    for (kind, hand) in [(TrainerKind::Supporter, 4), (TrainerKind::Item, 0)] {
        let mut game = borrowing(kind, DRAW_THEN_LOSE, Side::new(), plain());
        hit(&mut game);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), hand);
        assert_eq!(game.ids(YOU, Zone::Discard), [CARD]);
    }
    // 番の終わりの効果も働く。手札は 1 枚と、引いた 4 枚。
    let you = Side::new().hand([GRASS]);
    let mut game = borrowing(TrainerKind::Supporter, DRAW_THEN_LOSE, you, plain());
    hit(&mut game);
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 手札から使うときと同じく、コストを払えなければ使えない（公式 Q&A のメロコ）。
#[test]
fn a_borrowed_supporter_needs_its_cost() {
    const TEXT: &str = "このカードは、自分の手札を1枚トラッシュしなければ使えない。相手のベンチポケモンの数ぶん、自分の山札を引く。";
    for paid in [true, false] {
        let hand: &[CardId] = if paid { &[GRASS] } else { &[] };
        let you = Side::new().hand(hand.iter().copied());
        let opponent = plain().bench(PLAIN).bench(PLAIN);
        let mut game = borrowing(TrainerKind::Supporter, TEXT, you, opponent);
        hit(&mut game);
        if paid {
            must_pick(&mut game, GRASS);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let (hand, discard): (&[CardId], &[CardId]) = if paid {
            (&[FIRE, FIRE], &[CARD, GRASS])
        } else {
            (&[], &[CARD])
        };
        assert_eq!(game.ids(YOU, Zone::Hand), hand);
        assert_eq!(game.ids(YOU, Zone::Discard), discard);
    }
}

/// 手札の枚数の条件は、使うカードを除いて数える。トラッシュしたカードは手札に無いので、ほかの手札だけで決まる。
#[test]
fn a_borrowed_supporter_is_not_counted_in_the_hand() {
    const ONLY: &str = "このカードは、自分の手札がこのカード1枚だけのときにしか使えない。自分の山札から好きなカードを2枚まで選び、手札に加える。そして山札を切る。";
    const TWO: &str = "自分の手札を2枚選び、好きな順番に入れ替えて、山札の下にもどす。その後、山札を4枚引く。（自分の手札を2枚もどせないなら、このカードは使えない。）";
    for (text, hand, usable) in [
        (ONLY, 0, true),
        (ONLY, 1, false),
        (TWO, 1, false),
        (TWO, 2, true),
    ] {
        let you = Side::new().hand(vec![GRASS; hand]);
        let mut game = borrowing(TrainerKind::Supporter, text, you, plain());
        hit(&mut game);
        assert_eq!(game.waiting().0 == YOU, usable, "手札 {hand} 枚の {text}");
    }
}

/// ワザの効果なので、「ワザの効果を受けない」ポケモンは入れ替わらない（公式 Q&A の「ミストエネルギー」）。
#[test]
fn a_borrowed_supporter_is_an_effect_of_the_attack() {
    for energy in [FIRST, FIRE] {
        let opponent = plain().bench(pokemon(EX).energies([energy]));
        let mut game = borrowing(TrainerKind::Supporter, GUST, Side::new(), opponent);
        hit(&mut game);
        pick(&mut game, EX);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let front = if energy == FIRST { PLAIN } else { EX };
        assert_eq!(game.id_of(game.active(OPPONENT).card()), front);
    }
}

// --- 2 枚までつけられる「ポケモンのどうぐ」 ---

const ADAPTER: &str = "このポケモンがいるかぎり、名前に「ロトム」とつく自分のポケモン全員は、それぞれ「ポケモンのどうぐ」を2枚までつけられる。（この特性がなくなったとき、多くついている「ポケモンのどうぐ」をトラッシュする。）";

/// [`HOLDER`] が「マルチアダプタ」を持つ `name` で、[`SECOND`] が「ロトム」、[`CARD`] がどうぐの場面。
fn adapting(name: &str, you: Side, opponent: Side) -> Game {
    let mut user = with_ability(ADAPTER);
    name.clone_into(&mut user.name);
    user.hp = Hp(10);
    let more = vec![CardData::Pokemon(named(SECOND, "ヒートロトム", 300))];
    place(more, user, no_tool(), you, opponent).build()
}

/// 効果を試さないどうぐ。
fn no_tool() -> CardData {
    trainer(CARD.0, TrainerKind::Tool, NOT_TESTED)
}

/// `you` の手札のどうぐをつけられるポケモン。
fn can_hold(game: &mut Game) -> Vec<CardId> {
    let choices = game.decision().choices().to_vec();
    let targets = choices.into_iter().filter_map(|choice| {
        let Choice::AttachTool { to, .. } = choice else {
            return None;
        };
        Some(game.id_of(to))
    });
    sorted(targets.collect())
}

/// 2 匹いても 2 枚まで（公式 Q&A）。
#[effect_test(
    "このポケモンがいるかぎり、名前に「ロトム」とつく自分のポケモン全員は、それぞれ「ポケモンのどうぐ」を2枚までつけられる。（この特性がなくなったとき、多くついている「ポケモンのどうぐ」をトラッシュする。）"
)]
fn rotoms_hold_two_tools() {
    let tools = |count| vec![TOOL; count];
    let you = Side::new()
        .active(pokemon(HOLDER).tools(tools(1)))
        .bench(pokemon(HOLDER).tools(tools(2)))
        .bench(SECOND)
        .bench(pokemon(PLAIN).tools(tools(1)))
        .hand([CARD]);
    let mut game = adapting("ロトムex", you, plain());
    assert_eq!(can_hold(&mut game), [HOLDER, SECOND]);
    // 名前に「ロトム」とつかなければ、自分もふくめて 1 枚まで。
    let you = Side::new()
        .active(pokemon(HOLDER).tools(tools(1)))
        .bench(pokemon(SECOND).tools(tools(1)))
        .bench(PLAIN)
        .hand([CARD]);
    let mut game = adapting("べつのポケモン", you, plain());
    assert_eq!(can_hold(&mut game), [PLAIN, SECOND]);
}

/// 特性を持つポケモンがいなくなったら、多いぶんのどうぐを、持ち主が選んでトラッシュする。
#[test]
fn extra_tools_are_discarded_when_the_ability_is_gone() {
    let two = |id| pokemon(id).tools([TOOL, CARD]);
    let you = Side::new()
        .active(two(HOLDER))
        .bench(two(SECOND))
        .bench(PLAIN)
        .deck([GRASS; 3]);
    let mut game = adapting("ロトムex", you, plain());
    game.end_turn();
    game.use_attack(0);
    let kind = DecisionKind::TrimTools { count: 1 };
    assert_eq!(game.waiting(), (YOU, kind));
    let benched = game.bench(YOU, 0).tools().to_vec();
    assert_eq!(offered(&mut game), [CARD, TOOL]);
    game.choose(benched[0]);
    finish_knock_outs(&mut game);
    main_phase(&mut game);
    assert_eq!(game.active(YOU).tools(), &benched[1..]);
}

// --- 決まったスタジアムをトラッシュして出すスタジアム ---

const ANGE: &str = "このカードは、場に出ている「プリズムタワー」をトラッシュしなければ場に出せず、「プリズムタワー」を出した番でも場に出せる。おたがいの場の「メガフラエッテex」全員は、それぞれ最大HPが「+150」される。";

/// [`FIRST`] が「プリズムタワー」、[`SECOND`] が HP 100 の「メガフラエッテex」、[`CARD`] が [`ANGE`] の場面。
fn tower(you: Side, opponent: Side) -> Game {
    let stadium = |id: CardId, name: &str, text| {
        let mut card = trainer(id.0, TrainerKind::Stadium, text);
        if let CardData::Trainer(card) = &mut card {
            name.clone_into(&mut card.name);
        }
        card
    };
    let mega = CardData::Pokemon(named(SECOND, "メガフラエッテex", 100));
    let more = vec![stadium(FIRST, "プリズムタワー", NOT_TESTED), mega];
    let card = stadium(CARD, "アンジュフラエッテ", ANGE);
    game_with(more, card, you, opponent)
}

fn may_play(game: &mut Game, id: CardId) -> bool {
    let card = game.in_hand(YOU, id);
    game.offers(Choice::Play { card })
}

/// 「プリズムタワー」を出した番でも、相手が出した「プリズムタワー」でも出せる（公式 Q&A）。
#[effect_test(
    "このカードは、場に出ている「プリズムタワー」をトラッシュしなければ場に出せず、「プリズムタワー」を出した番でも場に出せる。おたがいの場の「メガフラエッテex」全員は、それぞれ最大HPが「+150」される。"
)]
fn a_stadium_takes_the_place_of_a_named_one() {
    let side = || Side::new().active(pokemon(SECOND).counters(9));
    let mut game = tower(side().hand([FIRST, CARD, OTHER_FIELD]), side());
    assert!(!may_play(&mut game, CARD));
    game.play(FIRST);
    assert!(!may_play(&mut game, OTHER_FIELD));
    game.play(CARD);
    main_phase(&mut game);
    assert_eq!(game.ids(YOU, Zone::Discard), [FIRST]);
    assert_eq!(
        game.state()
            .zones(YOU)
            .stadium()
            .map(|card| game.id_of(card)),
        Some(CARD)
    );
    // 出したあとは、番に 1 枚の決まりのまま。
    assert!(!may_play(&mut game, OTHER_FIELD));
    // 最大 HP が 250 になり、ワザのダメージを受けてもきぜつしない。
    game.use_attack(0);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));

    let mut game = tower(side().hand([CARD]), side().stadium(FIRST));
    game.play(CARD);
    main_phase(&mut game);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [FIRST]);
    let mut game = tower(side().hand([CARD]), side().stadium(OTHER_FIELD));
    assert!(!may_play(&mut game, CARD));
}

/// 場を離れて最大 HP がもとにもどれば、きぜつする（公式 Q&A）。
#[test]
fn leaving_the_field_ends_the_larger_hp() {
    let side = |counters| {
        Side::new()
            .active(pokemon(SECOND).counters(counters))
            .bench(PLAIN)
    };
    let you = side(0).hand([OTHER_FIELD]);
    let mut game = tower(you, side(10).stadium(CARD));
    game.play(OTHER_FIELD);
    assert!(matches!(
        game.waiting(),
        (YOU, DecisionKind::TakePrize { .. })
    ));
}

// --- 2 枚同時に使うグッズ ---

const CHANGE: &str = "「変化の書」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。）\n自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。";

/// 手札に `copies` 枚の「変化の書」がある場面。
fn changing(copies: usize, cards: Vec<CardData>, you: Side) -> Game {
    let card = trainer(CARD.0, TrainerKind::Item, CHANGE);
    let you = you.hand(vec![CARD; copies]).deck([FIRE; 3]);
    game_with(cards, card, you, plain())
}

#[effect_test(
    "「変化の書」は、2枚同時にしか使えない。（効果は、2枚で1回はたらく。）自分のトラッシュからたねポケモンを1枚選び、自分の場のたねポケモン1匹と入れ替える（ついているカード・ダメカン・特殊状態・効果などは、すべて引きつぐ）。入れ替えたポケモンはトラッシュする。"
)]
fn two_copies_change_a_basic_pokemon() {
    for (copies, playable) in [(1, false), (2, true), (3, true)] {
        let active = pokemon(PLAIN).energies([GRASS]).counters(3);
        let active = active.condition(SpecialCondition::Poisoned);
        let you = Side::new().active(active).discard([EX]);
        let mut game = changing(copies, Vec::new(), you);
        assert_eq!(may_play(&mut game, CARD), playable);
        if !playable {
            continue;
        }
        play(&mut game);
        pick(&mut game, EX);
        pick(&mut game, PLAIN);
        main_phase(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), EX);
        assert_eq!((attached(&game, YOU), counters(&game, YOU)), (vec![1], 3));
        let conditions = game.active(YOU).conditions();
        assert!(conditions.has(SpecialCondition::Poisoned));
        assert_eq!(game.ids(YOU, Zone::Hand).len(), copies - 2);
        let mut discard = game.ids(YOU, Zone::Discard);
        discard.sort_unstable();
        let mut used = vec![PLAIN, CARD, CARD];
        used.sort_unstable();
        assert_eq!(discard, used);
    }
}

/// 特性を使った状態を引きつぐ。同じ名前の特性は使えず、別の名前の特性は使える（公式 Q&A）。
#[test]
fn the_used_ability_is_inherited() {
    let drawer = |id: CardId, name: &str| {
        let mut card = named(id, "ひくポケモン", 300);
        card.abilities
            .push(ability("自分の番に1回使える。自分の山札を1枚引く。"));
        name.clone_into(&mut card.abilities[0].name);
        CardData::Pokemon(card)
    };
    for (name, usable) in [("おなじ", false), ("べつの", true)] {
        let cards = vec![drawer(FIRST, "おなじ"), drawer(SECOND, name)];
        let you = Side::new().active(FIRST).discard([SECOND]);
        let mut game = changing(2, cards, you);
        let ability = ability_offered(&mut game).unwrap();
        game.apply(ability);
        play(&mut game);
        pick(&mut game, SECOND);
        pick(&mut game, FIRST);
        main_phase(&mut game);
        assert_eq!(game.id_of(game.active(YOU).card()), SECOND);
        assert_eq!(ability_offered(&mut game).is_some(), usable);
    }
}

/// ダメカンを引きついで残り HP がなくなれば、きぜつする。前の番からいたポケモンは、進化できる（公式 Q&A）。
#[test]
fn the_new_pokemon_takes_the_place_of_the_old_one() {
    let small = CardData::Pokemon(named(FIRST, "ちいさいポケモン", 30));
    let grown = CardData::Pokemon(evolution(
        SECOND,
        "そだったポケモン",
        Stage::Stage1,
        "ちいさいポケモン",
    ));
    for (damage, survives) in [(2, true), (3, false)] {
        let active = pokemon(PLAIN).counters(damage);
        let you = Side::new().active(active).bench(LEAF).discard([FIRST]);
        let you = you.hand([SECOND]);
        let mut game = changing(2, vec![small.clone(), grown.clone()], you);
        game.play(CARD);
        pick(&mut game, FIRST);
        pick(&mut game, PLAIN);
        if survives {
            main_phase(&mut game);
            let card = game.in_hand(YOU, SECOND);
            let target = game.active(YOU).card();
            assert!(game.offers(Choice::Evolve { card, target }));
        } else {
            let (player, kind) = game.waiting();
            assert_eq!(player, OPPONENT);
            assert!(matches!(kind, DecisionKind::TakePrize { .. }));
        }
    }
}

/// 使う前のコインは 1 回だけ投げ（公式 Q&A）、ウラなら 2 枚ともトラッシュする。
#[test]
fn one_coin_decides_both_copies() {
    const COINS: &str = "次の相手の番、相手は手札からトレーナーズを出して使うたび、使う前にコインを1回投げる。ウラなら、そのカードは使ったことにならず、トラッシュする。";
    for (face, active) in [(CoinFace::Heads, EX), (CoinFace::Tails, PLAIN)] {
        let you = Side::new().active(HOLDER).deck([FIRE; 3]);
        let opponent = Side::new().active(PLAIN).discard([EX]);
        let opponent = opponent.hand([CARD, CARD]).deck([FIRE; 3]);
        let card = trainer(CARD.0, TrainerKind::Item, CHANGE);
        let scene = place(Vec::new(), with_text(None, COINS), card, you, opponent);
        let mut game = scene.coins([face]).build();
        game.use_attack(0);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let card = game.in_hand(OPPONENT, CARD);
        game.apply(Choice::Play { card });
        while game.waiting() != (OPPONENT, DecisionKind::MainAction) {
            let choice = game.decision().choices()[0];
            game.apply(choice);
        }
        assert_eq!(game.id_of(game.active(OPPONENT).card()), active);
        let used = game.ids(OPPONENT, Zone::Discard);
        assert_eq!(used.iter().filter(|&&id| id == CARD).count(), 2);
    }
}

// --- 山札からトラッシュされたときに働く特性 ---

const BURST: &str = "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュされたとき、相手の山札を上から8枚トラッシュする。";

/// [`FIRST`] が [`BURST`] を持つポケモンで、`text` のワザを使うポケモンがバトル場にいる場面。
fn bursting(text: &str, own: Vec<CardId>, theirs: Vec<CardId>) -> Game {
    let mut burr = named(FIRST, "はじけるポケモン", 300);
    burr.abilities.push(ability(BURST));
    let you = Side::new().active(HOLDER).deck(own);
    let user = with_text(None, text);
    let opponent = Side::new().active(PLAIN).deck(theirs);
    place(
        vec![CardData::Pokemon(burr)],
        user,
        no_card(),
        you,
        opponent,
    )
    .build()
}

#[effect_test(
    "相手の番に、このカードが相手のワザ・特性・グッズ・サポートの効果で山札からトラッシュされたとき、相手の山札を上から8枚トラッシュする。"
)]
fn a_pokemon_discarded_from_the_deck_strikes_back() {
    const MILL: &str = "相手の山札を上から3枚トラッシュする。";
    let mut game = bursting(
        MILL,
        vec![FIRE; 20],
        vec![GRASS, FIRST, GRASS, GRASS, GRASS],
    );
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 12);
    // 2 枚とも働く。順番は、番のプレイヤーが決める。
    let mut game = bursting(
        MILL,
        vec![FIRE; 20],
        vec![FIRST, FIRST, GRASS, GRASS, GRASS],
    );
    hit(&mut game);
    let timing = TriggerTiming::OnDiscardedFromDeck;
    assert_eq!(game.waiting(), (YOU, DecisionKind::TriggerOrder { timing }));
    let first = game.decision().choices()[0];
    game.apply(first);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 4);
}

/// 自分の効果でトラッシュしたときは働かない（公式 Q&A）。
#[test]
fn an_effect_of_its_own_side_does_not_count() {
    let own = vec![FIRST, FIRE, FIRE];
    let mut game = bursting(
        "自分の山札を上から2枚トラッシュする。",
        own,
        vec![GRASS; 20],
    );
    let deck = game.ids(OPPONENT, Zone::Deck).len();
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 1);
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), deck - 1);
}

/// 働いた特性で相手の「はじけるポケモン」がトラッシュされても、相手の番ではないので続けては働かない。
#[test]
fn it_does_not_answer_another_one() {
    let mill = "相手の山札を上から3枚トラッシュする。";
    let own = [vec![FIRST], vec![FIRE; 9]].concat();
    let mut game = bursting(mill, own, [vec![FIRST], vec![GRASS; 19]].concat());
    let deck = game.ids(OPPONENT, Zone::Deck).len();
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 2);
    assert_eq!(game.ids(OPPONENT, Zone::Deck).len(), deck - 4);
}

// --- ワザのコインを投げなおすどうぐ ---

const RETRY: &str = "自分の番ごとに1回、このカードをつけている無色ポケモンのワザで自分がコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。";

/// `energy_type` のポケモンが [`RETRY`] のどうぐをつけ、`text` のワザを使う場面。
fn retrying(energy_type: EnergyType, text: &str, coins: &[CoinFace]) -> Game {
    let mut user = with_text(Some((10, Some(DamageMark::Plus))), text);
    user.pokemon_type = energy_type;
    let you = Side::new().active(pokemon(HOLDER).tools([CARD]));
    let card = trainer(CARD.0, TrainerKind::Tool, RETRY);
    let scene = place(Vec::new(), user, card, you.deck([FIRE; 3]), plain());
    scene.coins(coins.iter().copied()).build()
}

/// 投げた結果を見てから選び、投げなおすときは、はじめから投げる（公式 Q&A）。1 枚では、番に 1 回だけ。
#[effect_test(
    "自分の番ごとに1回、このカードをつけている無色ポケモンのワザで自分がコインを投げたとき、そのコインの結果をすべてなくし、はじめからコインを投げなおしてよい。"
)]
fn the_coins_of_an_attack_are_flipped_again() {
    const UNTIL: &str = "ウラが出るまでコインを投げ、オモテの数×50ダメージ追加。";
    for (again, dealt) in [(Choice::No, 6), (Choice::Yes, 11)] {
        let coins = [Heads, Tails, Heads, Heads, Tails];
        let mut game = retrying(EnergyType::Colorless, UNTIL, &coins);
        let tool = game.active(YOU).tools()[0];
        hit(&mut game);
        let prompt = EffectPrompt::Reflip { heads: 1, tails: 1 };
        let kind = DecisionKind::EffectChoice {
            source: tool,
            prompt,
        };
        assert_eq!(game.waiting(), (YOU, kind));
        game.apply(again);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(counters(&game, OPPONENT), dealt);
        assert_eq!(game.coins_left(), if again == Choice::Yes { 0 } else { 3 });
    }
}

/// 無色ポケモンでなければ投げなおせない。
#[test]
fn only_a_colorless_pokemon_flips_again() {
    const ONCE: &str = "コインを1回投げオモテなら、20ダメージ追加。";
    let mut game = retrying(EnergyType::Fire, ONCE, &[Tails]);
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&game, OPPONENT), 1);
}

/// 投げなおせるのは自分が投げたコインだけで、相手が投げたコインは投げなおせない（効果文）。
#[test]
fn coins_of_the_opponent_are_not_flipped_again() {
    const TEXT: &str = "相手は相手自身のベンチポケモンの数ぶんコインを投げる。相手のバトルポケモンに、ウラの数×80ダメージ。このワザのダメージは弱点・抵抗力を計算しない。";
    let mut user = with_text(Some((80, Some(DamageMark::Times))), TEXT);
    user.pokemon_type = EnergyType::Colorless;
    let you = Side::new().active(pokemon(HOLDER).tools([CARD]));
    let card = trainer(CARD.0, TrainerKind::Tool, RETRY);
    let scene = place(Vec::new(), user, card, you, plain().bench(LEAF));
    let mut game = scene.coins([Tails]).build();
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&game, OPPONENT), 8);
}

/// こんらんのコインは、ワザで投げるコインではない（公式 Q&A）。
#[test]
fn the_coin_of_confusion_is_not_flipped_again() {
    const ONCE: &str = "コインを1回投げオモテなら、20ダメージ追加。";
    let mut user = with_text(Some((10, Some(DamageMark::Plus))), ONCE);
    user.pokemon_type = EnergyType::Colorless;
    let active = pokemon(HOLDER).tools([CARD]);
    let active = active.condition(SpecialCondition::Confused);
    let card = trainer(CARD.0, TrainerKind::Tool, RETRY);
    let you = Side::new().active(active).deck([FIRE; 3]);
    let scene = place(Vec::new(), user, card, you, plain());
    let mut game = scene.coins([Tails]).build();
    hit(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&game, OPPONENT), 0);
}

// --- ウラになっているサイドを見る、オモテにする ---

const PEEK: &str =
    "ウラになっている相手のサイドを1枚選び、そのカードのオモテを見て、もとにもどす。";
const MEDDLE: &str = "ウラになっている相手のサイド1枚と、相手の手札からオモテを見ないで1枚選び、それぞれオモテを見る。のぞむなら、選んだカードを相手に入れ替えさせる。（対戦が終わるまで、そのサイドはオモテのまま。）";
/// 場面の残りの 6 枚は、炎エネルギー。
const PRIZES: [CardId; 3] = [GRASS, CARD, GRASS];

fn prizes_seen(game: &Game, viewer: PlayerId, owner: PlayerId) -> (Vec<(u32, CardId)>, Vec<u32>) {
    let seen = game.state().observe(viewer);
    let prizes = seen.player(owner).prizes();
    let places = prizes.positions().iter();
    let places = places.map(|place| (place.from_top(), place.card().id()));
    (places.collect(), prizes.face_up().to_vec())
}

fn slots(game: &mut Game) -> Vec<Choice> {
    game.decision().choices().to_vec()
}

/// 見たカードと位置は、見た側だけが知る（公式 Q&A）。
#[effect_test("ウラになっている相手のサイドを1枚選び、そのカードのオモテを見て、もとにもどす。")]
fn a_prize_is_looked_at_in_secret() {
    let user = with_text(None, PEEK);
    let you = Side::new().active(HOLDER).deck([FIRE; 3]);
    let opponent = Side::new().active(PLAIN).prizes(PRIZES);
    let card = trainer(CARD.0, TrainerKind::Item, MEDDLE);
    let mut game = place(Vec::new(), user, card, you, opponent).build();
    hit(&mut game);
    let prompt = EffectPrompt::Prize { player: OPPONENT };
    let source = game.active(YOU).card();
    let kind = DecisionKind::EffectChoice { source, prompt };
    assert_eq!(game.waiting(), (YOU, kind));
    let all: Vec<Choice> = (0..9).map(Choice::PrizeSlot).collect();
    assert_eq!(slots(&mut game), all);
    game.apply(Choice::PrizeSlot(1));
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(prizes_seen(&game, YOU, OPPONENT), (vec![(1, CARD)], vec![]));
    assert_eq!(prizes_seen(&game, OPPONENT, OPPONENT), (vec![], vec![]));
    let known = game.state().observe(OPPONENT);
    assert!(known.player(OPPONENT).prizes().known().is_empty());
    assert_eq!(game.ids(OPPONENT, Zone::Prizes)[..3], PRIZES);
}

/// [`MEDDLE`] のグッズを `copies` 枚持つ場面。
fn meddling(copies: usize, hand: Vec<CardId>, prizes: Vec<CardId>) -> Game {
    let card = trainer(CARD.0, TrainerKind::Item, MEDDLE);
    let you = plain().hand(vec![CARD; copies]);
    game_with(
        Vec::new(),
        card,
        you,
        Side::new()
            .active(PLAIN)
            .hand(hand)
            .prizes(prizes)
            .deck([FIRE; 3]),
    )
}

/// オモテにしたサイドと手札のカードを入れ替える。入れ替えたサイドも、オモテのまま。
#[effect_test(
    "ウラになっている相手のサイド1枚と、相手の手札からオモテを見ないで1枚選び、それぞれオモテを見る。のぞむなら、選んだカードを相手に入れ替えさせる。（対戦が終わるまで、そのサイドはオモテのまま。）"
)]
fn a_prize_turned_face_up_is_swapped_with_the_hand() {
    for (answer, prize, hand) in [(Choice::Yes, PLAIN, FIRE), (Choice::No, FIRE, PLAIN)] {
        let mut game = meddling(1, vec![PLAIN], vec![GRASS, FIRE, GRASS]);
        play(&mut game);
        game.apply(Choice::PrizeSlot(1));
        assert_eq!(slots(&mut game), [Choice::Yes, Choice::No]);
        for viewer in [YOU, OPPONENT] {
            let seen = (vec![(1, FIRE)], vec![1]);
            assert_eq!(prizes_seen(&game, viewer, OPPONENT), seen);
        }
        let seen = game.state().observe(YOU);
        let known = seen.player(OPPONENT).hand().known();
        assert_eq!(
            known.iter().map(|card| card.id()).collect::<Vec<_>>(),
            [PLAIN]
        );
        game.apply(answer);
        main_phase(&mut game);
        assert_eq!(game.ids(OPPONENT, Zone::Prizes)[..3], [GRASS, prize, GRASS]);
        assert_eq!(game.ids(OPPONENT, Zone::Hand), [hand]);
        for viewer in [YOU, OPPONENT] {
            let seen = (vec![(1, prize)], vec![1]);
            assert_eq!(prizes_seen(&game, viewer, OPPONENT), seen);
        }
    }
}

/// オモテのサイドも、ウラのサイドと同じようにとれる。
#[test]
fn a_face_up_prize_can_be_taken() {
    let user = with_text(Some((300, None)), PEEK);
    let you = Side::new()
        .active(HOLDER)
        .prizes([GRASS, CARD])
        .deck([FIRE; 3]);
    let card = trainer(CARD.0, TrainerKind::Item, MEDDLE);
    let opponent = plain().hand([CARD]).bench(PLAIN);
    let mut game = place(Vec::new(), user, card, you, opponent).build();
    game.end_turn();
    play(&mut game);
    game.apply(Choice::PrizeSlot(1));
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    game.end_turn();
    hit(&mut game);
    game.apply(Choice::PrizeSlot(0));
    assert_eq!(slots(&mut game).len(), 8);
    game.apply(Choice::PrizeSlot(1));
    let bench = game.bench(OPPONENT, 0).card();
    game.choose(bench);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.ids(YOU, Zone::Prizes)[..2], [GRASS, FIRE]);
    assert!(prizes_seen(&game, YOU, YOU).1.is_empty());
    assert!(game.ids(YOU, Zone::Hand).contains(&CARD));
}

/// 相手の手札が無ければ、サイドをオモテにして終わる。オモテのサイドは選べず、すべてオモテなら、手札だけを
/// 見て、入れ替えない（公式 Q&A）。どちらも無ければ使えない。
#[test]
fn what_is_missing_is_skipped() {
    for hand in [vec![], vec![PLAIN]] {
        let mut game = meddling(7, hand.clone(), Vec::new());
        for slot in 0..6 {
            play(&mut game);
            let rest: Vec<Choice> = (slot..6).map(Choice::PrizeSlot).collect();
            assert_eq!(slots(&mut game), rest);
            game.apply(rest[0]);
            if !hand.is_empty() {
                game.apply(Choice::No);
            }
            main_phase(&mut game);
        }
        assert_eq!(prizes_seen(&game, YOU, OPPONENT).1, [0, 1, 2, 3, 4, 5]);
        assert_eq!(may_play(&mut game, CARD), !hand.is_empty());
        if !hand.is_empty() {
            play(&mut game);
            main_phase(&mut game);
        }
        assert_eq!(game.ids(OPPONENT, Zone::Prizes), [FIRE; 6]);
        assert_eq!(game.ids(OPPONENT, Zone::Hand), hand);
    }
}

// --- 名前だけを伝える効果 ---

const TIME: &str = "自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。相手はそのポケモンのHPを答える。ウラにしたポケモンをオモテにして、正解なら、相手は山札を4枚引く。不正解なら、自分は山札を4枚引く。その後、置いたカードを自分の手札にもどす。";

/// `hand` と [`TIME`] のサポートを持つ場面。[`FIRST`] と [`SECOND`] は、名前が同じで HP が違う。
fn quiz_game(hand: &[CardId], deck: usize) -> Game {
    let cards = [(FIRST, 60), (SECOND, 90)];
    let cards = cards.map(|(id, hp)| CardData::Pokemon(named(id, "ふたご", hp)));
    let card = trainer(CARD.0, TrainerKind::Supporter, TIME);
    let you = plain().hand([CARD]).hand(hand.to_vec());
    let you = you.deck(vec![GRASS; deck]);
    game_with(cards.into(), card, you, plain().deck(vec![FIRE; deck]))
}

#[effect_test(
    "自分の手札からポケモンを1枚選び、そのポケモンの名前を相手に伝えてから、ウラにして置く。相手はそのポケモンのHPを答える。ウラにしたポケモンをオモテにして、正解なら、相手は山札を4枚引く。不正解なら、自分は山札を4枚引く。その後、置いたカードを自分の手札にもどす。"
)]
fn the_opponent_guesses_the_hp_of_a_named_pokemon() {
    for (answer, right) in [
        (Choice::Number(90), true),
        (Choice::Number(60), false),
        (Choice::OtherNumber, false),
    ] {
        let mut game = quiz_game(&[FIRST, SECOND, GRASS], 5);
        play(&mut game);
        // ポケモンだけを選べる。
        assert_eq!(sorted(offered(&mut game)), [FIRST, SECOND]);
        pick(&mut game, SECOND);
        let decision = game.decision();
        assert_eq!(decision.player(), OPPONENT);
        let choices = [Choice::Number(60), Choice::Number(90), Choice::OtherNumber];
        assert_eq!(decision.choices(), choices);
        game.apply(answer);
        main_phase(&mut game);
        let hands = [YOU, OPPONENT].map(|player| game.ids(player, Zone::Hand).len());
        assert_eq!(hands, if right { [3, 4] } else { [7, 0] });
        let known = game.state().observe(OPPONENT);
        let known = known.player(YOU).hand().known().iter();
        assert_eq!(known.map(|card| card.id()).collect::<Vec<_>>(), [SECOND]);
    }
}

/// 上級ガイド p.7：選べるポケモンが手札に無ければ、何も起きないので使えない。
#[test]
fn a_quiz_needs_a_pokemon_in_the_hand() {
    for (hand, usable) in [(GRASS, false), (FIRST, true)] {
        let mut game = quiz_game(&[hand], 5);
        let card = game.in_hand(YOU, CARD);
        assert_eq!(game.offers(Choice::Play { card }), usable);
    }
}

/// 上級ガイド p.17：山札が足りなければ、あるだけ引く。
#[test]
fn a_quiz_draws_as_many_as_there_are() {
    let mut game = quiz_game(&[FIRST], 2);
    play(&mut game);
    pick(&mut game, FIRST);
    game.apply(Choice::OtherNumber);
    main_phase(&mut game);
    assert_eq!(
        sorted(game.ids(YOU, Zone::Hand)),
        sorted(vec![FIRST, GRASS, GRASS])
    );
}
