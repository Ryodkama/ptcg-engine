//! Rust 版が書いた観測の行と、C++ 版のドライバーが書いた行を、対戦ごとに比べる。
//!
//! 最初に食い違った行だけを報告する。それより前の判断はすべて一致しているので、
//! 記録をその判断の直前まで（ドライバーが答えを進められなかったときは、その判断まで）で
//! 切ったものが、ずれを再現する最小の記録になる。

use std::collections::BTreeMap;

use crate::protocol::Event;
use crate::record::GameRecord;

/// 1 対戦の、最初の食い違い。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Divergence {
    /// 対戦の番号。
    pub(crate) index: u64,
    /// 食い違った行の位置（`game` の行が 0）。
    pub(crate) line: usize,
    /// 食い違った判断の番号。準備の前や結果の行なら `None`。
    pub(crate) decision: Option<usize>,
    /// ドライバーが `error` の行を書いた。観測は一致したが答えを進められなかったか、
    /// 観測を書けなかった。
    pub(crate) driver_error: bool,
    /// Rust 版の行。C++ 版の行のほうが多ければ `None`。
    pub(crate) expected: Option<String>,
    /// C++ 版の行。足りなければ `None`。
    pub(crate) actual: Option<String>,
}

/// ドライバーの出力を、`game <番号>` の行ごとに分ける。
pub(crate) fn split_games(output: &str) -> BTreeMap<u64, Vec<String>> {
    let mut games: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    let mut current = None;
    for line in output.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        if let Some(index) = line
            .strip_prefix("game ")
            .and_then(|i| i.parse::<u64>().ok())
        {
            current = Some(index);
        }
        if let Some(index) = current {
            games.entry(index).or_default().push(line.to_owned());
        }
    }
    games
}

/// `game` の観測の行と `actual` を比べる。一致すれば `None`。
pub(crate) fn compare(game: &GameRecord, actual: Option<&[String]>) -> Option<Divergence> {
    let actual = actual.unwrap_or_default();
    let at = (0..game.expected.len().max(actual.len()))
        .find(|&i| game.expected.get(i) != actual.get(i))?;
    let expected = game.expected.get(at).cloned();
    let actual = actual.get(at).cloned();
    let error = actual.as_deref().and_then(|l| l.strip_prefix("error "));
    let decision = error
        .or(expected.as_deref())
        .or(actual.as_deref())
        .and_then(decision_number);
    Some(Divergence {
        index: game.index,
        line: at,
        decision,
        driver_error: error.is_some(),
        expected,
        actual,
    })
}

/// 記録に残す判断の数。ドライバーが答えを進められなかったときは、その判断まで含める。
pub(crate) fn repro_decisions(divergence: &Divergence) -> Option<usize> {
    let n = divergence.decision?;
    Some(if divergence.driver_error { n + 1 } else { n })
}

/// 観測の行の、判断の番号。
fn decision_number(line: &str) -> Option<usize> {
    line.split(' ').next()?.parse().ok()
}

/// 判断を表す記録の行か。
pub(crate) fn is_decision(event: &Event) -> bool {
    match event {
        Event::First(_)
        | Event::Active(..)
        | Event::Bench(..)
        | Event::Main(..)
        | Event::DiscardEnergy(..)
        | Event::Switch(..)
        | Event::Promote(..)
        | Event::Prizes(..) => true,
        Event::Game(_) | Event::Deck(..) | Event::Shuffle(..) | Event::End => false,
    }
}

/// `decision` 番目の判断の直前までの記録。
pub(crate) fn prefix(game: &GameRecord, decision: usize) -> Vec<&Event> {
    let mut seen = 0;
    game.events
        .iter()
        .take_while(|event| {
            if is_decision(event) {
                seen += 1;
            }
            seen < decision && !matches!(event, Event::End)
        })
        .collect()
}

/// `decision` 番目の判断の記録（1 から数える）。
pub(crate) fn nth_decision(game: &GameRecord, decision: usize) -> Option<&Event> {
    game.events
        .iter()
        .filter(|e| is_decision(e))
        .nth(decision.checked_sub(1)?)
}

#[cfg(test)]
mod tests {
    use ptcg_engine::{CardId, PlayerId};

    use super::*;
    use crate::protocol::Action;

    fn game() -> GameRecord {
        GameRecord {
            index: 7,
            events: vec![
                Event::Game(7),
                Event::First(PlayerId::P0),
                Event::Active(PlayerId::P0, CardId(1)),
                Event::Main(PlayerId::P0, Action::End),
                Event::End,
            ],
            expected: [
                "game 7",
                "1 first",
                "2 active 0 1",
                "3 main 0 end",
                "result p1 9",
            ]
            .map(String::from)
            .to_vec(),
        }
    }

    fn lines(text: &str) -> Vec<String> {
        split_games(text).remove(&7).unwrap_or_default()
    }

    #[test]
    fn identical_output_matches() {
        let game = game();
        let actual = lines("game 7\n1 first\n2 active 0 1\n3 main 0 end\nresult p1 9\n");
        assert_eq!(compare(&game, Some(&actual)), None);
    }

    #[test]
    fn first_differing_line_is_reported_with_its_decision() {
        let game = game();
        let actual = lines("game 7\n1 first\n2 active 0 1,5\n3 main 0 end\nresult p0 9\n");
        let divergence = compare(&game, Some(&actual)).unwrap();
        assert_eq!(divergence.decision, Some(2));
        assert_eq!(divergence.expected.as_deref(), Some("2 active 0 1"));
        assert_eq!(divergence.actual.as_deref(), Some("2 active 0 1,5"));
        assert_eq!(divergence.line, 2);
        assert!(!divergence.driver_error);
        let prefix: Vec<String> = prefix(&game, repro_decisions(&divergence).unwrap())
            .iter()
            .map(|e| e.line())
            .collect();
        assert_eq!(prefix, ["game 7", "first 0"]);
        assert_eq!(nth_decision(&game, 1), Some(&Event::First(PlayerId::P0)));
    }

    /// 観測は一致したが答えを進められなかったときは、その答えまでを再現の記録に含める。
    #[test]
    fn driver_errors_keep_the_rejected_answer() {
        let game = game();
        let actual = lines("game 7\n1 first\n2 active 0 1\nerror 2 選択肢に無い 1\n");
        let divergence = compare(&game, Some(&actual)).unwrap();
        assert_eq!(divergence.decision, Some(2));
        assert!(divergence.driver_error);
        let prefix: Vec<String> = prefix(&game, repro_decisions(&divergence).unwrap())
            .iter()
            .map(|e| e.line())
            .collect();
        assert_eq!(prefix, ["game 7", "first 0", "active 0 1"]);
    }

    #[test]
    fn missing_or_extra_lines_diverge() {
        let game = game();
        let short = lines("game 7\n1 first\n");
        let divergence = compare(&game, Some(&short)).unwrap();
        assert_eq!(divergence.actual, None);
        assert_eq!(compare(&game, None).unwrap().actual, None);
        let long = lines("game 7\n1 first\n2 active 0 1\n3 main 0 end\nresult p1 9\nerror x\n");
        let divergence = compare(&game, Some(&long)).unwrap();
        assert_eq!(divergence.expected, None);
        assert_eq!(divergence.actual.as_deref(), Some("error x"));
    }

    #[test]
    fn output_is_split_by_game() {
        let games = split_games("noise\ngame 1\na\ngame 2\nb\nc\n");
        assert_eq!(games.len(), 2);
        assert_eq!(games[&2], ["game 2", "b", "c"]);
    }
}
