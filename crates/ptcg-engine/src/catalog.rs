//! カードの定義を引く入口。ルールの処理が、`CardId` から必要な定義を引くのに使う。
//!
//! 定義そのもの（基本データの読み込みと検証）は `ptcg-cards` が持ち、[`CardCatalog`] を実装する。
//! engine が `ptcg-cards` に依存せずに定義を使えるよう、形だけをここで決める（依存性の逆転）。
//! 引ける内容は、ルールの処理が要るようになった Issue で足す。

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::ids::CardId;

/// `CardId` からカードの定義を引く。対戦の間は変わらない。
///
/// 状態は `Arc` で持ち、探索で複製しても定義は複製しない（docs/design.md 3 章）。
pub trait CardCatalog: Send + Sync {
    /// `id` のカードの種類。知らない ID なら `None`。
    fn kind(&self, id: CardId) -> Option<CardKind>;
}

/// カードの種類と、種類ごとにルールが使う定義。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardKind {
    /// ポケモン。
    Pokemon {
        /// 進化段階。
        stage: Stage,
    },
    /// 基本エネルギー。
    BasicEnergy {
        /// 出すエネルギーのタイプ。
        energy_type: EnergyType,
    },
}

impl CardKind {
    /// たねポケモンか。
    #[must_use]
    pub fn is_basic_pokemon(self) -> bool {
        match self {
            CardKind::Pokemon { stage } => stage == Stage::Basic,
            CardKind::BasicEnergy { .. } => false,
        }
    }
}

/// 進化段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// たね
    Basic,
    /// 1 進化
    Stage1,
    /// 2 進化
    Stage2,
}

/// ポケモンとエネルギーのタイプ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnergyType {
    /// 草
    Grass,
    /// 炎
    Fire,
    /// 水
    Water,
    /// 雷
    Lightning,
    /// 超
    Psychic,
    /// 闘
    Fighting,
    /// 悪
    Darkness,
    /// 鋼
    Metal,
    /// ドラゴン
    Dragon,
    /// フェアリー
    Fairy,
    /// 無色
    Colorless,
}

/// 最大 HP。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hp(pub u16);

/// 状態が持つカードの定義。
///
/// 定義は保存せず、比べもしない。保存と比較の対象は対戦の様子で、定義は復元する側が渡す。
#[derive(Clone)]
pub(crate) struct Catalog(Arc<dyn CardCatalog>);

impl Catalog {
    pub(crate) fn new(catalog: Arc<dyn CardCatalog>) -> Self {
        Self(catalog)
    }

    /// `id` のカードの種類。
    pub(crate) fn kind(&self, id: CardId) -> Option<CardKind> {
        self.0.kind(id)
    }

    /// `id` がたねポケモンか。知らない ID は、たねポケモンとして扱わない。
    pub(crate) fn is_basic_pokemon(&self, id: CardId) -> bool {
        self.kind(id).is_some_and(CardKind::is_basic_pokemon)
    }
}

impl fmt::Debug for Catalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // 定義の全部を出すと、状態の表示が読めなくなる。
        f.write_str("Catalog")
    }
}

impl PartialEq for Catalog {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for Catalog {}

#[cfg(test)]
pub(crate) mod testing {
    //! テストに使う架空のカードの定義。

    use std::collections::BTreeMap;

    use super::*;
    use crate::state::GameState;

    /// 架空のたねポケモン。
    pub(crate) const BASIC: CardId = CardId(1);
    /// 架空の別のたねポケモン。
    pub(crate) const OTHER_BASIC: CardId = CardId(2);
    /// 架空の 1 進化ポケモン。
    pub(crate) const STAGE1: CardId = CardId(3);
    /// 架空の基本エネルギー。
    pub(crate) const ENERGY: CardId = CardId(4);

    /// 決めた ID だけを知っている定義。
    struct Listed(BTreeMap<CardId, CardKind>);

    impl CardCatalog for Listed {
        fn kind(&self, id: CardId) -> Option<CardKind> {
            self.0.get(&id).copied()
        }
    }

    /// [`BASIC`]、[`OTHER_BASIC`]、[`STAGE1`]、[`ENERGY`] を知っている定義。
    pub(crate) fn sample() -> Arc<dyn CardCatalog> {
        let basic = CardKind::Pokemon {
            stage: Stage::Basic,
        };
        Arc::new(Listed(BTreeMap::from([
            (BASIC, basic),
            (OTHER_BASIC, basic),
            (
                STAGE1,
                CardKind::Pokemon {
                    stage: Stage::Stage1,
                },
            ),
            (
                ENERGY,
                CardKind::BasicEnergy {
                    energy_type: EnergyType::Fire,
                },
            ),
        ])))
    }

    /// どの ID もたねポケモンとして知っている定義。ルールに関係しない仕組みのテストに使う。
    struct AllBasic;

    impl CardCatalog for AllBasic {
        fn kind(&self, _id: CardId) -> Option<CardKind> {
            Some(CardKind::Pokemon {
                stage: Stage::Basic,
            })
        }
    }

    /// どの ID もたねポケモンとして知っている定義。
    pub(crate) fn all_basic() -> Arc<dyn CardCatalog> {
        Arc::new(AllBasic)
    }

    /// [`all_basic`] の定義で、JSON の値から状態を復元する。
    pub(crate) fn restore(value: serde_json::Value) -> Result<GameState, serde_json::Error> {
        GameState::restore(value, all_basic())
    }

    /// [`all_basic`] の定義で、JSON の文字列から状態を復元する。
    pub(crate) fn restore_json(json: &str) -> Result<GameState, serde_json::Error> {
        GameState::restore(&mut serde_json::Deserializer::from_str(json), all_basic())
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn only_basic_pokemon_is_basic() {
        let catalog = Catalog::new(sample());
        assert!(catalog.is_basic_pokemon(BASIC));
        assert!(!catalog.is_basic_pokemon(STAGE1));
        assert!(!catalog.is_basic_pokemon(ENERGY));
        assert!(!catalog.is_basic_pokemon(CardId(999)));
    }
}
