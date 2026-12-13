//! 効果の条件に使う、これまでに起きたことの記録（上級ガイド p.55〜56、63〜65）。
//!
//! 「きぜつしていたなら」「ベンチから出ていたなら」「回復していたなら」は効果ではないので、
//! ベンチにもどって受けていた効果がなくなっても判定できる。何回起きても 1 度だけ数える。
//! 記録するのは条件の判定に要るものだけで、出来事の列（`event`）とは別に持つ。
//! 出来事は作らない設定にできるが、条件の判定は設定にかかわらず同じにするため。
//! 「進化していたなら」は、場のポケモンが持つ進化した番から求めるので、ここでは持たない。

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};

use crate::ids::{PlayerId, PokemonId};
use crate::turn::TurnInfo;

/// 場のポケモンに、この番に起きたこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Happening {
    /// ベンチからバトル場に出た（にげる、入れ替え、きぜつのあとに出す）。
    MovedFromBench,
    /// HP を回復した。ダメカンを 1 個（10）以上取り除いたときだけ（上級ガイド p.65）。
    Healed,
}

/// 場のポケモン 1 匹に、ある番に起きたこと。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    turn: NonZeroU32,
    pokemon: PokemonId,
    happening: Happening,
}

/// これまでに起きたことの記録。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct History {
    /// プレイヤー 0 と 1 のポケモンが、最後にきぜつした番。
    knocked_out: [Option<NonZeroU32>; 2],
    /// 今の番に起きたこと。前の番の記録は、次に記録するときに捨てる。
    records: Vec<Record>,
}

impl History {
    /// 今の番 `turn` に、`pokemon` に `happening` が起きたと記録する。準備の間は記録しない。
    pub(crate) fn record(
        &mut self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
        happening: Happening,
    ) {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return;
        };
        self.records.retain(|record| record.turn == turn);
        let record = Record {
            turn,
            pokemon,
            happening,
        };
        if !self.records.contains(&record) {
            self.records.push(record);
        }
    }

    /// 今の番 `turn` に、`player` のポケモンがきぜつしたと記録する。準備の間は記録しない。
    pub(crate) fn record_knock_out(&mut self, turn: Option<TurnInfo>, player: PlayerId) {
        if let Some(turn) = turn {
            *self.knocked_out_mut(player) = Some(turn.number_nonzero());
        }
    }

    /// 今の番 `turn` に、`pokemon` に `happening` が起きたか。
    pub(crate) fn happened(
        &self,
        turn: Option<TurnInfo>,
        pokemon: PokemonId,
        happening: Happening,
    ) -> bool {
        let Some(turn) = turn.map(TurnInfo::number_nonzero) else {
            return false;
        };
        self.records.contains(&Record {
            turn,
            pokemon,
            happening,
        })
    }

    /// 今の番 `turn` の 1 つ前の番に、`player` のポケモンがきぜつしたか。
    /// 番の後のポケモンチェックできぜつしたときも、その番に数える。
    pub(crate) fn knocked_out_last_turn(&self, turn: Option<TurnInfo>, player: PlayerId) -> bool {
        let previous = turn.and_then(|turn| turn.number().checked_sub(1));
        let last = match player {
            PlayerId::P0 => self.knocked_out[0],
            PlayerId::P1 => self.knocked_out[1],
        };
        previous.is_some_and(|previous| last.map(NonZeroU32::get) == Some(previous))
    }

    fn knocked_out_mut(&mut self, player: PlayerId) -> &mut Option<NonZeroU32> {
        match player {
            PlayerId::P0 => &mut self.knocked_out[0],
            PlayerId::P1 => &mut self.knocked_out[1],
        }
    }
}
