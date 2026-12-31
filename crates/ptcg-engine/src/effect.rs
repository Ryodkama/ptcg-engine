//! 効果の木と、効果を解決するフレーム（docs/design.md 5 章、docs/design-effects.md 2.3）。
//!
//! 効果は木構造の値（[`Effect`]）で表し、処理のスタックの [`EffectFrame`] が 1 段ずつ行う。
//! 効果の中の選択は、フレームが待っている選択と盤面から判断を作るので、途中でも状態を
//! 複製・保存できる。カード固有の処理は [`Effect::Custom`] から `ptcg-cards` の関数を呼ぶ。
//!
//! ワザの手順、トリガー、トレーナーズと特性は、[`EffectFrame::new`] で作ったフレームを
//! 積んで効果を解決する。ワザの効果では、ワザの効果を受けないポケモンへの命令を行わない
//! （docs/design-effects.md 4 章）。トレーナーズと特性を使えるか（使っても何も変わらないと
//! 分かっているか）は [`may_change`] で判定する。

mod change;
mod custom;
mod eval;
mod frame;
mod purpose;
mod size;
mod tree;
mod unread;
mod var_table;

pub(crate) use change::{
    SeenBy, cabt_attack_may_change, cabt_condition_holds, cabt_skips_check, declared_may_be_used,
    holds_now, holds_when_playing, may_change, picks_stadium,
};
pub use custom::{CustomCtx, CustomFn, CustomStage, CustomStep};
pub(crate) use eval::{
    attached_unit, can_enter_bench, enters_only_by_replacing, field_pokemon, matches_filter,
    pokemon_has_tag, same_name,
};
pub(crate) use frame::{Advance, EffectFrame, ToldCard, effect_with_cost};
pub use purpose::{ChoicePurpose, ChosenUse, Purpose};
pub(crate) use size::{MAX_WORK, work};
pub use tree::{
    AttackSource, CardFilter, CardSource, CardZone, Cmp, Cond, CustomId, Destination, Effect,
    EvolveTiming, Expr, Flips, LastAttacker, PlayerSpec, PokemonFilter, PokemonGroup,
    PokemonTraits, PrizeChange, Recipient, Selection, SwitchReceiver, Target, Var,
};

#[cfg(test)]
mod tests;
