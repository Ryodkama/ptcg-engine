//! 句の型を言い回しごとに展開し、文に当てはめる。照合は登録の鍵と同じ
//! [`Template`] で行い、完全に当てはまったものだけを返す（docs/design-cards.md 10.4）。

use std::collections::BTreeMap;

use ptcg_cards::TemplateError;
use ptcg_cards::parts::{Params, Template, normalize};

use crate::phrase::{Bound, Keyed};
use crate::slot::{SlotValue, expand};

/// 展開した型の照合のしかた。
#[derive(Debug)]
enum Pattern {
    /// 変数の無い型。文と同じなら当てはまる。
    Exact(String),
    /// 変数のある型。
    Template(Template),
}

/// 句の型の表を、言い回しごとに展開して引ける形にしたもの。
#[derive(Debug)]
pub(crate) struct Matcher<T: 'static> {
    entries: Vec<(Pattern, &'static T, Vec<SlotValue>, Vec<String>)>,
    /// 型の、最初の変数より前の文字列ごとの、`entries` の位置。展開した型は数十万あるので、文の始めが合う
    /// 型だけを調べる。
    by_prefix: BTreeMap<String, Vec<usize>>,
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
            for expanded in expand(phrase.key()) {
                let key = normalize(&expanded.key);
                let prefix = key.split('{').next().unwrap_or_default();
                by_prefix
                    .entry(prefix.to_owned())
                    .or_default()
                    .push(entries.len());
                let pattern = match Template::parse(&key) {
                    Ok(Some(template)) => Pattern::Template(template),
                    Ok(None) => Pattern::Exact(key),
                    Err(error) => return Err((phrase.key(), error)),
                };
                entries.push((pattern, phrase, expanded.slots, expanded.labels));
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
            .filter_map(|(pattern, phrase, slots, labels)| {
                let params = match pattern {
                    Pattern::Exact(key) => (key == text).then(Params::default)?,
                    Pattern::Template(template) => template.matches(text)?,
                };
                Some(Matched {
                    phrase: *phrase,
                    bound: Bound {
                        params,
                        slots: slots.clone(),
                    },
                    labels: labels.clone(),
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
