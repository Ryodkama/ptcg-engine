//! デッキのファイルの読み込みと検証。ファイルの形は `ptcg-cli` と同じ。

use std::fs;
use std::path::Path;

use ptcg_cards::{CardDb, DECK_SIZE, DeckProblem};
use ptcg_engine::CardId;

use crate::error::DeckFileError;

/// `path` のデッキのファイルを読む。デッキの決まりは確かめない（[`deck_problems`]）。
///
/// # Errors
///
/// 読めないとき、[`parse_deck`] と同じとき。
pub fn read_deck(path: &Path) -> Result<Vec<CardId>, DeckFileError> {
    parse_deck(&fs::read_to_string(path).map_err(DeckFileError::Io)?)
}

/// デッキのファイルの中身を読む。1 行に `<枚数> <カード ID>`。`#` から行の終わりまでは読み飛ばす。
///
/// # Errors
///
/// 行の形が違うとき、枚数が 1〜60 でないとき、カードが無いとき。
pub fn parse_deck(text: &str) -> Result<Vec<CardId>, DeckFileError> {
    let mut cards = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (number, line) in (1..).zip(text.lines()) {
        let line = line.split('#').next().unwrap_or_default();
        let fields: Vec<&str> = line.split_whitespace().collect();
        let error = |reason| DeckFileError::Line { number, reason };
        let (count, id) = match fields.as_slice() {
            [] => continue,
            [count, id] => (*count, *id),
            _ => return Err(error("`<枚数> <カード ID>` の形でない")),
        };
        let count: usize = count.parse().map_err(|_| error("枚数が読めない"))?;
        if count == 0 || count > DECK_SIZE {
            return Err(error("枚数が 1〜60 でない"));
        }
        let id: u32 = id.parse().map_err(|_| error("カード ID が読めない"))?;
        cards.extend(std::iter::repeat_n(CardId(id), count));
    }
    if cards.is_empty() {
        return Err(DeckFileError::Empty);
    }
    Ok(cards)
}

/// デッキの問題の説明。対戦に使えるなら空。
#[must_use]
pub fn deck_problems(db: &CardDb, deck: &[CardId]) -> Vec<String> {
    match db.check_deck(deck) {
        Ok(()) => Vec::new(),
        Err(error) => error.0.iter().map(|p| describe(db, p)).collect(),
    }
}

/// 未対応のカードには名前を添える。
fn describe(db: &CardDb, problem: &DeckProblem) -> String {
    match problem {
        DeckProblem::Unsupported { id, .. } => match db.get(*id) {
            Some(card) => format!("{problem}：{}", card.name()),
            None => problem.to_string(),
        },
        DeckProblem::WrongSize(_)
        | DeckProblem::NoBasicPokemon
        | DeckProblem::MoreThanOneInGroup { .. }
        | DeckProblem::TooManyCopies { .. }
        | DeckProblem::UnknownCard(_) => problem.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;

    #[test]
    fn deck_text_lists_counts_and_ids() {
        let cards = parse_deck("\u{feff}# コメント\n2 10\n\n 1  20 # 名前\n").unwrap();
        assert_eq!(cards, [CardId(10), CardId(10), CardId(20)]);
        for (text, message) in [
            ("1 10\n10\n", "2 行目：`<枚数> <カード ID>` の形でない"),
            ("0 10\n", "1 行目：枚数が 1〜60 でない"),
            ("61 10\n", "1 行目：枚数が 1〜60 でない"),
            ("4 ピカ\n", "1 行目：カード ID が読めない"),
            ("# 空\n", "デッキにカードが無い"),
        ] {
            assert_eq!(parse_deck(text).unwrap_err().to_string(), message);
        }
    }

    #[test]
    fn problems_name_the_unsupported_card() {
        let cards = testing::cards();
        let [fire, _] = testing::decks();
        assert!(deck_problems(cards.db(), &fire).is_empty());
        let mut bad = fire;
        bad.truncate(58);
        bad.push(CardId(5));
        assert_eq!(
            deck_problems(cards.db(), &bad),
            [
                "デッキが 59 枚（60 枚にする）",
                "カード ID 5 は未対応（0 番目のワザ）：レンダコ"
            ]
        );
    }
}
