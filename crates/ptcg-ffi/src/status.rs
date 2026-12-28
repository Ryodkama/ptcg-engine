//! 対戦が何を待っているかを、数値だけで表したもの。

use ptcg_api::{End, Waiting};
use ptcg_engine::PlayerId;

use crate::error::Failure;

/// [`Status::waiting`] の値。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum WaitingCode {
    /// プレイヤーの答え。
    Decision = 1,
    /// コインの結果。
    Chance = 2,
    /// 何も待っていない。対戦が終わった。
    Finished = 3,
}

/// [`Status::end`] の値。続いていれば 0。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum EndCode {
    /// 勝敗が決まった。
    Win = 1,
    /// 引き分け。
    Draw = 2,
    /// ルールの外の理由で負けにした。
    Forfeit = 3,
    /// 判断か処理の数の上限で打ち切った。
    LimitReached = 4,
    /// エンジンの不具合で続けられない。
    Fault = 5,
}

/// 対戦が何を待っているか。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Status {
    /// [`WaitingCode`]。
    pub waiting: i32,
    /// 答えるプレイヤー。いなければ -1。
    pub player: i32,
    /// 選べる答えか、コインの結果の数。実際の対戦の判断では、相手の手札が分かるので -1。
    pub count: i32,
    /// [`EndCode`]。続いていれば 0。
    pub end: i32,
    /// 勝ったプレイヤー。いなければ -1。
    pub winner: i32,
}

impl Status {
    pub(crate) fn new(waiting: &Waiting, choices: Option<usize>) -> Self {
        let none = Self {
            waiting: WaitingCode::Finished as i32,
            player: -1,
            count: 0,
            end: 0,
            winner: -1,
        };
        let over = |end: EndCode| Self {
            end: end as i32,
            ..none
        };
        match waiting {
            Waiting::Decision(player) => Self {
                waiting: WaitingCode::Decision as i32,
                player: number(*player),
                count: choices.map_or(-1, count),
                ..none
            },
            Waiting::Chance(node) => Self {
                waiting: WaitingCode::Chance as i32,
                count: count(node.outcomes().len()),
                ..none
            },
            Waiting::Finished(end) => match end {
                End::Win(player) => Self {
                    winner: number(*player),
                    ..over(EndCode::Win)
                },
                End::Draw => over(EndCode::Draw),
                End::Forfeit { loser, .. } => Self {
                    winner: number(loser.opponent()),
                    ..over(EndCode::Forfeit)
                },
                End::LimitReached => over(EndCode::LimitReached),
                End::Fault => over(EndCode::Fault),
            },
        }
    }
}

pub(crate) fn count(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn number(player: PlayerId) -> i32 {
    match player {
        PlayerId::P0 => 0,
        PlayerId::P1 => 1,
    }
}

/// 0 か 1 のプレイヤー。
pub(crate) fn player(number: i32) -> Result<PlayerId, Failure> {
    match number {
        0 => Ok(PlayerId::P0),
        1 => Ok(PlayerId::P1),
        other => Err(Failure::argument(format!(
            "プレイヤー {other} は無い（0 か 1）"
        ))),
    }
}

/// 番号で選んだ 1 つ。
pub(crate) fn pick<T: Copy>(items: &[T], index: i32) -> Result<T, Failure> {
    let item = usize::try_from(index).ok().and_then(|i| items.get(i));
    item.copied().ok_or_else(|| {
        let len = items.len();
        Failure::argument(format!("番号 {index} は無い（{len} 個）"))
    })
}
