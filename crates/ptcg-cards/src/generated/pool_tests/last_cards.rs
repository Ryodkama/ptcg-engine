//! 1 枚のために足した仕組み（#226）。

use ptcg_engine::{EffectPeriod, TriggerTiming};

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
