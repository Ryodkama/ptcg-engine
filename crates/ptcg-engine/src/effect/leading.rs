//! 互換モードで、C++ 版が効果の前に確かめる条件を、効果の木の先頭から読み取る
//! （docs/design.md 7 章「C++ 版との互換モード」）。
//!
//! C++ 版は、ワザやトリガーの効果の並びの先頭に「対象のカードがある」などの条件を持ち、満たさなければ
//! ワザを選べず、トリガーは働かない。Rust 版の効果の木はその条件を持たないので、先頭の命令から
//! 同じ条件を組み立てる。先頭とは、順に行う並びの最初の命令で、条件だけの分岐（「〜なら」）は
//! 中に入ってたどる。

use crate::ids::{PlayerId, PokemonId};
use crate::state::GameState;

use super::eval::{Scope, Vars};
use super::tree::Effect;

/// 先頭の「〜なら」の条件をどう扱うか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LeadingIf {
    /// 条件も確かめる。C++ 版のトリガーは、効果文の「なら」も働く前に確かめる。
    Check,
    /// 条件は確かめずに中をたどる。C++ 版のワザの条件は、対象のカードの有無だけを見る。
    Skip,
}

/// `effect` の先頭の命令が取るカードがあり、`conds` が `Check` なら先頭の「〜なら」の条件も
/// 満たすか。先頭が山札を引く命令なら山札、カードを選ぶ命令なら選べるカードがあるかを見る。
/// ほかの命令から始まるなら `true`。
pub(crate) fn leading_sources_exist(
    state: &GameState,
    effect: &Effect,
    owner: PlayerId,
    pokemon: Option<PokemonId>,
    conds: LeadingIf,
) -> bool {
    let vars = Vars::default();
    let scope = Scope {
        state,
        owner,
        pokemon,
        vars: &vars,
    };
    let mut current = effect;
    loop {
        match current {
            Effect::Seq(effects) => match effects.first() {
                Some(first) => current = first,
                None => return true,
            },
            Effect::If {
                cond,
                then,
                otherwise: None,
            } => {
                if conds == LeadingIf::Check && !scope.holds(cond) {
                    return false;
                }
                current = then;
            }
            Effect::Draw { player, .. } => {
                return !state.zones(scope.player(*player)).deck().is_empty();
            }
            Effect::ChooseCards { from, filter, .. } => {
                return !scope.source_cards(*from, filter).is_empty();
            }
            Effect::If {
                otherwise: Some(_), ..
            }
            | Effect::ChooseOne { .. }
            | Effect::Optional { .. }
            | Effect::AndThen { .. }
            | Effect::Repeat { .. }
            | Effect::FlipCoins { .. }
            | Effect::FlipCoinForEach { .. }
            | Effect::LookAtDeckTop { .. }
            | Effect::LookAtDeckBottom { .. }
            | Effect::CollectCards { .. }
            | Effect::OrderForCoins { .. }
            | Effect::ChoosePokemon { .. }
            | Effect::MoveCards { .. }
            | Effect::MoveCardsRevealed { .. }
            | Effect::Reveal { .. }
            | Effect::DiscardDeckTop { .. }
            | Effect::ShuffleDeck { .. }
            | Effect::ShuffleHandIntoDeck { .. }
            | Effect::Clear(_)
            | Effect::CollectPokemon { .. }
            | Effect::PlaceDamageCounters { .. }
            | Effect::RemoveDamageCounters { .. }
            | Effect::Heal { .. }
            | Effect::AttachEnergy { .. }
            | Effect::Evolve { .. }
            | Effect::Switch { .. }
            | Effect::Damage(_)
            | Effect::ApplyCondition { .. }
            | Effect::ApplyContinuous { .. }
            | Effect::ApplyContinuousToPlayer { .. }
            | Effect::Listen { .. }
            | Effect::FailAttack
            | Effect::Custom(_) => return true,
        }
    }
}
