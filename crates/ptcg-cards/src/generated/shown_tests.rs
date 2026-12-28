//! カードを見せる、もどす、枚数で決まる効果文が、対戦で働くことのテスト（#259）。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, OPPONENT, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, Choice, DecisionKind, EnergyType, Event, PlayerId, RetreatCost, TrainerKind, Zone,
};

use super::deck_tests::{
    CARD, FIELD, FIRE, GRASS, HOLDER, LEAF, PLAIN, PLUS, STAGE1, TIMES, card_game, cards, counters,
    hit, holder, holder_game, main_phase, named, no_card, offered, pick, plain, play, scenario_of,
    sorted, with_ability, with_text,
};
use crate::data::CardData;
use crate::testing::{NOT_TESTED, ability, trainer};

/// テストごとに決めるポケモン。
const OTHER: CardId = CardId(30);

/// `player` の手札か山札のうち、相手が知っているカード。
fn known_to_other(game: &Game, player: PlayerId, zone: Zone) -> Vec<CardId> {
    let observation = game.state().observe(player.opponent());
    let view = observation.player(player);
    let hidden = if zone == Zone::Hand {
        view.hand()
    } else {
        view.deck()
    };
    sorted(hidden.known().iter().map(|card| card.id()).collect())
}

/// 相手に見える出来事で、見せた自分のカード。
fn shown_to_the_opponent(game: &mut Game) -> Vec<CardId> {
    let log = game.state_mut().take_events();
    let shown = log.view(OPPONENT).into_iter().filter_map(|event| {
        if let Event::CardRevealed { card, .. } = event {
            Some(card.id())
        } else {
            None
        }
    });
    sorted(shown.collect())
}

fn shuffles(game: &mut Game) -> Vec<PlayerId> {
    let log = game.state_mut().take_events();
    let shuffled = log.view(OPPONENT).into_iter().filter_map(|event| {
        if let Event::DeckShuffled { player, .. } = event {
            Some(player)
        } else {
            None
        }
    });
    shuffled.collect()
}

fn trainer_named(id: CardId, name: &str, kind: TrainerKind, text: &str) -> CardData {
    let mut card = trainer(id.0, kind, text);
    if let CardData::Trainer(card) = &mut card {
        card.name = name.to_owned();
    }
    card
}

/// 枚数はもどす前に数える。山札を切るので、もどしたカードがどれかは相手に分からない。
#[effect_test(
    "自分のトラッシュにある「基本炎エネルギー」をすべて相手に見せて、その枚数×30ダメージ。その後、見せたエネルギーを山札にもどして切る。"
)]
fn discarded_energies_are_counted_and_returned() {
    const TEXT: &str = "自分のトラッシュにある「基本炎エネルギー」をすべて相手に見せて、その枚数×30ダメージ。その後、見せたエネルギーを山札にもどして切る。";
    let game = |discard: &[CardId]| {
        let you = Side::new().discard(discard.to_vec()).deck([LEAF; 3]);
        let holder = with_text(Some((30, TIMES)), TEXT);
        let mut game = holder_game(holder, HOLDER.into(), you, plain());
        game.state_mut().take_events();
        hit(&mut game);
        game
    };
    let mut returned = game(&[FIRE, GRASS, FIRE]);
    assert_eq!(counters(&returned, OPPONENT), 6);
    assert_eq!(returned.ids(YOU, Zone::Discard), [GRASS]);
    let deck = sorted(returned.ids(YOU, Zone::Deck));
    assert_eq!(deck, [FIRE, FIRE, LEAF, LEAF, LEAF]);
    assert_eq!(known_to_other(&returned, YOU, Zone::Deck), []);
    assert_eq!(shuffles(&mut returned), [YOU]);
    // もどすエネルギーが無ければ、切らない。
    let mut none = game(&[GRASS]);
    assert_eq!(counters(&none, OPPONENT), 0);
    assert_eq!(shuffles(&mut none), []);
}

/// 何枚見せてもよい（公式 Q&A のビークイン「ハニーラッシュ」）。見せなかったカードは相手に分からない。
#[effect_test(
    "自分の手札から「{card_name}」を好きなだけ相手に見せて、その枚数×100ダメージ追加。その後、見せた「{card_name}」を山札にもどして切る。"
)]
fn any_number_of_named_cards_are_shown_and_returned() {
    let text = "自分の手札から「トレーナーズ8」を好きなだけ相手に見せて、その枚数×100ダメージ追加。その後、見せた「トレーナーズ8」を山札にもどして切る。";
    for shown in 0..=2 {
        let you = Side::new().hand([CARD, GRASS, CARD, CARD]).deck([LEAF; 3]);
        let holder = with_text(Some((40, PLUS)), text);
        let mut game = holder_game(holder, HOLDER.into(), you, plain());
        game.state_mut().take_events();
        game.use_attack(0);
        assert_eq!(offered(&mut game), [CARD]);
        for _ in 0..shown {
            pick(&mut game, CARD);
        }
        game.done();
        game.decision();
        let count = u16::try_from(shown).unwrap();
        assert_eq!(counters(&game, OPPONENT), 4 + 10 * count);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 4 - shown);
        assert_eq!(game.ids(YOU, Zone::Deck).len(), 3 + shown);
        assert_eq!(known_to_other(&game, YOU, Zone::Deck), []);
        assert_eq!(known_to_other(&game, YOU, Zone::Hand), []);
        assert_eq!(shuffles(&mut game).len(), usize::from(shown > 0));
    }
}

/// 同じタイプは 1 つと数える。見せたポケモンだけが相手に分かり、手札に残る。
#[effect_test(
    "自分の手札からポケモンを好きなだけ相手に見せて、見せたポケモンのタイプの数×30ダメージ。"
)]
fn damage_for_each_type_among_the_shown_pokemon() {
    const TEXT: &str =
        "自分の手札からポケモンを好きなだけ相手に見せて、見せたポケモンのタイプの数×30ダメージ。";
    for (shown, damage) in [
        (&[][..], 0),
        (&[PLAIN, PLAIN], 3),
        (&[PLAIN, LEAF], 6),
        (&[PLAIN, LEAF, STAGE1, PLAIN], 9),
    ] {
        let hand = [PLAIN, LEAF, FIRE, PLAIN, STAGE1];
        let holder = with_text(Some((30, TIMES)), TEXT);
        let you = Side::new().hand(hand);
        let mut game = holder_game(holder, HOLDER.into(), you, plain());
        game.use_attack(0);
        assert_eq!(offered(&mut game), [PLAIN, STAGE1, LEAF]);
        for &id in shown {
            pick(&mut game, id);
        }
        if shown.len() < 4 {
            game.done();
        }
        game.decision();
        assert_eq!(counters(&game, OPPONENT), damage);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), hand.len());
        let shown = sorted(shown.to_vec());
        assert_eq!(known_to_other(&game, YOU, Zone::Hand), shown);
        assert_eq!(shown_to_the_opponent(&mut game), shown);
    }
}

#[effect_test(
    "のぞむなら、自分の手札から「{card_name}」を1枚選び、相手に見せる。その場合、120ダメージ追加。"
)]
fn showing_a_named_card_adds_damage() {
    let text = "のぞむなら、自分の手札から「トレーナーズ8」を1枚選び、相手に見せる。その場合、120ダメージ追加。";
    let start = |hand: &[CardId]| {
        let holder = with_text(Some((20, PLUS)), text);
        let you = Side::new().hand(hand.to_vec());
        let mut game = holder_game(holder, HOLDER.into(), you, plain());
        game.use_attack(0);
        game
    };
    let mut shown = start(&[CARD, CARD, GRASS]);
    pick(&mut shown, CARD);
    shown.decision();
    assert_eq!(counters(&shown, OPPONENT), 14);
    assert_eq!(shown.ids(YOU, Zone::Hand), [CARD, CARD, GRASS]);
    assert_eq!(known_to_other(&shown, YOU, Zone::Hand), [CARD]);
    let mut kept = start(&[CARD, GRASS]);
    kept.done();
    kept.decision();
    assert_eq!(counters(&kept, OPPONENT), 2);
    assert_eq!(known_to_other(&kept, YOU, Zone::Hand), []);
    // 手札に無くても、ワザは使える。
    let mut none = start(&[GRASS]);
    assert_eq!(none.waiting(), (OPPONENT, DecisionKind::MainAction));
    assert_eq!(counters(&none, OPPONENT), 2);
}

/// 2 個ついていれば、1 個だけは選べない（公式 Q&A のフライゴン）。
#[effect_test(
    "のぞむなら、相手のバトルポケモンについているエネルギーを2個選び、相手の山札にもどして切る。"
)]
fn energies_of_the_opponents_active_return_to_the_deck() {
    const TEXT: &str = "のぞむなら、相手のバトルポケモンについているエネルギーを2個選び、相手の山札にもどして切る。";
    let start = |energies: &[CardId]| {
        let active = pokemon(PLAIN).energies(energies.to_vec());
        let opponent = Side::new().active(active);
        let holder = with_text(Some((90, None)), TEXT);
        let mut game = holder_game(holder, HOLDER.into(), Side::new(), opponent);
        game.state_mut().take_events();
        game.use_attack(0);
        game
    };
    let attached = |game: &Game| game.active(OPPONENT).energies().len();
    let mut returned = start(&[FIRE, GRASS, GRASS]);
    returned.yes();
    pick(&mut returned, GRASS);
    assert!(!returned.offers(Choice::Done));
    pick(&mut returned, FIRE);
    returned.decision();
    assert_eq!(counters(&returned, OPPONENT), 9);
    assert_eq!(attached(&returned), 1);
    // 次の番に 1 枚引いても、もどした 2 枚と合わせて 8 枚から減るのは 1 枚。
    assert_eq!(returned.ids(OPPONENT, Zone::Deck).len(), 7);
    assert_eq!(shuffles(&mut returned), [OPPONENT]);

    let mut declined = start(&[FIRE, GRASS]);
    declined.no();
    declined.decision();
    assert_eq!(attached(&declined), 2);
    assert_eq!(shuffles(&mut declined), []);
}

/// 「おいしげる」で 2 個ぶんになった草エネルギーは、1 枚を 2 個として選べる（公式 Q&A のフライゴン）。
#[test]
fn one_energy_that_counts_as_two_is_enough() {
    let text = "のぞむなら、相手のバトルポケモンについているエネルギーを2個選び、相手の山札にもどして切る。";
    let doubling = "このポケモンがいるかぎり、自分のポケモン全員についている「基本草エネルギー」は、それぞれ草エネルギー2個ぶんとしてはたらく。この特性の効果は重ならない。";
    let mut doubler = named(OTHER, "ふやすポケモン", 100);
    doubler.abilities.push(ability(doubling));
    let mut all = cards(with_text(Some((90, None)), text), no_card());
    all.push(CardData::Pokemon(doubler));
    // 1 枚を 2 個としても、1 個ずつ 2 枚でも選べる。
    for both in [false, true] {
        let active = pokemon(PLAIN).energies([FIRE, GRASS]);
        let opponent = Side::new().active(active).bench(OTHER);
        let you = Side::new().active(HOLDER);
        let mut game = scenario_of(all.clone(), you, opponent).build();
        game.state_mut().take_events();
        game.use_attack(0);
        game.yes();
        pick(&mut game, GRASS);
        if both {
            pick(&mut game, FIRE);
        } else {
            game.done();
        }
        assert_eq!(game.waiting(), (OPPONENT, DecisionKind::MainAction));
        let left = game.active(OPPONENT).energies().to_vec();
        let left: Vec<CardId> = left.into_iter().map(|card| game.id_of(card)).collect();
        assert_eq!(left, if both { vec![] } else { vec![FIRE] });
        assert_eq!(shuffles(&mut game), [OPPONENT]);
    }
}

/// 選択肢の番号が枚数になる。山札より多くは選べない（公式の記述なし）。
#[effect_test("のぞむなら、自分の山札を上から10枚までトラッシュし、その枚数×10ダメージ追加。")]
fn damage_for_each_card_discarded_from_the_deck() {
    const TEXT: &str =
        "のぞむなら、自分の山札を上から10枚までトラッシュし、その枚数×10ダメージ追加。";
    let start = |deck: usize| {
        let holder = with_text(Some((120, PLUS)), TEXT);
        let you = Side::new().deck(vec![GRASS; deck]);
        let mut game = holder_game(holder, HOLDER.into(), you, plain());
        game.use_attack(0);
        game
    };
    for (deck, most) in [(12, 10), (10, 10), (3, 3), (1, 1)] {
        for count in [0, 1, most] {
            let mut game = start(deck);
            assert_eq!(game.decision().choices().len(), usize::from(most) + 1);
            game.choose_option(count);
            game.decision();
            assert_eq!(counters(&game, OPPONENT), 12 + u16::from(count));
            let discarded = usize::from(count);
            assert_eq!(game.ids(YOU, Zone::Discard).len(), discarded);
            assert_eq!(game.ids(YOU, Zone::Deck).len(), deck - discarded);
        }
    }
    let mut empty = start(0);
    empty.decision();
    assert_eq!(counters(&empty, OPPONENT), 12);
}

#[effect_test(
    "自分の山札から、にげるためのエネルギーが4個のポケモンを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。"
)]
fn pokemon_are_searched_by_their_retreat_cost() {
    const TEXT: &str = "自分の山札から、にげるためのエネルギーが4個のポケモンを3枚まで選び、相手に見せて、手札に加える。そして山札を切る。";
    let mut heavy = named(OTHER, "おもいポケモン", 100);
    heavy.retreat = RetreatCost(4);
    let mut all = cards(with_text(None, TEXT), no_card());
    all.push(CardData::Pokemon(heavy));
    let deck = [OTHER, PLAIN, OTHER, FIRE, OTHER, OTHER];
    let you = Side::new().active(HOLDER).deck(deck);
    let mut game = scenario_of(all, you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [OTHER]);
    for _ in 0..3 {
        pick(&mut game, OTHER);
    }
    game.decision();
    assert_eq!(game.ids(YOU, Zone::Hand), [OTHER; 3]);
    assert_eq!(known_to_other(&game, YOU, Zone::Hand), [OTHER; 3]);
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 3);
}

/// もどすカードは相手に見せない。自分は、いちばん下にあると分かる。
#[effect_test(
    "自分の番に1回使える。自分の山札を1枚引く。その後、のぞむなら、自分の手札を1枚選び、山札の下にもどす。"
)]
fn a_card_goes_to_the_bottom_after_drawing() {
    const TEXT: &str = "自分の番に1回使える。自分の山札を1枚引く。その後、のぞむなら、自分の手札を1枚選び、山札の下にもどす。";
    let start = |deck: &[CardId]| {
        let you = Side::new().hand([GRASS]).deck(deck.to_vec());
        holder_game(with_ability(TEXT), HOLDER.into(), you, plain())
    };
    let usable = |game: &mut Game| {
        let choices = game.decision().choices().to_vec();
        let mut abilities = choices.into_iter();
        abilities.find(|choice| matches!(choice, Choice::UseAbility { .. }))
    };
    for returns in [true, false] {
        let mut game = start(&[LEAF, FIRE, FIRE]);
        let ability = usable(&mut game).unwrap();
        game.apply(ability);
        if returns {
            game.yes();
            assert_eq!(offered(&mut game), [GRASS, LEAF]);
            pick(&mut game, GRASS);
        } else {
            game.no();
        }
        main_phase(&mut game);
        assert!(usable(&mut game).is_none());
        let deck: &[CardId] = if returns {
            &[FIRE, FIRE, GRASS]
        } else {
            &[FIRE, FIRE]
        };
        assert_eq!(game.ids(YOU, Zone::Deck), deck);
        assert_eq!(known_to_other(&game, YOU, Zone::Deck), []);
        assert_eq!(known_to_other(&game, YOU, Zone::Hand), []);
        let mine = game.state().observe(YOU);
        let positions = mine.player(YOU).deck().positions().len();
        assert_eq!(positions, usize::from(returns));
    }
    // 引けなければ使えない（公式 Q&A のブルンゲル「しんかいドロー」）。
    assert!(usable(&mut start(&[])).is_none());
}

/// 使っているカードは、まだトラッシュに無い。
#[effect_test(
    "自分のバトルポケモンのHPを「30」回復する。自分のトラッシュにある「{card_name}」（このカードをのぞく）1枚につき、回復するHPは「30」多くなる。"
)]
fn healing_grows_with_the_same_cards_in_the_discard_pile() {
    let text = "自分のバトルポケモンのHPを「30」回復する。自分のトラッシュにある「トレーナーズ8」（このカードをのぞく）1枚につき、回復するHPは「30」多くなる。";
    for (discard, left) in [(&[][..], 7), (&[CARD, FIRE, CARD], 1)] {
        let you = Side::new()
            .active(pokemon(PLAIN).counters(10))
            .discard(discard.to_vec());
        let mut game = card_game(TrainerKind::Item, text, you, plain());
        play(&mut game);
        assert_eq!(counters(&game, YOU), left);
        assert_eq!(game.ids(YOU, Zone::Discard).len(), discard.len() + 1);
    }
}

/// 「伝説」とつくスタジアムが出ているときだけ、使ったカードが手札にもどる。サポートを使ったことは残る。
#[effect_test(
    "自分の山札を2枚引く。その後、名前に「伝説」とつくスタジアムが場に出ているなら、この「{card_name}」はトラッシュせず、手札にもどす。"
)]
fn a_used_supporter_returns_to_the_hand() {
    let text = "自分の山札を2枚引く。その後、名前に「伝説」とつくスタジアムが場に出ているなら、この「トレーナーズ8」はトラッシュせず、手札にもどす。";
    let start = |stadium: &str, deck: usize| {
        let card = trainer(CARD.0, TrainerKind::Supporter, text);
        let mut all = cards(holder(), card);
        all.retain(|card| card.id() != FIELD);
        all.push(trainer_named(
            FIELD,
            stadium,
            TrainerKind::Stadium,
            NOT_TESTED,
        ));
        let you = plain().hand([CARD]).deck(vec![GRASS; deck]).stadium(FIELD);
        scenario_of(all, you, plain()).build()
    };
    let mut returned = start("伝説の海", 3);
    play(&mut returned);
    main_phase(&mut returned);
    let hand = sorted(returned.ids(YOU, Zone::Hand));
    assert_eq!(hand, [CARD, GRASS, GRASS]);
    assert_eq!(returned.ids(YOU, Zone::Discard), []);
    assert_eq!(returned.ids(YOU, Zone::Playing), []);
    assert_eq!(known_to_other(&returned, YOU, Zone::Hand), [CARD]);
    let card = returned.in_hand(YOU, CARD);
    assert!(!returned.offers(Choice::Play { card }));

    let mut discarded = start("ふつうの海", 3);
    play(&mut discarded);
    assert_eq!(discarded.ids(YOU, Zone::Hand), [GRASS, GRASS]);
    assert_eq!(discarded.ids(YOU, Zone::Discard), [CARD]);

    // 引けなければ使えない（公式の記述なし）。
    let mut empty = start("伝説の海", 0);
    let card = empty.in_hand(YOU, CARD);
    assert!(!empty.offers(Choice::Play { card }));
}

/// 見せるポケモンに、手札の化石は選べない（公式 Q&A のカクレオン「カラフルウィップ」）。
#[test]
fn fossils_in_the_hand_are_not_shown_as_pokemon() {
    let text =
        "自分の手札からポケモンを好きなだけ相手に見せて、見せたポケモンのタイプの数×30ダメージ。";
    let mut fossil = trainer(CARD.0, TrainerKind::Item, NOT_TESTED);
    if let CardData::Trainer(card) = &mut fossil {
        card.fossil = Some(crate::data::Fossil {
            hp: ptcg_engine::Hp(60),
            pokemon_type: EnergyType::Colorless,
            abilities: Vec::new(),
        });
    }
    let all = cards(with_text(Some((30, TIMES)), text), fossil);
    let you = Side::new().active(HOLDER).hand([CARD, LEAF]);
    let mut game = scenario_of(all, you, plain()).build();
    game.use_attack(0);
    assert_eq!(offered(&mut game), [LEAF]);
}
