//! 1 枚のために足した仕組み（#226）。

use ptcg_engine::{EffectPeriod, TriggerTiming};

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
