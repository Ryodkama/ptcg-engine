//! 復元ポケモン（#328）が、対戦で働くことのテスト。
//!
//! 復元ポケモンは、たねポケモンでも進化ポケモンでもない（BW 期の公式ルール）。手札から場に出せず、「化石」のグッズなどの
//! 効果でだけベンチに出る。場に出たあとは、1 進化ポケモンに進化できる。

use ptcg_cards_macros::effect_test;
use ptcg_engine::testing::{Game, Scenario, Side, YOU, pokemon};
use ptcg_engine::{
    CardId, Choice, CoinFace, DecisionKind, GameState, Stage, StepResult, TrainerKind, Zone,
};

use super::more_tests::{ability_of, assert_main, basic_energy, card_of, choose, offered};
use crate::data::{CardData, Pokemon};
use crate::testing::{NOT_TESTED, ability, attack, basic, db, trainer};

/// 50 ダメージのワザを持つ、HP 200 のたねポケモン。
const FIGHTER: CardId = CardId(1);
/// HP 100 の復元ポケモン「リリーラ」。
const RESTORED: CardId = CardId(2);
/// 「リリーラ」から進化する 1 進化ポケモン。
const STAGE1: CardId = CardId(3);
/// `STAGE1` から進化する 2 進化ポケモン。
const STAGE2: CardId = CardId(4);
/// 確かめる効果文のトレーナーズ。
const CARD: CardId = CardId(5);
const FIRE: CardId = CardId(6);

const FOSSIL_TEXT: &str = "自分の山札を下から7枚見る。その中から「リリーラ」を1枚選び、ベンチに出してよい。残りのカードは山札にもどし、山札を切る。";
const DRUM_TEXT: &str = "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の山札の下にもどす。";
const TWIST_TEXT: &str = "おたがいのプレイヤーは、それぞれ、自分の番ごとにコインを1回投げてよい。オモテなら、自分の手札から復元ポケモンを1枚選び、ベンチに出す。";
const NEST_TEXT: &str = "自分の山札からたねポケモンを1枚選び、ベンチに出す。そして山札を切る。";
const CANDY_TEXT: &str = "自分の手札から2進化ポケモンを1枚選び、そのポケモンへと進化する自分の場のたねポケモンにのせ、1進化をとばして進化させる。（最初の自分の番や、出したばかりのポケモンには使えない。）";

fn of_stage(id: CardId, name: &str, stage: Stage, from: Option<&str>) -> Pokemon {
    let mut pokemon = basic(id.0, name, 100);
    pokemon.stage = stage;
    pokemon.evolves_from = from.map(str::to_owned);
    pokemon
}

fn cards(kind: TrainerKind, text: &str) -> Vec<CardData> {
    let mut fighter = basic(FIGHTER.0, "たたかう", 200);
    fighter.attacks.push(attack(Some((50, None)), ""));
    let mut restored = of_stage(RESTORED, "リリーラ", Stage::Restored, None);
    restored.abilities.push(ability(DRUM_TEXT));
    vec![
        CardData::Pokemon(fighter),
        CardData::Pokemon(restored),
        CardData::Pokemon(of_stage(
            STAGE1,
            "ふっかつ",
            Stage::Stage1,
            Some("リリーラ"),
        )),
        CardData::Pokemon(of_stage(
            STAGE2,
            "おおきい",
            Stage::Stage2,
            Some("ふっかつ"),
        )),
        trainer(CARD.0, kind, text),
        basic_energy(FIRE, "炎", ptcg_engine::EnergyType::Fire),
    ]
}

fn scenario(kind: TrainerKind, text: &str, you: Side) -> Scenario {
    let opponent = side().active(FIGHTER).deck([FIRE; 9]);
    Scenario::new(db(cards(kind, text)))
        .turn(3)
        .you(you)
        .opponent(opponent)
}

fn side() -> Side {
    Side::new().prizes([FIRE; 6])
}

fn evolve(game: &Game, into: CardId) -> Choice {
    Choice::Evolve {
        card: game.in_hand(YOU, into),
        target: game.bench(YOU, 0).card(),
    }
}

/// 手札からは場に出せない。
#[test]
fn a_restored_pokemon_is_not_played_from_the_hand() {
    let you = side().active(FIGHTER).hand([RESTORED, FIGHTER]);
    let mut game = scenario(TrainerKind::Item, NOT_TESTED, you.deck([FIRE; 9])).build();
    let [restored, fighter] = [RESTORED, FIGHTER].map(|id| game.in_hand(YOU, id));
    assert!(!game.offers(Choice::PlayBasic { card: restored }));
    assert!(game.offers(Choice::PlayBasic { card: fighter }));
}

/// 対戦準備で出せず、復元ポケモンだけの手札は引き直しになる。
#[test]
fn a_restored_pokemon_is_not_put_out_during_setup() {
    let mut deck = vec![FIGHTER; 8];
    deck.resize(60, RESTORED);
    let (mut setups, mut mulligans) = (0, 0);
    for seed in 0..20 {
        let cards = db(cards(TrainerKind::Item, NOT_TESTED));
        let decks = [deck.clone(), deck.clone()];
        let mut state = GameState::new(cards, decks, [seed; 32]).unwrap();
        loop {
            let StepResult::Decision(decision) = state.step() else {
                panic!("準備の途中で止まった");
            };
            let kind = decision.kind();
            if kind == DecisionKind::MainAction {
                break;
            }
            mulligans += usize::from(matches!(kind, DecisionKind::MulliganExtraDraw { .. }));
            if matches!(kind, DecisionKind::SetupActive | DecisionKind::SetupBench) {
                setups += 1;
                for card in decision.choices().iter().copied().filter_map(card_of) {
                    assert_eq!(state.card(card).unwrap().id(), FIGHTER);
                }
            }
            state.apply(decision.choices()[0]).unwrap();
        }
    }
    assert!(setups >= 40 && mulligans > 0, "{setups} {mulligans}");
}

/// 復元ポケモンだけのデッキは、たねポケモンが無いので使えない。
#[test]
fn a_deck_of_restored_pokemon_has_no_basic_pokemon() {
    let cards = db(cards(TrainerKind::Item, NOT_TESTED));
    let decks = [vec![RESTORED; 60], vec![RESTORED; 60]];
    assert!(GameState::new(cards, decks, [0; 32]).is_err());
}

/// 化石のグッズは、山札の下の 7 枚から出す。8 枚目より上は見ない。出した次の自分の番に、進化できる。
#[effect_test(
    "自分の山札を下から7枚見る。その中から「リリーラ」を1枚選び、ベンチに出してよい。残りのカードは山札にもどし、山札を切る。"
)]
fn a_fossil_item_restores_a_pokemon_from_the_bottom_of_the_deck() {
    let you = |deck: Vec<CardId>| side().active(FIGHTER).hand([CARD, STAGE1]).deck(deck);
    // 山札は上から並ぶ。
    let mut bottom = vec![FIRE; 9];
    bottom.push(RESTORED);
    let mut game = scenario(TrainerKind::Item, FOSSIL_TEXT, you(bottom)).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [RESTORED]);
    choose(&mut game, RESTORED);
    assert_main(&mut game, YOU);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), RESTORED);
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 9);
    let choice = evolve(&game, STAGE1);
    assert!(!game.offers(choice), "出した番には進化できない");
    game.end_turn();
    game.end_turn();
    game.apply(choice);
    assert_eq!(game.id_of(game.bench(YOU, 0).card()), STAGE1);

    let mut top = vec![RESTORED];
    top.extend([FIRE; 9]);
    let mut game = scenario(TrainerKind::Item, FOSSIL_TEXT, you(top)).build();
    game.play(CARD);
    while game.waiting().1 != DecisionKind::MainAction {
        assert!(offered(&mut game).is_empty());
        game.done();
    }
    assert_eq!(game.ids(YOU, Zone::Deck).len(), 10);
}

/// 「たねポケモン」を選ぶ効果では、復元ポケモンを選べない。
#[test]
fn a_restored_pokemon_is_not_a_basic_pokemon() {
    let you = side().active(FIGHTER).hand([CARD]);
    let you = you.deck([RESTORED, FIGHTER, STAGE1]);
    let mut game = scenario(TrainerKind::Item, NEST_TEXT, you).build();
    game.play(CARD);
    assert_eq!(offered(&mut game), [FIGHTER]);
}

/// ふしぎなアメは「たねポケモン」にのせるので、復元ポケモンには使えない。
#[test]
fn a_rare_candy_does_not_evolve_a_restored_pokemon() {
    let you = side().active(FIGHTER).bench(RESTORED);
    let you = you.hand([CARD, STAGE2]).deck([FIRE; 9]);
    let mut game = scenario(TrainerKind::Item, CANDY_TEXT, you).build();
    let card = game.in_hand(YOU, CARD);
    assert!(!game.offers(Choice::Play { card }));
}

/// オモテのときだけ、手札の復元ポケモンを出せる。たねポケモンは選べない。
#[effect_test(
    "おたがいのプレイヤーは、それぞれ、自分の番ごとにコインを1回投げてよい。オモテなら、自分の手札から復元ポケモンを1枚選び、ベンチに出す。"
)]
fn a_stadium_puts_a_restored_pokemon_from_the_hand() {
    for (face, benched) in [(CoinFace::Heads, 1), (CoinFace::Tails, 0)] {
        let you = side().active(FIGHTER).hand([RESTORED, FIGHTER]);
        let you = you.deck([FIRE; 9]).stadium(CARD);
        let mut game = scenario(TrainerKind::Stadium, TWIST_TEXT, you)
            .coins([face])
            .build();
        game.apply(Choice::UseStadium);
        if benched == 1 {
            assert_eq!(offered(&mut game), [RESTORED]);
            choose(&mut game, RESTORED);
        }
        assert_main(&mut game, YOU);
        assert_eq!(game.ids(YOU, Zone::Hand).len(), 2 - benched);
        assert!(!game.offers(Choice::UseStadium), "番に 1 回");
    }
}

/// トラッシュにあるときに使い、山札のいちばん下にもどす。場にいるときは使えない。
#[effect_test(
    "この特性は、このカードがトラッシュにあるなら、自分の番に1回使える。このカードを、自分の山札の下にもどす。"
)]
fn a_restored_pokemon_returns_from_the_discard_pile_to_the_bottom_of_the_deck() {
    let you = side()
        .active(FIGHTER)
        .bench(pokemon(RESTORED))
        .discard([RESTORED])
        .deck([FIRE; 3]);
    let mut game = scenario(TrainerKind::Item, NOT_TESTED, you).build();
    let in_play = game.bench(YOU, 0).card();
    let choices = game.decision().choices().to_vec();
    let mut usable = choices
        .into_iter()
        .filter(|choice| matches!(choice, Choice::UseAbility { .. }));
    let choice = usable.next().unwrap();
    assert_eq!(usable.next(), None);
    assert_ne!(choice, ability_of(in_play));
    game.apply(choice);
    assert_main(&mut game, YOU);
    assert!(game.ids(YOU, Zone::Discard).is_empty());
    assert_eq!(game.ids(YOU, Zone::Deck), [FIRE, FIRE, FIRE, RESTORED]);
}

/// 「場のポケモンから進化する」トレーナーズは、復元ポケモンしかいなくても使える。
#[test]
fn trainers_evolve_a_restored_pokemon() {
    let soda = "自分の場のポケモン1匹から進化するカードを、自分の山札から1枚選び、そのポケモンにのせて進化させる。そして山札を切る。（最初の自分の番と、この番出したばかりのポケモンには使えない。）";
    let breeder = "自分の場のポケモンを2匹まで選び、そのポケモンから進化するカードを、自分の山札からそれぞれ1枚選び、それぞれにのせて進化させる。そして山札を切る。（最初の自分の番や、出したばかりのポケモンには使えない。）";
    for (kind, text) in [(TrainerKind::Item, soda), (TrainerKind::Supporter, breeder)] {
        let you = side().active(RESTORED).hand([CARD]);
        let mut game = scenario(kind, text, you.deck([STAGE2, STAGE1, FIRE])).build();
        game.play(CARD);
        while game.waiting().1 != DecisionKind::MainAction {
            let first = game.decision().choices()[0];
            game.apply(first);
        }
        assert_eq!(game.id_of(game.active(YOU).card()), STAGE1, "{text}");
    }
}

/// 偉大な大樹で進化させられるのは、たねポケモンだけ（公式 Q&A のアーケンとスカイアローブリッジ）。
#[test]
fn a_stadium_for_basics_does_not_evolve_a_restored_pokemon() {
    const TREE: &str = "おたがいのプレイヤーは、自分の番ごとに1回、自分の場のたねポケモン1匹から進化する1進化ポケモンを、自分の山札から1枚選び、そのポケモンにのせて進化させてよい。進化したなら、続けて2進化ポケモンを1枚選び、進化させてよい。そして山札を切る。（最初の自分の番や、出したばかりのたねポケモンは進化させられない。）";
    const FROM_BASIC: CardId = CardId(7);
    let basic_line = of_stage(FROM_BASIC, "たたかうよ", Stage::Stage1, Some("たたかう"));
    let mut cards = cards(TrainerKind::Stadium, TREE);
    cards.push(CardData::Pokemon(basic_line));
    let you = side()
        .active(FIGHTER)
        .bench(RESTORED)
        .deck([STAGE1, FROM_BASIC, FIRE])
        .stadium(CARD);
    let opponent = side().active(FIGHTER).deck([FIRE; 9]);
    let mut game = Scenario::new(db(cards))
        .turn(3)
        .you(you)
        .opponent(opponent)
        .build();
    game.apply(Choice::UseStadium);
    assert_eq!(offered(&mut game), [FROM_BASIC]);
    choose(&mut game, FROM_BASIC);
    assert_eq!(offered(&mut game), [FIGHTER]);
}
