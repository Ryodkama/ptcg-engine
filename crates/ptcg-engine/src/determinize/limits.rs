//! 保存データと、外からの組み立てで受け取る量の上限。
//!
//! 書き間違いや壊れたデータで、読み込みや探索が終わらなくなったり、プロセスが落ちたりしないようにする。
//! 上限は、実際のカードと対戦に十分な大きさにする。悪意のあるデータをすべて防ぐものではない。

use std::fmt;

use crate::effect::{MAX_WORK, work};
use crate::stack::Frame;
use crate::state::GameState;

/// 起きたことの記録の数の上限。記録が増えるのは判断に答えたときなので、判断の数がこれより少ない対戦では
/// 届かない。
const MAX_RECORDS: usize = 10_000;

/// 受けている、期間つきの効果の数の上限。
const MAX_EFFECTS: usize = 1_000;

/// 処理のスタックの段の数の上限。
const MAX_FRAMES: usize = 1_000;

/// 受け取る量の上限を超えたもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Excess {
    /// 効果の木が深すぎるか、くり返しやコインの回数が多すぎる。
    EffectTree,
    /// 受けている効果が多すぎる。
    Effects,
    /// 使った特性や、きぜつしたポケモンなど、これまでに起きたことの記録が多すぎる。
    Records,
}

impl fmt::Display for Excess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Excess::EffectTree => "効果の入れ子が深すぎるか、くり返しやコインの回数が多すぎる",
            Excess::Effects => "受けている効果が多すぎる",
            Excess::Records => "これまでに起きたことの記録が多すぎる",
        })
    }
}

/// `records` 個の記録と `effects` 個の効果が、上限に収まるか。
pub(super) fn check_counts(records: usize, effects: usize) -> Result<(), Excess> {
    if records > MAX_RECORDS {
        Err(Excess::Records)
    } else if effects > MAX_EFFECTS {
        Err(Excess::Effects)
    } else {
        Ok(())
    }
}

/// `state` にある効果と記録が、どれも上限に収まるか。
pub(super) fn check(state: &GameState) -> Result<(), Excess> {
    let history = state.history().len();
    let records = [
        state.used_abilities().len(),
        state.triggers().len(),
        state.ability_order().len(),
    ];
    let records = records.into_iter().fold(history, usize::saturating_add);
    let effects = state.effects();
    let on_players = [state.player_effects().len(), state.player_listeners().len()];
    let count = on_players
        .into_iter()
        .fold(effects.len(), usize::saturating_add);
    check_counts(records, count)?;
    if state.frames().count() > MAX_FRAMES {
        return Err(Excess::EffectTree);
    }
    let frames = state.frames().map(|frame| match frame {
        Frame::Effect(effect) => effect.work(),
        Frame::Attack(attack) => attack.resolver().work(),
        Frame::Trigger(trigger) => trigger.effects().map(work).try_fold(0, add),
        Frame::Setup(_)
        | Frame::Turn(_)
        | Frame::KnockOut(_)
        | Frame::Play(_)
        | Frame::Checkup(_) => Some(0),
        #[cfg(test)]
        Frame::Test(_) => Some(0),
    });
    let of_players = state.player_listeners().effects();
    let listeners = effects.listeners().chain(of_players).map(work);
    let total = frames.chain(listeners).try_fold(0, add);
    total.map(|_| ()).ok_or(Excess::EffectTree)
}

/// 手間の合計。どれかが大きすぎるか、合計が上限を超えれば `None`。
fn add(sum: u64, work: Option<u64>) -> Option<u64> {
    Some(sum.saturating_add(work?)).filter(|&sum| sum <= MAX_WORK)
}
