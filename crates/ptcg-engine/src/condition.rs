//! 特殊状態（docs/design-effects.md 7.1、公式の遊びかたのページ）。
//!
//! 特殊状態は場のポケモン（[`FieldPokemon`](crate::FieldPokemon)）が持ち、場を離れれば一緒に消える。ここは、
//! 特殊状態にする、回復する、ベンチにもどるか進化して回復する操作と、番の中の制限を持つ。
//! ポケモンチェックでの処理は `checkup`、こんらんのコインは `attack` が持つ。

use std::num::NonZeroU32;

use serde::{Deserialize, Deserializer, Serialize};

use crate::catalog::{CounterCondition, PokemonAction};
use crate::event::{Event, PokemonRef};
use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::state::{GameState, ZoneError};
use crate::zones::{FieldPokemon, Zone};

/// 特殊状態の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpecialCondition {
    /// どく。
    Poisoned,
    /// やけど。
    Burned,
    /// ねむり。
    Asleep,
    /// マヒ。
    Paralyzed,
    /// こんらん。
    Confused,
}

/// 場のポケモン 1 匹の特殊状態。どく・やけどはほかと重なり、ねむり・マヒ・こんらんは
/// 新しく受けたほうになる（あそびかた「特殊状態」）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecialConditions {
    poisoned: Option<Inflicted>,
    burned: Option<Inflicted>,
    exclusive: Option<Exclusive>,
}

/// どく・やけど 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Inflicted {
    /// 特殊状態にした効果が決めた、ポケモンチェックでのせるダメカンの数（「〜個になる」）。
    counters: Option<u8>,
}

/// ねむり・マヒ・こんらんのどれか 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Exclusive {
    Asleep,
    /// 回復を確かめるコインの数を効果文が決めたねむり（「このねむりで投げるコインは2回になり、すべてオモテが出ないと
    /// 回復しない」）。
    AsleepWith {
        coins: u8,
    },
    /// `since` の番に受けたマヒ。その番より後の持ち主の番を終えたら回復する。
    Paralyzed {
        since: NonZeroU32,
    },
    Confused,
    /// 特殊状態にした効果が決めた、コインがウラのときにのせるダメカンの数（「〜個になる」）のあるこんらん。
    ConfusedWith {
        counters: u8,
    },
}

/// 知らないキーを断って [`SpecialConditions`] を読む。
#[derive(Deserialize)]
#[serde(remote = "SpecialConditions", deny_unknown_fields)]
pub(crate) struct StrictConditions {
    #[serde(default, deserialize_with = "strict_inflicted")]
    poisoned: Option<Inflicted>,
    #[serde(default, deserialize_with = "strict_inflicted")]
    burned: Option<Inflicted>,
    #[serde(default, deserialize_with = "strict_exclusive")]
    exclusive: Option<Exclusive>,
}

fn strict_inflicted<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Inflicted>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Strict {
        #[serde(default)]
        counters: Option<u8>,
    }
    let read = Option::<Strict>::deserialize(deserializer)?;
    Ok(read.map(|Strict { counters }| Inflicted { counters }))
}

fn strict_exclusive<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Exclusive>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    enum Strict {
        Asleep,
        AsleepWith { coins: u8 },
        Paralyzed { since: NonZeroU32 },
        Confused,
        ConfusedWith { counters: u8 },
    }
    let read = Option::<Strict>::deserialize(deserializer)?;
    Ok(read.map(|read| match read {
        Strict::Asleep => Exclusive::Asleep,
        Strict::AsleepWith { coins } => Exclusive::AsleepWith { coins },
        Strict::Paralyzed { since } => Exclusive::Paralyzed { since },
        Strict::Confused => Exclusive::Confused,
        Strict::ConfusedWith { counters } => Exclusive::ConfusedWith { counters },
    }))
}

impl SpecialConditions {
    /// どの特殊状態でもない。
    pub(crate) const NONE: Self = Self {
        poisoned: None,
        burned: None,
        exclusive: None,
    };

    /// `turn` の番に `condition` を受けたあとの特殊状態。`counters` は、どく・やけど・こんらんにした効果が
    /// 決めた、のせるダメカンの数。ねむりなら、回復を確かめるコインの数。ねむり・マヒ・こんらんは、あとから
    /// 受けたものだけが残る。
    #[must_use]
    pub fn with(
        mut self,
        condition: SpecialCondition,
        counters: Option<u8>,
        turn: NonZeroU32,
    ) -> Self {
        self.inflict(condition, counters, turn);
        self
    }

    /// 特殊状態 `condition` になっているか。
    #[must_use]
    pub fn has(&self, condition: SpecialCondition) -> bool {
        match condition {
            SpecialCondition::Poisoned => self.poisoned.is_some(),
            SpecialCondition::Burned => self.burned.is_some(),
            SpecialCondition::Asleep | SpecialCondition::Paralyzed | SpecialCondition::Confused => {
                self.exclusive.map(Exclusive::condition) == Some(condition)
            }
        }
    }

    /// なっている特殊状態。ポケモンチェックで確かめる順。
    pub fn iter(&self) -> impl Iterator<Item = SpecialCondition> + '_ {
        const ALL: [SpecialCondition; 5] = [
            SpecialCondition::Poisoned,
            SpecialCondition::Burned,
            SpecialCondition::Asleep,
            SpecialCondition::Paralyzed,
            SpecialCondition::Confused,
        ];
        ALL.into_iter().filter(|&condition| self.has(condition))
    }

    /// 特殊状態が 1 つも無いか。
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// ルールで `action` ができないか。ねむりとマヒでは、ワザもにげるも使えない。
    pub(crate) fn restricts(&self, action: PokemonAction) -> bool {
        match action {
            PokemonAction::Attack | PokemonAction::Retreat => matches!(
                self.exclusive,
                Some(
                    Exclusive::Asleep | Exclusive::AsleepWith { .. } | Exclusive::Paralyzed { .. }
                )
            ),
        }
    }

    /// ねむりにした効果が決めた、回復を確かめるコインの数。すべてオモテのときだけ回復する。決めていないか、
    /// ねむりでなければ `None`。
    #[must_use]
    pub fn sleep_coins(&self) -> Option<u8> {
        match self.exclusive {
            Some(Exclusive::AsleepWith { coins }) => Some(coins),
            Some(
                Exclusive::Asleep
                | Exclusive::Paralyzed { .. }
                | Exclusive::Confused
                | Exclusive::ConfusedWith { .. },
            )
            | None => None,
        }
    }

    /// どく・やけどにした効果が決めた、のせるダメカンの数。決めていないか、なっていなければ `None`。
    #[must_use]
    pub fn inflicted_counters(&self, condition: CounterCondition) -> Option<u8> {
        let inflicted = match condition {
            CounterCondition::Poisoned => self.poisoned,
            CounterCondition::Burned => self.burned,
        };
        inflicted.and_then(|inflicted| inflicted.counters)
    }

    /// こんらんにした効果が決めた、のせるダメカンの数。決めていないか、こんらんでなければ `None`。
    #[must_use]
    pub fn confusion_counters(&self) -> Option<u8> {
        match self.exclusive {
            Some(Exclusive::ConfusedWith { counters }) => Some(counters),
            Some(
                Exclusive::Asleep
                | Exclusive::AsleepWith { .. }
                | Exclusive::Paralyzed { .. }
                | Exclusive::Confused,
            )
            | None => None,
        }
    }

    /// `condition` で、のせるダメカンの数を決めた効果も `counters` と同じか。受け直しても変わらない。
    pub(crate) fn is_inflicted(&self, condition: SpecialCondition, counters: Option<u8>) -> bool {
        let same = |inflicted: Option<Inflicted>| {
            inflicted.is_some_and(|inflicted| inflicted.counters == counters)
        };
        match condition {
            SpecialCondition::Poisoned => same(self.poisoned),
            SpecialCondition::Burned => same(self.burned),
            SpecialCondition::Asleep => self.has(condition) && self.sleep_coins() == counters,
            SpecialCondition::Paralyzed => self.has(condition),
            SpecialCondition::Confused => {
                self.has(condition) && self.confusion_counters() == counters
            }
        }
    }

    /// マヒを受けた番。マヒでなければ `None`。
    #[must_use]
    pub fn paralyzed_since(&self) -> Option<NonZeroU32> {
        match self.exclusive {
            Some(Exclusive::Paralyzed { since }) => Some(since),
            Some(
                Exclusive::Asleep
                | Exclusive::AsleepWith { .. }
                | Exclusive::Confused
                | Exclusive::ConfusedWith { .. },
            )
            | None => None,
        }
    }

    /// `turn` の番に `condition` を受ける。同じ種類を受け直したら、新しく受けたほうで上書きする
    /// （上級ガイド p.58）。ねむり・マヒ・こんらんで置き換わったものを返す。
    pub(crate) fn inflict(
        &mut self,
        condition: SpecialCondition,
        counters: Option<u8>,
        turn: NonZeroU32,
    ) -> Option<SpecialCondition> {
        let exclusive = match condition {
            SpecialCondition::Poisoned => {
                self.poisoned = Some(Inflicted { counters });
                return None;
            }
            SpecialCondition::Burned => {
                self.burned = Some(Inflicted { counters });
                return None;
            }
            SpecialCondition::Asleep => match counters {
                Some(coins) => Exclusive::AsleepWith { coins },
                None => Exclusive::Asleep,
            },
            SpecialCondition::Paralyzed => Exclusive::Paralyzed { since: turn },
            SpecialCondition::Confused => match counters {
                Some(counters) => Exclusive::ConfusedWith { counters },
                None => Exclusive::Confused,
            },
        };
        let replaced = self.exclusive.replace(exclusive).map(Exclusive::condition);
        replaced.filter(|&old| old != condition)
    }

    /// `condition` から回復する。なっていなければ `false`。
    fn remove(&mut self, condition: SpecialCondition) -> bool {
        if !self.has(condition) {
            return false;
        }
        match condition {
            SpecialCondition::Poisoned => self.poisoned = None,
            SpecialCondition::Burned => self.burned = None,
            SpecialCondition::Asleep | SpecialCondition::Paralyzed | SpecialCondition::Confused => {
                self.exclusive = None;
            }
        }
        true
    }
}

impl Exclusive {
    fn condition(self) -> SpecialCondition {
        match self {
            Exclusive::Asleep | Exclusive::AsleepWith { .. } => SpecialCondition::Asleep,
            Exclusive::Paralyzed { .. } => SpecialCondition::Paralyzed,
            Exclusive::Confused | Exclusive::ConfusedWith { .. } => SpecialCondition::Confused,
        }
    }
}

impl GameState {
    /// 場のポケモン `pokemon`（いちばん上のカード）を `condition` にする。`counters` は、どく・
    /// やけど・こんらんでのせるダメカンの数か、ねむりのコインの数を効果が決めるとき。特殊状態になるのは
    /// バトルポケモンだけなので、ベンチのポケモンなら何もせず `false` を返す。
    ///
    /// # Errors
    ///
    /// - 番の進行の間でない：[`ZoneError::NoTurn`]
    /// - `pokemon` が、どちらのプレイヤーの場のポケモンでもない：[`ZoneError::NotInPlay`]
    pub(crate) fn apply_condition(
        &mut self,
        pokemon: CardIdx,
        condition: SpecialCondition,
        counters: Option<u8>,
    ) -> Result<bool, ZoneError> {
        let turn = self.turn().ok_or(ZoneError::NoTurn)?.number_nonzero();
        let location = self
            .find_pokemon(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?;
        if location.zone != Zone::Active {
            return Ok(false);
        }
        let replaced = self
            .zones_mut(location.player)
            .pokemon_mut(pokemon)
            .ok_or(ZoneError::NotInPlay(pokemon))?
            .conditions_mut()
            .inflict(condition, counters, turn);
        if let Some(target) = self.pokemon_ref(pokemon) {
            if let Some(replaced) = replaced {
                self.emit(Event::ConditionRecovered {
                    pokemon: target,
                    condition: replaced,
                });
            }
            self.emit(Event::ConditionApplied {
                pokemon: target,
                condition,
            });
        }
        Ok(true)
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）を `condition` から回復させる。
    /// なっていなかったか、場にいなければ何もしない。
    pub(crate) fn recover_condition(&mut self, pokemon: CardIdx, condition: SpecialCondition) {
        let Some(location) = self.find_pokemon(pokemon) else {
            return;
        };
        let removed = self
            .zones_mut(location.player)
            .pokemon_mut(pokemon)
            .is_some_and(|target| target.conditions_mut().remove(condition));
        if removed && let Some(pokemon) = self.pokemon_ref(pokemon) {
            self.emit(Event::ConditionRecovered { pokemon, condition });
        }
    }

    /// 番号が `pokemon` の場のポケモンの特殊状態を、`kept` のほかはすべて回復させる。ベンチにもどったときと、
    /// 進化したときに呼ぶ（あそびかた「特殊状態」）。`card` は出来事に出すカード。
    pub(crate) fn clear_conditions(
        &mut self,
        pokemon: PokemonId,
        card: CardIdx,
        kept: &[SpecialCondition],
    ) {
        let Some((player, top)) = PlayerId::ALL.into_iter().find_map(|player| {
            let found = self.zones(player).field().find(|p| p.id() == pokemon)?;
            Some((player, found.card()))
        }) else {
            return;
        };
        let Some(target) = self.zones_mut(player).pokemon_mut(top) else {
            return;
        };
        let mut cleared = *target.conditions_mut();
        let conditions = target.conditions_mut();
        for condition in cleared.iter().filter(|condition| !kept.contains(condition)) {
            conditions.remove(condition);
        }
        for &condition in kept {
            cleared.remove(condition);
        }
        self.emit_recovered(pokemon, card, cleared);
    }

    /// 領域から取り除いた `pokemon` の特殊状態をすべて回復させる。ベンチにもどすときに呼ぶ。
    pub(crate) fn recover_all(&mut self, pokemon: &mut FieldPokemon) {
        let cleared = std::mem::take(pokemon.conditions_mut());
        self.emit_recovered(pokemon.id(), pokemon.card(), cleared);
    }

    fn emit_recovered(&mut self, pokemon: PokemonId, card: CardIdx, cleared: SpecialConditions) {
        if let Some(card) = self.card_view(card) {
            for condition in cleared.iter() {
                self.emit(Event::ConditionRecovered {
                    pokemon: PokemonRef::new(pokemon, card),
                    condition,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
