//! 配列の並びと意味。Python から読める表にする。

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::Serialize;

use super::vocabulary::{self, Vocabulary};
use super::{NO_ROW, Table, cards};

/// 並びと意味の版。列、列の順、値の意味、語彙のどれかを変えたら上げる。
pub const SCHEMA_VERSION: u32 = 21;

/// 列の値の意味。
#[derive(Debug, Clone, Copy)]
pub(super) enum Meaning {
    /// 大小に意味のある数。
    Number,
    /// 0 か 1。
    Flag,
    /// 語彙の番号。0 は「無し」。
    Category(Vocabulary),
    /// カードの番号。カードの表の行で、0 は「無し」か「見えない」。
    Card,
    /// 同じ対戦の `entities` の行。-1 は「無し」か「見えない」。
    Entity,
    /// 大小に意味が無く、語彙も無い番号。等しいかだけを見る。
    Key,
}

impl Meaning {
    fn name(self) -> &'static str {
        match self {
            Meaning::Number => "number",
            Meaning::Flag => "flag",
            Meaning::Category(_) => "category",
            Meaning::Card => "card",
            Meaning::Entity => "entity",
            Meaning::Key => "key",
        }
    }

    /// 行が無いことを表す値。
    pub(super) fn padding(self) -> i32 {
        match self {
            Meaning::Entity => NO_ROW,
            Meaning::Number
            | Meaning::Flag
            | Meaning::Category(_)
            | Meaning::Card
            | Meaning::Key => 0,
        }
    }

    fn vocabulary(self) -> Option<Vocabulary> {
        match self {
            Meaning::Category(vocabulary) => Some(vocabulary),
            Meaning::Number | Meaning::Flag | Meaning::Card | Meaning::Entity | Meaning::Key => {
                None
            }
        }
    }
}

/// 列 1 つ。
#[derive(Debug, Clone)]
pub(super) struct Column {
    pub(super) name: Cow<'static, str>,
    pub(super) meaning: Meaning,
    pub(super) text: &'static str,
}

/// 固定の列を持つ行の型と、その列の表。書く順と表の順が、いつも同じになる。
macro_rules! row {
    ($(#[$doc:meta])* $row:ident { $($field:ident: $meaning:expr, $text:literal;)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Default)]
        pub(super) struct $row { $(pub(super) $field: i32,)+ }

        impl $row {
            pub(super) const COLUMNS: &'static [Column] = &[$(Column {
                name: std::borrow::Cow::Borrowed(stringify!($field)),
                meaning: $meaning,
                text: $text,
            }),+];

            pub(super) fn write(&self, values: &mut Vec<i32>) {
                values.extend_from_slice(&[$(self.$field),+]);
            }

            /// [`Self::write`] で書いた行を読む。
            #[allow(dead_code, reason = "読みもどさない行の型もある")]
            pub(super) fn read(values: &[i32; Self::COLUMNS.len()]) -> Self {
                let [$($field),+] = *values;
                Self { $($field),+ }
            }
        }
    };
}
pub(super) use row;

/// Python に渡す、並びと意味の表。
#[derive(Debug, Serialize)]
pub struct Schema {
    version: u32,
    dtype: &'static str,
    /// 配列の名前ごとの、列の順の一覧。
    tables: BTreeMap<&'static str, Vec<ColumnSchema>>,
    /// 語彙の名前ごとの、番号の順の名前。
    vocabularies: BTreeMap<&'static str, Vec<String>>,
}

#[derive(Debug, Serialize)]
struct ColumnSchema {
    name: String,
    meaning: &'static str,
    vocabulary: Option<&'static str>,
    /// `padded` で、足りない行を埋める値。
    padding: i32,
    description: &'static str,
}

/// 並びと意味の表を作る。
#[must_use]
pub fn schema() -> Schema {
    let cards = cards::columns();
    let tables = Table::ALL.map(|table| (table.name(), table.columns()));
    Schema {
        version: SCHEMA_VERSION,
        dtype: "int32",
        tables: tables
            .into_iter()
            .chain([("cards", cards.as_slice())])
            .map(|(name, columns)| (name, columns.iter().map(ColumnSchema::from).collect()))
            .collect(),
        vocabularies: vocabulary::ALL
            .into_iter()
            .map(|vocabulary| (vocabulary.name, vocabulary.entries()))
            .collect(),
    }
}

impl From<&Column> for ColumnSchema {
    fn from(column: &Column) -> Self {
        Self {
            name: column.name.clone().into_owned(),
            meaning: column.meaning.name(),
            vocabulary: column.meaning.vocabulary().map(|v| v.name),
            padding: column.meaning.padding(),
            description: column.text,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::hash::Fnv1a;

    /// 並びが変わったら失敗する。`SCHEMA_VERSION` を上げてから、値を書き直す。
    #[test]
    fn the_version_changes_with_the_layout() {
        let mut schema = schema();
        // 説明の文だけの変更では、版を上げない。
        for column in schema.tables.values_mut().flatten() {
            column.description = "";
        }
        let layout = Fnv1a::of(&serde_json::to_vec(&schema).unwrap()).finish();
        assert_eq!((SCHEMA_VERSION, layout), (21, 12_597_046_357_247_140_471));
    }

    #[test]
    fn names_are_unique_and_vocabularies_are_listed() {
        let schema = schema();
        assert_eq!(schema.vocabularies.len(), vocabulary::ALL.len());
        let mut used = BTreeSet::new();
        for (table, columns) in &schema.tables {
            let names: BTreeSet<&str> = columns.iter().map(|c| c.name.as_str()).collect();
            assert_eq!(names.len(), columns.len(), "{table}");
            used.extend(columns.iter().filter_map(|c| c.vocabulary));
        }
        assert_eq!(used, schema.vocabularies.keys().copied().collect());
        for (vocabulary, entries) in &schema.vocabularies {
            let names: BTreeSet<&String> = entries.iter().collect();
            assert_eq!(names.len(), entries.len(), "{vocabulary}");
            assert_eq!(entries[0], "none");
        }
    }
}
