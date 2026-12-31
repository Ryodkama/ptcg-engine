//! 効果の木を行う手間の見積もり。
//!
//! 保存データや外からの組み立てで渡された効果が、深すぎるか、終わるまで長くかかるかを、行う前に確かめる。
//! カードの定義の効果は確かめない。2026-12-28 のカードの効果は、深さが 12 段以下、手間が 2,000 以下。

use super::tree::{AttackSource, CardFilter, Cond, Effect, Expr, Flips, Selection};

/// 木の深さの上限。JSON にしたときの入れ子が、読み込める深さ（128 段）に収まるようにする。
const MAX_DEPTH: u32 = 24;

/// [`work`] の上限。行うのに 1 秒もかからない。
pub(crate) const MAX_WORK: u64 = 100_000;

/// 盤面や変数で決まる数の見積もり。場と領域のカードやダメカンの数は、ふつうこれより少ない。
const BOARD_COUNT: u64 = 100;

/// `effect` を行うのにたどる、命令、式、条件の数の見積もり。くり返しは回数を掛け、コインは投げる数だけ数える。
/// 深すぎるか、[`MAX_WORK`] を超えれば `None`。
pub(crate) fn work(effect: &Effect) -> Option<u64> {
    of_effect(effect, MAX_DEPTH)
}

/// `body` を `times` 回行う手間。
pub(crate) fn repeated(times: u64, body: u64) -> Option<u64> {
    within(times.saturating_mul(body))
}

fn within(work: u64) -> Option<u64> {
    (work <= MAX_WORK).then_some(work)
}

/// 1 つと、その中身の手間の合計。
fn total(parts: impl IntoIterator<Item = Option<u64>>) -> Option<u64> {
    let mut parts = parts.into_iter();
    parts.try_fold(1_u64, |sum, part| within(sum.saturating_add(part?)))
}

fn of_attack_source(from: &AttackSource, depth: u32) -> Option<u64> {
    let depth = depth.checked_sub(1)?;
    match from {
        AttackSource::Pokemon(..) | AttackSource::EvolvedFrom(_) => Some(1),
        AttackSource::Cards(_, wanted) => total([of_filter(wanted, depth)]),
        AttackSource::ExceptGx(from) => total([of_attack_source(from, depth)]),
    }
}

fn of_effect(effect: &Effect, depth: u32) -> Option<u64> {
    let depth = depth.checked_sub(1)?;
    let sub = |effect: &Effect| of_effect(effect, depth);
    let expr = |expr: &Expr| of_expr(expr, depth);
    let filter = |filter: &CardFilter| of_filter(filter, depth);
    match effect {
        Effect::Seq(effects)
        | Effect::ChooseOne {
            options: effects, ..
        } => total(effects.iter().map(sub)),
        Effect::If {
            cond,
            then,
            otherwise,
        } => {
            let otherwise = otherwise.as_deref().map_or(Some(0), sub);
            total([of_cond(cond, depth), sub(then), otherwise])
        }
        Effect::Optional { effect, .. } => total([sub(effect)]),
        Effect::AndThen { first, then } => total([sub(first), sub(then)]),
        Effect::Repeat { times, body } => {
            let body = repeated(most(times), sub(body)?);
            total([expr(times), body])
        }
        Effect::ForEachPokemon { body, .. } => total([repeated(BOARD_COUNT, sub(body)?)]),
        Effect::FlipCoins { flips, .. } => match flips {
            Flips::Times(times) => total([expr(times), within(most(times))]),
            Flips::UntilTails => Some(1),
        },
        Effect::ChooseCards {
            filter: wanted,
            selection,
            ..
        } => total([filter(wanted), of_selection(selection, depth)]),
        Effect::CollectCards { filter: wanted, .. } => total([filter(wanted)]),
        Effect::ChoosePokemon { selection, .. } => total([of_selection(selection, depth)]),
        Effect::ChooseAttack { from, .. } => of_attack_source(from, depth),
        Effect::LookAtDeckTop { count, .. }
        | Effect::LookAtDeckBottom { count, .. }
        | Effect::Draw { count, .. }
        | Effect::PutDeckTopInPrizes { count, .. }
        | Effect::DrawFromBottom { count, .. }
        | Effect::DiscardDeckTop { count, .. }
        | Effect::LoseDeckTop { count, .. }
        | Effect::PickUnseen { count, .. }
        | Effect::PlaceDamageCounters { count, .. }
        | Effect::RemoveDamageCounters { count, .. }
        | Effect::Heal { amount: count, .. } => total([expr(count)]),
        Effect::SetNumber { value, .. } => total([expr(value)]),
        Effect::TakePrizes { count, .. } => total([Some(u64::from(*count))]),
        Effect::Damage(spec) => total([expr(&spec.base)]),
        Effect::Listen { trigger, .. } | Effect::ListenForYou { trigger, .. } => {
            total([sub(&trigger.effect)])
        }
        Effect::FlipCoinForEach { .. }
        | Effect::OrderForCoins { .. }
        | Effect::MoveCards { .. }
        | Effect::MoveCardsRevealed { .. }
        | Effect::Reveal { .. }
        | Effect::TellName { .. }
        | Effect::AnswerHp { .. }
        | Effect::AnswerType { .. }
        | Effect::PlayRockPaperScissors { .. }
        | Effect::ShuffleDeck { .. }
        | Effect::PutDeckTopOnBottom { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::ShuffleToDeckBottom { .. }
        | Effect::UseAttack(_)
        | Effect::UseRecordedAttack { .. }
        | Effect::UseTrainerEffect(_)
        | Effect::LetOpponentUse(_)
        | Effect::ReplaceCard { .. }
        | Effect::Cover { .. }
        | Effect::PutInPlaceOf { .. }
        | Effect::Clear(_)
        | Effect::ChooseReceiver { .. }
        | Effect::Exclude { .. }
        | Effect::KeepMovable { .. }
        | Effect::CollectPokemon { .. }
        | Effect::CollectPokemonMatching { .. }
        | Effect::KnockOut { .. }
        | Effect::Switch { .. }
        | Effect::FailAttack
        | Effect::AttachEnergy { .. }
        | Effect::AttachEnergyToEach { .. }
        | Effect::AttachTool { .. }
        | Effect::AttachThisCard { .. }
        | Effect::ApplyContinuous { .. }
        | Effect::GrantAbility { .. }
        | Effect::EndAttackEffects { .. }
        | Effect::ApplyContinuousToPlayer { .. }
        | Effect::ApplyCondition { .. }
        | Effect::RecoverCondition { .. }
        | Effect::RecoverConditions { .. }
        | Effect::Evolve { .. }
        | Effect::Devolve { .. }
        | Effect::ReturnToHand { .. }
        | Effect::LosePokemon { .. }
        | Effect::PutInActive { .. }
        | Effect::DiscardPokemon { .. }
        | Effect::ChangePrizes { .. }
        | Effect::ChooseNextActive { .. }
        | Effect::ReplacePrizes { .. }
        | Effect::ChooseFaceDownPrize { .. }
        | Effect::ChoosePrizes { .. }
        | Effect::CollectPrizes { .. }
        | Effect::PutInPrizes { .. }
        | Effect::LookAtPrizes { .. }
        | Effect::ShufflePrizes { .. }
        | Effect::ShowPrize { .. }
        | Effect::SwapPrize { .. }
        | Effect::SwapPrizeWithDeckTop { .. }
        | Effect::ForbidAttack { .. }
        | Effect::PutStadiumInPlay { .. }
        | Effect::MorePoisonCounters { .. }
        | Effect::EndTurn
        | Effect::ExtraTurn
        | Effect::WinGame { .. }
        | Effect::Custom(_) => Some(1),
    }
}

fn of_selection(selection: &Selection, depth: u32) -> Option<u64> {
    match selection {
        Selection::Exactly(count)
        | Selection::UpTo(count)
        | Selection::Units(count)
        | Selection::UpToUnits(count) => of_expr(count, depth),
        Selection::Repeated(count) => total([of_expr(count, depth), within(most(count))]),
        Selection::Between(low, high) => total([of_expr(low, depth), of_expr(high, depth)]),
        Selection::AnyNumber | Selection::All => Some(1),
        Selection::OneOfEach(types) => within(u64::try_from(types.len()).unwrap_or(u64::MAX)),
    }
}

fn of_expr(expr: &Expr, depth: u32) -> Option<u64> {
    let depth = depth.checked_sub(1)?;
    match expr {
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Min(a, b) => {
            total([of_expr(a, depth), of_expr(b, depth)])
        }
        Expr::Holds(cond) => total([of_cond(cond, depth)]),
        Expr::CountOf(_, filter)
        | Expr::CardsMatching { filter, .. }
        | Expr::SelectableCards { filter, .. } => total([of_filter(filter, depth)]),
        Expr::Const(_)
        | Expr::Heads(_)
        | Expr::Tails(_)
        | Expr::Count(_)
        | Expr::CardsIn { .. }
        | Expr::PokemonCount(_)
        | Expr::PokemonMatching { .. }
        | Expr::BenchRoom(_)
        | Expr::PrizesRemaining(_)
        | Expr::FaceDownPrizes(_)
        | Expr::PrizesTakenLastTurn(_)
        | Expr::DamageCounters(_)
        | Expr::Energies(_)
        | Expr::EnergiesOf(..)
        | Expr::EnergiesOfEither(..)
        | Expr::EnergiesOverCostOf(_)
        | Expr::RetreatCost(_)
        | Expr::TypesOn(_)
        | Expr::RemainingCounters(_)
        | Expr::DamageDealt
        | Expr::CountersReceived
        | Expr::AttackDamageTaken(_)
        | Expr::TypesOf(_)
        | Expr::PrintedHpOf(_)
        | Expr::EnergiesAmong(..)
        | Expr::TimesPicked { .. } => Some(1),
    }
}

fn of_cond(cond: &Cond, depth: u32) -> Option<u64> {
    let depth = depth.checked_sub(1)?;
    match cond {
        Cond::And(conds) | Cond::Or(conds) => total(conds.iter().map(|cond| of_cond(cond, depth))),
        Cond::Not(cond) => total([of_cond(cond, depth)]),
        Cond::Compare(a, _, b) => total([of_expr(a, depth), of_expr(b, depth)]),
        Cond::PlayedThisTurn(_, filter) => total([of_filter(filter, depth)]),
        Cond::KnockedOutLastTurn(_)
        | Cond::KnockedOutLastTurnWhere { .. }
        | Cond::KnockedOutByThisAttack(_)
        | Cond::FirstTurnOf(_)
        | Cond::SecondPlayersFirstTurn
        | Cond::AttackedLastTurn { .. }
        | Cond::Evolved(_)
        | Cond::EvolvedFrom(..)
        | Cond::HasPreEvolution(_)
        | Cond::EnergiesOverCost(_)
        | Cond::EnergiesOverCostOfEach(_)
        | Cond::HasEnergyFor(_)
        | Cond::SameNameMayRemain(_)
        | Cond::ToolAttachedFromHand(_)
        | Cond::MovedFromBench(_)
        | Cond::MovedFromBenchLastTurn(_)
        | Cond::RetreatedLastTurn(_)
        | Cond::DamagedInActive(_)
        | Cond::AttackCoinTails(_)
        | Cond::Healed(_)
        | Cond::InCondition(..)
        | Cond::IsActive(_)
        | Cond::Matches(..)
        | Cond::Resists(..)
        | Cond::WeakToTypeOf(..)
        | Cond::UsedAbilityNamed(..)
        | Cond::HandsShareName
        | Cond::OpponentIsAffected
        | Cond::VstarPowerUsed(_)
        | Cond::GxAttackUsed(_)
        | Cond::UnderEffectThisTurn { .. }
        | Cond::GxAttackedLastTurn(_) => Some(1),
    }
}

fn of_filter(filter: &CardFilter, depth: u32) -> Option<u64> {
    let depth = depth.checked_sub(1)?;
    match filter {
        CardFilter::AllOf(filters) | CardFilter::AnyOf(filters) => {
            total(filters.iter().map(|filter| of_filter(filter, depth)))
        }
        CardFilter::Not(filter) => total([of_filter(filter, depth)]),
        CardFilter::Any
        | CardFilter::Pokemon
        | CardFilter::BasicPokemon
        | CardFilter::PokemonOfStage(_)
        | CardFilter::HpAtMost(_)
        | CardFilter::RetreatCostIs(_)
        | CardFilter::PokemonOfType(_)
        | CardFilter::ResistsType(_)
        | CardFilter::PokemonOfBasicEnergyOn(_)
        | CardFilter::PokemonWithTag(_)
        | CardFilter::WithTag(_)
        | CardFilter::NameContains(_)
        | CardFilter::SameName(_)
        | CardFilter::BasicEnergy
        | CardFilter::BasicEnergyOf(_)
        | CardFilter::EnergyOf(_)
        | CardFilter::AttachableFromHand
        | CardFilter::CanBeBenched
        | CardFilter::Trainer(_)
        | CardFilter::AnyTrainer
        | CardFilter::DifferentTypeFromPicked
        | CardFilter::PokemonWithAbility
        | CardFilter::WithSkill(_)
        | CardFilter::NotChosen(_)
        | CardFilter::EvolvesFrom(..)
        | CardFilter::SkipsStage1
        | CardFilter::SkipsStage1AnyTime
        | CardFilter::PokemonOfTypeAmong(_)
        | CardFilter::DifferentTypeFrom(_)
        | CardFilter::EvolvesFromCard(_)
        | CardFilter::EvolvesFromNameContains(_)
        | CardFilter::DifferentNameFromPicked
        | CardFilter::SameNameAsDiscarded(_)
        | CardFilter::OtherStadium(_)
        | CardFilter::UsableSupporter
        | CardFilter::SameNameAsField(_)
        | CardFilter::SharesTypeWithField(_) => Some(1),
    }
}

/// 式の値の、見積もりの最大。
fn most(expr: &Expr) -> u64 {
    match expr {
        &Expr::Const(value) => u64::from(value),
        Expr::Add(a, b) => most(a).saturating_add(most(b)),
        Expr::Sub(a, _) => most(a),
        Expr::Mul(a, b) => most(a).saturating_mul(most(b)),
        Expr::Min(a, b) => most(a).min(most(b)),
        Expr::Holds(_) => 1,
        Expr::Heads(_)
        | Expr::Tails(_)
        | Expr::Count(_)
        | Expr::CountOf(..)
        | Expr::TypesOf(_)
        | Expr::PrintedHpOf(_)
        | Expr::EnergiesAmong(..)
        | Expr::CardsIn { .. }
        | Expr::CardsMatching { .. }
        | Expr::SelectableCards { .. }
        | Expr::PokemonCount(_)
        | Expr::PokemonMatching { .. }
        | Expr::BenchRoom(_)
        | Expr::PrizesRemaining(_)
        | Expr::FaceDownPrizes(_)
        | Expr::PrizesTakenLastTurn(_)
        | Expr::DamageCounters(_)
        | Expr::Energies(_)
        | Expr::EnergiesOf(..)
        | Expr::EnergiesOfEither(..)
        | Expr::EnergiesOverCostOf(_)
        | Expr::RetreatCost(_)
        | Expr::TypesOn(_)
        | Expr::RemainingCounters(_)
        | Expr::DamageDealt
        | Expr::CountersReceived
        | Expr::AttackDamageTaken(_)
        | Expr::TimesPicked { .. } => BOARD_COUNT,
    }
}
