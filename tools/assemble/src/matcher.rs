//! 句の型を言い回しごとに展開し、文に当てはめる。照合は登録の鍵と同じ
//! [`Template`] で行い、完全に当てはまったものだけを返す（docs/design-cards.md 10.4）。

use std::collections::BTreeMap;

use ptcg_cards::TemplateError;
use ptcg_cards::parts::{Params, Template, normalize};

use crate::phrase::{Bound, Keyed};
use crate::slot::Expanded;

/// 句の型の表を、文の始めで引ける形にしたもの。
///
/// 変数が 2 つ以上ある型をすべて展開すると数百万になるので、型の始めにある変数だけを先に展開し、残りは文に
/// 当てはめるときに展開する。
#[derive(Debug)]
pub(crate) struct Matcher<T: 'static> {
    entries: Vec<(Expanded, &'static T)>,
    /// 型の、最初の変数より前の文字列ごとの、`entries` の位置。文の始めが合う型だけを調べる。
    by_prefix: BTreeMap<String, Vec<usize>>,
}

/// 変数の中身を問わなければ、型 `key` が文 `text` に当てはまりうるか。
fn may_match(key: &str, text: &str) -> bool {
    let mut parts = key.split('{');
    let Some(mut rest) = parts.next().and_then(|head| text.strip_prefix(head)) else {
        return false;
    };
    let mut last = None;
    for part in parts {
        let literal = part.split_once('}').map_or("", |(_, literal)| literal);
        let Some((_, after)) = rest.split_once(literal) else {
            return false;
        };
        rest = after;
        last = Some(literal);
    }
    last.map_or(rest.is_empty(), |literal| text.ends_with(literal))
}

/// 型 `key` の書き方が正しいか。変数の表の言い回しは、1 つずつ確かめる。
fn check(key: &Expanded) -> Result<(), TemplateError> {
    let mut key = key.clone();
    while let Some(next) = key.step().map(Iterator::collect::<Vec<_>>) {
        for expanded in &next {
            let mut one = expanded.clone();
            while let Some(first) = one.step().and_then(|mut all| all.next()) {
                one = first;
            }
            Template::parse(&one.key)?;
        }
        let Some(first) = next.into_iter().next() else {
            return Ok(());
        };
        key = first;
    }
    Template::parse(&key.key).map(|_| ())
}

/// 文に当てはまった句の型と値。
#[derive(Debug, Clone)]
pub(crate) struct Matched<T: 'static> {
    pub(crate) phrase: &'static T,
    pub(crate) bound: Bound,
    /// 組み立てだけが使う変数に当てはまった言い回し。
    pub(crate) labels: Vec<String>,
}

impl<T: Keyed> Matcher<T> {
    /// 表を展開する。型の書き方が誤っていれば、その型の鍵と誤り。
    pub(crate) fn new(table: &'static [T]) -> Result<Self, (&'static str, TemplateError)> {
        Self::of_tables(&[table])
    }

    /// 2 つ以上の表を、1 つの表として展開する。
    pub(crate) fn of_tables(
        tables: &[&'static [T]],
    ) -> Result<Self, (&'static str, TemplateError)> {
        let mut entries = Vec::new();
        let mut by_prefix: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for phrase in tables.iter().copied().flatten() {
            let whole = Expanded::unexpanded(normalize(phrase.key()));
            check(&whole).map_err(|error| (phrase.key(), error))?;
            let first = whole.step().filter(|_| whole.key.starts_with('{'));
            let first = first.map(Iterator::collect);
            let expanded = first.unwrap_or_else(|| vec![whole]);
            for entry in expanded {
                let prefix = entry.key.split('{').next().unwrap_or_default();
                by_prefix
                    .entry(prefix.to_owned())
                    .or_default()
                    .push(entries.len());
                entries.push((entry, phrase));
            }
        }
        Ok(Self { entries, by_prefix })
    }

    /// 正規化した文 `text` に当てはまる型。2 つ以上の型に当てはまれば、それらの鍵を `Err` で返す。
    pub(crate) fn find(&self, text: &str) -> Result<Option<Matched<T>>, Vec<&'static str>> {
        let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        let mut candidates: Vec<usize> = ends
            .filter_map(|end| self.by_prefix.get(text.get(..end)?))
            .flatten()
            .copied()
            .collect();
        candidates.sort_unstable();
        let mut found: Vec<Matched<T>> = candidates
            .into_iter()
            .filter_map(|index| self.entries.get(index))
            .flat_map(|(entry, phrase)| {
                let expanded = entry.clone().expand(&|key| may_match(key, text));
                expanded.into_iter().map(move |e| (e, *phrase))
            })
            .filter_map(|(expanded, phrase)| {
                let params = match Template::parse(&expanded.key).ok()? {
                    Some(template) => template.matches(text)?,
                    None => (expanded.key == text).then(Params::default)?,
                };
                Some(Matched {
                    phrase,
                    bound: Bound {
                        params,
                        slots: expanded.slots,
                    },
                    labels: expanded.labels,
                })
            })
            .collect();
        match found.len() {
            0 | 1 => Ok(found.pop()),
            _ => Err(found.iter().map(|m| m.phrase.key()).collect()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrase::{Follow, Phrase, Piece};

    const TABLE: &[Phrase] = &[
        Phrase {
            key: "自分の山札を{n}枚引く。",
            build: |_, _| Ok(Piece::Fail),
            follow: Follow::Nothing,
        },
        Phrase {
            key: "自分の山札を2枚引く。",
            build: |_, _| Ok(Piece::Fail),
            follow: Follow::Nothing,
        },
        Phrase {
            key: "{who}を{condition}にする。",
            build: |_, _| Ok(Piece::Fail),
            follow: Follow::Nothing,
        },
    ];

    #[test]
    fn two_matching_phrases_are_ambiguous() {
        let matcher = Matcher::new(TABLE).unwrap();
        assert_eq!(
            matcher.find("自分の山札を2枚引く。").unwrap_err(),
            ["自分の山札を{n}枚引く。", "自分の山札を2枚引く。"]
        );
        assert_eq!(
            matcher
                .find("自分の山札を3枚引く。")
                .unwrap()
                .unwrap()
                .bound
                .params
                .n(0),
            Ok(3)
        );
    }

    #[test]
    fn slots_match_only_their_vocabulary() {
        let matcher = Matcher::new(TABLE).unwrap();
        let matched = matcher
            .find("このポケモンをねむりにする。")
            .unwrap()
            .unwrap();
        assert_eq!(matched.labels, ["このポケモン"]);
        assert!(
            matcher
                .find("ベンチのポケモンをねむりにする。")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn malformed_phrase_types_are_errors() {
        const BAD: &[Phrase] = &[Phrase {
            key: "{x}を引く。",
            build: |_, _| Ok(Piece::Fail),
            follow: Follow::Nothing,
        }];
        assert_eq!(
            Matcher::new(BAD).unwrap_err(),
            (
                "{x}を引く。",
                TemplateError::UnknownPlaceholder("x".to_owned())
            )
        );
    }
}
