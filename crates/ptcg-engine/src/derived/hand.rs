//! 手札から出すことを変える効果。

use std::collections::BTreeSet;

use crate::catalog::{CardKind, CardTag, Catalog, ContinuousEffect, EnergyType, TrainerKind};
use crate::ids::{CardId, CardIdx, PlayerId};

use super::{Entry, Source};

/// 継続効果が、手札から出すことをどう変えるか。効果の種類を足したら、[`HandEffect::of`] で必ず選ぶ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HandEffect {
    /// この種類のトレーナーズを出せない。
    Trainers(TrainerKind),
    /// このタグのカードを出せない。
    Tagged(CardTag),
    /// どのカードも出せない。
    Anything,
    /// 特殊エネルギーを出せない。
    SpecialEnergy,
    /// ポケモンを出して進化させられない。
    Evolving,
    /// 特性を持つポケモンを出せない。`except` のタグのポケモンは出せる。
    PokemonWithAbility { except: Option<CardTag> },
    /// このタイプのほかのポケモンを出せない。手札のほかからも出せない。
    OnlyType(EnergyType),
    /// トレーナーズを使う前にコインを投げる。
    TrainerCoin,
    /// エネルギーをつける前にコインを投げる。
    EnergyCoin,
    /// 番に使えるサポートの枚数を変える。
    Supporters(u8),
    /// 受けるポケモンに、エネルギーをつけられない。
    EnergyToPokemon,
    /// 受けるポケモンを、出したポケモンに進化させられない。
    EvolvingPokemon,
    /// 手札から出すことを変えない。
    Other,
}

impl HandEffect {
    pub(super) fn of(effect: ContinuousEffect) -> Self {
        match effect {
            ContinuousEffect::CannotPlay(kind) => Self::Trainers(kind),
            ContinuousEffect::CannotPlayWithTag(tag) => Self::Tagged(tag),
            ContinuousEffect::CannotPlayFromHand => Self::Anything,
            ContinuousEffect::CannotAttachSpecialEnergy => Self::SpecialEnergy,
            ContinuousEffect::CannotEvolveFromHand => Self::Evolving,
            ContinuousEffect::CannotPlayPokemonWithAbility { except } => {
                Self::PokemonWithAbility { except }
            }
            ContinuousEffect::OnlyTypeInPlay(energy_type) => Self::OnlyType(energy_type),
            ContinuousEffect::TrainersNeedHeads => Self::TrainerCoin,
            ContinuousEffect::EnergyFromHandNeedsHeads => Self::EnergyCoin,
            ContinuousEffect::NoEnergyFromHand => Self::EnergyToPokemon,
            ContinuousEffect::SupporterLimit(count) => Self::Supporters(count),
            ContinuousEffect::CannotEvolveByHand => Self::EvolvingPokemon,
            ContinuousEffect::NegateAbilities
            | ContinuousEffect::NegateSelfKnockOutAbilities
            | ContinuousEffect::NegateAbilitiesOutOfPlay(..)
            | ContinuousEffect::NegateTools
            | ContinuousEffect::NegateToolsExcept(..)
            | ContinuousEffect::TypesOfOwnBasicEnergy
            | ContinuousEffect::AttackAsleepOrParalyzed
            | ContinuousEffect::TurnContinuesAfter(..)
            | ContinuousEffect::TurnContinuesOnEvolvingInto(..)
            | ContinuousEffect::KeepsConditionOnHeads(..)
            | ContinuousEffect::DamageToOpponents { .. }
            | ContinuousEffect::NegateSpecialEnergy(..)
            | ContinuousEffect::AddType(..)
            | ContinuousEffect::AddTag(..)
            | ContinuousEffect::MaxHp(..)
            | ContinuousEffect::NoWeakness
            | ContinuousEffect::WeaknessType(..)
            | ContinuousEffect::WeaknessTimes(..)
            | ContinuousEffect::NoResistance
            | ContinuousEffect::ResistanceMinus(..)
            | ContinuousEffect::CannotUseGxAttacks
            | ContinuousEffect::GxAttackAgain
            | ContinuousEffect::AnyNumberOfEnergiesFromHand
            | ContinuousEffect::AttackCost(..)
            | ContinuousEffect::AttackCostOf { .. }
            | ContinuousEffect::AttackCostBecomes { .. }
            | ContinuousEffect::AttackCostLess(..)
            | ContinuousEffect::AttackCostLessOf { .. }
            | ContinuousEffect::NoAttackCost
            | ContinuousEffect::NoColorlessAttackCost
            | ContinuousEffect::RetreatCost(..)
            | ContinuousEffect::NoRetreatCost
            | ContinuousEffect::Cannot(..)
            | ContinuousEffect::Can(..)
            | ContinuousEffect::EvolveOnEnteredTurn(..)
            | ContinuousEffect::EvolveAnyTurn
            | ContinuousEffect::EvolvesFromHandAnyTurn
            | ContinuousEffect::HealsOnEvolving
            | ContinuousEffect::TwoEnergiesFromHand
            | ContinuousEffect::EvolveOnEnteredTurnToAny
            | ContinuousEffect::AttackOnFirstTurn
            | ContinuousEffect::CannotUseAttack(..)
            | ContinuousEffect::CannotUseAttackOf(..)
            | ContinuousEffect::UseAttacksOf(..)
            | ContinuousEffect::AttackTwice { .. }
            | ContinuousEffect::AttackNeedsHeads
            | ContinuousEffect::NoAttackDamage(..)
            | ContinuousEffect::NoAttackDamageFrom(..)
            | ContinuousEffect::NoAttackDamageFromOpponents(..)
            | ContinuousEffect::NoAttackDamageOf { .. }
            | ContinuousEffect::NoAttackEffects(..)
            | ContinuousEffect::NoAttackEffectsFromOpponents(..)
            | ContinuousEffect::NoAttackEffectsFrom(..)
            | ContinuousEffect::RetreatNeedsHeads
            | ContinuousEffect::CannotReturnToHand
            | ContinuousEffect::KeepsCondition(..)
            | ContinuousEffect::EvolvesFromHandAs { .. }
            | ContinuousEffect::EvolvesFromHandHealingAs(..)
            | ContinuousEffect::EvolvesFromHandInto(..)
            | ContinuousEffect::NoHeal
            | ContinuousEffect::NoTrainerEffects(..)
            | ContinuousEffect::NoOwnersTrainerEffects(..)
            | ContinuousEffect::NoCondition(..)
            | ContinuousEffect::RecoversFrom(..)
            | ContinuousEffect::DamageDealt { .. }
            | ContinuousEffect::DamageToOpponentsActive(..)
            | ContinuousEffect::DamageToActive(..)
            | ContinuousEffect::DamageToType { .. }
            | ContinuousEffect::DamageToOpponentsActiveWithTag { .. }
            | ContinuousEffect::DamageToOpponentsActiveEvolved(..)
            | ContinuousEffect::DamageToOpponentsActiveWithAbility(..)
            | ContinuousEffect::IgnoresOpponentsActiveEffects
            | ContinuousEffect::DamageTaken { .. }
            | ContinuousEffect::DamageTakenFromOpponents { .. }
            | ContinuousEffect::DamageTakenThenDiscard { .. }
            | ContinuousEffect::AttackDamage { .. }
            | ContinuousEffect::AttackDamageOf { .. }
            | ContinuousEffect::NoCountersFromOpponents
            | ContinuousEffect::NoOpponentsEffects
            | ContinuousEffect::NoOpponentsAbilityEffects
            | ContinuousEffect::NoStadiumEffects
            | ContinuousEffect::NoCountersFromOpponentsAttacks(..)
            | ContinuousEffect::KeepsDeck
            | ContinuousEffect::DiscardsNextStadium
            | ContinuousEffect::ChoosesNextCoin
            | ContinuousEffect::PoisonFollowsTrainerSwitch
            | ContinuousEffect::ReturnsFromActiveToDeck
            | ContinuousEffect::CannotTakeFromDiscard
            | ContinuousEffect::KeepsTrainersInDiscard
            | ContinuousEffect::KeepsEnergies { .. }
            | ContinuousEffect::SupportersOnlyDraw(..)
            | ContinuousEffect::NoSupporterEffectsOnPlayer
            | ContinuousEffect::NoAttackEffectsOnPlayer
            | ContinuousEffect::CoinsAreTails
            | ContinuousEffect::SleepCoins(..)
            | ContinuousEffect::OnlyInSetup
            | ContinuousEffect::CountersCannotMove
            | ContinuousEffect::BasicEnergyUnits { .. }
            | ContinuousEffect::StaysInDiscard
            | ContinuousEffect::StadiumIgnoresTrainers
            | ContinuousEffect::BenchCapacity(..)
            | ContinuousEffect::ToolCapacity(..)
            | ContinuousEffect::ReflipAttackCoins { .. }
            | ContinuousEffect::ConditionCounters { .. }
            | ContinuousEffect::SurviveAttack { .. }
            | ContinuousEffect::SurviveAttackThenDiscard
            | ContinuousEffect::AvoidAttackDamageOnHeads
            | ContinuousEffect::LessAttackDamageOnHeads(..)
            | ContinuousEffect::SurviveAttackOnHeads
            | ContinuousEffect::KnockedOutToHand(..)
            | ContinuousEffect::KnockedOutEnergiesToHand(..)
            | ContinuousEffect::KnockedOutToLostZone
            | ContinuousEffect::KnocksOutToLostZone
            | ContinuousEffect::PrizesToLostZone
            | ContinuousEffect::PrizesTaken { .. }
            | ContinuousEffect::PrizesTakenOncePerGame { .. }
            | ContinuousEffect::MorePrizes { .. }
            | ContinuousEffect::NoPrizesTaken(..)
            | ContinuousEffect::PrizesTakenDiscarded(..)
            | ContinuousEffect::RetreatEnergyToHand
            | ContinuousEffect::BasicRetreatEnergyToHand
            | ContinuousEffect::AddTypesOfOwnBench
            | ContinuousEffect::AttackCostNamed { .. }
            | ContinuousEffect::HealsDouble
            | ContinuousEffect::DamageToOpponentsBench(..)
            | ContinuousEffect::IgnoresResistance
            | ContinuousEffect::IgnoresWeakness
            | ContinuousEffect::WeaknessNotCalculated(..)
            | ContinuousEffect::DiscardedToHand
            | ContinuousEffect::NoDamageFromOwnAttacks
            | ContinuousEffect::KeepsBasicEnergies
            | ContinuousEffect::EnergiesAre(..)
            | ContinuousEffect::TypeIs(..)
            | ContinuousEffect::MaxHpIs(..)
            | ContinuousEffect::OnlyAttackOf(..)
            | ContinuousEffect::CoinsOfAttack { .. }
            | ContinuousEffect::TurnDraw(..)
            | ContinuousEffect::CalculatesWeaknessOnBench
            | ContinuousEffect::TypesOfOpponentsActive
            | ContinuousEffect::NegateStadiums => Self::Other,
        }
    }

    /// プレイヤーが受けるか。
    pub(super) fn is_on_player(self) -> bool {
        match self {
            Self::Trainers(_)
            | Self::Tagged(_)
            | Self::Anything
            | Self::SpecialEnergy
            | Self::Evolving
            | Self::PokemonWithAbility { .. }
            | Self::OnlyType(_)
            | Self::TrainerCoin
            | Self::EnergyCoin
            | Self::Supporters(_) => true,
            Self::EnergyToPokemon | Self::EvolvingPokemon | Self::Other => false,
        }
    }
}

/// 手札から出せなくしている効果 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HandLimit {
    pub(crate) receiver: LimitReceiver,
    pub(crate) effect: ContinuousEffect,
    pub(crate) source: Source,
}

/// 手札から出せなくしている効果を受けるもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LimitReceiver {
    /// このプレイヤーは、手札から出せない。
    Player(PlayerId),
    /// この場のポケモン（いちばん上のカード）には、手札からつけられないか、手札から出して進化させられない。
    Pokemon(CardIdx),
}

impl HandLimit {
    /// `player` が受ける `entry`。出せなくする効果でなければ `None`。
    pub(super) fn on_player(player: PlayerId, entry: &Entry) -> Option<Self> {
        let effect = HandEffect::of(entry.effect);
        let may_play = matches!(
            effect,
            HandEffect::TrainerCoin | HandEffect::EnergyCoin | HandEffect::Supporters(_)
        );
        let limits = effect.is_on_player() && !may_play;
        limits.then(|| Self::new(LimitReceiver::Player(player), entry))
    }

    /// 場の `pokemon` が受ける `entry`。つけることも進化もさまたげなければ `None`。
    pub(super) fn on_pokemon(pokemon: CardIdx, entry: &Entry) -> Option<Self> {
        let limits = matches!(
            HandEffect::of(entry.effect),
            HandEffect::EnergyToPokemon | HandEffect::EvolvingPokemon
        );
        limits.then(|| Self::new(LimitReceiver::Pokemon(pokemon), entry))
    }

    fn new(receiver: LimitReceiver, entry: &Entry) -> Self {
        Self {
            receiver,
            effect: entry.effect,
            source: entry.source,
        }
    }
}

/// プレイヤー 1 人が、手札から出せないもの（層 4）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct HandLimits {
    pub(super) trainers: BTreeSet<TrainerKind>,
    pub(super) tags: BTreeSet<CardTag>,
    /// どのカードも出せないか。
    pub(super) anything: bool,
    pub(super) special_energy: bool,
    /// ポケモンを出して進化させられないか。
    pub(super) evolving: bool,
    /// 特性を持つポケモンを出せない効果ごとの、出せるポケモンのタグ。
    pub(super) pokemon_with_ability: Vec<Option<CardTag>>,
    /// 場に出せるポケモンのタイプ。2 つ以上あれば、どれにも当てはまるものだけを出せる。
    pub(super) only_types: Vec<EnergyType>,
    /// トレーナーズを使う前にコインを投げさせる効果の出どころ。
    pub(super) trainer_coin: Option<Source>,
    /// 手札からエネルギーをつける前にコインを投げさせる効果の出どころ。2 つ以上あれば、最初のもの。
    pub(super) energy_coin: Option<Source>,
    /// 番に使えるサポートの枚数。変わっていなければ `None`。
    pub(super) supporters: Option<u8>,
}

impl HandLimits {
    /// `effect` を足す。
    pub(super) fn add(&mut self, effect: ContinuousEffect, source: Source) {
        match HandEffect::of(effect) {
            HandEffect::Trainers(kind) => {
                self.trainers.insert(kind);
            }
            HandEffect::Tagged(tag) => {
                self.tags.insert(tag);
            }
            HandEffect::Anything => self.anything = true,
            HandEffect::SpecialEnergy => self.special_energy = true,
            HandEffect::Evolving => self.evolving = true,
            HandEffect::PokemonWithAbility { except } => self.pokemon_with_ability.push(except),
            HandEffect::OnlyType(energy_type) => self.only_types.push(energy_type),
            HandEffect::TrainerCoin => self.trainer_coin = self.trainer_coin.or(Some(source)),
            HandEffect::EnergyCoin => self.energy_coin = self.energy_coin.or(Some(source)),
            HandEffect::Supporters(count) => self.supporters = self.supporters.max(Some(count)),
            HandEffect::EnergyToPokemon | HandEffect::EvolvingPokemon | HandEffect::Other => {}
        }
    }

    /// 出せないものがあるか。コインを投げれば出せるものは数えない。
    pub(super) fn forbids_any(&self) -> bool {
        !self.trainers.is_empty()
            || !self.tags.is_empty()
            || self.anything
            || self.special_energy
            || self.evolving
            || !self.pokemon_with_ability.is_empty()
            || !self.only_types.is_empty()
    }

    /// カード `id` が、タイプによって場に出せないポケモンか。化石もふくむ。
    pub(super) fn bars_type_of(&self, catalog: &Catalog, id: CardId) -> bool {
        !self.only_types.is_empty()
            && catalog.pokemon(id).is_some_and(|stats| {
                let mut types = self.only_types.iter();
                types.any(|&wanted| !stats.types.contains(wanted))
            })
    }

    /// カード `id` を、手札からポケモンにつけられないか。ポケモンのカードも、ついているときの種類で見る。
    pub(super) fn forbids_attaching(&self, catalog: &Catalog, id: CardId) -> bool {
        if !self.forbids_any() {
            return false;
        }
        let barred = match catalog.kind_attached(id) {
            Some(CardKind::SpecialEnergy) => self.special_energy,
            Some(CardKind::Trainer(kind)) => self.trainers.contains(&kind),
            Some(CardKind::BasicEnergy { .. } | CardKind::Pokemon { .. }) | None => false,
        };
        let tags = catalog.tags(id);
        barred || self.anything || self.tags.iter().any(|&tag| tags.contains(tag))
    }

    /// カード `id` を、タグ、特殊エネルギー、特性、タイプによって出せないか。`negated` は、手札のポケモン `id` の特性が
    /// なくなっているか。
    pub(super) fn forbids(
        &self,
        catalog: &Catalog,
        id: CardId,
        negated: impl FnOnce() -> bool,
    ) -> bool {
        if self.anything || self.bars_type_of(catalog, id) {
            return true;
        }
        // ほとんどの盤面では何も無いので、カードの定義を引く前に見る。
        if self.tags.is_empty() && !self.special_energy && self.pokemon_with_ability.is_empty() {
            return false;
        }
        let tags = catalog.tags(id);
        let (is_special, is_pokemon) = match catalog.kind(id) {
            Some(CardKind::SpecialEnergy) => (true, false),
            Some(CardKind::Pokemon { .. }) => (false, true),
            Some(CardKind::BasicEnergy { .. } | CardKind::Trainer(_)) | None => (false, false),
        };
        let has_ability = || is_pokemon && !catalog.abilities(id).is_empty() && !negated();
        let mut excepts = self.pokemon_with_ability.iter();
        self.tags.iter().any(|&tag| tags.contains(tag))
            || (self.special_energy && is_special)
            || (excepts.any(|except| except.is_none_or(|tag| !tags.contains(tag))) && has_ability())
    }
}
