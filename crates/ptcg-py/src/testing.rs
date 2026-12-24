//! テストで使う架空のカードとデッキ。Python のテストと同じファイルを読む。

use ptcg_engine::CardId;

use crate::deck::parse_deck;
use crate::game::Cards;

pub(crate) fn cards() -> Cards {
    Cards::from_json(include_str!("../tests/data/cards.json")).unwrap()
}

/// 炎と水のデッキ。
pub(crate) fn decks() -> [Vec<CardId>; 2] {
    [
        include_str!("../tests/data/fire.txt"),
        include_str!("../tests/data/water.txt"),
    ]
    .map(|text| parse_deck(text).unwrap())
}
