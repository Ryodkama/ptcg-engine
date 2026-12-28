//! スカーレット＆バイオレット（SV5〜SV9）の残りのカード（#265）。

use ptcg_engine::Event;

use super::*;

const GUST: &str = "相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。";

/// `text` のワザを持つ [`HOLDER`] がバトル場にいる場面。
fn attack_game(damage: Option<(u16, Option<DamageMark>)>, text: &str, opponent: Side) -> Game {
    let user = with_text(damage, text);
    holder_game(user, HOLDER.into(), Side::new().deck([FIRE; 3]), opponent)
}

fn has(game: &Game, player: PlayerId, condition: SpecialCondition) -> bool {
    game.active(player).conditions().has(condition)
}

/// `owner` の山札と手札の中で、`viewer` が知っているカード。
fn known_cards(game: &Game, viewer: PlayerId, owner: PlayerId) -> Vec<CardId> {
    let seen = game.state().observe(viewer);
    let owner = seen.player(owner);
    let known = owner.deck().known().iter().chain(owner.hand().known());
    known.map(|card| card.id()).collect()
}

fn use_ability(game: &mut Game) {
    let ability = ability_offered(game).unwrap();
    game.apply(ability);
    game.decision();
}

// --- ワザ：ダメカンとダメージ ---

/// 取り除いたダメカンは、のせる側が効果を受けなくても、もどらない（公式 Q&A のヤミラミとミストエネルギー）。
#[effect_test(
    "相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手のバトルポケモンにのせ替える。"
)]
fn counters_are_collected_from_the_opponents_bench() {
    const TEXT: &str = "相手のベンチポケモンにのっているダメカンを好きなだけ選び、相手のバトルポケモンにのせ替える。";
    let game = |active: CardId| {
        let opponent = Side::new().active(active);
        let opponent = opponent.bench(pokemon(BEE).counters(3)).bench(PLAIN);
        attack_game(None, TEXT, opponent.bench(pokemon(LEAF).counters(1)))
    };
    let mut some = game(PLAIN);
    some.use_attack(0);
    assert_eq!(offered(&mut some), [LEAF, BEE]);
    pick(&mut some, BEE);
    pick(&mut some, LEAF);
    assert_eq!(offered(&mut some), [BEE]);
    some.done();
    some.decision();
    assert_eq!(counters(&some, OPPONENT), 2);
    assert_eq!(on_bench(&some, OPPONENT), [2, 0, 0]);

    let mut all = game(PLAIN);
    all.use_attack(0);
    for id in [BEE, BEE, BEE, LEAF] {
        pick(&mut all, id);
    }
    assert_eq!(all.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&all, OPPONENT), 4);

    let mut shielded = game(HIDER);
    shielded.use_attack(0);
    pick(&mut shielded, BEE);
    shielded.done();
    shielded.decision();
    assert_eq!(counters(&shielded, OPPONENT), 0);
    assert_eq!(on_bench(&shielded, OPPONENT), [2, 0, 1]);
}

#[effect_test(
    "このポケモン以外の、ダメカンがのっているおたがいのポケモン全員に、それぞれ50ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn every_other_damaged_pokemon_takes_damage() {
    const TEXT: &str = "このポケモン以外の、ダメカンがのっているおたがいのポケモン全員に、それぞれ50ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let you = Side::new().bench(pokemon(PLAIN).counters(1)).bench(LEAF);
    let opponent = Side::new().active(pokemon(PLAIN).counters(1));
    let opponent = opponent.bench(PLAIN).bench(pokemon(EX).counters(2));
    let active = pokemon(HOLDER).counters(1);
    let mut game = holder_game(with_text(None, TEXT), active, you, opponent);
    hit(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (1, 6));
    assert_eq!(on_bench(&game, YOU), [6, 0]);
    assert_eq!(on_bench(&game, OPPONENT), [0, 7]);
}

#[effect_test("ダメカンがのっている相手のポケモン全員に、それぞれダメカンを2個のせる。")]
fn every_damaged_pokemon_of_the_opponent_gets_counters() {
    const TEXT: &str = "ダメカンがのっている相手のポケモン全員に、それぞれダメカンを2個のせる。";
    let opponent = plain().bench(pokemon(PLAIN).counters(1)).bench(EX);
    let mut game = attack_game(None, TEXT, opponent);
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 0);
    assert_eq!(on_bench(&game, OPPONENT), [3, 0]);
}

#[effect_test(
    "自分の場の「フワンテ」と「フワライド」の数×50ダメージ。自分の場の「フワンテ」と「フワライド」全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力を計算しない。］"
)]
fn pokemon_of_two_names_explode_together() {
    const TEXT: &str = "自分の場の「フワンテ」と「フワライド」の数×50ダメージ。自分の場の「フワンテ」と「フワライド」全員にも、それぞれ30ダメージ。［ベンチは弱点・抵抗力を計算しない。］";
    let mut user = with_text(Some((50, TIMES)), TEXT);
    user.name = "フワライド".to_owned();
    let you = Side::new().active(HOLDER);
    let you = you.bench(FIRST).bench(PLAIN).bench(FIRST);
    let cards = vec![named_card(FIRST, "フワンテ")];
    let mut game = place(cards, user, no_card(), you, plain()).build();
    hit(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (3, 15));
    assert_eq!(on_bench(&game, YOU), [3, 0, 3]);
}

/// バトルポケモンが効果を受けなければ入れ替わらず、ダメージも与えない（公式 Q&A のオーロンゲと
/// ミストエネルギー）。
#[effect_test(
    "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。その後、新しく出てきたポケモンに160ダメージ。"
)]
fn the_new_active_chosen_by_the_opponent_takes_damage() {
    const TEXT: &str = "相手のバトルポケモンをベンチポケモンと入れ替える（バトル場に出すポケモンは相手が選ぶ）。その後、新しく出てきたポケモンに160ダメージ。";
    let mut game = attack_game(None, TEXT, plain().bench(BEE).bench(EX));
    game.use_attack(0);
    pick_by(&mut game, OPPONENT, EX);
    game.decision();
    assert_eq!(game.id_of(game.active(OPPONENT).card()), EX);
    assert_eq!(counters(&game, OPPONENT), 16);
    assert_eq!(on_bench(&game, OPPONENT), [0, 0]);
    for (active, bench) in [(HIDER, Some(EX)), (PLAIN, None)] {
        let opponent = Side::new().active(active);
        let opponent = bench.into_iter().fold(opponent, Side::bench);
        let mut stays = attack_game(None, TEXT, opponent);
        stays.use_attack(0);
        if let Some(bench) = bench {
            pick_by(&mut stays, OPPONENT, bench);
        }
        assert_eq!(stays.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(stays.id_of(stays.active(OPPONENT).card()), active);
        assert_eq!(counters(&stays, OPPONENT), 0);
    }
}

/// トラッシュはダメージのあと（公式 Q&A のトドロクツキex、デンリュウex）。手札が無ければ追加しない。
#[effect_test(
    "のぞむなら、自分の手札をすべてトラッシュする。トラッシュした場合、120ダメージ追加。"
)]
fn discarding_the_hand_adds_damage() {
    const TEXT: &str =
        "のぞむなら、自分の手札をすべてトラッシュする。トラッシュした場合、120ダメージ追加。";
    let game = |hand: Vec<CardId>| {
        let user = with_text(Some((120, PLUS)), TEXT);
        let mut game = holder_game(user, HOLDER.into(), Side::new().hand(hand), plain());
        game.use_attack(0);
        game
    };
    let mut yes = game(vec![FIRE, GRASS]);
    yes.state_mut().take_events();
    yes.yes();
    yes.decision();
    assert_eq!(counters(&yes, OPPONENT), 24);
    assert_eq!(sorted(yes.ids(YOU, Zone::Discard)), [FIRE, GRASS]);
    let log = yes.state_mut().take_events();
    let place = |found: fn(Event) -> bool| log.events().position(found).unwrap();
    let hit = place(|event| matches!(event, Event::Damaged { .. }));
    let discard = place(|event| matches!(event, Event::CardMoved { .. }));
    assert!(hit < discard);
    let mut no = game(vec![FIRE, GRASS]);
    no.no();
    no.decision();
    assert_eq!(counters(&no, OPPONENT), 12);
    assert_eq!(no.ids(YOU, Zone::Hand).len(), 2);
    let mut empty = game(Vec::new());
    if empty.offers(Choice::Yes) {
        empty.yes();
    }
    empty.decision();
    assert_eq!(counters(&empty, OPPONENT), 12);
}

#[effect_test(
    "のぞむなら、ウラになっている自分のサイドを1枚選び、オモテにする。その場合、80ダメージ追加。（対戦が終わるまで、そのサイドはオモテのまま。）"
)]
fn turning_a_prize_face_up_adds_damage() {
    const TEXT: &str = "のぞむなら、ウラになっている自分のサイドを1枚選び、オモテにする。その場合、80ダメージ追加。（対戦が終わるまで、そのサイドはオモテのまま。）";
    let game = || attack_game(Some((80, PLUS)), TEXT, plain());
    let face_up = |game: &Game, viewer| {
        let seen = game.state().observe(viewer);
        seen.player(YOU).prizes().face_up().to_vec()
    };
    let mut yes = game();
    yes.use_attack(0);
    yes.yes();
    yes.apply(Choice::PrizeSlot(2));
    yes.decision();
    assert_eq!(counters(&yes, OPPONENT), 16);
    assert_eq!(face_up(&yes, YOU), [2]);
    assert_eq!(face_up(&yes, OPPONENT), [2]);
    let mut no = game();
    no.use_attack(0);
    no.no();
    no.decision();
    assert_eq!(counters(&no, OPPONENT), 8);
    assert!(face_up(&no, YOU).is_empty());
}

#[effect_test("自分の山札を上から3枚トラッシュし、その中にあるエネルギーの枚数×80ダメージ。")]
fn each_energy_from_the_deck_adds_damage() {
    const TEXT: &str =
        "自分の山札を上から3枚トラッシュし、その中にあるエネルギーの枚数×80ダメージ。";
    let user = with_text(Some((80, TIMES)), TEXT);
    let you = Side::new().deck([FIRE, PLAIN, SPECIAL, GRASS]);
    let you = you.active(HOLDER);
    let mut game = scenario(user, no_card(), you, plain()).build();
    hit(&mut game);
    assert_eq!(counters(&game, OPPONENT), 16);
    assert_eq!(game.ids(YOU, Zone::Deck), [GRASS]);
}

// --- ワザ：手札、山札 ---

const COPY: &str = "相手の手札を見る。のぞむなら、その中にあるサポートを1枚選び、その効果を、このワザの効果として使う。";

fn copying(supporter: &str, hand: Vec<CardId>) -> Game {
    let card = trainer(CARD.0, TrainerKind::Supporter, supporter);
    let you = Side::new().active(HOLDER).deck([GRASS, GRASS, FIRE]);
    let opponent = plain().hand(hand);
    let mut game = scenario(with_text(None, COPY), card, you, opponent).build();
    game.use_attack(0);
    game
}

/// 使うのは効果だけで、サポートは相手の手札に残る。
#[effect_test(
    "相手の手札を見る。のぞむなら、その中にあるサポートを1枚選び、その効果を、このワザの効果として使う。"
)]
fn a_supporter_in_the_opponents_hand_is_copied() {
    const DRAW: &str = "自分の山札を3枚引く。";
    let mut used = copying(DRAW, vec![CARD, FIRE]);
    assert_eq!(offered(&mut used), [CARD]);
    pick(&mut used, CARD);
    used.decision();
    assert_eq!(used.ids(YOU, Zone::Hand), [GRASS, GRASS, FIRE]);
    assert!(used.ids(OPPONENT, Zone::Hand).contains(&CARD));
    let mut declined = copying(DRAW, vec![CARD]);
    declined.done();
    assert_eq!(declined.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(declined.ids(YOU, Zone::Hand).is_empty());
}

/// 使える条件を満たさないサポートは、選んでも効果が無い（公式 Q&A のバリヤードとメロコ）。
#[test]
fn a_copied_supporter_needs_its_condition() {
    const REVENGE: &str = "このカードは、前の相手の番に、自分のポケモンがきぜつしていなければ使えない。自分のトラッシュから「基本炎エネルギー」を1枚選び、自分のポケモンにつける。その後、自分の手札が6枚になるように、山札を引く。";
    let mut game = copying(REVENGE, vec![CARD]);
    if game.offers(Choice::Done) {
        pick(&mut game, CARD);
    }
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert!(game.ids(YOU, Zone::Hand).is_empty());
}

/// 見たカードは、相手には見せない（公式 Q&A のマーイーカ）。
#[effect_test("相手の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切る。")]
fn the_opponents_deck_is_seen_and_may_be_shuffled() {
    const TEXT: &str = "相手の山札を上から1枚見て、もとにもどす。のぞむなら、その山札を切る。";
    for shuffle in [false, true] {
        let mut game = attack_game(None, TEXT, plain().deck([GRASS]));
        game.use_attack(0);
        assert_eq!(game.decision().player(), YOU);
        assert_eq!(known_cards(&game, YOU, OPPONENT), [GRASS]);
        assert!(known_cards(&game, OPPONENT, OPPONENT).is_empty());
        if shuffle {
            game.yes();
            game.decision();
            assert!(known_cards(&game, YOU, OPPONENT).is_empty());
        } else {
            game.no();
            game.decision();
            assert_eq!(game.ids(OPPONENT, Zone::Hand), [GRASS]);
        }
    }
}

/// もどしたカードも選べる（公式 Q&A のワタシラガ）。
#[effect_test(
    "このポケモンと、ついているすべてのカードを、自分の山札にもどす。その後、山札から好きなカードを3枚まで選び、手札に加える。そして山札を切る。"
)]
fn a_pokemon_returns_to_the_deck_and_cards_are_taken() {
    const TEXT: &str = "このポケモンと、ついているすべてのカードを、自分の山札にもどす。その後、山札から好きなカードを3枚まで選び、手札に加える。そして山札を切る。";
    let active = pokemon(HOLDER).energies([GRASS]);
    let you = Side::new().bench(PLAIN).deck([LEAF, EX, LEAF]);
    let mut game = holder_game(with_text(None, TEXT), active, you, plain());
    game.use_attack(0);
    assert_eq!(sorted(offered(&mut game)), [HOLDER, EX, GRASS, LEAF]);
    for id in [HOLDER, GRASS, EX] {
        pick(&mut game, id);
    }
    finish_knock_outs(&mut game);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(game.id_of(game.active(YOU).card()), PLAIN);
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [HOLDER, EX, GRASS]);
    assert_eq!(game.ids(YOU, Zone::Deck), [LEAF, LEAF]);
    assert_eq!(game.ids(OPPONENT, Zone::Prizes).len(), 6);
}

/// 比べるのは、カードに書かれたタイプ（公式 Q&A のマホイップとスコヴィランex）。
#[effect_test(
    "自分の山札から、このポケモンについている基本エネルギーと同じタイプのポケモンを合計5枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn pokemon_matching_the_attached_energies_are_searched() {
    const TEXT: &str = "自分の山札から、このポケモンについている基本エネルギーと同じタイプのポケモンを合計5枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let active = pokemon(HOLDER).energies([GRASS, LIGHTNING, SPECIAL]);
    let you = Side::new().active(active);
    let you = you.deck([LEAF, PLAIN, SPARK, GRASS, STAGE1, LEAF]);
    let user = with_text(None, TEXT);
    let mut game = scenario(user, no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [LEAF, SPARK]);
    for id in [LEAF, SPARK, LEAF] {
        pick(&mut game, id);
    }
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(sorted(game.ids(YOU, Zone::Hand)), [LEAF, LEAF, SPARK]);
}

/// 進化ポケモンも、ベンチに出せる。
#[effect_test(
    "自分の山札から「イッカネズミ（『ポケモンex』をふくむ）」を2枚まで選び、ベンチに出す。そして山札を切る。"
)]
fn a_named_family_is_put_onto_the_bench() {
    const TEXT: &str = "自分の山札から「イッカネズミ（『ポケモンex』をふくむ）」を2枚まで選び、ベンチに出す。そして山札を切る。";
    let family = [(FIRST, "イッカネズミ"), (SECOND, "イッカネズミex")];
    let family = family
        .map(|(id, name)| CardData::Pokemon(evolution(id, name, Stage::Stage1, "ワッカネズミ")));
    let mut cards = vec![named_card(THIRD, "ワッカネズミ")];
    cards.extend(family);
    let you = Side::new()
        .active(HOLDER)
        .deck([FIRST, THIRD, SECOND, LEAF]);
    let mut game = place(cards, with_text(None, TEXT), no_card(), you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRST, SECOND]);
    pick(&mut game, FIRST);
    pick(&mut game, SECOND);
    game.decision();
    let bench = [0, 1].map(|index| game.id_of(game.bench(YOU, index).card()));
    assert_eq!(bench, [FIRST, SECOND]);
}

#[effect_test("自分の山札を下から3枚引く。")]
fn cards_are_drawn_from_the_bottom() {
    const TEXT: &str = "自分の山札を下から3枚引く。";
    for (deck, hand, left) in [
        (
            vec![FIRE, LEAF, GRASS, EX, BEE],
            vec![GRASS, EX, BEE],
            vec![FIRE, LEAF],
        ),
        (vec![FIRE, LEAF], vec![FIRE, LEAF], vec![]),
    ] {
        let you = Side::new().deck(deck);
        let mut game = holder_game(with_text(None, TEXT), HOLDER.into(), you, plain());
        hit(&mut game);
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(sorted(game.ids(YOU, Zone::Hand)), sorted(hand));
        assert_eq!(game.ids(YOU, Zone::Deck), left);
    }
}

// --- ワザ：エネルギー ---

#[effect_test(
    "のぞむなら、相手のバトル場の2進化ポケモンについているエネルギーを2個選び、相手の手札にもどす。"
)]
fn energies_of_a_stage_two_pokemon_return_to_the_hand() {
    const TEXT: &str = "のぞむなら、相手のバトル場の2進化ポケモンについているエネルギーを2個選び、相手の手札にもどす。";
    let game = |active: CardId| {
        let active = pokemon(active).energies([FIRE, GRASS, GRASS]);
        let opponent = Side::new().active(active).deck([PLAIN]);
        let mut game = attack_game(Some((30, None)), TEXT, opponent);
        game.use_attack(0);
        game
    };
    let mut yes = game(STAGE2);
    yes.yes();
    must_pick(&mut yes, FIRE);
    must_pick(&mut yes, GRASS);
    assert_eq!(yes.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(attached(&yes, OPPONENT), [1]);
    assert_eq!(sorted(yes.ids(OPPONENT, Zone::Hand)), [PLAIN, FIRE, GRASS]);
    assert_eq!(counters(&yes, OPPONENT), 3);
    let mut no = game(STAGE2);
    no.no();
    no.decision();
    assert_eq!(attached(&no, OPPONENT), [3]);
    let mut stage1 = game(STAGE1);
    assert_eq!(stage1.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(attached(&stage1, OPPONENT), [3]);
}

/// マヒにならなくても、エネルギーはトラッシュする（公式 Q&A のマッギョとキョジオーンex）。
#[effect_test(
    "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。さらに、そのポケモンについているエネルギーを1個選び、トラッシュする。"
)]
fn heads_paralyze_and_discard_an_energy() {
    const TEXT: &str = "コインを1回投げオモテなら、相手のバトルポケモンをマヒにする。さらに、そのポケモンについているエネルギーを1個選び、トラッシュする。";
    let mut salt = named(FIRST, "しおポケモン", 300);
    salt.abilities
        .push(ability("このポケモンは特殊状態にならない。"));
    for (coin, active, paralyzed, left) in [
        (Heads, PLAIN, true, 1),
        (Heads, FIRST, false, 1),
        (Tails, PLAIN, false, 2),
    ] {
        let user = with_text(Some((50, None)), TEXT);
        let active = pokemon(active).energies([FIRE, GRASS]);
        let you = Side::new().active(HOLDER);
        let opponent = Side::new().active(active);
        let cards = vec![CardData::Pokemon(salt.clone())];
        let scene = place(cards, user, no_card(), you, opponent);
        let mut game = scene.coins([coin]).build();
        game.use_attack(0);
        if coin == Heads {
            must_pick(&mut game, GRASS);
        }
        game.decision();
        assert_eq!(has(&game, OPPONENT, SpecialCondition::Paralyzed), paralyzed);
        assert_eq!(attached(&game, OPPONENT), [left]);
        assert_eq!(counters(&game, OPPONENT), 5);
    }
}

#[effect_test(
    "コインを3回投げ、ウラの数ぶん、このポケモンについているエネルギーを選び、トラッシュする。"
)]
fn each_tails_discards_an_energy() {
    const TEXT: &str =
        "コインを3回投げ、ウラの数ぶん、このポケモンについているエネルギーを選び、トラッシュする。";
    for (coins, discarded) in [
        ([Heads, Heads, Heads], vec![]),
        ([Tails, Heads, Tails], vec![FIRE, GRASS]),
    ] {
        let user = with_text(Some((130, None)), TEXT);
        let active = pokemon(HOLDER).energies([FIRE, GRASS, GRASS]);
        let you = Side::new().active(active);
        let scene = scenario(user, no_card(), you, plain());
        let mut game = scene.coins(coins).build();
        game.use_attack(0);
        for &id in &discarded {
            must_pick(&mut game, id);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(sorted(game.ids(YOU, Zone::Discard)), discarded);
        assert_eq!(counters(&game, OPPONENT), 13);
    }
}

/// 特殊エネルギーも選べる（公式 Q&A のタギングル）。選ぶのもつける先を決めるのも、ワザを使ったプレイヤー。
#[effect_test("相手のトラッシュからエネルギーを3枚まで選び、相手のポケモンに好きなようにつける。")]
fn energies_in_the_opponents_discard_are_attached_to_their_pokemon() {
    const TEXT: &str =
        "相手のトラッシュからエネルギーを3枚まで選び、相手のポケモンに好きなようにつける。";
    let opponent = plain().bench(LEAF).discard([FIRE, PLAIN, SPECIAL, GRASS]);
    let you = Side::new().active(HOLDER);
    let mut game = scenario(with_text(None, TEXT), no_card(), you, opponent).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [FIRE, GRASS, SPECIAL]);
    pick(&mut game, SPECIAL);
    pick(&mut game, FIRE);
    game.done();
    attach_everything(&mut game, YOU, LEAF);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(attached(&game, OPPONENT), [0, 2]);
    assert_eq!(game.ids(OPPONENT, Zone::Discard), [PLAIN, GRASS]);
}

// --- ワザ：次の番 ---

const DAYDREAM: &str = "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、相手の番は終わる。";

#[effect_test(
    "次の相手の番、このワザを受けたポケモンに、相手が手札からエネルギーをつけたなら、相手の番は終わる。"
)]
fn attaching_an_energy_ends_the_opponents_turn() {
    let opponent = plain().bench(LEAF).hand([FIRE, GRASS]);
    let mut game = attack_game(Some((80, None)), DAYDREAM, opponent);
    hit(&mut game);
    let bench = game.bench(OPPONENT, 0).card();
    let active = game.active(OPPONENT).card();
    let mut other = game.clone();
    attach(&mut other, OPPONENT, FIRE, bench);
    assert_eq!(other.waiting(), (OPPONENT, DecisionKind::MainAction));
    attach(&mut game, OPPONENT, FIRE, active);
    main_phase(&mut game);
    // 効果は、次の相手の番だけ。
    game.end_turn();
    attach(&mut game, OPPONENT, GRASS, active);
    assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
}

const PROTECT: &str = "次の相手の番、自分の「未来」のポケモン全員は、「ポケモンex」からワザのダメージを受けない。このポケモンがバトル場をはなれたら、この効果はなくなる。";

/// ワザ [`PROTECT`] を使ったあとの、相手の番。`gust` なら、ベンチの「未来」のポケモンを呼び出す。
fn protected(attacker: CardId, gust: Option<CardId>) -> Game {
    let user = tagged(with_text(Some((40, None)), PROTECT), [CardTag::Future]);
    let future = tagged(named(FIRST, "みらいポケモン", 300), [CardTag::Future]);
    let card = trainer(CARD.0, TrainerKind::Item, GUST);
    let you = Side::new().active(HOLDER).bench(FIRST).bench(PLAIN);
    let you = you.deck([FIRE]);
    let opponent = Side::new().active(attacker).hand([CARD]);
    let mut game = place(vec![CardData::Pokemon(future)], user, card, you, opponent).build();
    hit(&mut game);
    if let Some(target) = gust {
        game.play(CARD);
        pick_by(&mut game, OPPONENT, target);
        game.decision();
    }
    hit(&mut game);
    game
}

#[effect_test(
    "次の相手の番、自分の「未来」のポケモン全員は、「ポケモンex」からワザのダメージを受けない。このポケモンがバトル場をはなれたら、この効果はなくなる。"
)]
fn future_pokemon_are_protected_until_the_user_leaves() {
    assert_eq!(counters(&protected(EX, None), YOU), 0);
    assert_eq!(counters(&protected(PLAIN, None), YOU), 10);
    assert_eq!(counters(&protected(EX, Some(FIRST)), YOU), 10);
}

#[effect_test(
    "次の自分の番、自分のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）"
)]
fn no_own_pokemon_can_attack_next_turn() {
    const TEXT: &str = "次の自分の番、自分のポケモン全員は、ワザが使えない。（新しく場に出したポケモンもふくむ。）";
    let mut game = attack_game(Some((10, None)), TEXT, plain());
    hit(&mut game);
    assert_eq!(game.offered_attacks(), [0]);
    game.end_turn();
    main_phase(&mut game);
    assert!(game.offered_attacks().is_empty());
    game.end_turn();
    game.end_turn();
    assert_eq!(game.offered_attacks(), [0]);
}

#[effect_test(
    "相手のバトルポケモンをこんらんにする。このこんらんでのせるダメカンの数は8個になる。"
)]
fn a_deeper_confusion_places_more_counters() {
    const TEXT: &str =
        "相手のバトルポケモンをこんらんにする。このこんらんでのせるダメカンの数は8個になる。";
    let you = Side::new().active(HOLDER).deck([FIRE]);
    let scene = scenario(with_text(None, TEXT), no_card(), you, plain());
    let mut game = scene.coins([Tails]).build();
    hit(&mut game);
    assert!(has(&game, OPPONENT, SpecialCondition::Confused));
    hit(&mut game);
    assert_eq!((counters(&game, YOU), counters(&game, OPPONENT)), (0, 8));
}

// --- 特性 ---

/// 山札から進化させる。ダメカンはそのまま残る。
#[effect_test(
    "このポケモンの残りHPが「30」以下なら、自分の番に1回使える。自分の山札から「ケンホロウ（『ポケモンex』をふくむ）」を1枚選び、この「マメパト」にのせて進化させる。そして山札を切る。"
)]
fn a_weakened_pokemon_evolves_two_stages_at_once() {
    const TEXT: &str = "このポケモンの残りHPが「30」以下なら、自分の番に1回使える。自分の山札から「ケンホロウ（『ポケモンex』をふくむ）」を1枚選び、この「マメパト」にのせて進化させる。そして山札を切る。";
    let game = |count| {
        let mut user = with_ability(TEXT);
        user.name = "マメパト".to_owned();
        let birds = vec![
            CardData::Pokemon(evolution(THIRD, "ハトーボー", Stage::Stage1, "マメパト")),
            CardData::Pokemon(evolution(FIRST, "ケンホロウ", Stage::Stage2, "ハトーボー")),
        ];
        let you = Side::new().active(pokemon(HOLDER).counters(count));
        let you = you.deck([THIRD, STAGE2, FIRST]);
        place(birds, user, no_card(), you, plain()).build()
    };
    assert_eq!(ability_offered(&mut game(16)), None);
    let mut evolved = game(17);
    use_ability(&mut evolved);
    assert_eq!(offered(&mut evolved), [FIRST]);
    pick(&mut evolved, FIRST);
    main_phase(&mut evolved);
    assert_eq!(evolved.id_of(evolved.active(YOU).card()), FIRST);
    assert_eq!(counters(&evolved, YOU), 17);
}

#[effect_test(
    "自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをこんらんにする。"
)]
fn heads_call_and_confuse_a_benched_pokemon() {
    const TEXT: &str = "自分の番に1回使える。コインを1回投げオモテなら、相手のベンチポケモンを1匹選び、バトルポケモンと入れ替える。その後、新しく出てきたポケモンをこんらんにする。";
    let game = |coin, opponent| {
        let you = Side::new().active(HOLDER);
        let scene = scenario(with_ability(TEXT), no_card(), you, opponent);
        scene.coins([coin]).build()
    };
    let mut heads = game(Heads, plain().bench(BEE).bench(LEAF));
    use_ability(&mut heads);
    pick(&mut heads, LEAF);
    main_phase(&mut heads);
    assert_eq!(heads.id_of(heads.active(OPPONENT).card()), LEAF);
    assert!(has(&heads, OPPONENT, SpecialCondition::Confused));
    let mut tails = game(Tails, plain().bench(LEAF));
    use_ability(&mut tails);
    main_phase(&mut tails);
    assert_eq!(tails.id_of(tails.active(OPPONENT).card()), PLAIN);
    assert_eq!(ability_offered(&mut tails), None);
    assert_eq!(ability_offered(&mut game(Heads, plain())), None);
}

/// 必要なエネルギーを増やす効果があっても、すべてなくなる。
#[effect_test(
    "自分の手札と相手の手札が同じ枚数なら、このポケモンが「パニックハウル」を使うためのエネルギーは、すべてなくなる。"
)]
fn equal_hands_make_the_attack_free() {
    const TEXT: &str = "自分の手札と相手の手札が同じ枚数なら、このポケモンが「パニックハウル」を使うためのエネルギーは、すべてなくなる。";
    const HEAVY: &str = "おたがいの場のたねポケモンがワザを使うためのエネルギーは、それぞれ無色エネルギー1個ぶん多くなる。";
    for (hands, stadium, usable) in [
        ((1, 1), false, true),
        ((0, 0), true, true),
        ((1, 0), false, false),
        ((0, 2), false, false),
    ] {
        let mut user = with_ability(TEXT);
        user.attacks[0].name = "パニックハウル".to_owned();
        user.attacks[0].cost = vec![EnergyType::Colorless; 3];
        let card = trainer(CARD.0, TrainerKind::Stadium, HEAVY);
        let you = Side::new().active(HOLDER).hand(vec![FIRE; hands.0]);
        let you = if stadium { you.stadium(CARD) } else { you };
        let opponent = plain().hand(vec![FIRE; hands.1]);
        let mut game = scenario(user, card, you, opponent).build();
        assert_eq!(!game.offered_attacks().is_empty(), usable, "{hands:?}");
    }
}

#[effect_test(
    "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。"
)]
fn supporters_of_the_opponent_do_not_affect_the_field() {
    const TEXT: &str = "このポケモンがバトル場にいるかぎり、自分のポケモン全員は、相手が手札からサポートを出して使ったとき、その効果を受けない。";
    const STEAL: &str = "相手のバトルポケモンについているエネルギーを1個選び、相手の手札にもどす。その後、自分の手札からエネルギーを1枚選び、バトルポケモンにつける。";
    for (active, bench, left) in [(HOLDER, PLAIN, 1), (PLAIN, HOLDER, 0)] {
        let card = trainer(CARD.0, TrainerKind::Supporter, STEAL);
        let you = Side::new().active(pokemon(active).energies([GRASS]));
        let you = you.bench(bench).deck([FIRE; 2]);
        let opponent = plain().hand([CARD, FIRE]);
        let mut game = scenario(with_ability(TEXT), card, you, opponent).build();
        game.end_turn();
        let card = game.in_hand(OPPONENT, CARD);
        if game.offers(Choice::Play { card }) {
            game.play(CARD);
            attach_everything(&mut game, OPPONENT, GRASS);
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        assert_eq!(attached(&game, YOU), [left, 0]);
    }
}

// --- トレーナーズ ---

/// 山札が無ければ、「公民館」が出ていても使えない（公式 Q&A の管理人）。
#[effect_test(
    "自分の山札を2枚引く。その後、場に「公民館」が出ているなら、この「管理人」はトラッシュせず、山札にもどして切る。"
)]
fn the_caretaker_returns_to_the_deck() {
    const TEXT: &str = "自分の山札を2枚引く。その後、場に「公民館」が出ているなら、この「管理人」はトラッシュせず、山札にもどして切る。";
    let game = |stadium: CardId, deck: usize| {
        let named = |id, kind, name: &str, text| {
            let mut card = trainer(id, kind, text);
            if let CardData::Trainer(card) = &mut card {
                card.name = name.to_owned();
            }
            card
        };
        let hall = named(FIRST.0, TrainerKind::Stadium, "公民館", NOT_TESTED);
        let card = named(CARD.0, TrainerKind::Supporter, "管理人", TEXT);
        let you = plain().stadium(stadium).hand([CARD]);
        let you = you.deck(vec![FIRE; deck]);
        place(vec![hall], holder(), card, you, plain()).build()
    };
    let mut back = game(FIRST, 4);
    play(&mut back);
    main_phase(&mut back);
    assert_eq!(back.ids(YOU, Zone::Hand), [FIRE; 2]);
    assert_eq!(sorted(back.ids(YOU, Zone::Deck)), [CARD, FIRE, FIRE]);
    assert!(back.ids(YOU, Zone::Discard).is_empty());
    let mut last = game(FIRST, 1);
    play(&mut last);
    main_phase(&mut last);
    assert_eq!(last.ids(YOU, Zone::Hand), [FIRE]);
    assert_eq!(last.ids(YOU, Zone::Deck), [CARD]);
    let mut other = game(FIELD, 4);
    play(&mut other);
    main_phase(&mut other);
    assert_eq!(other.ids(YOU, Zone::Discard), [CARD]);
    let mut empty = game(FIRST, 0);
    let card = empty.in_hand(YOU, CARD);
    assert!(!empty.offers(Choice::Play { card }));
}
