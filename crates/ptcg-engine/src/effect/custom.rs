//! カード固有の処理（[`Effect::Custom`]）の形。中身は `ptcg-cards` が持ち、カードの定義
//! （[`CardCatalog::custom_effect`](crate::CardCatalog::custom_effect)）から引く。
//!
//! docs/design-cards.md 9.2 の候補 B の「段階を分けて書く関数」。関数は盤面と変数を読むだけで、
//! 状態を変えるときと選ばせるときは、行う効果の木を返す。効果を解決し終えたら、返した段階から
//! もう一度呼ぶ。呼ぶ間の値は変数に入れるので、途中でも状態を複製・保存できる。

use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::state::GameState;

use super::eval::Scope;
use super::tree::{Cond, Effect, Expr, Var};

/// カード固有の処理。`stage` は、何段目から続けるか（最初は 0）。
pub type CustomFn = fn(&CustomCtx<'_>, CustomStage) -> CustomStep;

/// カード固有の処理の段階。
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct CustomStage(pub u8);

/// カード固有の処理の、次にすること。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustomStep {
    /// 終える。
    Done,
    /// 効果を行って終える。
    Run(Effect),
    /// 効果を行ってから、この段階で呼び直す。
    RunThen(Effect, CustomStage),
}

/// カード固有の処理が読める文脈。状態を変える操作は持たない。
pub struct CustomCtx<'a> {
    scope: Scope<'a>,
    source: CardIdx,
}

impl<'a> CustomCtx<'a> {
    pub(crate) fn new(scope: Scope<'a>, source: CardIdx) -> Self {
        Self { scope, source }
    }

    /// 今の状態。
    #[must_use]
    pub fn state(&self) -> &GameState {
        self.scope.state
    }

    /// 効果を使ったプレイヤー。
    #[must_use]
    pub fn owner(&self) -> PlayerId {
        self.scope.owner
    }

    /// 効果の出どころのカード。
    #[must_use]
    pub fn source(&self) -> CardIdx {
        self.source
    }

    /// 効果の出どころのポケモン。ポケモンの効果でなければ `None`。
    #[must_use]
    pub fn source_pokemon(&self) -> Option<PokemonId> {
        self.scope.pokemon
    }

    /// 変数に入れたカード。
    #[must_use]
    pub fn cards(&self, var: Var) -> &[CardIdx] {
        self.scope.vars.cards(var)
    }

    /// 変数に入れたポケモン。
    #[must_use]
    pub fn pokemon(&self, var: Var) -> &[PokemonId] {
        self.scope.vars.pokemon(var)
    }

    /// 式の値。
    #[must_use]
    pub fn eval(&self, expr: &Expr) -> u32 {
        self.scope.eval(expr)
    }

    /// 条件を満たすか。
    #[must_use]
    pub fn holds(&self, cond: &Cond) -> bool {
        self.scope.holds(cond)
    }
}
