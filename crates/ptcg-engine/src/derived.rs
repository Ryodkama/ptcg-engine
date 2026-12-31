//! 派生値（docs/design.md 5 章、docs/design-effects.md 8 章）。
//!
//! 最大 HP、弱点、抵抗力、にげるためのエネルギー、ワザに必要なエネルギー、できること・
//! できないこと、ダメージの修正、特殊状態でのせるダメカンの数を、継続効果を反映して求める。状態は書き換えない。
//! 継続効果の出どころは、場のポケモンの特性、付いているどうぐと特殊エネルギー、場のスタジアム、受けている効果。
//!
//! 層の順に求め、どの層も前の層の結果だけを使う。同じ層の中は合計、最大、論理和だけなので、
//! 効果を適用する順番を決める必要がない（8.2）。

mod energy;
mod hand;
mod inputs;

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use smallvec::SmallVec;

use crate::applied::{Origin, Phase};
use crate::cached::Forget;
use crate::card::CardInstance;
use crate::catalog::{
    Ability, AbilityHolder, AttackLender, AttackerKind, AttackerTraits, BaseDamageChange, CardKind,
    CardTag, CardTags, Catalog, ConditionImmunity, ContinuousEffect, CounterChange,
    CounterCondition, DamageCondition, DamageReceiver, DamageSize, EnergyFilter, EnergyType,
    FieldFilter, FieldState, HandCondition, Hp, KnockOutCondition, Passive, PassiveCondition,
    PassiveCount, PokemonAction, PokemonStats, Position, PrizeCondition, PrizeSource, Provides,
    ProvidesWhen, Recipients, ReflipLimit, Resistance, RetreatCost, Stacking, Stage, TagFilter,
    TrainerKind, UseCost, Weakness, WeaknessModifier, Whose,
};
use crate::condition::{SpecialCondition, SpecialConditions};
use crate::damage::DamageCounters;
use crate::ids::{AttackIndex, AttackRef, CardId, CardIdx, DefId, PlayerId, Skill, SkillNameId};
use crate::knockout::AttackKnockOut;
use crate::state::GameState;
use crate::zones::{DEFAULT_BENCH_CAPACITY, Zone};

use hand::{HandEffect, HandLimits};
use inputs::{FieldInput, Inputs, OnPlayer, Placed};

pub(crate) use energy::{Cost, EnergyUnit, EnergyUnits, most_more_cards};
pub(crate) use hand::{HandLimit, LimitReceiver};

/// 継続効果の出どころ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// 場のポケモン `pokemon`（いちばん上のカード）の特性。
    Ability { pokemon: CardIdx },
    /// 場のポケモン `pokemon`（いちばん上のカード）の、特性ではない決まり。化石の決まりか、古代能力。
    Rule { pokemon: CardIdx },
    /// 場のポケモン `pokemon` に付いているどうぐ `tool`。
    Tool { pokemon: CardIdx, tool: CardIdx },
    /// 場のポケモン `pokemon` に付いている特殊エネルギー `card`。
    Energy { pokemon: CardIdx, card: CardIdx },
    /// 場のスタジアム `card`。
    Stadium { card: CardIdx },
    /// ポケモンが受けている効果（`AppliedEffects`）。
    Applied(Origin),
}

impl Source {
    /// 効果を持つカード。どうぐと特殊エネルギーは付いているポケモン。
    pub(crate) fn card(self) -> CardIdx {
        match self {
            Source::Ability { pokemon }
            | Source::Rule { pokemon }
            | Source::Tool { pokemon, .. }
            | Source::Energy { pokemon, .. } => pokemon,
            Source::Stadium { card } => card,
            Source::Applied(origin) => origin.card(),
        }
    }

    /// 効果が書かれているカード。同じポケモンに付いているカードも見分ける。
    pub(crate) fn printed_on(self) -> CardIdx {
        match self {
            Source::Tool { tool, .. } => tool,
            Source::Energy { card, .. } => card,
            Source::Ability { .. }
            | Source::Rule { .. }
            | Source::Stadium { .. }
            | Source::Applied(_) => self.card(),
        }
    }
}

/// ワザのダメージの修正 1 つ（docs/design-effects.md 3.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DamageModifier {
    /// 効果を受けているポケモン（いちばん上のカード）。
    pub(crate) holder: CardIdx,
    /// ダメージ計算のどの手順で使うか。
    pub(crate) step: ModifierStep,
    /// 増減する量。
    pub(crate) amount: i32,
    /// 働く条件。
    pub(crate) when: DamageCondition,
    /// この場所のポケモンへのダメージだけに働く。
    pub(crate) to: Position,
    /// このポケモンへのダメージだけに働くか。
    pub(crate) receiver: Option<DamageReceiver>,
    /// 進化ポケモンへのダメージだけに働くか。
    pub(crate) receiver_evolved: bool,
    /// 特性を持つポケモンへのダメージだけに働くか。
    pub(crate) receiver_with_ability: bool,
    /// 働いたらトラッシュするどうぐ。
    pub(crate) used_up: Option<CardIdx>,
    /// この種類のポケモンが使うワザだけに働くか。
    pub(crate) from: Option<AttackerKind>,
    /// ワザを使い始めたとき、使うポケモンにダメカンがのっていて、残り HP がこの値以下のときだけに働くか。
    pub(crate) user_hurt_to: Option<Hp>,
    /// 出どころ。
    pub(crate) source: Source,
}

/// 受けている [`ContinuousEffect::ReflipAttackCoins`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CoinReflip {
    /// 効果の書かれたカード。
    pub(crate) source: CardIdx,
    pub(crate) limit: ReflipLimit,
    pub(crate) any_player: bool,
}

/// ダメージの修正を使う手順。加算か減算かではなく、どちらのポケモンが受けている効果かで決まる（p.19〜20）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModifierStep {
    /// 手順 2。ダメージを与えるポケモンが受けている効果。
    Attacker,
    /// 手順 5。ダメージを受けるポケモンが受けている効果。
    Defender,
}

/// 2 回連続で使えるワザ。どちらの効果も受けていれば、広いほう。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum TwiceWith {
    /// 自分のカードに書かれているワザだけ。
    OwnAttacks,
    /// 使えるワザのどれでも。
    AnyAttack,
}

/// ワザに必要なエネルギーの決まり方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CostBasis {
    /// カードの表記どおり。増減の効果を受ける。
    Printed,
    /// 効果文の条件で決まる（「●●なら、▲▲エネルギー■■個で使える」）。増減の効果を受けない（p.68）。
    Conditional,
}

/// 場のポケモン 1 匹の派生値。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PokemonDerived {
    abilities_active: bool,
    /// どのどうぐの効果もなくなっているか。
    tools_negated: bool,
    /// 一部のどうぐだけなら、効果がなくなっているもの。
    negated_tools: Option<Box<[CardIdx]>>,
    types: TypeList,
    max_hp: Option<Hp>,
    weakness: Option<Weakness>,
    resistance: Option<Resistance>,
    retreat_cost: Option<RetreatCost>,
    energy: EnergyUnits,
    /// 付いている特殊エネルギーの効果がなくなっているか。
    special_energy_negated: bool,
    /// テラスタルの注記で、ワザのダメージを受けないか。
    no_attack_damage: bool,
    /// 受けている継続効果。受けていないポケモンがほとんどで、大きいので、あるときだけ持つ。
    received: Option<Box<Received>>,
}

/// 置き換える効果と、とられるサイドの枚数を変える効果（docs/design-effects.md 5 章）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Replacements {
    survive_attack: Vec<(bool, DamageCondition)>,
    to_hand: Vec<KnockOutCondition>,
    /// きぜつしたときに、ロストゾーンに置く効果のカード。
    to_lost_zone: Option<CardIdx>,
    prizes: Vec<(i8, KnockOutCondition)>,
    /// 対戦中に 1 回だけ働くもの。効果を持つカードと、増減する枚数、働く条件。
    prizes_once: Vec<(CardIdx, i8, KnockOutCondition)>,
    no_prizes: Vec<KnockOutCondition>,
    /// 相手がとるサイドを、手札に加えず、トラッシュする。
    prizes_discarded: Vec<KnockOutCondition>,
    retreat_energy_to_hand: bool,
    /// [`ContinuousEffect::BasicRetreatEnergyToHand`]
    basic_retreat_energy_to_hand: bool,
}

/// 特殊状態 1 種類の、のせるダメカンの数を変える効果をまとめたもの（層 5）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct CounterChanges {
    /// 「個になる」のうち最も大きい数。
    become_max: Option<u8>,
    /// 「個多くなる」の合計。
    more: u16,
}

impl CounterChanges {
    fn add(&mut self, change: CounterChange) {
        match change {
            CounterChange::Become(n) => self.become_max = self.become_max.max(Some(n)),
            CounterChange::More(n) => self.more = self.more.saturating_add(u16::from(n)),
        }
    }
}

impl PokemonDerived {
    fn rare(&self) -> Option<&RareLists> {
        self.received.as_deref()?.rare.as_deref()
    }

    /// 継続効果を受けていて、それが `matches` を満たすか。
    fn receives(&self, matches: impl FnOnce(&Received) -> bool) -> bool {
        self.received.as_deref().is_some_and(matches)
    }

    /// 特性を持ち、それがなくなっていないか。
    pub(crate) fn abilities_active(&self) -> bool {
        self.abilities_active
    }

    /// 付いているどうぐの効果が、すべてなくなっているか。
    pub(crate) fn tools_negated(&self) -> bool {
        self.tools_negated
    }

    /// 付いている `tool` の効果がなくなっているか。
    pub(crate) fn tool_negated(&self, tool: CardIdx) -> bool {
        self.tools_negated
            || (self.negated_tools.as_deref()).is_some_and(|tools| tools.contains(&tool))
    }

    /// タイプ。カードのタイプが先。ワザとダメージ計算の定義が無ければ空。
    pub(crate) fn types(&self) -> &[EnergyType] {
        &self.types
    }

    /// 最大 HP。ワザとダメージ計算の定義が無ければ `None`。
    pub(crate) fn max_hp(&self) -> Option<Hp> {
        self.max_hp
    }

    /// 弱点。
    pub(crate) fn weakness(&self) -> Option<Weakness> {
        self.weakness
    }

    /// 抵抗力。
    pub(crate) fn resistance(&self) -> Option<Resistance> {
        self.resistance
    }

    /// にげるためのエネルギーの数。ポケモンでなければ `None`。
    pub(crate) fn retreat_cost(&self) -> Option<RetreatCost> {
        self.retreat_cost
    }

    /// `attack` 番目（ほかのカードのワザなら `None`）のワザに必要な【無】エネルギーの増減。`named` は、ワザの
    /// 名前で決まるぶん。すべてなくなるなら `None`。
    fn colorless_change(&self, attack: Option<AttackIndex>, named: i32) -> Option<i32> {
        let Some(received) = self.received.as_deref() else {
            return Some(0);
        };
        let of_this = received.attack_cost_of.iter();
        let of_this = of_this.filter_map(|&(changed, n)| (Some(changed) == attack).then_some(n));
        let every = received.attack_cost.saturating_add(named);
        (!received.no_colorless_cost).then(|| of_this.fold(every, i32::saturating_add))
    }

    /// ワザ `attack` に必要な【無】エネルギーの、ワザの名前で決まる増減。
    pub(crate) fn named_cost_change(&self, catalog: &Catalog, attack: AttackRef) -> i32 {
        let changes = self.rare().map_or(&[][..], |rare| &rare.attack_cost_named);
        // ほとんどの盤面では何も無いので、名前を引く前に見る。
        if changes.is_empty() {
            return 0;
        }
        let name = catalog.attack_name(attack);
        let of_this = changes.iter().filter(|&&(named, _)| Some(named) == name);
        of_this.fold(0, |sum: i32, &(_, amount)| sum.saturating_add(amount))
    }

    /// `attack` 番目（ほかのカードのワザなら `None`）の、必要なエネルギーが `cost` のワザを使うのに要るエネルギー。
    /// `named` は [`PokemonDerived::named_cost_change`]。「なくなる」は増減より優先する（p.45〜47）。
    pub(crate) fn attack_cost(
        &self,
        attack: Option<AttackIndex>,
        named: i32,
        cost: &[EnergyType],
        basis: CostBasis,
    ) -> Cost {
        let received = self.received.as_deref();
        if received.is_some_and(|received| received.no_attack_cost) {
            return Cost::default();
        }
        if let Some((energy_type, count)) = self.replaced_cost(attack) {
            return Cost::printed(&vec![energy_type; count.into()]);
        }
        let mut cost = Cost::printed(cost);
        match basis {
            CostBasis::Printed => {
                let colorless = self.colorless_change(attack, named).map_or(0, |change| {
                    i32::from(cost.colorless).saturating_add(change).max(0)
                });
                cost.colorless = u8::try_from(colorless).unwrap_or(u8::MAX);
                if let Some(received) = received {
                    cost.less = received.attack_cost_less;
                    received.remove_typed_cost(&mut cost.typed);
                }
            }
            CostBasis::Conditional => {}
        }
        cost
    }

    /// `attack` 番目の、表記が `cost` のワザに必要な、エネルギーの数。[`PokemonDerived::attack_cost`] の
    /// 合計と同じ。
    pub(crate) fn attack_cost_count(
        &self,
        attack: AttackIndex,
        named: i32,
        cost: &[EnergyType],
    ) -> u8 {
        let received = self.received.as_deref();
        if received.is_some_and(|received| received.no_attack_cost) {
            return 0;
        }
        if let Some((_, count)) = self.replaced_cost(Some(attack)) {
            return count;
        }
        let colorless = cost.iter().filter(|&&t| t == EnergyType::Colorless).count();
        let typed = match received {
            Some(received) if received.reduces_typed_cost() => {
                let mut typed = Cost::printed(cost).typed;
                received.remove_typed_cost(&mut typed);
                typed.len()
            }
            Some(_) | None => cost.len().saturating_sub(colorless),
        };
        let less = received.map_or(0, |received| received.attack_cost_less);
        let change = self.colorless_change(Some(attack), named);
        let colorless = change.map_or(0, |change| {
            i32::try_from(colorless)
                .unwrap_or(i32::MAX)
                .saturating_add(change)
        });
        let total = usize::try_from(colorless.max(0)).unwrap_or(usize::MAX);
        let total = total.saturating_add(typed).saturating_sub(less.into());
        u8::try_from(total).unwrap_or(u8::MAX)
    }

    /// `attack` 番目のワザに必要なエネルギーが、決まったタイプと個数になっていれば、そのタイプと個数。
    fn replaced_cost(&self, attack: Option<AttackIndex>) -> Option<(EnergyType, u8)> {
        let changes = &self.rare()?.attack_cost_becomes;
        let of_this = changes.iter().filter(|&&(of, ..)| Some(of) == attack);
        of_this
            .map(|&(_, energy_type, count)| (energy_type, count))
            .min_by_key(|&(_, count)| count)
    }

    /// `action` をできるか。`by_rule` はルール（特殊状態など）でできるか。
    /// 「できない」効果が 1 つでもあればできない（p.17）。「できる」効果は、ルールでできないときに働く。
    pub(crate) fn may(&self, action: PokemonAction, by_rule: bool) -> bool {
        match self.received.as_deref() {
            Some(received) => {
                !received.cannot.contains(&action) && (by_rule || received.can.contains(&action))
            }
            None => by_rule,
        }
    }

    /// 「【ワザ名】が使えない」効果で使えないワザ（p.33）。`card` は、このポケモンのいちばん上のカード。
    pub(crate) fn forbidden_attacks(&self, card: CardId) -> Vec<AttackRef> {
        let Some(received) = self.received.as_deref() else {
            return Vec::new();
        };
        let own = received.forbidden_attacks.iter();
        own.map(|&attack| AttackRef { card, attack })
            .chain(received.forbidden_borrowed_attacks.iter().copied())
            .collect()
    }

    /// 「選ばれたワザしか使えない」効果で選ばれたワザ。使えるのは、このすべてと同じワザだけ。
    pub(crate) fn only_attacks(&self) -> &[AttackRef] {
        self.rare().map_or(&[], |rare| &rare.only_attacks)
    }

    /// `attack` のワザの効果で、使ったプレイヤーが決まった回数投げるコインの、変わったあとの回数。
    pub(crate) fn coins_of_attack(&self, catalog: &Catalog, attack: AttackRef) -> Option<u8> {
        let changes = &self.rare()?.coins_of_attack;
        if changes.is_empty() {
            return None;
        }
        let name = catalog.attack_name(attack);
        let mut last = changes.iter().rev();
        last.find_map(|&(of, count)| (Some(of) == name).then_some(count))
    }

    /// `lender` のカードに書かれているワザも使えるか。
    pub(crate) fn may_use_attacks_of(&self, lender: AttackLender) -> bool {
        self.receives(|received| received.attack_lenders.contains(&lender))
    }

    /// 付いているどうぐのうち、書かれているワザと特性をこのポケモンが使えるもの。
    pub(crate) fn usable_tools(&self) -> &[CardIdx] {
        let received = self.received.as_deref();
        received.map_or(&[], |received| &received.usable_tools)
    }

    /// GX ワザが使えないか。
    pub(crate) fn cannot_use_gx_attacks(&self) -> bool {
        self.receives(|received| received.no_gx_attacks)
    }

    /// すでに GX ワザを使っていても、GX ワザが使えるか。
    pub(crate) fn may_use_gx_attack_again(&self) -> bool {
        self.receives(|received| received.gx_attack_again)
    }

    /// ワザを 2 回連続で使えるなら、自分のカードに書かれているワザだけか。
    pub(crate) fn attacks_twice(&self) -> Option<TwiceWith> {
        self.received.as_deref()?.attacks_twice
    }

    /// 相手のバトルポケモンへのダメージの素点を変える効果と、そのワザ。`card` は、このポケモンのいちばん上のカード。
    pub(crate) fn attack_damage_changes(&self, card: CardId) -> Vec<(AttackRef, BaseDamageChange)> {
        let Some(received) = self.received.as_deref() else {
            return Vec::new();
        };
        let own = received.attack_damage.iter();
        own.map(|&(attack, change)| (AttackRef { card, attack }, change))
            .chain(
                received
                    .rare
                    .iter()
                    .flat_map(|rare| rare.borrowed_attack_damage.iter().copied()),
            )
            .collect()
    }

    /// HP が回復しないか。
    pub(crate) fn cannot_heal(&self) -> bool {
        self.receives(|received| received.no_heal)
    }

    /// 回復する HP が 2 倍になるか。
    pub(crate) fn heals_double(&self) -> bool {
        self.receives(|received| received.heals_double)
    }

    /// 場に出したか進化したその番でも、おたがいの最初の番でも、進化できるか。
    pub(crate) fn may_evolve_any_turn(&self) -> bool {
        self.receives(|received| received.evolve_any_turn)
    }

    /// 番の中の行動で手札からエネルギーをつけるとき、同時に 2 枚までつけられるか。
    pub(crate) fn takes_two_energies(&self) -> bool {
        self.receives(|received| received.two_energies_from_hand)
    }

    /// 先攻プレイヤーの最初の番でも、ワザが使えるか。
    pub(crate) fn may_attack_on_first_turn(&self) -> bool {
        self.receives(|received| received.attack_on_first_turn)
    }

    /// ねむりまたはマヒでも、ワザが使えるか。
    pub(crate) fn may_attack_asleep_or_paralyzed(&self) -> bool {
        self.receives(|received| received.attack_asleep_or_paralyzed)
    }

    /// ポケモンチェックのコインがオモテでも、`condition` から回復しないか。
    pub(crate) fn keeps_condition_on_heads(&self, condition: SpecialCondition) -> bool {
        self.rare()
            .is_some_and(|rare| rare.keeps_on_heads.contains(&condition))
    }

    /// 場に出したか進化したその番でも、タイプが `into` のポケモンに進化できるか。
    pub(crate) fn may_evolve_on_entered_turn(&self, into: EnergyType) -> bool {
        self.receives(|received| {
            received.evolve_on_entered_turn_to_any
                || received.evolve_on_entered_turn.contains(&into)
        })
    }

    /// 「ワザを使うとき、コインを投げ、ウラなら失敗」の効果の出どころ。効果ごとに 1 回投げる。
    pub(crate) fn attack_coins(&self) -> &[Source] {
        self.rare().map_or(&[], |rare| &rare.attack_coins)
    }

    /// 「ワザのダメージを受けるとき、コインを投げ、オモテなら受けない」の効果の出どころ。効果ごとに 1 回投げる。
    pub(crate) fn avoid_damage_coins(&self) -> &[Source] {
        self.rare().map_or(&[], |rare| &rare.avoid_damage_coins)
    }

    /// 「ワザのダメージを受けてきぜつするとき、コインを投げ、オモテなら残る」の効果の出どころ。
    pub(crate) fn survive_coins(&self) -> &[Source] {
        self.rare().map_or(&[], |rare| &rare.survive_coins)
    }

    /// 「にげるとき、コインを投げ、ウラならにげられない」の効果の出どころ。
    pub(crate) fn retreat_coin(&self) -> Option<Source> {
        self.received
            .as_deref()
            .and_then(|received| received.retreat_coin)
    }

    /// `user` のワザのダメージを、`owner` のこのポケモンが受けないか。
    pub(crate) fn blocks_attack_damage(&self, user: PlayerId, owner: PlayerId) -> bool {
        self.no_attack_damage
            || self.receives(|received| {
                let mut conditions = received.no_attack_damage.iter();
                conditions.any(|when| when.holds(user, owner))
            })
    }

    /// 大きさが `damage` の `user` のワザのダメージを、`owner` のこのポケモンが受けないか。
    pub(crate) fn blocks_damage_of(&self, damage: u32, user: PlayerId, owner: PlayerId) -> bool {
        self.rare().is_some_and(|rare| {
            let mut sizes = rare.no_attack_damage_of.iter();
            sizes.any(|&(size, when)| when.holds(user, owner) && size.covers(damage))
        })
    }

    /// 付いているエネルギーが、相手のグッズとサポートの効果でトラッシュされないか。`returning` なら、手札と山札に
    /// もどされないか。
    pub(crate) fn keeps_energy(&self, is_basic: bool, returning: bool) -> bool {
        self.receives(|received| received.kept_energies.keeps(is_basic, returning))
    }

    /// 手札から出すエネルギーをつけられないか。
    pub(crate) fn no_energy_from_hand(&self) -> bool {
        self.receives(|received| received.no_energy_from_hand)
    }

    /// 手札から出すポケモンに進化できないか。
    pub(crate) fn cannot_evolve_by_hand(&self) -> bool {
        self.receives(|received| received.cannot_evolve_by_hand)
    }

    /// 手札から出すカードの使い方を減らす効果を受けているか。
    fn limits_hand(&self) -> bool {
        self.no_energy_from_hand() || self.cannot_evolve_by_hand()
    }

    /// ねむりの回復を確かめるコインの数を決める効果があれば、その数。
    pub(crate) fn sleep_coins(&self) -> Option<u8> {
        self.received.as_deref()?.sleep_coins
    }

    /// このポケモンと、ついているカードを、手札にもどせないか。
    pub(crate) fn cannot_return_to_hand(&self) -> bool {
        self.receives(|received| received.cannot_return_to_hand)
    }

    /// 進化・退化しても回復しない特殊状態。
    pub(crate) fn kept_conditions(&self) -> &[SpecialCondition] {
        self.rare().map_or(&[], |rare| &rare.keeps_conditions)
    }

    /// 手札からなら、この名前のポケモンとしても進化できる。名前と、進化先のタグ。
    pub(crate) fn evolves_from_hand_as(&self) -> &[(CardId, CardTag)] {
        self.rare().map_or(&[], |rare| &rare.evolves_from_hand_as)
    }

    /// このポケモンが `evolved` に進化しても、自分の番が終わらないか。
    pub(crate) fn turn_continues_on_evolving_into(
        &self,
        catalog: &Catalog,
        evolved: CardId,
    ) -> bool {
        let name = catalog.name_id(evolved);
        self.rare().is_some_and(|rare| {
            let mut into = rare.turn_continues_on_evolving_into.iter();
            into.any(|&into| name.is_some() && catalog.name_id(into) == name)
        })
    }

    /// 手札からなら、この名前のポケモンとしても、HP をすべて回復してから進化できる。
    pub(crate) fn evolves_from_hand_healing_as(&self) -> &[CardId] {
        self.rare()
            .map_or(&[], |rare| &rare.evolves_from_hand_healing_as)
    }

    /// 手札からなら、この進化段階のどのポケモンにも進化できる。
    pub(crate) fn evolves_from_hand_into(&self) -> &[Stage] {
        self.rare().map_or(&[], |rare| &rare.evolves_from_hand_into)
    }

    /// `user` の `attacker` のポケモンから、`owner` のこのポケモンがワザのダメージを受けないか。
    pub(crate) fn blocks_attack_damage_from(
        &self,
        attacker: AttackerTraits<'_>,
        user: PlayerId,
        owner: PlayerId,
    ) -> bool {
        self.receives(|received| {
            let mut conditions = received.no_attack_damage_from.iter();
            conditions.any(|&(kind, when)| when.holds(user, owner) && kind.matches(attacker))
        })
    }

    /// `user` のワザの効果を、`owner` のこのポケモンが受けないか。
    pub(crate) fn blocks_attack_effects(&self, user: PlayerId, owner: PlayerId) -> bool {
        self.receives(|received| {
            let mut guards = received.no_attack_effects.iter();
            user != owner && received.no_opponents_effects
                || guards.any(|(when, _)| when.holds(user, owner))
        })
    }

    /// `user` のワザの効果を、`owner` のこのポケモンが、場のポケモンに広く働く効果で受けないか。
    pub(crate) fn sheltered_from_attacks(
        &self,
        user: PlayerId,
        owner: PlayerId,
        by_gx_attack: bool,
    ) -> bool {
        self.receives(|received| {
            let mut guards = received.no_attack_effects.iter();
            let mut kinds = received.no_attack_effects_from.iter();
            guards.any(|&(when, spread)| spread && when.holds(user, owner))
                || by_gx_attack
                    && kinds.any(|&(kind, when, spread)| {
                        spread && kind == AttackerKind::UsingGxAttack && when.holds(user, owner)
                    })
        })
    }

    /// `user` のワザの効果を、`owner` のこのポケモンが、自分だけに働く効果で受けないか。
    pub(crate) fn guards_itself_from_attacks(&self, user: PlayerId, owner: PlayerId) -> bool {
        self.receives(|received| {
            let mut guards = received.no_attack_effects.iter();
            user != owner && received.no_opponents_effects
                || guards.any(|&(when, spread)| !spread && when.holds(user, owner))
        })
    }

    /// `user` の `attacker` のポケモンが使うワザの効果を、`owner` のこのポケモンが、自分だけに働く効果で受けないか。
    pub(crate) fn guards_itself_from_attack_of(
        &self,
        attacker: AttackerTraits<'_>,
        user: PlayerId,
        owner: PlayerId,
    ) -> bool {
        self.guards_itself_from_attacks(user, owner)
            || self.receives(|received| {
                let mut kinds = received.no_attack_effects_from.iter();
                kinds.any(|&(kind, when, spread)| {
                    !spread && when.holds(user, owner) && kind.matches(attacker)
                })
            })
    }

    /// `user` の `attacker` のポケモンが使うワザの効果を、`owner` のこのポケモンが受けないか。
    pub(crate) fn blocks_attack_effects_from(
        &self,
        attacker: AttackerTraits<'_>,
        user: PlayerId,
        owner: PlayerId,
    ) -> bool {
        self.receives(|received| {
            let mut kinds = received.no_attack_effects_from.iter();
            kinds.any(|&(kind, when, _)| when.holds(user, owner) && kind.matches(attacker))
        })
    }

    /// `user` の特性の効果を、`owner` のこのポケモンが受けないか。
    pub(crate) fn blocks_ability_effects(&self, user: PlayerId, owner: PlayerId) -> bool {
        user != owner
            && self.receives(|received| {
                received.no_opponents_effects || received.no_opponents_ability_effects
            })
    }

    /// つけられる「ポケモンのどうぐ」の枚数。
    pub(crate) fn tool_capacity(&self) -> usize {
        let received = self.received.as_deref();
        let capacity = received.and_then(|received| received.tool_capacity);
        capacity.unwrap_or(DEFAULT_TOOL_CAPACITY).into()
    }

    /// コインがオモテなら受けるワザのダメージを減らす効果の、出どころと減らす大きさ。
    pub(crate) fn less_damage_coins(&self) -> &[(Source, u16)] {
        self.rare().map_or(&[], |rare| &rare.less_damage_coins)
    }

    /// カードに書かれているもののほかに持つタグ。
    pub(crate) fn added_tag(&self) -> Option<CardTag> {
        self.rare()?.added_tag
    }

    /// ワザの効果のコインを投げなおさせる効果。
    pub(crate) fn coin_reflips(&self) -> &[CoinReflip] {
        self.rare().map_or(&[], |rare| &rare.coin_reflips)
    }

    /// 相手のワザと特性の効果で、ダメカンがのらないか。
    pub(crate) fn blocks_opponents_counters(&self) -> bool {
        self.receives(|received| received.no_opponents_counters)
    }

    /// 相手の `attacker` のポケモンが使うワザの効果で、ダメカンがのらないか。
    pub(crate) fn blocks_counters_from(&self, attacker: AttackerTraits<'_>) -> bool {
        self.rare().is_some_and(|rare| {
            let mut kinds = rare.no_counters_from_attacks.iter();
            kinds.any(|kind| kind.matches(attacker))
        })
    }

    /// スタジアムの効果を受けないか。
    pub(crate) fn blocks_stadium_effects(&self) -> bool {
        self.receives(|received| received.no_stadium_effects)
    }

    /// のっているダメカンを、別のポケモンにのせ替えられないか。
    pub(crate) fn keeps_counters(&self) -> bool {
        self.receives(|received| received.counters_cannot_move)
    }

    /// 「残り HP が 10 で残り、このカードをトラッシュする」どうぐを持つか。
    pub(crate) fn has_survival_tool(&self) -> bool {
        self.receives(|received| received.survives_with_tool)
    }

    /// `user` が手札から出して使った `kind` のトレーナーズの効果を、`owner` のこのポケモンが
    /// 受けないか（上級ガイド p.65〜66）。
    pub(crate) fn blocks_trainer_effects(
        &self,
        kind: TrainerKind,
        user: PlayerId,
        owner: PlayerId,
    ) -> bool {
        self.receives(|received| {
            let blocked = if user == owner {
                &received.no_owners_trainer_effects
            } else {
                &received.no_trainer_effects
            };
            blocked.contains(&kind)
        })
    }

    /// 使うワザのダメージで、相手のバトルポケモンにかかっている効果を計算しないか。
    pub(crate) fn ignores_opponents_active_effects(&self) -> bool {
        self.receives(|received| received.ignores_opponents_active_effects)
    }

    /// 使うワザのダメージで、抵抗力を計算しないか。
    pub(crate) fn ignores_resistance(&self) -> bool {
        self.receives(|received| received.ignores_resistance)
    }

    /// 使うワザのダメージで、弱点の計算をしないか。
    pub(crate) fn ignores_weakness(&self) -> bool {
        self.receives(|received| received.ignores_weakness)
    }

    /// 使うワザのダメージできぜつさせた相手のポケモンを、ついているカードごとロストゾーンに置くか。
    pub(crate) fn knocks_out_to_lost_zone(&self) -> bool {
        self.receives(|received| received.knocks_out_to_lost_zone)
    }

    /// ワザのダメージを受けるときに計算する弱点。
    pub(crate) fn calculated_weakness(&self) -> Option<Weakness> {
        self.weakness.filter(|weakness| {
            !self.receives(|received| {
                received
                    .weakness_not_calculated
                    .contains(&weakness.energy_type)
            })
        })
    }

    /// 使うワザの、相手のベンチポケモンへのダメージも、弱点・抵抗力の計算をするか。
    pub(crate) fn calculates_weakness_on_bench(&self) -> bool {
        self.receives(|received| received.weakness_on_bench)
    }

    /// 自身が使うワザのダメージを受けないか。
    pub(crate) fn no_damage_from_own_attacks(&self) -> bool {
        self.receives(|received| received.no_damage_from_own_attacks)
    }

    /// 付いている基本エネルギーが、相手の効果でトラッシュされないか。
    pub(crate) fn keeps_basic_energies(&self) -> bool {
        self.receives(|received| received.keeps_basic_energies)
    }

    /// 特殊状態 `condition` にならないか。
    pub(crate) fn immune_to(&self, condition: SpecialCondition) -> bool {
        self.receives(|received| {
            let mut immunities = received.no_conditions.iter();
            immunities.any(|immunity| immunity.covers(condition))
        })
    }

    /// ポケモンチェックで `condition` でのせるダメカンの数。`inflicted` は、特殊状態にした効果が
    /// 決めた数で、ほかの「個になる」と同じに扱う（p.59〜60）。
    pub(crate) fn condition_counters(
        &self,
        condition: CounterCondition,
        inflicted: Option<u8>,
    ) -> DamageCounters {
        let changes = self.received.as_deref().map(|received| match condition {
            CounterCondition::Poisoned => received.poison_counters,
            CounterCondition::Burned => received.burn_counters,
        });
        let changes = changes.unwrap_or_default();
        let base = inflicted
            .max(changes.become_max)
            .unwrap_or_else(|| condition.default_counters());
        DamageCounters(u16::from(base).saturating_add(changes.more))
    }

    /// 付いている特殊エネルギーの効果がなくなっているか。
    pub(crate) fn special_energy_negated(&self) -> bool {
        self.special_energy_negated
    }

    /// 受けている特殊状態 `condition` を回復する効果を受けているか。
    pub(crate) fn recovers_from(&self, condition: SpecialCondition) -> bool {
        self.receives(|received| {
            let mut recovers = received.recovers.iter();
            recovers.any(|immunity| immunity.covers(condition))
        })
    }

    /// 付いているエネルギー。
    pub(crate) fn energy(&self) -> &EnergyUnits {
        &self.energy
    }

    /// `user` のワザのダメージで `owner` のこのポケモンがきぜつするとき、きぜつせずに残るか。
    /// `full_hp` は、ダメカンをのせる前に HP がまんたんだったか。
    pub(crate) fn survives_attack(&self, user: PlayerId, owner: PlayerId, full_hp: bool) -> bool {
        self.receives(|received| {
            let mut effects = received.replacements.survive_attack.iter();
            effects.any(|&(needs_full, when)| (full_hp || !needs_full) && when.holds(user, owner))
        })
    }

    /// `owner` のこのポケモンがきぜつしたとき、トラッシュせず手札にもどすか。`attack` は
    /// [`KnockOutCondition::holds`] と同じ。
    pub(crate) fn knocked_out_to_hand(
        &self,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> bool {
        self.receives(|received| {
            // 手札にもどせないなら、トラッシュする（公式の記述なし）。
            if received.cannot_return_to_hand {
                return false;
            }
            let mut conditions = received.replacements.to_hand.iter();
            conditions.any(|when| when.holds(catalog, attack, owner))
        })
    }

    /// このポケモンがきぜつしたとき、トラッシュせずロストゾーンに置く効果のカード。
    pub(crate) fn knocked_out_to_lost_zone(&self) -> Option<CardIdx> {
        self.received.as_deref()?.replacements.to_lost_zone
    }

    /// `owner` のこのポケモンがきぜつしたとき、付いている基本エネルギーを手札にもどす効果のカード。
    pub(crate) fn knocked_out_energies_to_hand(
        &self,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> Option<CardIdx> {
        let mut effects = self.rare()?.energies_to_hand.iter();
        let holds = effects.find(|(when, _)| when.holds(catalog, attack, owner));
        holds.map(|&(_, card)| card)
    }

    /// `owner` のこのポケモンがきぜつしたとき、相手がとるサイドの枚数。`printed` はカードの枚数。
    /// 「とれない」は増減より優先し、増減は合計して 0 枚より少なくはしない（ガイドに記述なし）。
    pub(crate) fn prizes_taken(
        &self,
        printed: u8,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> u8 {
        let more = attack.map_or(0, |attack| attack.more_prizes);
        let Some(received) = &self.received else {
            return printed.saturating_add(more);
        };
        let replacements = &received.replacements;
        if self.takes_no_prizes(catalog, attack, owner) {
            return 0;
        }
        let change: i32 = replacements
            .prizes
            .iter()
            .filter(|(_, when)| when.holds(catalog, attack, owner))
            .map(|&(amount, _)| i32::from(amount))
            .sum();
        let count = i32::from(printed)
            .saturating_add(i32::from(more))
            .saturating_add(change);
        u8::try_from(count.max(0)).unwrap_or(u8::MAX)
    }

    /// `owner` のこのポケモンがきぜつしても、相手がサイドをとれないか。
    pub(crate) fn takes_no_prizes(
        &self,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> bool {
        self.receives(|received| {
            let mut conditions = received.replacements.no_prizes.iter();
            conditions.any(|when| when.holds(catalog, attack, owner))
        })
    }

    /// `owner` のこのポケモンがきぜつしたことで相手がとるサイドを、手札に加えず、トラッシュするか。
    pub(crate) fn discards_prizes(
        &self,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> bool {
        self.receives(|received| {
            let mut conditions = received.replacements.prizes_discarded.iter();
            conditions.any(|when| when.holds(catalog, attack, owner))
        })
    }

    /// 対戦中に 1 回だけ働く、とられるサイドの枚数を変える効果のうち、このきぜつに働くもの。効果を持つカードと、
    /// 増減する枚数。
    pub(crate) fn prizes_taken_once(
        &self,
        catalog: &Catalog,
        attack: Option<AttackKnockOut>,
        owner: PlayerId,
    ) -> Vec<(CardIdx, i8)> {
        let Some(received) = &self.received else {
            return Vec::new();
        };
        let once = received.replacements.prizes_once.iter();
        once.filter(|(_, _, when)| when.holds(catalog, attack, owner))
            .map(|&(card, amount, _)| (card, amount))
            .collect()
    }

    /// このポケモンのワザのダメージで、`stage` の相手のポケモンがきぜつしたとき、多くとるサイドの枚数。
    /// `in_active` は、バトル場でダメージを受けたなら、そのポケモンのタグ。
    pub(crate) fn more_prizes(&self, stage: Option<Stage>, in_active: Option<CardTags>) -> u8 {
        let received = self.received.as_deref();
        let more = received.map_or(&[][..], |received| &received.more_prizes);
        more.iter()
            .filter(|(_, from)| match from {
                PrizeSource::Active => in_active.is_some(),
                PrizeSource::ActiveWithEitherTag(first, second) => {
                    in_active.is_some_and(|tags| tags.contains(*first) || tags.contains(*second))
                }
                PrizeSource::Any => true,
                PrizeSource::OfStage(wanted) => stage == Some(*wanted),
                PrizeSource::ActiveUntilKnockedOut => false,
            })
            .fold(0, |sum: u8, &(count, _)| sum.saturating_add(count))
    }

    /// [`PrizeSource::ActiveUntilKnockedOut`] で多くとるサイドの枚数。
    pub(crate) fn more_prizes_if_still_active(&self) -> u8 {
        let received = self.received.as_deref();
        let more = received.map_or(&[][..], |received| &received.more_prizes);
        more.iter()
            .filter(|(_, from)| *from == PrizeSource::ActiveUntilKnockedOut)
            .fold(0, |sum: u8, &(count, _)| sum.saturating_add(count))
    }

    /// にげるためのエネルギーを、トラッシュせず手札にもどすか。
    pub(crate) fn retreat_energy_to_hand(&self) -> bool {
        self.receives(|received| {
            received.replacements.retreat_energy_to_hand && !received.cannot_return_to_hand
        })
    }

    /// にげるためにトラッシュする基本エネルギーを、手札にもどすか。
    pub(crate) fn basic_retreat_energy_to_hand(&self) -> bool {
        self.receives(|received| {
            received.replacements.basic_retreat_energy_to_hand && !received.cannot_return_to_hand
        })
    }
}

/// 効果が無いとき、場のポケモン 1 匹につけられる「ポケモンのどうぐ」の枚数。
const DEFAULT_TOOL_CAPACITY: u8 = 1;

/// 派生値。[`compute_derived`] で求める。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Derived {
    /// 求めるのに使ったもの。
    inputs: Inputs,
    /// 場のポケモンのいちばん上のカードと派生値。数が少ないので、並びのまま探す。
    pokemon: Vec<(CardIdx, PokemonDerived)>,
    damage_modifiers: Vec<DamageModifier>,
    /// プレイヤー 0 と 1 が、手札から出せないもの。
    hand_limits: [HandLimits; 2],
    bench: BenchCapacities,
    /// プレイヤー 0 と 1 の、手札のほかのことについての効果。
    rules: [PlayerRules; 2],
    /// プレイヤー 0 と 1 の、手札とトラッシュにあるポケモンの特性をなくす効果の相手。
    negated_out_of_play: [Vec<AbilityHolder>; 2],
    /// 定義のある特殊エネルギーが、どちらかの場のポケモンに付いているか。無ければ、特殊エネルギーの確認を省く。
    special_energy_in_play: bool,
    /// [`Derived::ability_order`]。
    ability_order: Vec<CardIdx>,
}

impl Derived {
    /// `player` がベンチに出せるポケモンの数。
    pub(crate) fn bench_capacity(&self, player: PlayerId) -> u8 {
        let least = match player {
            PlayerId::P0 => self.bench.least[0],
            PlayerId::P1 => self.bench.least[1],
        };
        least.unwrap_or(DEFAULT_BENCH_CAPACITY)
    }

    fn rules(&self, player: PlayerId) -> &PlayerRules {
        match player {
            PlayerId::P0 => &self.rules[0],
            PlayerId::P1 => &self.rules[1],
        }
    }

    /// `player` が手札から次に出すスタジアムを、すぐにトラッシュするか。
    pub(crate) fn discards_next_stadium(&self, player: PlayerId) -> bool {
        self.rules(player).discards_next_stadium
    }

    /// `player` がトレーナーズの効果で入れ替えると、新しいバトルポケモンがどくを引きつぐか。
    pub(crate) fn poison_follows_switch(&self, player: PlayerId) -> bool {
        self.rules(player).poison_follows_switch
    }

    /// `player` の山札が、相手のスタジアム以外の効果でトラッシュされないか。
    pub(crate) fn keeps_deck(&self, player: PlayerId) -> bool {
        self.rules(player).keeps_deck
    }

    /// `player` が、自身の特性とトレーナーズの効果で、トラッシュのカードを手札に加えられないか。
    pub(crate) fn cannot_take_from_discard(&self, player: PlayerId) -> bool {
        self.rules(player).cannot_take_from_discard
    }

    /// `player` が、自身のグッズとサポートの効果で、トラッシュのトレーナーズを山札にもどせないか。
    pub(crate) fn keeps_trainers_in_discard(&self, player: PlayerId) -> bool {
        self.rules(player).keeps_trainers_in_discard
    }

    /// `player` の手札にあるサポートの効果が「自分の山札を●枚引く。」になっているなら、その枚数。
    pub(crate) fn supporters_only_draw(&self, player: PlayerId) -> Option<u8> {
        self.rules(player).supporters_only_draw
    }

    /// `player` とその手札が、相手が手札から使ったサポートの効果を受けないか。
    pub(crate) fn no_supporter_effects(&self, player: PlayerId) -> bool {
        self.rules(player).no_supporter_effects
    }

    /// `player` とその手札が、相手のポケモンが使うワザの効果を受けないか。
    pub(crate) fn no_attack_effects(&self, player: PlayerId) -> bool {
        self.rules(player).no_attack_effects
    }

    /// `player` が投げるコインが、すべてウラになるか。
    pub(crate) fn coins_are_tails(&self, player: PlayerId) -> bool {
        self.rules(player).coins_are_tails
    }

    /// `player` が受けている、ワザの効果のコインを投げなおさせる効果。
    pub(crate) fn coin_reflips(&self, player: PlayerId) -> &[CoinReflip] {
        &self.rules(player).coin_reflips
    }

    /// ベンチの数を変えているスタジアムの持ち主。
    pub(crate) fn bench_stadium_owner(&self) -> Option<PlayerId> {
        self.bench.stadium_owner
    }

    /// `player` が、とるサイドを手札に加えず、ロストゾーンに置くか。
    pub(crate) fn loses_prizes(&self, player: PlayerId) -> bool {
        self.rules(player).loses_prizes
    }

    /// `player` が、カード `card` を使っても、自分の番が終わらないか。
    pub(crate) fn turn_continues_after(
        &self,
        catalog: &Catalog,
        player: PlayerId,
        card: CardId,
    ) -> bool {
        let name = catalog.name_id(card);
        let mut named = self.rules(player).turn_continues_after.iter();
        named.any(|&named| name.is_some() && catalog.name_id(named) == name)
    }

    /// `player` が、自分の番に、手札からエネルギーを何枚でもつけられるか。
    pub(crate) fn attaches_any_number(&self, player: PlayerId) -> bool {
        self.rules(player).attaches_any_number
    }

    /// `player` が、自分の番のはじめに引く山札の枚数。
    pub(crate) fn turn_draw(&self, player: PlayerId) -> u8 {
        self.rules(player).turn_draw.unwrap_or(1)
    }

    /// 場のスタジアムの効果が、すべてなくなっているか。
    pub(crate) fn stadiums_negated(&self) -> bool {
        self.rules.iter().any(|rules| rules.negates_stadiums)
    }

    /// `player` が、手札からどのカードも出せないか。
    pub(crate) fn cannot_play_from_hand(&self, player: PlayerId) -> bool {
        self.hand_limits(player).anything
    }

    /// 定義のある特殊エネルギーが、どちらかの場のポケモンに付いているか。
    pub(crate) fn special_energy_in_play(&self) -> bool {
        self.special_energy_in_play
    }

    /// `player` が、手札から `kind` のトレーナーズを出して使えるか（上級ガイド p.37）。
    pub(crate) fn may_play(&self, player: PlayerId, kind: TrainerKind) -> bool {
        !self.hand_limits(player).trainers.contains(&kind)
    }

    /// `player` が、手札からポケモンを出して進化させられるか。
    pub(crate) fn may_evolve_from_hand(&self, player: PlayerId) -> bool {
        !self.hand_limits(player).evolving
    }

    /// `player` が手札のトレーナーズを使う前に、コインを投げさせる効果の出どころ。
    pub(crate) fn trainer_coin(&self, player: PlayerId) -> Option<Source> {
        self.hand_limits(player).trainer_coin
    }

    /// `player` が手札のエネルギーをつける前に、コインを投げさせる効果の出どころ。いくつあっても、最初の
    /// 1 つだけで、コインは 1 回投げる。
    pub(crate) fn energy_coin(&self, player: PlayerId) -> Option<Source> {
        self.hand_limits(player).energy_coin
    }

    /// `player` が番に使えるサポートの枚数。
    pub(crate) fn supporters_a_turn(&self, player: PlayerId) -> u8 {
        self.hand_limits(player).supporters.unwrap_or(1)
    }

    fn hand_limits(&self, player: PlayerId) -> &HandLimits {
        match player {
            PlayerId::P0 => &self.hand_limits[0],
            PlayerId::P1 => &self.hand_limits[1],
        }
    }

    /// `player` が、手札の `card` を、カードの種類やタグによって出して使えなくなっていないか（上級ガイド
    /// p.37）。トレーナーズの種類は [`Derived::may_play`] で見る。
    pub(crate) fn may_play_card(&self, state: &GameState, player: PlayerId, card: CardIdx) -> bool {
        let limits = self.hand_limits(player);
        let id = state.card(card).map(CardInstance::id);
        let catalog = state.catalog();
        !id.is_some_and(|id| {
            limits.forbids(catalog, id, || {
                self.negates_out_of_play(catalog, player, id, Zone::Hand)
            })
        })
    }

    /// `player` が、手札の `card` をポケモンにつけられるか。つけられるポケモンがいるかは見ない。
    pub(crate) fn may_attach_card(
        &self,
        state: &GameState,
        player: PlayerId,
        card: CardIdx,
    ) -> bool {
        let limits = self.hand_limits(player);
        let id = state.card(card).map(CardInstance::id);
        !id.is_some_and(|id| limits.forbids_attaching(state.catalog(), id))
    }

    /// `player` の `zone`（手札かトラッシュ）にあるポケモン `id` の特性が、なくなっているか。
    pub(crate) fn negates_out_of_play(
        &self,
        catalog: &Catalog,
        player: PlayerId,
        id: CardId,
        zone: Zone,
    ) -> bool {
        let holders = match player {
            PlayerId::P0 => &self.negated_out_of_play[0],
            PlayerId::P1 => &self.negated_out_of_play[1],
        };
        holders.iter().any(|holder| match *holder {
            AbilityHolder::OfStage(wanted) => {
                matches!(catalog.kind(id), Some(CardKind::Pokemon { stage, .. }) if stage == wanted)
            }
            AbilityHolder::ExceptType(except) => {
                (catalog.pokemon(id)).is_some_and(|stats| !stats.types.contains(except))
            }
            AbilityHolder::TaggedExceptSkill { tag, except } => {
                (catalog.pokemon(id)).is_some_and(|stats| stats.tags.contains(tag))
                    && !catalog.has_skill(id, except)
            }
            AbilityHolder::ExceptSkill(skill) => !catalog.has_skill(id, skill),
            AbilityHolder::Any => true,
            AbilityHolder::AnyInDiscard => zone == Zone::Discard,
        })
    }

    /// `player` が、カード `id` のポケモンを場に出せるか。どこから出すときも同じ。
    pub(crate) fn may_put_in_play(&self, catalog: &Catalog, player: PlayerId, id: CardId) -> bool {
        !self.hand_limits(player).bars_type_of(catalog, id)
    }

    /// 場の `pokemon` の、付いている `tool` の最大 HP を変える効果がなくなっていないとしたときの最大 HP。
    /// 効果の条件は見る。
    pub(crate) fn max_hp_as_if_active(
        &self,
        catalog: &Catalog,
        pokemon: CardIdx,
        tool: CardIdx,
    ) -> Option<Hp> {
        let now = self.pokemon(pokemon)?.max_hp()?;
        let board = Board {
            catalog,
            inputs: &self.inputs,
        };
        let mut field = field_pokemon(board);
        let (mut entries, _) = entries(board, &field);
        let negation = negate_first(board, &mut field, &mut entries);
        let types = layer_two_types(board, &field, &entries, &negation);
        settle_by_retreat_cost(board, &field, &mut entries, &negation, &types);
        let max_hp = layer_two_max_hp(board, &field, &entries, &negation, &types);
        let known = LayerTwo {
            types: &types,
            max_hp: &max_hp,
        };
        let ability_active = |card| negation.ability_active(card);
        let mut change = 0_i32;
        for entry in &entries {
            if entry.source != (Source::Tool { pokemon, tool }) || negation.is_active(entry) {
                continue;
            }
            let entry = scaled(board, entry, &field, &ability_active, known);
            if let ContinuousEffect::MaxHp(n) = entry.effect
                && recipients(board, &entry, &field, ability_active, Some(known)).contains(&pokemon)
            {
                change = change.saturating_add(i32::from(n));
            }
        }
        Some(change_max_hp(now, change))
    }

    /// 手札から出せなくしている効果と、その出どころ。派生値は出どころを覚えないので、あるときだけ求め直す。
    pub(crate) fn hand_limit_sources(&self, catalog: &Catalog) -> Vec<HandLimit> {
        let mut limits = Vec::new();
        let on_player = self.hand_limits.iter().any(HandLimits::forbids_any);
        if on_player || (self.pokemon.iter()).any(|(_, pokemon)| pokemon.limits_hand()) {
            let inputs = &self.inputs;
            derive(Board { catalog, inputs }, Some(&mut limits));
        }
        limits
    }

    /// 場のポケモン `pokemon`（いちばん上のカード）の派生値。場にいなければ `None`。
    pub(crate) fn pokemon(&self, pokemon: CardIdx) -> Option<&PokemonDerived> {
        find(&self.pokemon, pokemon)
    }

    /// ダメージの修正の一覧。並びに意味は無く、同じ手順の修正は合計する（p.19〜20）。
    pub(crate) fn damage_modifiers(&self) -> &[DamageModifier] {
        &self.damage_modifiers
    }

    /// 働いている、特性をなくす効果などの出どころ。働き始めた順。順番で結果が変わるカードが無い対戦では空。
    pub(crate) fn ability_order(&self) -> &[CardIdx] {
        &self.ability_order
    }
}

/// `list` から `card` の値を探す。
fn find<T>(list: &[(CardIdx, T)], card: CardIdx) -> Option<&T> {
    list.iter()
        .find_map(|(found, value)| (*found == card).then_some(value))
}

/// 覚えている派生値。
#[derive(Debug, Clone, Default)]
pub(crate) struct DerivedCache {
    /// 今の盤面の派生値。
    now: OnceLock<Arc<Derived>>,
    /// 盤面が変わる前の派生値。決めるものが同じと確かめたときだけ使い直す。
    before: Option<Arc<Derived>>,
}

impl Forget for DerivedCache {
    fn forget(&mut self) {
        if let Some(derived) = self.now.take() {
            self.before = Some(derived);
        }
    }

    /// 山札、手札、トラッシュ、ロストゾーンのカードと、これまでに起きたことは、数える効果が場にあるときだけ読む。
    fn forget_if_minor_matters(&mut self) {
        if self
            .now()
            .is_some_and(|derived| derived.inputs.reads_counts())
        {
            self.forget();
        }
    }
}

impl DerivedCache {
    /// 今の盤面の派生値。覚えていなければ、`state` から求めて覚える。
    pub(crate) fn get_or_compute(&self, state: &GameState) -> &Arc<Derived> {
        self.now.get_or_init(|| {
            let inputs = Inputs::new(state, state.phase());
            match &self.before {
                Some(before) if before.inputs == inputs => Arc::clone(before),
                Some(_) | None => Arc::new(Derived::new(state.catalog(), inputs)),
            }
        })
    }

    /// 今の盤面の派生値として覚えているもの。
    pub(crate) fn now(&self) -> Option<&Derived> {
        self.now.get().map(|derived| &**derived)
    }

    /// 食い違いを見つける検査を試すために、`derived` を覚えさせる。
    #[cfg(test)]
    pub(crate) fn holding(derived: Derived) -> Self {
        Self {
            now: OnceLock::from(Arc::new(derived)),
            before: None,
        }
    }
}

/// 今の盤面の派生値を、覚えているものを使わずに求める。`phase` は、受けている効果のうち働くものを決める。
pub(crate) fn compute_derived(state: &GameState, phase: Phase) -> Derived {
    Derived::new(state.catalog(), Inputs::new(state, phase))
}

impl Derived {
    fn new(catalog: &Catalog, inputs: Inputs) -> Self {
        let board = Board {
            catalog,
            inputs: &inputs,
        };
        let derived = derive(board, None);
        Self { inputs, ..derived }
    }
}

/// 派生値の計算が読むもの。
#[derive(Clone, Copy)]
struct Board<'a> {
    catalog: &'a Catalog,
    inputs: &'a Inputs,
}

/// プレイヤー 1 人の、手札のほかのことについての効果（層 4）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PlayerRules {
    /// どのポケモンで投げても、ワザの効果のコインを投げなおせる効果。
    coin_reflips: Vec<CoinReflip>,
    keeps_deck: bool,
    discards_next_stadium: bool,
    poison_follows_switch: bool,
    cannot_take_from_discard: bool,
    keeps_trainers_in_discard: bool,
    supporters_only_draw: Option<u8>,
    no_supporter_effects: bool,
    no_attack_effects: bool,
    coins_are_tails: bool,
    loses_prizes: bool,
    attaches_any_number: bool,
    /// 使っても、自分の番が終わらないカード。
    turn_continues_after: Vec<CardId>,
    /// [`ContinuousEffect::TurnDraw`]
    turn_draw: Option<u8>,
    /// [`ContinuousEffect::NegateStadiums`]
    negates_stadiums: bool,
}

impl PlayerRules {
    /// 当てはまる効果なら足して `true`。
    fn add(&mut self, entry: &Entry) -> bool {
        let effect = entry.effect;
        if let ContinuousEffect::ReflipAttackCoins { limit, any_player } = effect {
            self.coin_reflips.push(CoinReflip {
                source: entry.source.printed_on(),
                limit,
                any_player,
            });
        } else if effect == ContinuousEffect::KeepsDeck {
            self.keeps_deck = true;
        } else if effect == ContinuousEffect::DiscardsNextStadium {
            self.discards_next_stadium = true;
        } else if effect == ContinuousEffect::PoisonFollowsTrainerSwitch {
            self.poison_follows_switch = true;
        } else if effect == ContinuousEffect::CannotTakeFromDiscard {
            self.cannot_take_from_discard = true;
        } else if effect == ContinuousEffect::KeepsTrainersInDiscard {
            self.keeps_trainers_in_discard = true;
        } else if let ContinuousEffect::SupportersOnlyDraw(count) = effect {
            self.supporters_only_draw = self.supporters_only_draw.max(Some(count));
        } else if effect == ContinuousEffect::NoSupporterEffectsOnPlayer {
            self.no_supporter_effects = true;
        } else if effect == ContinuousEffect::NoAttackEffectsOnPlayer {
            self.no_attack_effects = true;
        } else if effect == ContinuousEffect::CoinsAreTails {
            self.coins_are_tails = true;
        } else if effect == ContinuousEffect::PrizesToLostZone {
            self.loses_prizes = true;
        } else if effect == ContinuousEffect::AnyNumberOfEnergiesFromHand {
            self.attaches_any_number = true;
        } else if let ContinuousEffect::TurnContinuesAfter(card) = effect {
            self.turn_continues_after.push(card);
        } else if let ContinuousEffect::TurnDraw(count) = effect {
            let most = self.turn_draw.map_or(count, |known| match (known, count) {
                (0, _) | (_, 0) => 0,
                (known, count) => known.max(count),
            });
            self.turn_draw = Some(most);
        } else if effect == ContinuousEffect::NegateStadiums {
            self.negates_stadiums = true;
        } else {
            return false;
        }
        true
    }
}

/// ベンチに出せるポケモンの数を変える効果（層 4）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct BenchCapacities {
    /// プレイヤー 0 と 1 の、受けている効果のうち最も少ない数。
    least: [Option<u8>; 2],
    /// スタジアムの効果なら、その持ち主。
    stadium_owner: Option<PlayerId>,
}

impl BenchCapacities {
    fn add(&mut self, entry: &Entry, field: &[OnField<'_>], capacity: u8) {
        if let Source::Stadium { .. } = entry.source {
            self.stadium_owner = Some(entry.owner);
        }
        for (player, least) in PlayerId::ALL.into_iter().zip(&mut self.least) {
            let receives = match entry.recipients {
                Recipients::Players(whose) => whose_matches(whose, entry.owner, player),
                Recipients::PlayersWith(whose, tag) => {
                    let mut own = field.iter().filter(|pokemon| pokemon.player == player);
                    whose_matches(whose, entry.owner, player)
                        && own.any(|pokemon| pokemon.tags().contains(tag))
                }
                Recipients::This | Recipients::Field(_) => false,
            };
            if receives {
                *least = Some(least.map_or(capacity, |least| least.min(capacity)));
            }
        }
    }
}

/// `sources` があれば、手札から出せなくしている効果を入れる。
fn derive(board: Board<'_>, mut sources: Option<&mut Vec<HandLimit>>) -> Derived {
    let mut field = field_pokemon(board);
    let (mut entries, special_energy_in_play) = entries(board, &field);
    let negation = negate_first(board, &mut field, &mut entries);
    change_energies_and_tags(board, &mut field, &entries, &negation);
    let types = layer_two_types(board, &field, &entries, &negation);
    settle_by_retreat_cost(board, &field, &mut entries, &negation, &types);
    let max_hp = layer_two_max_hp(board, &field, &entries, &negation, &types);
    let known = LayerTwo {
        types: &types,
        max_hp: &max_hp,
    };
    // `field` と同じ並び。
    let mut received: Vec<Option<Box<Received>>> = field.iter().map(|_| None).collect();
    let mut damage_modifiers = Vec::new();
    let mut applied_once = BTreeSet::new();
    let mut hand_limits: [HandLimits; 2] = Default::default();
    let mut bench = BenchCapacities::default();
    let mut rules: [PlayerRules; 2] = Default::default();
    let mut negated_out_of_play: [Vec<AbilityHolder>; 2] = Default::default();
    for entry in entries.iter().filter(|entry| negation.is_active(entry)) {
        let ability_active = |card| negation.ability_active(card);
        if let ContinuousEffect::BenchCapacity(capacity) = entry.effect {
            if holds(board, entry, &field, &ability_active, Some(known)) {
                bench.add(entry, &field, capacity);
            }
            continue;
        }
        if let ContinuousEffect::NegateAbilitiesOutOfPlay(holder) = entry.effect {
            if let Recipients::Players(whose) = entry.recipients
                && holds(board, entry, &field, &ability_active, Some(known))
            {
                for (player, negated) in PlayerId::ALL.into_iter().zip(&mut negated_out_of_play) {
                    if whose_matches(whose, entry.owner, player) {
                        negated.push(holder);
                    }
                }
            }
            continue;
        }
        if let Recipients::Players(whose) = entry.recipients
            && PlayerRules::default().add(entry)
        {
            if holds(board, entry, &field, &ability_active, Some(known)) {
                for (player, rules) in PlayerId::ALL.into_iter().zip(&mut rules) {
                    if whose_matches(whose, entry.owner, player) {
                        rules.add(entry);
                    }
                }
            }
            continue;
        }
        if let Recipients::Players(whose) = entry.recipients
            && HandEffect::of(entry.effect).is_on_player()
        {
            if holds(board, entry, &field, &ability_active, Some(known)) {
                for (player, limits) in PlayerId::ALL.into_iter().zip(&mut hand_limits) {
                    if whose_matches(whose, entry.owner, player) {
                        limits.add(entry.effect, entry.source);
                        if let Some(sources) = &mut sources {
                            sources.extend(HandLimit::on_player(player, entry));
                        }
                    }
                }
            }
            continue;
        }
        let mut entry = scaled(board, entry, &field, &ability_active, known);
        let user_hurt_to = split_users_hp(&mut entry);
        let entry = &entry;
        for recipient in recipients(board, entry, &field, ability_active, Some(known)) {
            // 「この特性の効果は重ならない」は、受けるポケモンごとに 1 つぶんだけ（p.58）。
            if let Some(key) = entry.once
                && !applied_once.insert((key, recipient))
            {
                continue;
            }
            if let Some(sources) = &mut sources {
                sources.extend(HandLimit::on_pokemon(recipient, entry));
            }
            // 場にいないカードは受けない。
            if let Some((_, received)) = field
                .iter()
                .zip(&mut received)
                .find(|(on_field, _)| on_field.card == recipient)
                && let Some(modifier) = received.get_or_insert_default().add(entry, recipient)
            {
                damage_modifiers.push(DamageModifier {
                    user_hurt_to,
                    ..modifier
                });
            }
        }
    }
    let ability_order = ability_order(board, &field, &entries, &negation, known);
    let pokemon = field
        .iter()
        .zip(received)
        .zip(types)
        .map(|((on_field, received), (_, types))| {
            let derived = PokemonDerived::new(board, on_field, types, &negation, received);
            (on_field.card, derived)
        })
        .collect();
    Derived {
        inputs: Inputs::default(),
        pokemon,
        damage_modifiers,
        hand_limits,
        bench,
        rules,
        negated_out_of_play,
        special_energy_in_play,
        ability_order,
    }
}

/// 与えるダメージを変える効果の条件から、ワザを使い始めたときに見る [`FieldState::DamagedWithHpAtMost`] を外し、その値を
/// 返す。ダメージを計算するときに見る。
fn split_users_hp(entry: &mut Entry) -> Option<Hp> {
    let PassiveCondition::Holder(filter) = &mut entry.condition else {
        return None;
    };
    let Some(FieldState::DamagedWithHpAtMost(most)) = filter.state else {
        return None;
    };
    matches!(
        entry.effect,
        ContinuousEffect::DamageToOpponentsActive(_) | ContinuousEffect::DamageToActive(_)
    )
    .then(|| {
        filter.state = None;
        most
    })
}

/// スタジアムの効果を受けないポケモンに印を付ける。守る特性と、それをなくすスタジアムは、先に働き始めたほうが
/// 残る（公式 Q&A のルナトーンとサイレントラボ）。
fn mark_stadium_free(board: Board<'_>, field: &mut [OnField<'_>], entries: &[Entry]) {
    let protects = |entry: &&Entry| entry.effect == ContinuousEffect::NoStadiumEffects;
    if !entries.iter().any(|entry| protects(&entry)) {
        return;
    }
    // 守る特性が、味方の特性に守られて残ることがある（ルナトーンとラブトロスV）。
    if entries.iter().any(guards_field) {
        mark_guarded(board, field, entries);
    }
    // 先に出ていたスタジアムでなくなる特性は、守る側に数えない。
    let is_late = |entry: &Entry, field: &[OnField<'_>]| {
        let holder = entry.source.card();
        entries.iter().any(|stadium| {
            matches!(stadium.source, Source::Stadium { .. })
                && negates_abilities(stadium)
                && started(board, field, stadium.source.card()) < started(board, field, holder)
                && recipients(board, stadium, field, |_| true, None).contains(&holder)
        })
    };
    let late: Vec<CardIdx> = entries
        .iter()
        .filter(|entry| protects(entry) && is_late(entry, field))
        .map(|entry| entry.source.card())
        .collect();
    // 1 回目は、ほかのどの特性も働くとして印を付け、2 回目は、それでもなくなる特性を除いて付け直す。
    let mut negation: Option<Negation> = None;
    for _ in 0..2 {
        let mut free = BTreeSet::new();
        for entry in entries.iter().filter(protects) {
            let active = |card: CardIdx| match &negation {
                Some(negation) => negation.ability_active(card),
                None => true,
            };
            let works = match &negation {
                Some(negation) => negation.is_active(entry),
                None => !late.contains(&entry.source.card()),
            };
            if works {
                free.extend(recipients(board, entry, field, active, None));
            }
        }
        for pokemon in &mut *field {
            pokemon.stadium_free = free.contains(&pokemon.card);
        }
        negation = Some(Negation::resolve(board, field, entries));
    }
}

/// 相手の特性の効果を受けなくする、自分の場への効果か（ラブトロスV「あいのしゅごしん」）。
fn guards_field(entry: &Entry) -> bool {
    blocks_opponents_abilities(entry.effect) && matches!(entry.recipients, Recipients::Field(_))
}

/// 相手の特性の効果を受けないポケモンに印を付ける。守る特性そのものがなくなるなら、守らない（公式 Q&A の
/// ガラル マタドガスとラブトロスV）。
///
/// ルナトーンとラブトロスV のように、守りどうしが支えあう盤面では、守られないとする（公式の記述なし）。
#[cold]
fn mark_guarded(board: Board<'_>, field: &mut [OnField<'_>], entries: &[Entry]) {
    for pokemon in &mut *field {
        pokemon.guarded = false;
    }
    let negation = Negation::resolve(board, field, entries);
    let mut guarded = BTreeSet::new();
    for entry in entries.iter().filter(|entry| guards_field(entry)) {
        if negation.is_active(entry) {
            let active = |card| negation.ability_active(card);
            guarded.extend(recipients(board, entry, field, active, None));
        }
    }
    for pokemon in &mut *field {
        pokemon.guarded = guarded.contains(&pokemon.card);
    }
}

/// 層 1：特性、どうぐ、特殊エネルギーの効果をなくす（docs/design-effects.md 8.3）。
///
/// スタジアムの効果を受けないポケモンに印を付けてから、特殊エネルギーの効果を、まずスタジアム、次に有効な特性が
/// なくす。相手の特性の効果を受けないポケモンには、その間に印を付ける。特性の効果を受けなくする特殊エネルギーが
/// なくなると、その持ち主に届く無効化が増えるので、有効な特性を求め直す。
///
/// ガイドに記述なし：求め直して、特殊エネルギーの効果をなくした特性がなくなっても、特殊エネルギーの効果は
/// なくなったまま。
fn negate_first(board: Board<'_>, field: &mut [OnField<'_>], entries: &mut Vec<Entry>) -> Negation {
    if !board.inputs.stadiums.is_empty() {
        mark_stadium_free(board, field, entries);
    }
    let mut by_stadium = false;
    let mut by_ability = false;
    let mut guards = false;
    for entry in &*entries {
        guards |= guards_field(entry);
        if special_energy_units(entry).is_some() {
            let ability = matches!(entry.source, Source::Ability { .. });
            by_ability |= ability;
            by_stadium |= !ability;
        }
    }
    if by_stadium {
        let is_stadium = |entry: &Entry| !matches!(entry.source, Source::Ability { .. });
        negate_special_energy(board, field, entries, is_stadium, |_| true);
    }
    if guards {
        mark_guarded(board, field, entries);
    }
    let negation = Negation::resolve(board, field, entries);
    if !by_ability {
        return negation;
    }
    let is_active =
        |entry: &Entry| matches!(entry.source, Source::Ability { .. }) && negation.is_active(entry);
    let active = |card| negation.ability_active(card);
    if negate_special_energy(board, field, entries, is_active, active) {
        if guards {
            mark_guarded(board, field, entries);
        }
        Negation::resolve(board, field, entries)
    } else {
        negation
    }
}

/// 特殊エネルギーの効果をなくす効果なら、1 枚が働く無色エネルギーの個数。
fn special_energy_units(entry: &Entry) -> Option<u8> {
    if let ContinuousEffect::NegateSpecialEnergy(units) = entry.effect {
        Some(units)
    } else {
        None
    }
}

/// 特殊エネルギーの効果を、`from` が選ぶ効果でなくす。なくしたポケモンがあれば `true`。
fn negate_special_energy(
    board: Board<'_>,
    field: &mut [OnField<'_>],
    entries: &mut Vec<Entry>,
    from: impl Fn(&Entry) -> bool,
    ability_active: impl Fn(CardIdx) -> bool,
) -> bool {
    let targets: Vec<(CardIdx, u8)> = entries
        .iter()
        .filter_map(|entry| Some((entry, special_energy_units(entry)?)))
        .filter(|(entry, _)| from(entry))
        .flat_map(|(entry, units)| {
            let cards = recipients(board, entry, field, &ability_active, None);
            cards.into_iter().map(move |card| (card, units))
        })
        .collect();
    if targets.is_empty() {
        return false;
    }
    for &(card, units) in &targets {
        for pokemon in field.iter_mut().filter(|pokemon| pokemon.card == card) {
            pokemon.special_energy_as = Some(units);
        }
    }
    entries.retain(|entry| match entry.source {
        Source::Energy { pokemon, .. } => !targets.iter().any(|&(card, _)| card == pokemon),
        Source::Ability { .. }
        | Source::Rule { .. }
        | Source::Tool { .. }
        | Source::Stadium { .. }
        | Source::Applied(_) => true,
    });
    true
}

/// 層 1：基本エネルギーが何個ぶんとして働くか、エネルギーが変わるタイプ、ポケモンに足すタグを決める。
fn change_energies_and_tags(
    board: Board<'_>,
    field: &mut [OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
) {
    for entry in entries {
        if !matches!(
            entry.effect,
            ContinuousEffect::BasicEnergyUnits { .. }
                | ContinuousEffect::EnergiesAre(_)
                | ContinuousEffect::AddTag(_)
        ) {
            continue;
        }
        if !negation.is_active(entry) {
            continue;
        }
        let ability_active = |card| negation.ability_active(card);
        let receivers = recipients(board, entry, field, ability_active, None);
        for pokemon in field.iter_mut().filter(|p| receivers.contains(&p.card)) {
            if let ContinuousEffect::BasicEnergyUnits { energy_type, units } = entry.effect {
                pokemon.basic_energy_units.push((energy_type, units));
            } else if let ContinuousEffect::EnergiesAre(energy_type) = entry.effect {
                pokemon.energies_as = Some(energy_type);
            } else if let ContinuousEffect::AddTag(tag) = entry.effect {
                pokemon.added_tag = Some(tag);
            }
        }
    }
}

/// `whose` が、出どころの持ち主 `owner` から見て `player` を含むか。
fn whose_matches(whose: Whose, owner: PlayerId, player: PlayerId) -> bool {
    match whose {
        Whose::Own => player == owner,
        Whose::Opponent => player != owner,
        Whose::Both => true,
    }
}

/// 1 匹のタイプ。カードのタイプが先。
type TypeList = SmallVec<[EnergyType; 4]>;

/// 場のポケモンのタイプ。並びは [`field_pokemon`] と同じ。
type Types = Vec<(CardIdx, TypeList)>;

/// 層 3 より後の条件が使う、層 2 の結果。
#[derive(Debug, Clone, Copy)]
struct LayerTwo<'a> {
    types: &'a Types,
    /// 最大 HP。まだ求めていなければ空。
    max_hp: &'a [(CardIdx, Hp)],
}

/// 最大 HP を増減する効果 1 つを、`hp` に足す。
fn change_max_hp(hp: Hp, change: i32) -> Hp {
    let hp = i32::from(hp.0).saturating_add(change);
    Hp(u16::try_from(hp.max(0)).unwrap_or(u16::MAX))
}

/// にげるためのエネルギーの数で決まる条件と量を、増減したあとの数で決める。[`PassiveCondition::HolderRetreatCost`] に
/// 当てはまらない効果は除き、[`PassiveCount::OpponentsActiveRetreatCost`] は量に直す。
fn settle_by_retreat_cost(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &mut Vec<Entry>,
    negation: &Negation,
    types: &Types,
) {
    let opponents_active = |entry: &Entry| {
        let mut active = field.iter().filter(|pokemon| pokemon.zone == Zone::Active);
        active
            .find(|pokemon| pokemon.player != entry.owner)
            .map(|pokemon| pokemon.card)
    };
    // 数を見るポケモン。見ない効果なら `None`。
    let counted = |entry: &Entry| {
        if matches!(entry.condition, PassiveCondition::HolderRetreatCost { .. }) {
            entry.anchor
        } else if entry.per == Some(PassiveCount::OpponentsActiveRetreatCost) {
            opponents_active(entry)
        } else {
            None
        }
    };
    let pokemon: SmallVec<[CardIdx; 2]> = entries.iter().filter_map(counted).collect();
    if pokemon.is_empty() {
        return;
    }
    let costs: SmallVec<[(CardIdx, u8); 2]> = pokemon
        .into_iter()
        .filter_map(|card| {
            let counted = field.iter().find(|pokemon| pokemon.card == card)?;
            // 化石は、にげるためのエネルギーを持たない。
            let (_, printed) = counted.printed.filter(|_| !counted.is_fossil)?;
            let changes = retreat_cost_changes(board, field, entries, negation, types, card);
            Some((card, changed_retreat_cost(printed, changes).0))
        })
        .collect();
    let cost_of = |card| find(&costs, card).copied();
    entries.retain_mut(|entry| {
        if let PassiveCondition::HolderRetreatCost { at_least, at_most } = entry.condition {
            entry.condition = PassiveCondition::Always;
            let cost = entry.anchor.and_then(cost_of);
            return cost.is_some_and(|cost| (at_least..=at_most).contains(&cost));
        }
        if entry.per == Some(PassiveCount::OpponentsActiveRetreatCost) {
            entry.per = None;
            let cost = opponents_active(entry).and_then(cost_of).unwrap_or(0);
            entry.effect = multiplied(entry.effect, cost.into());
        }
        true
    });
}

/// `card` のポケモンが受けている、にげるためのエネルギーの増減の合計。なくなるなら `None`。残り HP の条件は、カードの
/// 最大 HP で見る。
fn retreat_cost_changes(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
    types: &Types,
    card: CardIdx,
) -> Option<i32> {
    let known = LayerTwo { types, max_hp: &[] };
    let ability_active = |card| negation.ability_active(card);
    let mut applied_once = BTreeSet::new();
    let mut sum = 0_i32;
    for entry in entries {
        let change = if let ContinuousEffect::RetreatCost(change) = entry.effect {
            Some(change)
        } else if entry.effect == ContinuousEffect::NoRetreatCost {
            None
        } else {
            continue;
        };
        if !negation.is_active(entry)
            || !recipients(board, entry, field, ability_active, Some(known)).contains(&card)
            || entry.once.is_some_and(|key| !applied_once.insert(key))
        {
            continue;
        }
        sum = sum.saturating_add(i32::from(change?));
    }
    Some(sum)
}

/// 表記が `printed` の、増減したにげるためのエネルギーの数。`change` が `None` なら、なくなる。
fn changed_retreat_cost(printed: RetreatCost, change: Option<i32>) -> RetreatCost {
    let cost = change.map_or(0, |change| i32::from(printed.0).saturating_add(change));
    RetreatCost(u8::try_from(cost.max(0)).unwrap_or(u8::MAX))
}

/// 「残りHPが●●以下」の条件に使う最大 HP。その条件が無ければ求めない。
fn layer_two_max_hp(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
    types: &Types,
) -> Vec<(CardIdx, Hp)> {
    if !entries.iter().any(needs_remaining_hp) {
        return Vec::new();
    }
    let known = LayerTwo { types, max_hp: &[] };
    let ability_active = |card| negation.ability_active(card);
    let mut changes: Vec<i32> = field.iter().map(|_| 0).collect();
    let mut bases: Vec<(CardIdx, Hp)> = Vec::new();
    let mut applied_once = BTreeSet::new();
    let changes_max_hp = |entry: &&Entry| {
        matches!(
            entry.effect,
            ContinuousEffect::MaxHp(_) | ContinuousEffect::MaxHpIs(_)
        ) && negation.is_active(entry)
    };
    for entry in entries.iter().filter(changes_max_hp) {
        if let ContinuousEffect::MaxHpIs(hp) = entry.effect {
            let cards = recipients(board, entry, field, ability_active, Some(known));
            bases.extend(cards.into_iter().map(|card| (card, Hp(hp))));
            continue;
        }
        let ContinuousEffect::MaxHp(_) = entry.effect else {
            continue;
        };
        let entry = &scaled(board, entry, field, &ability_active, known);
        let ContinuousEffect::MaxHp(change) = entry.effect else {
            continue;
        };
        for card in recipients(board, entry, field, ability_active, Some(known)) {
            if entry
                .once
                .is_some_and(|key| !applied_once.insert((key, card)))
            {
                continue;
            }
            let mut found = field.iter().zip(&mut changes);
            if let Some((_, sum)) = found.find(|(pokemon, _)| pokemon.card == card) {
                *sum = sum.saturating_add(i32::from(change));
            }
        }
    }
    field
        .iter()
        .zip(changes)
        .filter_map(|(pokemon, change)| {
            let base = bases.iter().filter(|(card, _)| *card == pokemon.card);
            let base = base.map(|&(_, hp)| hp).max();
            let base = base.unwrap_or(pokemon.stats?.hp);
            Some((pokemon.card, change_max_hp(base, change)))
        })
        .collect()
}

/// 残り HP の条件を持つ効果か。
fn needs_remaining_hp(entry: &Entry) -> bool {
    let by_hp = |filter: FieldFilter| {
        matches!(
            filter.state,
            Some(FieldState::RemainingHpAtMost(_) | FieldState::DamagedWithHpAtMost(_))
        )
    };
    let condition = match entry.condition {
        PassiveCondition::Holder(filter)
        | PassiveCondition::HolderWhilePrizes(filter, _)
        | PassiveCondition::FewerThan { filter, .. }
        | PassiveCondition::AtLeast { filter, .. } => by_hp(filter),
        PassiveCondition::Always
        | PassiveCondition::MorePrizesRemaining
        | PassiveCondition::StadiumInPlay(_)
        | PassiveCondition::ToolAttached(_)
        | PassiveCondition::SecondPlayersFirstTurn
        | PassiveCondition::AnyToolAttached
        | PassiveCondition::EnergiesMatchOpponentsActive
        | PassiveCondition::EnergyNamed(_)
        | PassiveCondition::OwnFirstTurn
        | PassiveCondition::OwnFieldNotLarger
        | PassiveCondition::OwnFieldSmaller
        | PassiveCondition::ActiveInOpponentsTurn
        | PassiveCondition::HolderRetreatCost { .. }
        | PassiveCondition::AllInPlay(_)
        | PassiveCondition::Discarded(..)
        | PassiveCondition::OwnLostZoneAtLeast(_)
        | PassiveCondition::OwnDiscardedAtLeast(..)
        | PassiveCondition::PlayedThisTurn(_)
        | PassiveCondition::Prizes(_)
        | PassiveCondition::AnyStadiumInPlay(_)
        | PassiveCondition::HolderWithoutAbility
        | PassiveCondition::Hand(_) => false,
    };
    condition || matches!(entry.recipients, Recipients::Field(filter) if by_hp(filter))
}

/// `entry` の量に、[`Passive::per`] の数を掛けたもの。
fn scaled(
    board: Board<'_>,
    entry: &Entry,
    field: &[OnField<'_>],
    ability_active: &impl Fn(CardIdx) -> bool,
    known: LayerTwo<'_>,
) -> Entry {
    let Some(per) = entry.per else {
        return *entry;
    };
    let count = match per {
        PassiveCount::PrizesTaken(whose) => PlayerId::ALL
            .into_iter()
            .filter(|&player| whose_matches(whose, entry.owner, player))
            .map(|player| board.inputs.counts.prizes_taken(player))
            .sum(),
        PassiveCount::Pokemon(filter) => field
            .iter()
            .filter(|pokemon| matches(board, filter, entry, pokemon, ability_active, Some(known)))
            .count(),
        PassiveCount::EnergiesOnThis(energy_type) => field
            .iter()
            .find(|pokemon| entry.anchor == Some(pokemon.card))
            .map_or(0, |pokemon| {
                let count = attached_energy(board, pokemon).count_of(energy_type);
                usize::try_from(count).unwrap_or(usize::MAX)
            }),
        PassiveCount::Discarded(named) => board.inputs.counts.discarded(entry.owner, named),
        // `settle_by_retreat_cost` で、量に直した。
        PassiveCount::OpponentsActiveRetreatCost => 0,
    };
    Entry {
        effect: multiplied(entry.effect, count),
        ..*entry
    }
}

/// `effect` の量に `count` を掛けたもの。
fn multiplied(effect: ContinuousEffect, count: usize) -> ContinuousEffect {
    let times = |amount: i16| {
        let count = i16::try_from(count).unwrap_or(i16::MAX);
        amount.saturating_mul(count)
    };
    let few = |amount: i8| {
        let count = i8::try_from(count).unwrap_or(i8::MAX);
        amount.saturating_mul(count)
    };
    if let ContinuousEffect::MaxHp(n) = effect {
        ContinuousEffect::MaxHp(times(n))
    } else if let ContinuousEffect::DamageToOpponentsActive(n) = effect {
        ContinuousEffect::DamageToOpponentsActive(times(n))
    } else if let ContinuousEffect::DamageToActive(n) = effect {
        ContinuousEffect::DamageToActive(times(n))
    } else if let ContinuousEffect::DamageTaken { amount, when } = effect {
        let amount = times(amount);
        ContinuousEffect::DamageTaken { amount, when }
    } else if let ContinuousEffect::AttackCost(n) = effect {
        ContinuousEffect::AttackCost(few(n))
    } else if let ContinuousEffect::AttackCostOf { attack, amount } = effect {
        let amount = few(amount);
        ContinuousEffect::AttackCostOf { attack, amount }
    } else {
        // ほかの効果には、数を掛ける文が無い。
        effect
    }
}

/// 層 2 のタイプ。タイプを足す効果を受けるポケモンは、カードのタイプで決める。
fn layer_two_types(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
) -> Types {
    let mut types: Types = field
        .iter()
        .map(|pokemon| (pokemon.card, pokemon.printed_types().collect()))
        .collect();
    if !entries.iter().any(|entry| changes_types(entry.effect)) {
        return types;
    }
    become_types_of_energy(board, field, entries, negation, &mut types);
    for entry in entries {
        let ContinuousEffect::TypeIs(becomes) = entry.effect else {
            continue;
        };
        if !negation.is_active(entry) {
            continue;
        }
        let ability_active = |card| negation.ability_active(card);
        let receivers = recipients(board, entry, field, ability_active, None);
        for (_, list) in types
            .iter_mut()
            .filter(|(card, _)| receivers.contains(card))
        {
            *list = std::iter::once(becomes).collect();
        }
    }
    for entry in entries {
        let ContinuousEffect::AddType(added) = entry.effect else {
            continue;
        };
        if !negation.is_active(entry) {
            continue;
        }
        let ability_active = |card| negation.ability_active(card);
        for card in recipients(board, entry, field, ability_active, None) {
            if let Some((_, list)) = types.iter_mut().find(|(found, _)| *found == card)
                && !list.contains(&added)
            {
                list.push(added);
            }
        }
    }
    add_types_of_bench(board, field, entries, negation, &mut types);
    copy_types_of_active(board, field, entries, negation, &mut types);
    types
}

/// 「相手のバトルポケモンと同じタイプになる」を、ほかのタイプの効果のあとに反映する。
///
/// 相手のバトルポケモンも同じ効果を受けているなら、どちらも反映しない（公式 Q&A の「へんしょく」のカクレオンどうし）。
/// その相手のタイプがワザで決まっていれば、反映する（公式の記述なし）。
/// ワザなどでほかのタイプになっているポケモンは、そのタイプのまま（公式 Q&A の「へんしょく」）。
fn copy_types_of_active(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
    types: &mut Types,
) {
    let copies = |entry: &&Entry| {
        entry.effect == ContinuousEffect::TypesOfOpponentsActive && negation.is_active(entry)
    };
    let mut receivers: SmallVec<[CardIdx; 2]> = SmallVec::new();
    for entry in entries.iter().filter(copies) {
        let ability_active = |card| negation.ability_active(card);
        receivers.extend(recipients(board, entry, field, ability_active, None));
    }
    let applied = |card: CardIdx| {
        entries.iter().any(|entry| {
            matches!(entry.source, Source::Applied(_))
                && matches!(entry.effect, ContinuousEffect::TypeIs(_))
                && entry.anchor == Some(card)
        })
    };
    for &card in &receivers {
        let Some(owner) = field.iter().find(|p| p.card == card).map(|p| p.player) else {
            continue;
        };
        let active = field
            .iter()
            .find(|p| p.player != owner && p.zone == Zone::Active)
            .map(|p| p.card)
            .filter(|&active| !receivers.contains(&active) || applied(active))
            .filter(|_| !applied(card));
        let Some(copied) = active.and_then(|active| find(types, active)).cloned() else {
            continue;
        };
        if let Some((_, list)) = types.iter_mut().find(|(found, _)| *found == card) {
            *list = copied;
        }
    }
}

/// 「ついている基本エネルギーと同じタイプになる」を、タイプを足す効果より前に反映する（ガイドに記述なし）。
fn become_types_of_energy(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
    types: &mut Types,
) {
    for entry in entries {
        if entry.effect != ContinuousEffect::TypesOfOwnBasicEnergy || !negation.is_active(entry) {
            continue;
        }
        let ability_active = |card| negation.ability_active(card);
        let receivers = recipients(board, entry, field, ability_active, None);
        for (pokemon, (card, list)) in field.iter().zip(&mut *types) {
            if !receivers.contains(card) {
                continue;
            }
            let mut attached = TypeList::new();
            for energy in pokemon.energies {
                if let Some(CardKind::BasicEnergy { energy_type }) = board.catalog.kind(energy.id) {
                    let energy_type = pokemon.energies_as.unwrap_or(energy_type);
                    if !attached.contains(&energy_type) {
                        attached.push(energy_type);
                    }
                }
            }
            if !attached.is_empty() {
                *list = attached;
            }
        }
    }
}

/// 自分のベンチポケモンのタイプを足す効果を、ほかのタイプを足す効果のあとに反映する。
fn add_types_of_bench(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
    types: &mut Types,
) {
    let adds = |entry: &&Entry| {
        entry.effect == ContinuousEffect::AddTypesOfOwnBench && negation.is_active(entry)
    };
    let receivers: SmallVec<[CardIdx; 8]> = entries
        .iter()
        .filter(adds)
        .flat_map(|entry| {
            let ability_active = |card| negation.ability_active(card);
            recipients(board, entry, field, ability_active, None)
        })
        .collect();
    if receivers.is_empty() {
        return;
    }
    // この効果で足すタイプはどれもベンチの誰かのタイプなので、足す前のタイプを集めれば足りる。
    let on_bench = |player| {
        let mut all = TypeList::new();
        let own = field.iter().zip(&*types);
        for (_, (_, list)) in own.filter(|(p, _)| p.player == player && p.zone == Zone::Bench) {
            for &found in list {
                if !all.contains(&found) {
                    all.push(found);
                }
            }
        }
        all
    };
    let bench = PlayerId::ALL.map(|player| (player, on_bench(player)));
    for (pokemon, (card, list)) in field.iter().zip(types) {
        if !receivers.contains(card) {
            continue;
        }
        let own = bench.iter().filter(|(player, _)| *player == pokemon.player);
        for &added in own.flat_map(|(_, all)| all) {
            if !list.contains(&added) {
                list.push(added);
            }
        }
    }
}

/// 場のポケモン 1 匹。
#[derive(Debug, Clone)]
struct OnField<'a> {
    player: PlayerId,
    card: CardIdx,
    id: CardId,
    zone: Zone,
    /// ワザとダメージ計算の定義。無ければ `None`。
    stats: Option<PokemonStats<'a>>,
    /// 進化段階と、カードの表記のにげるためのエネルギーの数。ポケモンでなければ `None`。
    printed: Option<(Stage, RetreatCost)>,
    /// 化石か。
    is_fossil: bool,
    abilities: &'a [Ability],
    /// BREAK進化ポケモンなら、特性などを引きつぐカード。
    inherited: Option<CardId>,
    /// 特性ではない決まり。化石の「特殊状態にならず、にげられない」か、古代能力。なくならない。
    rules: &'a [Passive],
    /// 効果で場のポケモンが持つようになった特性。ほかのポケモンのものも含む。
    all_granted: &'a [(CardIdx, Passive)],
    energies: &'a [Placed],
    tools: &'a [Placed],
    /// ダメカンと特殊状態。読む効果があるときだけ持つ。
    condition: Option<&'a (DamageCounters, SpecialConditions)>,
    /// 付いている特殊エネルギーの効果がなくなっているなら、1 枚が働く無色エネルギーの個数。
    special_energy_as: Option<u8>,
    /// スタジアムの効果を受けないか。
    stadium_free: bool,
    /// 味方の特性によって、相手の特性の効果を受けないか。
    guarded: bool,
    /// 1 枚が 2 個ぶん以上として働く基本エネルギーのタイプと、その個数。
    basic_energy_units: SmallVec<[(EnergyType, u8); 1]>,
    /// 付いているエネルギーが、すべてこのタイプになっているか。
    energies_as: Option<EnergyType>,
    /// [`ContinuousEffect::AddTag`] で持つタグ。
    added_tag: Option<CardTag>,
}

impl OnField<'_> {
    /// 効果で持つようになった特性。
    fn granted(&self) -> impl Iterator<Item = &Passive> {
        let granted = self.all_granted.iter();
        granted.filter_map(|(holder, passive)| (*holder == self.card).then_some(passive))
    }

    /// カードに書かれている特性。引きついだものも含む。
    fn all_abilities<'a>(&'a self, catalog: &'a Catalog) -> impl Iterator<Item = &'a Ability> {
        let inherited = self
            .inherited
            .map_or(&[][..], |card| catalog.abilities(card));
        self.abilities.iter().chain(inherited)
    }

    /// 自分のカードに書かれているか、引きついだ、このワザか特性を持つか。
    fn has_skill(&self, catalog: &Catalog, skill: Skill) -> bool {
        catalog.has_skill(self.id, skill)
            || (self.inherited).is_some_and(|card| catalog.has_skill(card, skill))
    }

    /// カードのタイプ。
    fn printed_types(&self) -> impl Iterator<Item = EnergyType> {
        self.stats.into_iter().flat_map(|stats| stats.types.iter())
    }

    /// 自身をきぜつさせる効果の特性を持つか。
    fn knocks_itself_out(&self, catalog: &Catalog) -> bool {
        self.all_abilities(catalog).any(|ability| {
            let cost = ability.activated.as_ref().map(|used| &used.usage.cost);
            matches!(cost, Some(Some(UseCost::KnockOutThis)))
        })
    }

    fn tags(&self) -> CardTags {
        let printed = self.stats.map(|stats| stats.tags).unwrap_or_default();
        self.added_tag.map_or(printed, |tag| printed.with(tag))
    }
}

fn field_pokemon(board: Board<'_>) -> Vec<OnField<'_>> {
    let catalog = board.catalog;
    let on_field = |pokemon| {
        let &FieldInput {
            player,
            top: Placed { card, id },
            zone,
            ref energies,
            ref tools,
            ref condition,
        } = pokemon;
        let kind = catalog.kind(id);
        let stats = catalog.pokemon(id);
        let is_fossil = stats.is_some() && kind.and_then(CardKind::trainer).is_some();
        OnField {
            player,
            card,
            id,
            zone,
            stats,
            printed: match kind {
                Some(CardKind::Pokemon { stage, retreat }) => Some((stage, retreat)),
                Some(CardKind::Trainer(_)) if is_fossil => Some((Stage::Basic, RetreatCost(0))),
                Some(
                    CardKind::BasicEnergy { .. } | CardKind::SpecialEnergy | CardKind::Trainer(_),
                )
                | None => None,
            },
            is_fossil,
            abilities: catalog.abilities(id),
            inherited: None,
            rules: if is_fossil {
                catalog.trainer_passives(id)
            } else {
                catalog.ancient_trait(id)
            },
            all_granted: board.inputs.granted(),
            energies,
            tools,
            condition: condition.as_ref(),
            special_energy_as: None,
            stadium_free: false,
            guarded: false,
            basic_energy_units: SmallVec::new(),
            energies_as: None,
            added_tag: None,
        }
    };
    let mut field: Vec<OnField<'_>> = board.inputs.field.iter().map(on_field).collect();
    for &(card, below) in board.inputs.inherited() {
        if let Some(pokemon) = field.iter_mut().find(|pokemon| pokemon.card == card) {
            inherit(catalog, pokemon, below.id);
        }
    }
    field
}

/// BREAK進化ポケモン `pokemon` に、`below` の弱点、抵抗力、にげるエネルギーと特性を引きつがせる。
fn inherit(catalog: &Catalog, pokemon: &mut OnField<'_>, below: CardId) {
    pokemon.inherited = Some(below);
    if let (Some(stats), Some(below)) = (&mut pokemon.stats, catalog.pokemon(below)) {
        stats.weakness = below.weakness;
        stats.resistance = below.resistance;
    }
    let below = catalog.kind(below);
    if let (Some((_, printed)), Some(CardKind::Pokemon { retreat, .. })) =
        (&mut pokemon.printed, below)
    {
        *printed = retreat;
    }
}

/// 「この特性の効果は重ならない」を見分ける鍵。同じカードの、何番目の特性の何番目の効果か。
type OnceKey = (DefId, usize, usize);

/// 働くかもしれない継続効果 1 つ。
#[derive(Debug, Clone, Copy)]
struct Entry {
    source: Source,
    owner: PlayerId,
    /// 特性を持つか、どうぐが付いているポケモン。
    anchor: Option<CardIdx>,
    recipients: Recipients,
    effect: ContinuousEffect,
    once: Option<OnceKey>,
    condition: PassiveCondition,
    per: Option<PassiveCount>,
    /// プレイヤーが受けている効果なら、[`Inputs::on_players`] の何番目か。
    on_player: Option<usize>,
}

/// 働くかもしれない継続効果と、定義のある特殊エネルギーが付いているか。
fn entries(board: Board<'_>, field: &[OnField<'_>]) -> (Vec<Entry>, bool) {
    let catalog = board.catalog;
    let mut special_energy_in_play = false;
    let mut entries = Vec::new();
    // `index` は、カードの何番目の特性か。どうぐとスタジアムは 0。
    let mut push_passives = |source, owner, anchor, id, index, passives: &[Passive]| {
        for (i, passive) in passives.iter().enumerate() {
            let once = match passive.stacking {
                Stacking::Stacks => None,
                Stacking::Once => catalog.def_id(id).map(|def| (def, index, i)),
            };
            entries.push(Entry {
                source,
                owner,
                anchor,
                recipients: passive.recipients,
                effect: passive.effect,
                once,
                condition: passive.condition,
                per: passive.per,
                on_player: None,
            });
        }
    };
    for pokemon in field {
        let source = Source::Ability {
            pokemon: pokemon.card,
        };
        let anchor = Some(pokemon.card);
        for (i, ability) in pokemon.abilities.iter().enumerate() {
            push_passives(
                source,
                pokemon.player,
                anchor,
                pokemon.id,
                i,
                &ability.passives,
            );
        }
        if let Some(below) = pokemon.inherited {
            // 効果文の「このワザ」などは、引きついだカードのワザを指す。
            let own = pokemon.stats.map_or(0, |stats| stats.attacks.len());
            for (i, ability) in board.catalog.abilities(below).iter().enumerate() {
                let passives: Vec<Passive> = ability
                    .passives
                    .iter()
                    .map(|passive| Passive {
                        effect: passive.effect.with_attacks_inherited(below, own),
                        ..passive.clone()
                    })
                    .collect();
                push_passives(source, pokemon.player, anchor, below, i, &passives);
            }
        }
        for (i, passive) in (pokemon.abilities.len()..).zip(pokemon.granted()) {
            let passive = std::slice::from_ref(passive);
            push_passives(source, pokemon.player, anchor, pokemon.id, i, passive);
        }
    }
    for pokemon in field.iter().filter(|pokemon| !pokemon.rules.is_empty()) {
        let source = Source::Rule {
            pokemon: pokemon.card,
        };
        push_passives(
            source,
            pokemon.player,
            Some(pokemon.card),
            pokemon.id,
            0,
            pokemon.rules,
        );
    }
    for pokemon in field {
        let anchor = Some(pokemon.card);
        for tool in pokemon.tools {
            let source = Source::Tool {
                pokemon: pokemon.card,
                tool: tool.card,
            };
            let passives = catalog.trainer_passives(tool.id);
            push_passives(source, pokemon.player, anchor, tool.id, 0, passives);
        }
    }
    for pokemon in field {
        for &Placed { card, id } in pokemon.energies {
            let Some(def) = catalog.special_energy(id) else {
                continue;
            };
            special_energy_in_play = true;
            let source = Source::Energy {
                pokemon: pokemon.card,
                card,
            };
            let anchor = Some(pokemon.card);
            push_passives(source, pokemon.player, anchor, id, 0, &def.passives);
        }
    }
    let negates_stadiums =
        |on_player: &OnPlayer| on_player.passive.effect == ContinuousEffect::NegateStadiums;
    let stadiums = if board.inputs.on_players.iter().any(negates_stadiums) {
        &[]
    } else {
        &*board.inputs.stadiums
    };
    for &(owner, Placed { card, id }) in stadiums {
        let passives = catalog.trainer_passives(id);
        push_passives(Source::Stadium { card }, owner, None, id, 0, passives);
    }
    // 受けている効果は、受けているポケモンだけに働き、いつも重なる。
    for &(pokemon, effect, origin) in &board.inputs.on_pokemon {
        let Some(holder) = field.iter().find(|on_field| on_field.card == pokemon) else {
            continue;
        };
        entries.push(Entry {
            source: Source::Applied(origin),
            owner: holder.player,
            anchor: Some(pokemon),
            recipients: Recipients::This,
            effect,
            once: None,
            condition: PassiveCondition::Always,
            per: None,
            on_player: None,
        });
    }
    // プレイヤーが受けている効果は、受けているプレイヤーだけに働き、いつも重なる。
    for (index, on_player) in board.inputs.on_players.iter().enumerate() {
        let passive = &on_player.passive;
        entries.push(Entry {
            source: Source::Applied(on_player.origin),
            owner: on_player.player,
            anchor: None,
            recipients: passive.recipients,
            effect: passive.effect,
            once: None,
            condition: passive.condition,
            per: passive.per,
            on_player: Some(index),
        });
    }
    (entries, special_energy_in_play)
}

/// `entry` の働く条件を、今の盤面で満たすか。`ability_active` と `known` は [`recipients`] と同じ。
fn holds(
    board: Board<'_>,
    entry: &Entry,
    field: &[OnField<'_>],
    ability_active: &impl Fn(CardIdx) -> bool,
    known: Option<LayerTwo<'_>>,
) -> bool {
    match entry.condition {
        PassiveCondition::Always => true,
        PassiveCondition::Holder(filter) => field
            .iter()
            .find(|pokemon| entry.anchor == Some(pokemon.card))
            .is_some_and(|holder| matches(board, filter, entry, holder, ability_active, known)),
        PassiveCondition::MorePrizesRemaining => board.inputs.more_prizes == Some(entry.owner),
        PassiveCondition::FewerThan { filter, count } => {
            let matching = field
                .iter()
                .filter(|pokemon| matches(board, filter, entry, pokemon, ability_active, known));
            matching.count() < usize::from(count)
        }
        PassiveCondition::StadiumInPlay(named) => {
            let mut stadiums = board.inputs.stadiums.iter();
            stadiums.any(|(_, stadium)| same_name(board, stadium.id, named))
        }
        PassiveCondition::SecondPlayersFirstTurn => board.inputs.second_players_first_turn,
        PassiveCondition::OwnFirstTurn => board.inputs.first_turn_of == Some(entry.owner),
        PassiveCondition::OwnFieldNotLarger => {
            let of = |player| field.iter().filter(|p| p.player == player).count();
            of(entry.owner) <= of(entry.owner.opponent())
        }
        PassiveCondition::OwnFieldSmaller => {
            let of = |player| field.iter().filter(|p| p.player == player).count();
            of(entry.owner) < of(entry.owner.opponent())
        }
        PassiveCondition::ActiveInOpponentsTurn => {
            let mut holder = field.iter().filter(|on| entry.anchor == Some(on.card));
            board.inputs.counts.is_turn_of(entry.owner.opponent())
                && holder.any(|holder| holder.zone == Zone::Active)
        }
        // `settle_by_retreat_cost` で決めるまでは、働かない。
        PassiveCondition::HolderRetreatCost { .. } => false,
        PassiveCondition::EnergyNamed(named) => field
            .iter()
            .find(|pokemon| entry.anchor == Some(pokemon.card))
            .is_some_and(|holder| {
                let mut energies = holder.energies.iter();
                energies.any(|energy| same_name(board, energy.id, named))
            }),
        PassiveCondition::ToolAttached(named) => field
            .iter()
            .find(|pokemon| entry.anchor == Some(pokemon.card))
            .is_some_and(|holder| {
                let mut tools = holder.tools.iter();
                tools.any(|tool| same_name(board, tool.id, named))
            }),
        PassiveCondition::AnyToolAttached => field
            .iter()
            .find(|pokemon| entry.anchor == Some(pokemon.card))
            .is_some_and(|holder| !holder.tools.is_empty()),
        PassiveCondition::AtLeast { filter, count } => {
            let matching = field
                .iter()
                .filter(|pokemon| matches(board, filter, entry, pokemon, ability_active, known));
            matching.count() >= usize::from(count)
        }
        PassiveCondition::AllInPlay(named) => named.into_iter().flatten().all(|named| {
            let mut own = field.iter().filter(|pokemon| pokemon.player == entry.owner);
            own.any(|pokemon| same_name(board, pokemon.id, named))
        }),
        PassiveCondition::EnergiesMatchOpponentsActive => {
            let opponents = |pokemon: &&OnField<'_>| {
                pokemon.player != entry.owner && pokemon.zone == Zone::Active
            };
            let holder = field.iter().find(|on| entry.anchor == Some(on.card));
            let energies = |pokemon| attached_energy(board, pokemon).total();
            holder
                .zip(field.iter().find(opponents))
                .is_some_and(|(holder, active)| energies(holder) == energies(active))
        }
        PassiveCondition::Discarded(whose, part) => PlayerId::ALL.into_iter().any(|player| {
            whose_matches(whose, entry.owner, player)
                && board.inputs.counts.has_discarded_part(player, part)
        }),
        PassiveCondition::OwnDiscardedAtLeast(kind, count) => {
            board.inputs.counts.discarded_trainers(entry.owner, kind) >= usize::from(count)
        }
        PassiveCondition::PlayedThisTurn(card) => board.inputs.counts.has_played(entry.owner, card),
        PassiveCondition::Prizes(condition) => prizes_meet(board, entry, condition),
        PassiveCondition::HolderWhilePrizes(filter, condition) => {
            let holder = field.iter().find(|p| entry.anchor == Some(p.card));
            prizes_meet(board, entry, condition)
                && holder.is_some_and(|holder| {
                    matches(board, filter, entry, holder, ability_active, known)
                })
        }
        PassiveCondition::AnyStadiumInPlay(whose) => {
            let mut stadiums = board.inputs.stadiums.iter();
            stadiums.any(|&(player, _)| whose_matches(whose, entry.owner, player))
        }
        PassiveCondition::HolderWithoutAbility => {
            entry.anchor.is_some_and(|anchor| !ability_active(anchor))
        }
        PassiveCondition::OwnLostZoneAtLeast(count) => {
            board.inputs.counts.lost_zone(entry.owner) >= usize::from(count)
        }
        PassiveCondition::Hand(condition) => {
            let hand = |player| board.inputs.counts.hand(player);
            let (own, opponents) = (hand(entry.owner), hand(entry.owner.opponent()));
            match condition {
                HandCondition::OwnFewerThan(count) => own < usize::from(count),
                HandCondition::OwnExactly(count) => own == usize::from(count),
                HandCondition::OpponentsExactly(count) => opponents == usize::from(count),
                HandCondition::Same => own == opponents,
            }
        }
    }
}

/// `entry` を受けるポケモン。`ability_active` は「特性を持つポケモン」の、`known` は
/// 「●ポケモン」と残り HP の判定に使う。`known` が `None` なら、カードのタイプと HP で判定する。
fn recipients(
    board: Board<'_>,
    entry: &Entry,
    field: &[OnField<'_>],
    ability_active: impl Fn(CardIdx) -> bool,
    known: Option<LayerTwo<'_>>,
) -> SmallVec<[CardIdx; 8]> {
    if !holds(board, entry, field, &ability_active, known) {
        return SmallVec::new();
    }
    match entry.recipients {
        Recipients::This => entry.anchor.into_iter().collect(),
        Recipients::Players(_) | Recipients::PlayersWith(..) => SmallVec::new(),
        Recipients::Field(filter) => field
            .iter()
            .filter(|pokemon| matches(board, filter, entry, pokemon, &ability_active, known))
            .filter(|pokemon| !blocks_entry(board, entry, pokemon, &ability_active, known))
            .filter(|pokemon| !excepted(board, entry, pokemon.card))
            .map(|pokemon| pokemon.card)
            .collect(),
    }
}

/// `pokemon` が、プレイヤーが受けている効果 `entry` を受けなかったか。
fn excepted(board: Board<'_>, entry: &Entry, pokemon: CardIdx) -> bool {
    let on_player = entry
        .on_player
        .and_then(|index| board.inputs.on_players.get(index));
    on_player.is_some_and(|on_player| on_player.except.contains(&pokemon))
}

/// 相手の特性の効果を受けなくする効果か。
fn blocks_opponents_abilities(effect: ContinuousEffect) -> bool {
    matches!(
        effect,
        ContinuousEffect::NoOpponentsEffects | ContinuousEffect::NoOpponentsAbilityEffects
    )
}

/// `pokemon` が、相手の特性かスタジアムの効果を受けない特性か古代能力か特殊エネルギーを持っていて、`entry` を受けないか
/// （公式 Q&A の「フュージョンエネルギー」と、アンノーンVSTAR、プテラVSTAR、ヨノワール）。
fn blocks_entry(
    board: Board<'_>,
    entry: &Entry,
    pokemon: &OnField<'_>,
    ability_active: &impl Fn(CardIdx) -> bool,
    known: Option<LayerTwo<'_>>,
) -> bool {
    let from_opponents_ability = match entry.source {
        Source::Ability { .. } => pokemon.player != entry.owner,
        Source::Rule { .. }
        | Source::Tool { .. }
        | Source::Energy { .. }
        | Source::Stadium { .. }
        | Source::Applied(_) => false,
    };
    if pokemon.stadium_free && matches!(entry.source, Source::Stadium { .. }) {
        return true;
    }
    if !from_opponents_ability {
        return false;
    }
    if pokemon.guarded {
        return true;
    }
    // 「「ラブトロスV」をのぞく」のように、持っているポケモン自身には働かない効果もある。
    let from_itself = Entry {
        owner: pokemon.player,
        anchor: Some(pokemon.card),
        ..*entry
    };
    let covers_itself = |passive: &Passive| match passive.recipients {
        Recipients::This => true,
        Recipients::Field(filter) => {
            matches(board, filter, &from_itself, pokemon, ability_active, known)
        }
        Recipients::Players(_) | Recipients::PlayersWith(..) => false,
    };
    let protects =
        |passive: &Passive| blocks_opponents_abilities(passive.effect) && covers_itself(passive);
    let printed = pokemon
        .all_abilities(board.catalog)
        .flat_map(|a| &a.passives);
    let mut passives = printed.chain(pokemon.granted());
    let by_energy = |energy: &Placed| {
        let def = board.catalog.special_energy(energy.id);
        def.is_some_and(|def| def.passives.iter().any(protects))
    };
    pokemon.rules.iter().any(protects)
        || (passives.any(protects) && ability_active(pokemon.card))
        || (pokemon.special_energy_as.is_none() && pokemon.energies.iter().any(by_energy))
}

/// 2 枚のカードの名前が同じか。
fn same_name(board: Board<'_>, card: CardId, other: CardId) -> bool {
    let name = |id| board.catalog.name_id(id);
    name(card).is_some_and(|own| name(other) == Some(own))
}

/// サイドの残り枚数が `condition` を満たすか。「自分」は、`entry` の出どころの持ち主。
fn prizes_meet(board: Board<'_>, entry: &Entry, condition: PrizeCondition) -> bool {
    let prizes = |player| board.inputs.counts.prizes_left(player);
    let (own, opponents) = (prizes(entry.owner), prizes(entry.owner.opponent()));
    match condition {
        PrizeCondition::OwnExactly(count) => own == usize::from(count),
        PrizeCondition::OpponentsAtMost(count) => opponents <= usize::from(count),
        PrizeCondition::OpponentsAtLeast(count) => opponents >= usize::from(count),
        PrizeCondition::OpponentsMore => opponents > own,
    }
}

fn matches(
    board: Board<'_>,
    filter: FieldFilter,
    entry: &Entry,
    pokemon: &OnField<'_>,
    ability_active: &impl Fn(CardIdx) -> bool,
    known: Option<LayerTwo<'_>>,
) -> bool {
    let whose = whose_matches(filter.whose, entry.owner, pokemon.player);
    let position = match filter.position {
        Position::Any => true,
        Position::Active => pokemon.zone == Zone::Active,
        Position::Bench => pokemon.zone == Zone::Bench,
    };
    let is_of_type = |wanted: EnergyType| match known {
        Some(known) => find(known.types, pokemon.card).is_some_and(|types| types.contains(&wanted)),
        // 層 1 はタイプを変える効果より前なので、カードのタイプで比べる（特性をなくす効果は [`negated_by`]）。
        None => pokemon.printed_types().any(|printed| printed == wanted),
    };
    whose
        && position
        && (!filter.with_ability || ability_active(pokemon.card))
        && !(filter.exclude_this && entry.anchor == Some(pokemon.card))
        && filter
            .pokemon_type
            .is_none_or(|wanted| is_of_type(wanted) || filter.or_type.is_some_and(is_of_type))
        && !filter.except_type.is_some_and(is_of_type)
        && !(filter.with_tool && pokemon.tools.is_empty())
        && filter
            .name_contains
            .is_none_or(|part| board.catalog.name_contains(pokemon.id, part))
        && filter
            .stage
            .is_none_or(|wanted| pokemon.printed.is_some_and(|(stage, _)| stage == wanted))
        && filter.tag.is_none_or(|tag| match tag {
            TagFilter::With(tag) => pokemon.tags().contains(tag),
            TagFilter::Without(tag) => !pokemon.tags().contains(tag),
            TagFilter::WithExcept { with, except } => {
                pokemon.tags().contains(with) && !pokemon.tags().contains(except)
            }
        })
        && filter
            .except_name
            .is_none_or(|named| !same_name(board, pokemon.id, named))
        && filter
            .name
            .is_none_or(|named| same_name(board, pokemon.id, named))
        && filter
            .except_skill
            .is_none_or(|skill| !pokemon.has_skill(board.catalog, skill))
        && filter
            .evolves_from
            .is_none_or(|base| board.catalog.can_evolve_from(pokemon.id, base))
        && filter
            .skill
            .is_none_or(|skill| pokemon.has_skill(board.catalog, skill))
        && filter.state.is_none_or(|wanted| {
            pokemon.condition.is_some_and(|(counters, conditions)| {
                let hp_left_at_most = |most: Hp| {
                    let max_hp = known.and_then(|known| find(known.max_hp, pokemon.card));
                    let max_hp = max_hp.copied().or(pokemon.stats.map(|stats| stats.hp));
                    let lost = counters.0.saturating_mul(10);
                    max_hp.is_some_and(|hp| hp.0.saturating_sub(lost) <= most.0)
                };
                match wanted {
                    FieldState::Undamaged => counters.0 == 0,
                    FieldState::CountersAtLeast(count) => counters.0 >= u16::from(count),
                    FieldState::RemainingHpAtMost(most) => hp_left_at_most(most),
                    FieldState::DamagedWithHpAtMost(most) => {
                        counters.0 > 0 && hp_left_at_most(most)
                    }
                    FieldState::InCondition(condition) => conditions.has(condition),
                    FieldState::InAnyCondition => !conditions.is_empty(),
                }
            })
        })
        && filter.energy.is_none_or(|energy| match energy {
            EnergyFilter::Attached => !pokemon.energies.is_empty(),
            EnergyFilter::NotAttached => pokemon.energies.is_empty(),
            EnergyFilter::Special => special_energies(board, pokemon) > 0,
            EnergyFilter::AtLeast { energy_type, count } => {
                attached_energy(board, pokemon).count_of(energy_type) >= u32::from(count)
            }
            EnergyFilter::AtMost(count) => {
                attached_energy(board, pokemon).total() <= u32::from(count)
            }
            EnergyFilter::TotalAtLeast(count) => {
                attached_energy(board, pokemon).total() >= u32::from(count)
            }
            EnergyFilter::Basic => pokemon.energies.iter().any(|energy| {
                let kind = board.catalog.kind(energy.id);
                matches!(kind, Some(CardKind::BasicEnergy { .. }))
            }),
            EnergyFilter::BasicOf(wanted) => pokemon.energies.iter().any(|energy| {
                matches!(
                    board.catalog.kind(energy.id),
                    Some(CardKind::BasicEnergy { energy_type })
                        if pokemon.energies_as.unwrap_or(energy_type) == wanted
                )
            }),
            EnergyFilter::Named(named) => {
                (pokemon.energies.iter()).any(|energy| same_name(board, energy.id, named))
            }
            EnergyFilter::OfEither(first, second) => {
                let energy = attached_energy(board, pokemon);
                energy.count_of(first) > 0 || energy.count_of(second) > 0
            }
        })
}

/// 特性をなくす効果か。
fn negates_abilities(entry: &Entry) -> bool {
    entry.effect.negates_abilities()
}

/// 働き始めた順に小さい値。まだ順の決まっていないものは、決まっているものより後で、その中では先攻プレイヤーの
/// ポケモンを先とする（公式 Q&A のエンペルトV とクレッフィ）。
fn started(board: Board<'_>, field: &[OnField<'_>], source: CardIdx) -> (usize, bool, bool, usize) {
    let order = board.inputs.order();
    let known = order.and_then(|order| order.started.iter().position(|&card| card == source));
    let first_player = order.and_then(|order| order.first_player);
    let mut on_field = field.iter().enumerate();
    let found = on_field.find(|(_, pokemon)| pokemon.card == source);
    (
        known.unwrap_or(usize::MAX),
        found.is_none(),
        found.is_some_and(|(_, pokemon)| Some(pokemon.player) != first_player),
        found.map_or(usize::MAX, |(at, _)| at),
    )
}

/// 特性をなくす特性 `negates`（なくす側となくされる側の組）で、特性がなくなるポケモン。
///
/// なくす特性がなくなれば、それがなくしていた特性は働く（公式 Q&A のアローラベトベトンとソーナンス）。互いになくしあう
/// なら、先に働き始めたほうが残る。自身をなくすことはない（公式 Q&A のサンダース「じんらいのめざめ」）。
fn negated_in_order(
    board: Board<'_>,
    field: &[OnField<'_>],
    negates: &[(CardIdx, CardIdx)],
) -> BTreeSet<CardIdx> {
    let mut waiting: Vec<CardIdx> = negates.iter().map(|&(from, _)| from).collect();
    waiting.sort_unstable();
    waiting.dedup();
    if waiting.len() > 1 {
        waiting.sort_by_cached_key(|&source| started(board, field, source));
    }
    let mut negated = BTreeSet::new();
    while !waiting.is_empty() {
        let is_free = |&source: &CardIdx| {
            let by_waiting = |&(from, to): &(CardIdx, CardIdx)| {
                to == source && from != to && waiting.contains(&from)
            };
            !negates.iter().any(by_waiting)
        };
        let next = waiting.iter().position(is_free).unwrap_or(0);
        let source = waiting.remove(next);
        let targets = negates
            .iter()
            .filter(|(from, to)| *from == source && to != from);
        negated.extend(targets.map(|&(_, to)| to));
        waiting.retain(|other| !negated.contains(other));
    }
    negated
}

/// 自身のタイプを変える効果か。
fn changes_types(effect: ContinuousEffect) -> bool {
    matches!(
        effect,
        ContinuousEffect::AddType(_)
            | ContinuousEffect::TypeIs(_)
            | ContinuousEffect::AddTypesOfOwnBench
            | ContinuousEffect::TypesOfOwnBasicEnergy
            | ContinuousEffect::TypesOfOpponentsActive
    )
}

/// 特性をなくす効果のうち、対象をタイプで選ぶものか。
fn negates_by_type(entry: &Entry) -> bool {
    let by_type = |filter: FieldFilter| {
        filter.pokemon_type.is_some() || filter.or_type.is_some() || filter.except_type.is_some()
    };
    negates_abilities(entry) && matches!(entry.recipients, Recipients::Field(f) if by_type(f))
}

/// 特性をなくす効果 `entry` を受けるポケモン。`changed` は、特性がなくなっていないとしたときのタイプで、タイプを変える
/// 特性が無ければ `None`。
///
/// 変わったタイプで当たれば、なくなってもとのタイプにもどっても、なくなったまま（公式 Q&A のカクレオンとブースター）。
/// 変わったタイプでは当たらなくても、`entry` が先に働き始めていれば、もとのタイプで当たる（公式 Q&A のソーナンスと
/// フーパV）。どちらも今のタイプによらないので、結果が行き来しない。
fn negated_by(
    board: Board<'_>,
    field: &[OnField<'_>],
    entry: &Entry,
    ability_active: impl Fn(CardIdx) -> bool,
    changed: Option<&Types>,
) -> SmallVec<[CardIdx; 8]> {
    let printed = recipients(board, entry, field, &ability_active, None);
    let Some(types) = changed.filter(|_| negates_by_type(entry)) else {
        return printed;
    };
    let known = LayerTwo { types, max_hp: &[] };
    let mut cards = recipients(board, entry, field, &ability_active, Some(known));
    let from = started(board, field, entry.source.card());
    for card in printed {
        if !cards.contains(&card) && from < started(board, field, card) {
            cards.push(card);
        }
    }
    cards
}

/// 順番で結果が変わる効果の出どころのうち、働いているもの。働き始めた順。
fn ability_order(
    board: Board<'_>,
    field: &[OnField<'_>],
    entries: &[Entry],
    negation: &Negation,
    known: LayerTwo<'_>,
) -> Vec<CardIdx> {
    if board.inputs.order().is_none() {
        return Vec::new();
    }
    let matters = |entry: &&Entry| match entry.source {
        Source::Ability { .. } => {
            negates_abilities(entry)
                || entry.effect == ContinuousEffect::NoStadiumEffects
                || changes_types(entry.effect)
        }
        Source::Stadium { .. } => negates_abilities(entry),
        Source::Rule { .. } | Source::Tool { .. } | Source::Energy { .. } | Source::Applied(_) => {
            false
        }
    };
    let active = |card| negation.ability_active(card);
    let mut order: Vec<CardIdx> = entries
        .iter()
        .filter(matters)
        .filter(|entry| negation.is_active(entry))
        .filter(|entry| holds(board, entry, field, &active, Some(known)))
        .map(|entry| entry.source.card())
        .collect();
    order.sort_by_cached_key(|&source| started(board, field, source));
    order.dedup();
    order
}

/// 層 1：有効な特性とどうぐ（docs/design-effects.md 8.3）。
#[derive(Debug, Default)]
struct Negation {
    /// 特性がなくなっているポケモン。
    abilities: BTreeSet<CardIdx>,
    /// どのどうぐの効果もなくなっているポケモン。
    tools: BTreeSet<CardIdx>,
    /// それぞれ効果がなくなっているどうぐ。
    single_tools: BTreeSet<CardIdx>,
    /// 特性を持つポケモン。
    has_ability: Vec<CardIdx>,
}

impl Negation {
    /// 次の順に決める。3 のほかは、その段の効果を同時に適用する。
    ///
    /// 1. スタジアムと受けている効果による、どうぐの無効化。
    /// 2. スタジアム、受けている効果、1 で残ったどうぐによる、特性の無効化。
    /// 3. 2 で残った特性による、特性の無効化。互いになくしあう特性は、先に働き始めたほうが残る。
    /// 4. 3 で残った特性と、1 で残ったどうぐによる、どうぐの無効化。
    ///
    /// ガイドに記述なし：4 でなくなったどうぐが 2 でなくした特性は、なくなったまま。
    fn resolve(board: Board<'_>, field: &[OnField<'_>], entries: &[Entry]) -> Self {
        let has_ability: Vec<CardIdx> = field
            .iter()
            .filter(|pokemon| {
                pokemon.all_abilities(board.catalog).next().is_some()
                    || pokemon.granted().next().is_some()
            })
            .map(|pokemon| pokemon.card)
            .collect();
        // ほとんどの盤面には、なくす効果が無い。
        let negates = |entry: &Entry| {
            negates_abilities(entry)
                || matches!(
                    entry.effect,
                    ContinuousEffect::NegateTools | ContinuousEffect::NegateToolsExcept(_)
                )
        };
        if !entries.iter().any(negates) {
            return Self {
                has_ability,
                ..Self::default()
            };
        }
        Self::in_steps(board, field, entries, has_ability)
    }

    /// なくす効果があるときの [`Self::resolve`]。
    #[cold]
    fn in_steps(
        board: Board<'_>,
        field: &[OnField<'_>],
        entries: &[Entry],
        has_ability: Vec<CardIdx>,
    ) -> Self {
        let printed = |card: CardIdx| has_ability.contains(&card);
        // 特性をなくす効果 `entry` が、`card` の特性をなくすか。
        let loses = |entry: &Entry, card: CardIdx| {
            entry.effect != ContinuousEffect::NegateSelfKnockOutAbilities
                || field
                    .iter()
                    .any(|p| p.card == card && p.knocks_itself_out(board.catalog))
        };
        let targets = |kind: &dyn Fn(&Entry) -> bool,
                       from: &dyn Fn(&Entry) -> bool,
                       ability_active: &dyn Fn(CardIdx) -> bool| {
            entries
                .iter()
                .filter(|entry| kind(entry) && from(entry))
                .flat_map(|entry| {
                    let cards = recipients(board, entry, field, ability_active, None);
                    cards.into_iter().filter(|&card| loses(entry, card))
                })
                .collect::<BTreeSet<CardIdx>>()
        };
        let negates_tools = |entry: &Entry| entry.effect == ContinuousEffect::NegateTools;
        let not_from_card =
            |entry: &Entry| matches!(entry.source, Source::Stadium { .. } | Source::Applied(_));
        // 1.
        let mut tools = targets(&negates_tools, &not_from_card, &printed);
        // 2.
        let tool_active = |entry: &Entry| match entry.source {
            Source::Tool { pokemon, .. } => !tools.contains(&pokemon),
            Source::Stadium { .. } | Source::Applied(_) => true,
            Source::Ability { .. } | Source::Rule { .. } | Source::Energy { .. } => false,
        };
        let changing = entries.iter().any(negates_by_type)
            && entries.iter().any(|entry| {
                matches!(entry.source, Source::Ability { .. }) && changes_types(entry.effect)
            });
        // `lost` の特性がなくなり、ほかは働いているときのタイプ。
        let types_without = |lost: &BTreeSet<CardIdx>| {
            changing.then(|| {
                let negation = Self {
                    abilities: lost.clone(),
                    tools: tools.clone(),
                    single_tools: BTreeSet::new(),
                    has_ability: has_ability.clone(),
                };
                layer_two_types(board, field, entries, &negation)
            })
        };
        // ベンチのタイプを足す特性は、ベンチの特性が決まってから、タイプで選ぶ効果に当たるかを決める。
        let waits = |entry: &Entry, card: CardIdx| {
            changing
                && negates_by_type(entry)
                && entries.iter().any(|adder| {
                    adder.effect == ContinuousEffect::AddTypesOfOwnBench
                        && adder.source == Source::Ability { pokemon: card }
                })
        };
        let by_effect = |entry: &&Entry| negates_abilities(entry) && tool_active(entry);
        let types = types_without(&BTreeSet::new());
        let mut first = BTreeSet::new();
        for entry in entries.iter().filter(by_effect) {
            let cards = negated_by(board, field, entry, printed, types.as_ref());
            let cards = cards.into_iter().filter(|&card| loses(entry, card));
            first.extend(cards.filter(|&card| !waits(entry, card)));
        }
        if let Some(types) = types_without(&first) {
            for entry in entries.iter().filter(by_effect) {
                let cards = negated_by(board, field, entry, printed, Some(&types));
                first.extend(cards.into_iter().filter(|&card| waits(entry, card)));
            }
        }
        // 3.
        let survived = |card: CardIdx| printed(card) && !first.contains(&card);
        let by_ability = |entry: &Entry| match entry.source {
            Source::Ability { pokemon } => survived(pokemon),
            Source::Tool { .. }
            | Source::Rule { .. }
            | Source::Energy { .. }
            | Source::Stadium { .. }
            | Source::Applied(_) => false,
        };
        // 3. の無効化を、なくす側となくされる側の組で持つ。
        let types = types_without(&first);
        let negates: Vec<(CardIdx, CardIdx)> = entries
            .iter()
            .filter(|entry| negates_abilities(entry) && by_ability(entry))
            .flat_map(|entry| {
                let from = entry.source.card();
                negated_by(board, field, entry, survived, types.as_ref())
                    .into_iter()
                    .filter(|&to| loses(entry, to) && !waits(entry, to))
                    .map(move |to| (from, to))
                    .collect::<Vec<_>>()
            })
            .collect();
        let second = negated_in_order(board, field, &negates);
        let mut abilities: BTreeSet<CardIdx> = first.union(&second).copied().collect();
        if let Some(types) = types_without(&abilities) {
            let works =
                |entry: &&Entry| by_ability(entry) && !second.contains(&entry.source.card());
            for entry in entries.iter().filter(works) {
                let cards = negated_by(board, field, entry, survived, Some(&types));
                let others = cards.iter().filter(|&&card| card != entry.source.card());
                abilities.extend(others.filter(|&&card| waits(entry, card)));
            }
        }
        // 4.
        let active = |card: CardIdx| printed(card) && !abilities.contains(&card);
        let from_cards = |entry: &Entry| match entry.source {
            Source::Ability { pokemon } => active(pokemon),
            Source::Tool { pokemon, .. } => !tools.contains(&pokemon),
            Source::Rule { .. }
            | Source::Energy { .. }
            | Source::Stadium { .. }
            | Source::Applied(_) => false,
        };
        let later = targets(&negates_tools, &from_cards, &active);
        tools.extend(later);
        // 除く名前のどうぐどうしは、なくしあわない。
        let mut single_tools = BTreeSet::new();
        for entry in entries {
            let ContinuousEffect::NegateToolsExcept(except) = entry.effect else {
                continue;
            };
            if !matches!(entry.source, Source::Tool { pokemon, .. } if !tools.contains(&pokemon)) {
                continue;
            }
            let receivers = recipients(board, entry, field, active, None);
            for pokemon in field.iter().filter(|p| receivers.contains(&p.card)) {
                let lost = pokemon.tools.iter();
                let lost = lost.filter(|tool| !same_name(board, tool.id, except));
                single_tools.extend(lost.map(|tool| tool.card));
            }
        }
        Self {
            abilities,
            tools,
            single_tools,
            has_ability,
        }
    }

    fn ability_active(&self, card: CardIdx) -> bool {
        self.has_ability.contains(&card) && !self.abilities.contains(&card)
    }

    fn is_active(&self, entry: &Entry) -> bool {
        match entry.source {
            Source::Ability { pokemon } => self.ability_active(pokemon),
            Source::Tool { pokemon, tool } => {
                !self.tools.contains(&pokemon) && !self.single_tools.contains(&tool)
            }
            // 効果のなくなった特殊エネルギーは、[`negate_first`] で除いてある。
            Source::Rule { .. }
            | Source::Energy { .. }
            | Source::Stadium { .. }
            | Source::Applied(_) => true,
        }
    }
}

/// 層 2〜5 の効果を、受けるポケモンごとに合計したもの。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Received {
    max_hp: i32,
    /// 増減の前の最大 HP。
    max_hp_is: Option<u16>,
    no_weakness: bool,
    /// 弱点のタイプを変える効果のうち、最後のもの。受けている効果は、特性などより後に並ぶ。
    weakness_type: Option<EnergyType>,
    weakness_times: Option<u16>,
    no_resistance: bool,
    /// 抵抗力で減らすダメージの量。
    resistance_minus: Option<u16>,
    attack_cost: i32,
    no_attack_cost: bool,
    no_colorless_cost: bool,
    /// ワザごとの【無】エネルギーの増減。
    attack_cost_of: Vec<(AttackIndex, i32)>,
    /// どのタイプでも減らせる個数。
    attack_cost_less: u8,
    retreat_cost: i32,
    no_retreat_cost: bool,
    cannot: BTreeSet<PokemonAction>,
    can: BTreeSet<PokemonAction>,
    forbidden_attacks: BTreeSet<AttackIndex>,
    forbidden_borrowed_attacks: BTreeSet<AttackRef>,
    no_gx_attacks: bool,
    gx_attack_again: bool,
    attack_lenders: BTreeSet<AttackLender>,
    usable_tools: Vec<CardIdx>,
    attacks_twice: Option<TwiceWith>,
    evolve_on_entered_turn: Vec<EnergyType>,
    evolve_any_turn: bool,
    two_energies_from_hand: bool,
    evolve_on_entered_turn_to_any: bool,
    attack_on_first_turn: bool,
    attack_asleep_or_paralyzed: bool,
    more_prizes: Vec<(u8, PrizeSource)>,
    retreat_coin: Option<Source>,
    no_attack_damage: Vec<DamageCondition>,
    no_attack_damage_from: Vec<(AttackerKind, DamageCondition)>,
    /// 条件と、場のポケモンに広く働く効果（[`Recipients::Field`]）か。
    no_attack_effects: Vec<(DamageCondition, bool)>,
    /// 使うポケモンの種類、条件、場のポケモンに広く働く効果か。
    no_attack_effects_from: Vec<(AttackerKind, DamageCondition, bool)>,
    no_heal: bool,
    heals_double: bool,
    attack_damage: Vec<(AttackIndex, BaseDamageChange)>,
    no_trainer_effects: Vec<TrainerKind>,
    no_owners_trainer_effects: Vec<TrainerKind>,
    no_conditions: Vec<ConditionImmunity>,
    recovers: Vec<ConditionImmunity>,
    poison_counters: CounterChanges,
    burn_counters: CounterChanges,
    ignores_opponents_active_effects: bool,
    ignores_resistance: bool,
    ignores_weakness: bool,
    weakness_not_calculated: Vec<EnergyType>,
    knocks_out_to_lost_zone: bool,
    no_damage_from_own_attacks: bool,
    weakness_on_bench: bool,
    keeps_basic_energies: bool,
    no_opponents_counters: bool,
    no_opponents_effects: bool,
    no_opponents_ability_effects: bool,
    no_stadium_effects: bool,
    counters_cannot_move: bool,
    survives_with_tool: bool,
    tool_capacity: Option<u8>,
    no_energy_from_hand: bool,
    cannot_evolve_by_hand: bool,
    sleep_coins: Option<u8>,
    cannot_return_to_hand: bool,
    /// 相手のグッズとサポートから守られているエネルギー。
    kept_energies: KeptEnergies,
    replacements: Replacements,
    rare: Option<Box<RareLists>>,
}

/// [`Received`] のうち、使うカードの少ない一覧。場のポケモンごとに作る `Received` を小さくするために分ける。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct RareLists {
    attack_coins: Vec<Source>,
    avoid_damage_coins: Vec<Source>,
    less_damage_coins: Vec<(Source, u16)>,
    /// [`ContinuousEffect::AddTag`]
    added_tag: Option<CardTag>,
    survive_coins: Vec<Source>,
    /// ワザごとの、変わったあとのエネルギーのタイプと個数。
    attack_cost_becomes: Vec<(AttackIndex, EnergyType, u8)>,
    /// ワザの名前ごとの【無】エネルギーの増減。
    attack_cost_named: Vec<(SkillNameId, i32)>,
    attack_cost_less_of: Vec<(EnergyType, u8)>,
    keeps_on_heads: Vec<SpecialCondition>,
    no_attack_damage_of: Vec<(DamageSize, DamageCondition)>,
    borrowed_attack_damage: Vec<(AttackRef, BaseDamageChange)>,
    no_counters_from_attacks: Vec<AttackerKind>,
    coin_reflips: Vec<CoinReflip>,
    keeps_conditions: Vec<SpecialCondition>,
    evolves_from_hand_as: Vec<(CardId, CardTag)>,
    turn_continues_on_evolving_into: Vec<CardId>,
    evolves_from_hand_healing_as: Vec<CardId>,
    evolves_from_hand_into: Vec<Stage>,
    /// [`ContinuousEffect::OnlyAttackOf`]
    only_attacks: Vec<AttackRef>,
    /// [`ContinuousEffect::CoinsOfAttack`]
    coins_of_attack: Vec<(SkillNameId, u8)>,
    /// [`ContinuousEffect::KnockedOutEnergiesToHand`]
    energies_to_hand: Vec<(KnockOutCondition, CardIdx)>,
}

/// 受けている [`ContinuousEffect::KeepsEnergies`] の種類の組。1 つの種類を 1 ビットで表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct KeptEnergies(u8);

impl KeptEnergies {
    /// 基本エネルギーだけを守る種類のビット。
    const BASIC_ONLY: u8 = 0b1010;
    /// もどす効果も防ぐ種類のビット。
    const RETURNING: u8 = 0b1100;

    fn insert(&mut self, basic_only: bool, returning: bool) {
        self.0 |= 1 << (u8::from(basic_only) | (u8::from(returning) << 1));
    }

    fn keeps(self, is_basic: bool, returning: bool) -> bool {
        let skipped = if is_basic { 0 } else { Self::BASIC_ONLY };
        let wanted = if returning { Self::RETURNING } else { u8::MAX };
        self.0 & wanted & !skipped != 0
    }
}

impl Received {
    fn rare_mut(&mut self) -> &mut RareLists {
        self.rare.get_or_insert_default()
    }

    /// 【無】以外の指定のエネルギーを減らす効果があるか。
    fn reduces_typed_cost(&self) -> bool {
        let mut rare = self.rare.iter();
        rare.any(|rare| !rare.attack_cost_less_of.is_empty())
    }

    /// ワザに必要なエネルギーの、【無】以外の指定 `typed` から、[`ContinuousEffect::AttackCostLessOf`] のぶんを除く。
    fn remove_typed_cost(&self, typed: &mut SmallVec<[EnergyType; 4]>) {
        let lists = self.rare.iter();
        for &(energy_type, count) in lists.flat_map(|rare| &rare.attack_cost_less_of) {
            for _ in 0..count {
                let Some(at) = typed.iter().position(|&t| t == energy_type) else {
                    break;
                };
                typed.remove(at);
            }
        }
    }

    /// `entry` を足す。ダメージの修正なら、一覧に入れるものを返す。
    fn add(&mut self, entry: &Entry, holder: CardIdx) -> Option<DamageModifier> {
        let modifier = |step, amount: i16, when| DamageModifier {
            holder,
            step,
            amount: i32::from(amount),
            when,
            to: Position::Any,
            receiver: None,
            receiver_evolved: false,
            receiver_with_ability: false,
            used_up: None,
            from: None,
            user_hurt_to: None,
            source: entry.source,
        };
        let spread = matches!(entry.recipients, Recipients::Field(_));
        match entry.effect {
            // 層 1 は `Negation` と `change_energies` で、層 2 のタイプは `layer_two_types` で済ませた。
            ContinuousEffect::NegateAbilities
            | ContinuousEffect::NegateSelfKnockOutAbilities
            | ContinuousEffect::NegateTools
            | ContinuousEffect::NegateToolsExcept(_)
            | ContinuousEffect::NegateSpecialEnergy(_)
            | ContinuousEffect::BasicEnergyUnits { .. }
            | ContinuousEffect::TypesOfOwnBasicEnergy
            | ContinuousEffect::EnergiesAre(_)
            | ContinuousEffect::AddType(_)
            | ContinuousEffect::TypeIs(_)
            | ContinuousEffect::TypesOfOpponentsActive
            | ContinuousEffect::AddTypesOfOwnBench => {}
            ContinuousEffect::MaxHp(n) => self.max_hp = self.max_hp.saturating_add(i32::from(n)),
            ContinuousEffect::MaxHpIs(hp) => self.max_hp_is = self.max_hp_is.max(Some(hp)),
            ContinuousEffect::NoWeakness => self.no_weakness = true,
            ContinuousEffect::WeaknessType(energy_type) => self.weakness_type = Some(energy_type),
            // 大きいほうで計算する（公式 Q&A のユクシー「ひみつのテリトリー」とばつぐんグラス）。
            ContinuousEffect::WeaknessTimes(times) => {
                self.weakness_times = self.weakness_times.max(Some(times));
            }
            ContinuousEffect::NoResistance => self.no_resistance = true,
            ContinuousEffect::ResistanceMinus(minus) => {
                self.resistance_minus = self.resistance_minus.max(Some(minus));
            }
            ContinuousEffect::AttackCost(n) => {
                self.attack_cost = self.attack_cost.saturating_add(i32::from(n));
            }
            ContinuousEffect::AttackCostOf { attack, amount } => {
                self.attack_cost_of.push((attack, i32::from(amount)));
            }
            ContinuousEffect::AttackCostNamed { attack, amount } => {
                self.rare_mut()
                    .attack_cost_named
                    .push((attack, i32::from(amount)));
            }
            ContinuousEffect::AttackCostBecomes {
                attack,
                energy_type,
                count,
            } => self
                .rare_mut()
                .attack_cost_becomes
                .push((attack, energy_type, count)),
            ContinuousEffect::AttackCostLess(n) => {
                self.attack_cost_less = self.attack_cost_less.saturating_add(n);
            }
            ContinuousEffect::AttackCostLessOf { energy_type, count } => {
                self.rare_mut()
                    .attack_cost_less_of
                    .push((energy_type, count));
            }
            ContinuousEffect::NoAttackCost => self.no_attack_cost = true,
            ContinuousEffect::NoCountersFromOpponents => self.no_opponents_counters = true,
            ContinuousEffect::NoOpponentsEffects => self.no_opponents_effects = true,
            ContinuousEffect::NoOpponentsAbilityEffects => {
                self.no_opponents_ability_effects = true;
            }
            ContinuousEffect::NoStadiumEffects => self.no_stadium_effects = true,
            ContinuousEffect::NoCountersFromOpponentsAttacks(kind) => {
                self.rare_mut().no_counters_from_attacks.push(kind);
            }
            ContinuousEffect::CountersCannotMove => self.counters_cannot_move = true,
            ContinuousEffect::SurviveAttackThenDiscard => self.survives_with_tool = true,
            ContinuousEffect::NoColorlessAttackCost => self.no_colorless_cost = true,
            ContinuousEffect::NoHeal => self.no_heal = true,
            ContinuousEffect::HealsDouble => self.heals_double = true,
            ContinuousEffect::AttackDamage { attack, change } => {
                self.attack_damage.push((attack, change));
            }
            ContinuousEffect::AttackDamageOf { attack, change } => {
                self.rare_mut()
                    .borrowed_attack_damage
                    .push((attack, change));
            }
            ContinuousEffect::NoAttackEffectsFromOpponents(kind) => {
                let when = DamageCondition::OpponentsPokemon;
                self.no_attack_effects_from.push((kind, when, spread));
            }
            ContinuousEffect::NoAttackEffectsFrom(kind) => {
                let when = DamageCondition::Always;
                self.no_attack_effects_from.push((kind, when, spread));
            }
            ContinuousEffect::DamageTakenFromOpponents { amount, from } => {
                let when = DamageCondition::OpponentsPokemon;
                return Some(DamageModifier {
                    from: Some(from),
                    ..modifier(ModifierStep::Defender, amount, when)
                });
            }
            ContinuousEffect::DamageTakenThenDiscard { amount, from } => {
                let when = DamageCondition::OpponentsPokemon;
                // どうぐだけが持つ。
                let used_up = if let Source::Tool { tool, .. } = entry.source {
                    Some(tool)
                } else {
                    None
                };
                return Some(DamageModifier {
                    from: Some(from),
                    used_up,
                    ..modifier(ModifierStep::Defender, amount, when)
                });
            }
            ContinuousEffect::NoAttackDamageOf { size, when } => {
                self.rare_mut().no_attack_damage_of.push((size, when));
            }
            ContinuousEffect::NoEnergyFromHand => self.no_energy_from_hand = true,
            ContinuousEffect::CannotEvolveByHand => self.cannot_evolve_by_hand = true,
            ContinuousEffect::SleepCoins(count) => {
                self.sleep_coins = self.sleep_coins.max(Some(count));
            }
            ContinuousEffect::KeepsEnergies {
                basic_only,
                returning,
            } => self.kept_energies.insert(basic_only, returning),
            ContinuousEffect::CannotReturnToHand => self.cannot_return_to_hand = true,
            ContinuousEffect::KeepsCondition(condition) => {
                self.rare_mut().keeps_conditions.push(condition)
            }
            ContinuousEffect::EvolvesFromHandAs { name, into } => {
                self.rare_mut().evolves_from_hand_as.push((name, into));
            }
            ContinuousEffect::TurnContinuesOnEvolvingInto(card) => {
                self.rare_mut().turn_continues_on_evolving_into.push(card);
            }
            ContinuousEffect::EvolvesFromHandHealingAs(name) => {
                self.rare_mut().evolves_from_hand_healing_as.push(name);
            }
            ContinuousEffect::EvolvesFromHandInto(stage) => {
                self.rare_mut().evolves_from_hand_into.push(stage);
            }
            ContinuousEffect::RetreatCost(n) => {
                self.retreat_cost = self.retreat_cost.saturating_add(i32::from(n));
            }
            ContinuousEffect::NoRetreatCost => self.no_retreat_cost = true,
            ContinuousEffect::Cannot(action) => {
                self.cannot.insert(action);
            }
            ContinuousEffect::Can(action) => {
                self.can.insert(action);
            }
            ContinuousEffect::CannotUseAttack(attack) => {
                self.forbidden_attacks.insert(attack);
            }
            ContinuousEffect::CannotUseAttackOf(attack) => {
                self.forbidden_borrowed_attacks.insert(attack);
            }
            ContinuousEffect::OnlyAttackOf(attack) => self.rare_mut().only_attacks.push(attack),
            ContinuousEffect::CoinsOfAttack { attack, count } => {
                self.rare_mut().coins_of_attack.push((attack, count));
            }
            ContinuousEffect::CannotUseGxAttacks => self.no_gx_attacks = true,
            ContinuousEffect::GxAttackAgain => self.gx_attack_again = true,
            ContinuousEffect::UseAttacksOf(lender) => {
                self.attack_lenders.insert(lender);
                if let (AttackLender::ThisTool, Source::Tool { tool, .. }) = (lender, entry.source)
                {
                    self.usable_tools.push(tool);
                }
            }
            ContinuousEffect::AttackTwice { own_only } => {
                let with = if own_only {
                    TwiceWith::OwnAttacks
                } else {
                    TwiceWith::AnyAttack
                };
                self.attacks_twice = self.attacks_twice.max(Some(with));
            }
            ContinuousEffect::EvolveOnEnteredTurn(into) => {
                if !self.evolve_on_entered_turn.contains(&into) {
                    self.evolve_on_entered_turn.push(into);
                }
            }
            ContinuousEffect::EvolveAnyTurn => self.evolve_any_turn = true,
            ContinuousEffect::TwoEnergiesFromHand => self.two_energies_from_hand = true,
            // 進化するときに、カードの定義で見る。
            ContinuousEffect::EvolvesFromHandAnyTurn | ContinuousEffect::HealsOnEvolving => {}
            ContinuousEffect::EvolveOnEnteredTurnToAny => self.evolve_on_entered_turn_to_any = true,
            ContinuousEffect::AttackOnFirstTurn => self.attack_on_first_turn = true,
            ContinuousEffect::AttackAsleepOrParalyzed => self.attack_asleep_or_paralyzed = true,
            ContinuousEffect::KeepsConditionOnHeads(condition) => {
                self.rare_mut().keeps_on_heads.push(condition);
            }
            ContinuousEffect::DamageToOpponents {
                amount,
                to,
                receiver,
            } => {
                let when = DamageCondition::OpponentsPokemon;
                return Some(DamageModifier {
                    to,
                    receiver: Some(receiver),
                    ..modifier(ModifierStep::Attacker, amount, when)
                });
            }
            ContinuousEffect::MorePrizes { count, from } => self.more_prizes.push((count, from)),
            ContinuousEffect::AttackNeedsHeads => self.rare_mut().attack_coins.push(entry.source),
            ContinuousEffect::AvoidAttackDamageOnHeads => {
                self.rare_mut().avoid_damage_coins.push(entry.source);
            }
            ContinuousEffect::LessAttackDamageOnHeads(less) => {
                self.rare_mut().less_damage_coins.push((entry.source, less));
            }
            ContinuousEffect::AddTag(tag) => self.rare_mut().added_tag = Some(tag),
            ContinuousEffect::SurviveAttackOnHeads => {
                self.rare_mut().survive_coins.push(entry.source)
            }
            ContinuousEffect::RetreatNeedsHeads => {
                self.retreat_coin = self.retreat_coin.or(Some(entry.source));
            }
            ContinuousEffect::NoAttackDamage(when) => self.no_attack_damage.push(when),
            ContinuousEffect::NoAttackDamageFrom(kind) => {
                self.no_attack_damage_from
                    .push((kind, DamageCondition::Always));
            }
            ContinuousEffect::NoAttackDamageFromOpponents(kind) => {
                self.no_attack_damage_from
                    .push((kind, DamageCondition::OpponentsPokemon));
            }
            ContinuousEffect::NoAttackEffects(when) => {
                let spread = matches!(entry.recipients, Recipients::Field(_));
                self.no_attack_effects.push((when, spread));
            }
            ContinuousEffect::NoTrainerEffects(kind) => self.no_trainer_effects.push(kind),
            ContinuousEffect::NoOwnersTrainerEffects(kind) => {
                self.no_owners_trainer_effects.push(kind);
            }
            ContinuousEffect::NoCondition(immunity) => self.no_conditions.push(immunity),
            ContinuousEffect::RecoversFrom(immunity) => self.recovers.push(immunity),
            ContinuousEffect::DamageDealt { amount, when } => {
                return Some(modifier(ModifierStep::Attacker, amount, when));
            }
            ContinuousEffect::DamageToOpponentsActive(amount) => {
                return Some(DamageModifier {
                    to: Position::Active,
                    ..modifier(
                        ModifierStep::Attacker,
                        amount,
                        DamageCondition::OpponentsPokemon,
                    )
                });
            }
            ContinuousEffect::DamageToActive(amount) => {
                return Some(DamageModifier {
                    to: Position::Active,
                    ..modifier(ModifierStep::Attacker, amount, DamageCondition::Always)
                });
            }
            ContinuousEffect::DamageToType {
                amount,
                energy_type,
            } => {
                return Some(DamageModifier {
                    receiver: Some(DamageReceiver::OfType(energy_type)),
                    ..modifier(ModifierStep::Attacker, amount, DamageCondition::Always)
                });
            }
            ContinuousEffect::IgnoresOpponentsActiveEffects => {
                self.ignores_opponents_active_effects = true;
            }
            ContinuousEffect::IgnoresResistance => self.ignores_resistance = true,
            ContinuousEffect::IgnoresWeakness => self.ignores_weakness = true,
            ContinuousEffect::WeaknessNotCalculated(of_type) => {
                self.weakness_not_calculated.push(of_type);
            }
            ContinuousEffect::NoDamageFromOwnAttacks => self.no_damage_from_own_attacks = true,
            ContinuousEffect::CalculatesWeaknessOnBench => self.weakness_on_bench = true,
            ContinuousEffect::KeepsBasicEnergies => self.keeps_basic_energies = true,
            ContinuousEffect::DamageToOpponentsBench(amount) => {
                return Some(DamageModifier {
                    to: Position::Bench,
                    ..modifier(
                        ModifierStep::Attacker,
                        amount,
                        DamageCondition::OpponentsPokemon,
                    )
                });
            }
            ContinuousEffect::DamageToOpponentsActiveEvolved(amount) => {
                return Some(DamageModifier {
                    to: Position::Active,
                    receiver_evolved: true,
                    ..modifier(
                        ModifierStep::Attacker,
                        amount,
                        DamageCondition::OpponentsPokemon,
                    )
                });
            }
            ContinuousEffect::DamageToOpponentsActiveWithAbility(amount) => {
                return Some(DamageModifier {
                    to: Position::Active,
                    receiver_with_ability: true,
                    ..modifier(
                        ModifierStep::Attacker,
                        amount,
                        DamageCondition::OpponentsPokemon,
                    )
                });
            }
            ContinuousEffect::DamageToOpponentsActiveWithTag { amount, tag } => {
                return Some(DamageModifier {
                    to: Position::Active,
                    receiver: Some(DamageReceiver::WithTag(tag)),
                    ..modifier(
                        ModifierStep::Attacker,
                        amount,
                        DamageCondition::OpponentsPokemon,
                    )
                });
            }
            ContinuousEffect::DamageTaken { amount, when } => {
                return Some(modifier(ModifierStep::Defender, amount, when));
            }
            // プレイヤーにかかる効果で、ポケモンは受けない。
            ContinuousEffect::CannotPlay(_)
            | ContinuousEffect::CannotPlayWithTag(_)
            | ContinuousEffect::CannotPlayFromHand
            | ContinuousEffect::AnyNumberOfEnergiesFromHand
            | ContinuousEffect::CannotAttachSpecialEnergy
            | ContinuousEffect::CannotEvolveFromHand
            | ContinuousEffect::TrainersNeedHeads
            | ContinuousEffect::EnergyFromHandNeedsHeads
            | ContinuousEffect::SupporterLimit(_)
            | ContinuousEffect::TurnContinuesAfter(_)
            | ContinuousEffect::OnlyTypeInPlay(_)
            | ContinuousEffect::CannotPlayPokemonWithAbility { .. } => {}
            ContinuousEffect::ConditionCounters { condition, change } => match condition {
                CounterCondition::Poisoned => self.poison_counters.add(change),
                CounterCondition::Burned => self.burn_counters.add(change),
            },
            ContinuousEffect::SurviveAttack { full_hp, when } => {
                self.replacements.survive_attack.push((full_hp, when));
            }
            ContinuousEffect::KnockedOutToHand(when) => self.replacements.to_hand.push(when),
            ContinuousEffect::KnockedOutEnergiesToHand(when) => {
                let card = entry.source.printed_on();
                self.rare_mut().energies_to_hand.push((when, card));
            }
            ContinuousEffect::KnocksOutToLostZone => self.knocks_out_to_lost_zone = true,
            ContinuousEffect::KnockedOutToLostZone => {
                let first = self.replacements.to_lost_zone;
                self.replacements.to_lost_zone = first.or(Some(entry.source.printed_on()));
            }
            ContinuousEffect::PrizesTaken { amount, when } => {
                self.replacements.prizes.push((amount, when));
            }
            ContinuousEffect::PrizesTakenOncePerGame { amount, when } => {
                // 使ったことをカードの名前で覚えるので、カードから働くものだけが持てる。
                if let Source::Energy { card, .. } = entry.source {
                    self.replacements.prizes_once.push((card, amount, when));
                }
            }
            ContinuousEffect::NoPrizesTaken(when) => self.replacements.no_prizes.push(when),
            ContinuousEffect::PrizesTakenDiscarded(when) => {
                self.replacements.prizes_discarded.push(when);
            }
            // プレイヤーが受ける。
            ContinuousEffect::BenchCapacity(_)
            | ContinuousEffect::KeepsDeck
            | ContinuousEffect::DiscardsNextStadium
            | ContinuousEffect::ChoosesNextCoin
            | ContinuousEffect::PoisonFollowsTrainerSwitch
            | ContinuousEffect::ReturnsFromActiveToDeck
            | ContinuousEffect::CannotTakeFromDiscard
            | ContinuousEffect::KeepsTrainersInDiscard
            | ContinuousEffect::SupportersOnlyDraw(_)
            | ContinuousEffect::NoSupporterEffectsOnPlayer
            | ContinuousEffect::NoAttackEffectsOnPlayer
            | ContinuousEffect::CoinsAreTails
            | ContinuousEffect::PrizesToLostZone
            | ContinuousEffect::TurnDraw(_)
            | ContinuousEffect::NegateStadiums
            | ContinuousEffect::NegateAbilitiesOutOfPlay(_) => {}
            ContinuousEffect::ReflipAttackCoins { limit, any_player } => {
                self.rare_mut().coin_reflips.push(CoinReflip {
                    source: entry.source.printed_on(),
                    limit,
                    any_player,
                });
            }
            ContinuousEffect::ToolCapacity(count) => {
                self.tool_capacity = self.tool_capacity.max(Some(count));
            }
            // 場の外で働く。
            ContinuousEffect::StaysInDiscard | ContinuousEffect::OnlyInSetup => {}
            // スタジアムを動かすときと、カードをトラッシュするときに見る。
            ContinuousEffect::StadiumIgnoresTrainers | ContinuousEffect::DiscardedToHand => {}
            ContinuousEffect::RetreatEnergyToHand => {
                self.replacements.retreat_energy_to_hand = true;
            }
            ContinuousEffect::BasicRetreatEnergyToHand => {
                self.replacements.basic_retreat_energy_to_hand = true;
            }
        }
        None
    }
}

impl PokemonDerived {
    /// カードの表記に、受けている継続効果 `received` を反映する。
    fn new(
        board: Board<'_>,
        pokemon: &OnField<'_>,
        types: TypeList,
        negation: &Negation,
        received: Option<Box<Received>>,
    ) -> Self {
        let stats = pokemon.stats;
        let sum = |change: fn(&Received) -> i32| received.as_deref().map_or(0, change);
        let has = |effect: fn(&Received) -> bool| received.as_deref().is_some_and(effect);
        // 「多くなる」「少なくなる」は合計し、「なくなる」は優先する（p.45〜47）。
        let max_hp_is = received.as_deref().and_then(|received| received.max_hp_is);
        let max_hp = stats.map(|s| {
            let base = max_hp_is.map_or(s.hp, Hp);
            change_max_hp(base, sum(|received| received.max_hp))
        });
        // もともと弱点の無いポケモンの弱点は変えられるが（公式 Q&A のポリゴン「テクスチャー4」とドラゴンポケモン）、
        // 化石の弱点は変えられない（公式 Q&A の「なぞの化石」）。
        let changed = received
            .as_deref()
            .and_then(|received| received.weakness_type)
            .filter(|_| !pokemon.is_fossil);
        let times = received
            .as_deref()
            .and_then(|received| received.weakness_times);
        let printed = stats.and_then(|s| s.weakness);
        let weakness = changed
            .map(|energy_type| Weakness {
                energy_type,
                modifier: printed.map_or(WeaknessModifier::Times(2), |printed| printed.modifier),
            })
            .or(printed)
            .map(|weakness| Weakness {
                modifier: times.map_or(weakness.modifier, WeaknessModifier::Times),
                ..weakness
            })
            .filter(|_| !has(|received| received.no_weakness));
        let resistance = stats
            .and_then(|s| s.resistance)
            .filter(|_| !has(|received| received.no_resistance))
            .map(|printed| {
                let minus = (received.as_deref()).and_then(|received| received.resistance_minus);
                Resistance {
                    minus: minus.unwrap_or(printed.minus),
                    ..printed
                }
            });
        // 化石は、にげるためのエネルギーを持たないので、増減もしない（公式 Q&A の「めずらしい化石」と
        // 「ガラル鉱山」）。
        let has_retreat_cost = !pokemon.is_fossil;
        let printed = pokemon.printed.filter(|_| has_retreat_cost);
        let retreat_cost = printed.map(|(_, printed)| {
            let gone = has(|received| received.no_retreat_cost);
            changed_retreat_cost(
                printed,
                (!gone).then(|| sum(|received| received.retreat_cost)),
            )
        });
        let mut negated_tools: Vec<CardIdx> = Vec::new();
        if !negation.single_tools.is_empty() {
            let tools = pokemon.tools.iter().map(|tool| tool.card);
            negated_tools.extend(tools.filter(|tool| negation.single_tools.contains(tool)));
        }
        Self {
            abilities_active: negation.ability_active(pokemon.card),
            tools_negated: negation.tools.contains(&pokemon.card)
                || (!negated_tools.is_empty() && negated_tools.len() == pokemon.tools.len()),
            negated_tools: (!negated_tools.is_empty()).then(|| negated_tools.into_boxed_slice()),
            types,
            max_hp,
            weakness,
            resistance,
            retreat_cost,
            energy: attached_energy(board, pokemon),
            special_energy_negated: pokemon.special_energy_as.is_some(),
            // テラスタルの注記「このポケモンは、ベンチにいるかぎり、ワザのダメージを受けない。」。
            // 特性ではないので、特性がなくなっても働く。自分のワザのダメージも受けない。
            no_attack_damage: pokemon.zone == Zone::Bench
                && pokemon.tags().contains(CardTag::Terastal),
            received,
        }
    }
}

/// 付いているエネルギー。基本エネルギーは、増やす効果を受けていなければ、そのタイプの 1 個ぶん。
fn attached_energy(board: Board<'_>, pokemon: &OnField<'_>) -> EnergyUnits {
    let catalog = board.catalog;
    pokemon
        .energies
        .iter()
        .filter_map(|&Placed { card, id }| {
            let (provides, count) = match (catalog.kind(id)?, pokemon.special_energy_as) {
                (CardKind::BasicEnergy { energy_type }, _) => {
                    let units = pokemon.basic_energy_units.iter();
                    let units = units.filter(|&&(of, _)| of == energy_type);
                    let units = units.map(|&(_, units)| units).max();
                    (Provides::Type(energy_type), units.unwrap_or(1))
                }
                // ポケモンのカードは、特殊エネルギーとしてついている。
                (CardKind::SpecialEnergy | CardKind::Pokemon { .. }, Some(units)) => {
                    (Provides::Type(EnergyType::Colorless), units)
                }
                (CardKind::SpecialEnergy | CardKind::Pokemon { .. }, None) => {
                    let mut provisions = catalog.special_energy(id)?.provisions.iter().rev();
                    let provision = provisions.find(|provision| {
                        let mut when = provision.when.iter();
                        when.all(|&when| provides_when(board, pokemon, when))
                    })?;
                    (provision.provides, provision.units)
                }
                (CardKind::Trainer(_), _) => return None,
            };
            Some(EnergyUnit {
                card,
                provides: pokemon.energies_as.map_or(provides, Provides::Type),
                count,
            })
        })
        .collect()
}

/// `pokemon` に付いている特殊エネルギーが働く条件を満たすか。
fn provides_when(board: Board<'_>, pokemon: &OnField<'_>, when: ProvidesWhen) -> bool {
    let stage = pokemon.printed.map(|(stage, _)| stage);
    match when {
        ProvidesWhen::OnBasic => stage == Some(Stage::Basic),
        ProvidesWhen::OnEvolved => stage.is_some_and(Stage::is_evolved),
        ProvidesWhen::OnStage2 => stage == Some(Stage::Stage2),
        ProvidesWhen::OnPokemonWith(tag) => pokemon.tags().contains(tag),
        ProvidesWhen::OnPokemonWithout(tag) => !pokemon.tags().contains(tag),
        ProvidesWhen::MorePrizesRemaining => board.inputs.more_prizes == Some(pokemon.player),
        ProvidesWhen::WithOtherSpecialEnergy => special_energies(board, pokemon) > 1,
        ProvidesWhen::Stage2InPlay(count) => {
            let own = board
                .inputs
                .field
                .iter()
                .filter(|on| on.player == pokemon.player);
            let stages = own.map(|on| board.catalog.stage(on.top.id));
            let stage2 = stages.filter(|&stage| stage == Some(Stage::Stage2));
            stage2.count() >= usize::from(count)
        }
    }
}

/// `pokemon` に付いている特殊エネルギーの枚数。
fn special_energies(board: Board<'_>, pokemon: &OnField<'_>) -> usize {
    let is_special =
        |energy: &&Placed| board.catalog.kind_attached(energy.id) == Some(CardKind::SpecialEnergy);
    pokemon.energies.iter().filter(is_special).count()
}

#[cfg(test)]
mod tests;
