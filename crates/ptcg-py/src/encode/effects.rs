//! 受けている効果 1 つを、固定の列にする。
//!
//! 効果の中身は入れ子の木なので、よく使う数と引数だけを列にし、残りの違いは `signature` で見分ける。

use ptcg_cards::CardDb;
use ptcg_engine::{
    AttachedTo, AttackerKind, BaseDamageChange, CardId, ConditionImmunity, ContinuousEffect,
    CounterChange, CounterCondition, DamageCondition, DamageReceiver, DamageSize, EffectPeriod,
    EffectSource, EnergyType, KnockOutCondition, PassiveCondition, PlayerEffectView,
    PlayerListenerView, PokemonEffect, PokemonEffectView, PrizeSource, Recipients,
    SpecialCondition, TriggerPokemon, TriggerWhen, Whose,
};
use serde::Serialize;

use super::cards::card_number;
use super::number;
use super::rows::EffectRow;
use super::vocabulary::{self as v, Argument};
use crate::hash::Fnv1a;

/// 今の番が `turn` のときの、ポケモンが受けている効果。`side`、`pokemon`、`user` は呼ぶ側が入れる。
pub(super) fn on_pokemon(db: &CardDb, turn: i32, view: &PokemonEffectView) -> EffectRow {
    let (effect, detail) = match view.effect() {
        &PokemonEffect::Continuous(effect) => (v::continuous(effect), continuous(effect)),
        PokemonEffect::Listener(trigger) => (v::trigger(trigger.when), listener(trigger.when)),
        PokemonEffect::Ability(passive) => {
            (v::continuous(passive.effect), continuous(passive.effect))
        }
    };
    let (recipients, condition, is_ability) = match view.effect() {
        PokemonEffect::Continuous(_) | PokemonEffect::Listener(_) => {
            (Recipients::This, PassiveCondition::Always, false)
        }
        PokemonEffect::Ability(passive) => (passive.recipients, passive.condition, true),
    };
    let attack_card = match view.effect() {
        PokemonEffect::Continuous(
            ContinuousEffect::CannotUseAttackOf(attack)
            | ContinuousEffect::OnlyAttackOf(attack)
            | ContinuousEffect::AttackDamageOf { attack, change: _ },
        ) => card_number(db, attack.card),
        PokemonEffect::Continuous(_) | PokemonEffect::Listener(_) | PokemonEffect::Ability(_) => 0,
    };
    EffectRow {
        attack_card,
        recipients: v::recipients_code(recipients),
        conditional: i32::from(condition != PassiveCondition::Always),
        is_ability: i32::from(is_ability),
        while_user_active: i32::from(view.while_user_active()),
        signature: signature(view.effect()),
        ..common(db, turn, view.period(), view.source())
    }
    .with(effect, detail)
}

/// [`on_pokemon`] と同じ。プレイヤーが受けている効果。
pub(super) fn on_player(db: &CardDb, turn: i32, view: &PlayerEffectView) -> EffectRow {
    let passive = view.effect();
    EffectRow {
        recipients: v::recipients_code(passive.recipients),
        conditional: i32::from(passive.condition != PassiveCondition::Always),
        while_user_active: i32::from(view.while_user_active()),
        signature: signature(passive),
        ..common(db, turn, view.period(), view.source())
    }
    .with(v::continuous(passive.effect), continuous(passive.effect))
}

/// [`on_pokemon`] と同じ。プレイヤーが使った効果のうち、このあと出来事に合わせて働くもの。
pub(super) fn of_player(db: &CardDb, turn: i32, view: &PlayerListenerView) -> EffectRow {
    let trigger = view.trigger();
    EffectRow {
        recipients: v::recipients_code(Recipients::Players(Whose::Own)),
        signature: signature(trigger),
        ..common(db, turn, view.period(), view.source())
    }
    .with(v::trigger(trigger.when), listener(trigger.when))
}

fn common(db: &CardDb, turn: i32, period: EffectPeriod, source: Option<EffectSource>) -> EffectRow {
    let (source, source_card) = self::source(db, source);
    let turns_left = match period {
        EffectPeriod::DuringTurn(last) | EffectPeriod::ThroughTurn(last) => {
            number(last).saturating_sub(turn)
        }
        EffectPeriod::WhileInPlay => 0,
    };
    EffectRow {
        period: v::period_code(period),
        turns_left,
        source,
        source_card,
        ..EffectRow::default()
    }
}

impl EffectRow {
    fn with(self, effect: i32, detail: Detail) -> Self {
        Self {
            effect,
            amount: detail.amount,
            sets_amount: i32::from(detail.sets_amount),
            argument: detail.argument.code(),
            when: detail.when,
            ..self
        }
    }
}

/// 効果を持つカードの種類と、カードの番号。
pub(super) fn source(db: &CardDb, source: Option<EffectSource>) -> (i32, i32) {
    source.map_or((0, 0), |source| {
        (v::source_code(source), card_number(db, source_card(source)))
    })
}

fn source_card(source: EffectSource) -> CardId {
    match source {
        EffectSource::Attack(card)
        | EffectSource::Ability(card)
        | EffectSource::Trainer(card)
        | EffectSource::Tool(card)
        | EffectSource::Energy(card) => card,
    }
}

/// 効果の種類のほかに、列にする値。
struct Detail {
    amount: i32,
    sets_amount: bool,
    argument: Argument,
    when: i32,
}

const NOTHING: Detail = Detail {
    amount: 0,
    sets_amount: false,
    argument: Argument::None,
    when: 0,
};

fn amount(amount: impl Into<i32>) -> Detail {
    Detail {
        amount: amount.into(),
        ..NOTHING
    }
}

fn argument(argument: Argument) -> Detail {
    Detail {
        argument,
        ..NOTHING
    }
}

fn when(when: i32) -> Detail {
    Detail { when, ..NOTHING }
}

fn continuous(effect: ContinuousEffect) -> Detail {
    use ContinuousEffect as E;
    match effect {
        E::NegateAbilities
        | E::NegateTools
        | E::CannotAttachSpecialEnergy
        | E::NegateSelfKnockOutAbilities
        // どのポケモンの特性かは `signature` で見分ける。
        | E::NegateAbilitiesOutOfPlay(_)
        | E::EvolveAnyTurn
        | E::EvolveOnEnteredTurnToAny
        // どの名前かは `signature` で見分ける。
        | E::EvolvesFromHandHealingAs(_)
        | E::AttackOnFirstTurn
        | E::NoWeakness
        | E::NoResistance
        | E::NoAttackCost
        | E::NoRetreatCost
        | E::AttackNeedsHeads
        | E::IgnoresOpponentsActiveEffects
        | E::IgnoresResistance
        | E::IgnoresWeakness
        | E::DiscardedToHand
        | E::KnocksOutToLostZone
        | E::NoDamageFromOwnAttacks
        | E::KeepsBasicEnergies
        | E::AddTypesOfOwnBench
        | E::HealsDouble
        | E::HealsOnEvolving
        | E::EvolvesFromHandAnyTurn
        | E::TwoEnergiesFromHand
        | E::NoColorlessAttackCost
        | E::NoHeal
        | E::RetreatEnergyToHand
        | E::BasicRetreatEnergyToHand
        // 回数の数え方は `signature` で見分ける。
        | E::ReflipAttackCoins { .. }
        | E::AvoidAttackDamageOnHeads
        | E::SurviveAttackOnHeads
        | E::SurviveAttackThenDiscard
        | E::NoCountersFromOpponents
        | E::NoStadiumEffects
        | E::KeepsDeck
        | E::DiscardsNextStadium
        | E::ChoosesNextCoin
        | E::PoisonFollowsTrainerSwitch
        | E::ReturnsFromActiveToDeck
        | E::CannotTakeFromDiscard
        | E::KeepsTrainersInDiscard
        | E::KeepsEnergies { .. }
        | E::CoinsAreTails
        | E::CannotEvolveByHand
        | E::OnlyInSetup
        | E::NoOpponentsEffects
        | E::NoOpponentsAbilityEffects
        | E::CountersCannotMove
        | E::StaysInDiscard
        | E::StadiumIgnoresTrainers
        | E::KnockedOutToLostZone
        | E::PrizesToLostZone
        | E::NoEnergyFromHand
        | E::CannotReturnToHand
        | E::CannotEvolveFromHand
        | E::TrainersNeedHeads
        | E::TypesOfOwnBasicEnergy
        | E::AttackAsleepOrParalyzed
        | E::EnergyFromHandNeedsHeads
        // どのカードかは `signature` で見分ける。
        | E::NegateToolsExcept(_)
        | E::TurnContinuesAfter(_)
        | E::TurnContinuesOnEvolvingInto(_)
        | E::CannotPlayPokemonWithAbility { except: None }
        | E::NoSupporterEffectsOnPlayer
        | E::NoAttackEffectsOnPlayer
        | E::CannotUseGxAttacks
        | E::GxAttackAgain
        | E::CannotPlayFromHand
        | E::AnyNumberOfEnergiesFromHand
        | E::CalculatesWeaknessOnBench
        | E::TypesOfOpponentsActive
        | E::NegateStadiums
        | E::RetreatNeedsHeads => NOTHING,
        E::AddType(energy_type)
        | E::TypeIs(energy_type)
        | E::EnergiesAre(energy_type)
        | E::EvolveOnEnteredTurn(energy_type)
        | E::WeaknessType(energy_type)
        | E::WeaknessNotCalculated(energy_type)
        | E::OnlyTypeInPlay(energy_type) => argument(Argument::Type(energy_type)),
        E::MaxHp(change)
        | E::DamageToOpponentsActive(change)
        | E::DamageToActive(change)
        | E::DamageToOpponentsBench(change) => amount(change),
        E::NegateSpecialEnergy(units) => amount(units),
        E::AttackCostLessOf { energy_type, count } => Detail {
            argument: Argument::Type(energy_type),
            ..amount(count)
        },
        // `AttackCostBecomes` がどのワザかは `signature` で見分ける。
        E::BenchCapacity(count)
        | E::ToolCapacity(count)
        | E::SupporterLimit(count)
        | E::SleepCoins(count)
        | E::SupportersOnlyDraw(count)
        | E::AttackCostLess(count)
        | E::TurnDraw(count)
        // どのワザかは `signature` で見分ける。
        | E::CoinsOfAttack { attack: _, count }
        | E::AttackCostBecomes {
            attack: _,
            energy_type: EnergyType::Colorless,
            count,
        } => amount(count),
        E::AttackCostBecomes {
            attack: _,
            energy_type,
            count,
        } => Detail {
            argument: Argument::Type(energy_type),
            ..amount(count)
        },
        E::BasicEnergyUnits { energy_type, units } => Detail {
            argument: Argument::Type(energy_type),
            ..amount(units)
        },
        // `AttackCostOf` と `AttackCostNamed` がどのワザかは `signature` で見分ける。
        E::AttackCost(change)
        | E::RetreatCost(change)
        | E::AttackCostOf {
            attack: _,
            amount: change,
        }
        | E::AttackCostNamed {
            attack: _,
            amount: change,
        } => amount(change),
        E::Cannot(action) | E::Can(action) => argument(Argument::Action(action)),
        E::CannotUseAttack(attack) => amount(attack.0),
        E::CannotUseAttackOf(attack) | E::OnlyAttackOf(attack) => amount(attack.attack.0),
        E::UseAttacksOf(lender) => argument(Argument::AttacksOf(lender)),
        E::AttackTwice { own_only: true } => argument(Argument::OwnAttacks),
        E::AttackTwice { own_only: false } => NOTHING,
        E::NoAttackDamage(condition) | E::NoAttackEffects(condition) => {
            when(damage_condition(condition))
        }
        E::LessAttackDamageOnHeads(less) => amount(less),
        E::NoAttackDamageFrom(attacker)
        | E::NoAttackDamageFromOpponents(attacker)
        | E::NoAttackEffectsFromOpponents(attacker)
        | E::NoAttackEffectsFrom(attacker) => argument(attacker_kind(attacker)),
        E::DamageTakenFromOpponents {
            amount: change,
            from,
        }
        | E::DamageTakenThenDiscard {
            amount: change,
            from,
        } => Detail {
            argument: attacker_kind(from),
            ..amount(change)
        },
        // どのワザかは `signature` で見分ける。
        E::AttackDamage { attack: _, change } | E::AttackDamageOf { attack: _, change } => {
            let (damage, sets_amount) = match change {
                BaseDamageChange::Become(damage) => (damage, true),
                BaseDamageChange::More(damage) => (damage, false),
            };
            Detail {
                sets_amount,
                ..amount(damage)
            }
        }
        E::NoTrainerEffects(kind) | E::NoOwnersTrainerEffects(kind) | E::CannotPlay(kind) => argument(Argument::Trainer(kind)),
        E::NoCondition(ConditionImmunity::All) | E::RecoversFrom(ConditionImmunity::All) => NOTHING,
        E::NoCondition(ConditionImmunity::Only(condition))
        | E::RecoversFrom(ConditionImmunity::Only(condition)) => {
            argument(Argument::Condition(condition))
        }
        E::DamageDealt {
            amount: change,
            when: condition,
        }
        | E::DamageTaken {
            amount: change,
            when: condition,
        } => Detail {
            when: damage_condition(condition),
            ..amount(change)
        },
        E::DamageToOpponentsActiveWithTag {
            amount: change,
            tag,
        } => Detail {
            argument: Argument::Tag(tag),
            ..amount(change)
        },
        // 受けるポケモンの場所は `signature` で見分ける。
        E::DamageToType {
            amount: change,
            energy_type,
        } => Detail {
            argument: Argument::Type(energy_type),
            ..amount(change)
        },
        E::DamageToOpponents {
            amount: change,
            to: _,
            receiver,
        } => Detail {
            argument: match receiver {
                DamageReceiver::WithTag(tag) => Argument::Tag(tag),
                DamageReceiver::OfType(energy_type) => Argument::Type(energy_type),
                DamageReceiver::OfAttackersWeakness => Argument::OfAttackersWeakness,
            },
            ..amount(change)
        },
        // 防ぐのが以上か以下か、とびとびの値かは `signature` で見分ける。
        E::NoAttackDamageOf {
            size:
                DamageSize::AtLeast(damage)
                | DamageSize::AtMost(damage)
                | DamageSize::Stepped { from: damage, .. },
            when: condition,
        } => Detail {
            when: damage_condition(condition),
            ..amount(damage)
        },
        E::NoCountersFromOpponentsAttacks(attacker) => argument(attacker_kind(attacker)),
        E::KeepsCondition(condition) | E::KeepsConditionOnHeads(condition) => argument(Argument::Condition(condition)),
        // どの名前かは `signature` で見分ける。
        E::EvolvesFromHandAs { name: _, into } => argument(Argument::Tag(into)),
        E::EvolvesFromHandInto(stage) => argument(Argument::Stage(stage)),
        E::CannotPlayPokemonWithAbility { except: Some(tag) } => argument(Argument::Tag(tag)),
        E::DamageToOpponentsActiveWithAbility(change) => Detail {
            argument: Argument::WithAbility,
            ..amount(change)
        },
        E::DamageToOpponentsActiveEvolved(change) => Detail {
            argument: Argument::Evolved,
            ..amount(change)
        },
        E::WeaknessTimes(times) => Detail {
            sets_amount: true,
            ..amount(times)
        },
        E::ResistanceMinus(minus) => Detail {
            sets_amount: true,
            ..amount(minus)
        },
        E::MaxHpIs(hp) => Detail {
            sets_amount: true,
            ..amount(hp)
        },
        E::CannotPlayWithTag(tag) | E::AddTag(tag) => argument(Argument::Tag(tag)),
        E::ConditionCounters { condition, change } => {
            let (counters, sets_amount) = match change {
                CounterChange::Become(counters) => (counters, true),
                CounterChange::More(counters) => (counters, false),
            };
            Detail {
                sets_amount,
                argument: Argument::Condition(match condition {
                    CounterCondition::Poisoned => SpecialCondition::Poisoned,
                    CounterCondition::Burned => SpecialCondition::Burned,
                }),
                ..amount(counters)
            }
        }
        E::SurviveAttack {
            full_hp,
            when: condition,
        } => Detail {
            argument: if full_hp {
                Argument::FullHp
            } else {
                Argument::None
            },
            ..when(damage_condition(condition))
        },
        E::KnockedOutToHand(condition)
        | E::KnockedOutEnergiesToHand(condition)
        | E::NoPrizesTaken(condition)
        | E::PrizesTakenDiscarded(condition) => when(knock_out_condition(condition)),
        E::MorePrizes { count, from } => Detail {
            argument: match from {
                PrizeSource::Any => Argument::None,
                // きぜつするまでバトル場にいるかは `signature` で見分ける。
                PrizeSource::Active | PrizeSource::ActiveUntilKnockedOut => Argument::Active,
                // もう 1 つのタグは `signature` で見分ける。
                PrizeSource::ActiveWithEitherTag(tag, _) => Argument::Tag(tag),
                PrizeSource::OfStage(stage) => Argument::Stage(stage),
            },
            ..amount(count)
        },
        E::PrizesTaken {
            amount: change,
            when: condition,
        }
        | E::PrizesTakenOncePerGame {
            amount: change,
            when: condition,
        } => Detail {
            when: knock_out_condition(condition),
            ..amount(change)
        },
    }
}

fn listener(when: TriggerWhen) -> Detail {
    let pokemon = |pokemon| match pokemon {
        TriggerPokemon::This => Argument::ThisPokemon,
        // どのポケモンに限るかは `signature` で見分ける。
        TriggerPokemon::Field(whose)
        | TriggerPokemon::Active(whose)
        | TriggerPokemon::OfType(whose, _)
        | TriggerPokemon::ExceptType(whose, _)
        | TriggerPokemon::WithTag(whose, _) => Argument::PokemonOf(whose),
    };
    match when {
        TriggerWhen::Damaged
        | TriggerWhen::DamagedInActiveByOpponent
        | TriggerWhen::DamagedByOpponent
        // もどったときにいた場所は `signature` で見分ける。
        | TriggerWhen::OpponentsActiveBenched(_)
        | TriggerWhen::OpponentRetreated
        | TriggerWhen::DiscardedFromDeckByOpponent
        | TriggerWhen::DiscardedFromHandByOpponent
        // どの名前かは `signature` で見分ける。
        | TriggerWhen::DiscardedByOwnTrainer(_)
        | TriggerWhen::BasicPlayedToBench
        | TriggerWhen::OwnActiveBenched
        // どの名前かは `signature` で見分ける。
        | TriggerWhen::OwnNamedDamagedInActiveByOpponent(_)
        | TriggerWhen::StayedAsleep
        | TriggerWhen::Checkup
        | TriggerWhen::BasicPutOnBench { except: None }
        | TriggerWhen::AttachedFromHand(AttachedTo::Any)
        | TriggerWhen::DiscardedByHoldersAttack(None) => NOTHING,
        TriggerWhen::AttachedFromHand(AttachedTo::Bench) => argument(Argument::Benched),
        TriggerWhen::AttachedFromHand(AttachedTo::Active) => argument(Argument::Active),
        TriggerWhen::AttachedFromHand(AttachedTo::OfType(energy_type))
        | TriggerWhen::DiscardedByHoldersAttack(Some(energy_type))
        | TriggerWhen::OwnDamagedInActiveByOpponent(energy_type)
        | TriggerWhen::EnergyOfAttachedFromHand(energy_type)
        // のぞくタイプ。
        | TriggerWhen::BasicPutOnBench {
            except: Some(energy_type),
        } => {
            argument(Argument::Type(energy_type))
        }
        TriggerWhen::EnergyAttached(to)
        | TriggerWhen::EnergyAttachedFromHand(to)
        | TriggerWhen::EvolvedFromHand(to) => argument(pokemon(to)),
        TriggerWhen::EndOfTurn(whose) => argument(Argument::PokemonOf(whose)),
        TriggerWhen::KnockedOut { pokemon: of, when } => Detail {
            when: knock_out_condition(when),
            ..argument(pokemon(of))
        },
    }
}

fn attacker_kind(attacker: AttackerKind) -> Argument {
    match attacker {
        AttackerKind::Basic => Argument::Basic,
        AttackerKind::BasicExceptColorless => Argument::BasicExceptColorless,
        AttackerKind::Evolved => Argument::Evolved,
        // ほかのタイプは `signature` で見分ける。
        AttackerKind::OfType(energy_type)
        | AttackerKind::OfAnyType([Some(energy_type), ..])
        // 除くタイプ。
        | AttackerKind::ExceptType(energy_type) => {
            Argument::Type(energy_type)
        }
        AttackerKind::OfAnyType([None, ..]) => Argument::None,
        // たねポケモンに限るか、どの名前を除くか、ほかの条件は `signature` で見分ける。
        AttackerKind::WithTag(tag)
        | AttackerKind::BasicWithTag(tag)
        | AttackerKind::OfTypeWithTag(_, tag)
        | AttackerKind::WithBothTags(tag, _)
        | AttackerKind::WithAbilityAndTag(tag)
        | AttackerKind::WithTagExcept(tag, _) => Argument::Tag(tag),
        AttackerKind::OfStage(stage) => Argument::Stage(stage),
        AttackerKind::UsingGxAttack => Argument::GxAttack,
        AttackerKind::InCondition(condition) => Argument::Condition(condition),
        // 除く名前は `signature` で見分ける。
        AttackerKind::WithAbility | AttackerKind::WithAbilityExcept(_) => Argument::WithAbility,
        AttackerKind::WithSpecialEnergy => Argument::WithSpecialEnergy,
        // 個数は `signature` で見分ける。
        AttackerKind::EnergiesAtMost(_) => Argument::EnergiesAtMost,
        AttackerKind::RemainingHpAtMost(_) => Argument::RemainingHpAtMost,
    }
}

/// 語彙 [`v::WHEN`] の番号。
fn damage_condition(condition: DamageCondition) -> i32 {
    match condition {
        DamageCondition::Always => 0,
        DamageCondition::OpponentsPokemon => 1,
    }
}

/// 語彙 [`v::WHEN`] の番号。
fn knock_out_condition(condition: KnockOutCondition) -> i32 {
    match condition {
        KnockOutCondition::Any => 0,
        KnockOutCondition::AttackDamage(DamageCondition::Always) => 2,
        KnockOutCondition::AttackDamage(DamageCondition::OpponentsPokemon) => 3,
        KnockOutCondition::AttackDamageInActive(DamageCondition::Always) => 4,
        KnockOutCondition::AttackDamageInActive(DamageCondition::OpponentsPokemon) => 5,
        // どのタグかは `signature` で見分ける。
        KnockOutCondition::AttackDamageFromOpponentsWithTag(_) => 6,
        KnockOutCondition::AttackDamageFromOpponentsAtFullHp => 7,
    }
}

/// 辞書の観測の `effect` と同じ JSON のハッシュ。符号の付かない 31 ビットにする。
fn signature(effect: &impl Serialize) -> i32 {
    let mut hash = Fnv1a::new();
    // 書く先が失敗しないので、失敗するのは JSON にできない型だけで、効果には無い。
    if serde_json::to_writer(&mut hash, effect).is_err() {
        return 0;
    }
    let hash = hash.finish();
    i32::try_from((hash ^ (hash >> 32)) & 0x7fff_ffff).unwrap_or(0)
}
