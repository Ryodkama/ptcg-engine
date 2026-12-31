//! これから行う効果が、変数の今の値を読むか。
//!
//! 探索用の状態の作り直し（`determinize`）で、もう読まない変数の中身を捨てるのに使う。読まないと
//! 言い切れなければ、読むとする。

use super::tree::{
    AttackSource, CardFilter, CardSource, Cond, Effect, Expr, Flips, PokemonFilter, Selection,
    Target, Var,
};

/// 効果が、変数の今の値をどうするか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Use {
    /// 読むかもしれない。
    Reads,
    /// 読まずに、必ず別の値を入れる。
    Overwrites,
    /// 読まない。別の値を入れるとは限らない。
    Leaves,
}

impl Use {
    /// これを行ってから `next` を行うとき。
    pub(super) fn then(self, next: impl FnOnce() -> Self) -> Self {
        match self {
            Use::Leaves => next(),
            Use::Reads | Use::Overwrites => self,
        }
    }

    /// 行わないこともあるとき。
    pub(super) fn maybe(self) -> Self {
        match self {
            Use::Reads => Use::Reads,
            Use::Overwrites | Use::Leaves => Use::Leaves,
        }
    }

    fn reading(reads: bool) -> Self {
        if reads { Use::Reads } else { Use::Leaves }
    }

    /// `reads` なら読み、そのあと `store` に入れる。
    pub(super) fn storing(reads: bool, store: Var, var: Var) -> Self {
        if reads {
            Use::Reads
        } else if store == var {
            Use::Overwrites
        } else {
            Use::Leaves
        }
    }
}

/// `effects` を先頭から順に行うとき。
fn sequence<'a>(effects: impl IntoIterator<Item = &'a Effect>, var: Var) -> Use {
    effects.into_iter().fold(Use::Leaves, |used, effect| {
        used.then(|| of_effect(effect, var))
    })
}

/// `effect` を行うとき、変数 `var` の今の値をどうするか。
pub(super) fn of_effect(effect: &Effect, var: Var) -> Use {
    match effect {
        Effect::Seq(effects) => sequence(effects, var),
        Effect::If {
            cond,
            then,
            otherwise,
        } => Use::reading(in_cond(cond, var)).then(|| {
            let otherwise = otherwise.as_deref().map(|effect| of_effect(effect, var));
            either(of_effect(then, var), otherwise.unwrap_or(Use::Leaves))
        }),
        Effect::ChooseOne { options, .. } => options.iter().fold(Use::Leaves, |used, effect| {
            either(used, of_effect(effect, var).maybe())
        }),
        Effect::Optional { effect, .. } => of_effect(effect, var).maybe(),
        Effect::AndThen { first, then } => {
            of_effect(first, var).then(|| of_effect(then, var).maybe())
        }
        Effect::Repeat { times, body } => {
            Use::reading(in_expr(times, var)).then(|| of_effect(body, var).maybe())
        }
        Effect::ForEachPokemon {
            pokemon,
            each,
            body,
        } => Use::reading(*pokemon == var).then(|| of_each(*each, body, var)),
        Effect::FlipCoins { flips, store, .. } => {
            let reads = match flips {
                Flips::Times(times) => in_expr(times, var),
                Flips::UntilTails => false,
            };
            Use::storing(reads, *store, var)
        }
        Effect::FlipCoinForEach { pokemon, heads } => Use::storing(*pokemon == var, *heads, var),
        Effect::LookAtDeckTop { count, store, .. }
        | Effect::LookAtDeckBottom { count, store, .. }
        | Effect::DiscardDeckTop { count, store, .. }
        | Effect::LoseDeckTop { count, store, .. }
        | Effect::PickUnseen { count, store, .. } => Use::storing(in_expr(count, var), *store, var),
        Effect::ChooseCards {
            from,
            filter,
            selection,
            store,
            ..
        } => Use::storing(
            in_source(*from, var) || in_card_filter(filter, var) || in_selection(selection, var),
            *store,
            var,
        ),
        Effect::CollectCards {
            from,
            filter,
            store,
        } => Use::storing(
            in_source(*from, var) || in_card_filter(filter, var),
            *store,
            var,
        ),
        Effect::OrderForCoins { store, .. } => Use::storing(false, *store, var),
        Effect::ChoosePokemon {
            filter,
            selection,
            store,
            ..
        } => Use::storing(
            in_pokemon_filter(*filter, var) || in_selection(selection, var),
            *store,
            var,
        ),
        Effect::ChooseReceiver {
            energy,
            filter,
            store,
            ..
        } => Use::storing(
            *energy == var || in_pokemon_filter(*filter, var),
            *store,
            var,
        ),
        Effect::CollectPokemon { target, store } => {
            Use::storing(in_target(*target, var), *store, var)
        }
        Effect::CollectPokemonMatching { filter, store, .. } => {
            Use::storing(in_pokemon_filter(*filter, var), *store, var)
        }
        Effect::RemoveDamageCounters {
            target,
            count,
            store,
        } => Use::storing(in_target(*target, var) || in_expr(count, var), *store, var),
        Effect::MoveCards { cards, .. }
        | Effect::PutInActive { card: cards }
        | Effect::DiscardPokemon { pokemon: cards, .. }
        | Effect::MoveCardsRevealed { cards, .. }
        | Effect::Reveal { cards }
        | Effect::TellName { card: cards }
        | Effect::ShuffleToDeckBottom { cards } => Use::reading(*cards == var),
        Effect::PlayRockPaperScissors { store } => Use::storing(false, *store, var),
        Effect::AnswerHp { card, store, .. } | Effect::AnswerType { card, store, .. } => {
            Use::storing(*card == var, *store, var)
        }
        Effect::KeepMovable { cards, .. } => {
            if *cards == var {
                Use::Reads
            } else {
                Use::Leaves
            }
        }
        Effect::Exclude { cards, from } => {
            if [*cards, *from].contains(&var) {
                Use::Reads
            } else {
                Use::Leaves
            }
        }
        Effect::Clear(cleared) => Use::storing(false, *cleared, var),
        Effect::Draw { count, .. }
        | Effect::DrawFromBottom { count, .. }
        | Effect::PutDeckTopInPrizes { count, .. } => Use::reading(in_expr(count, var)),
        Effect::PutStadiumInPlay { card, .. } => Use::reading(*card == var),
        Effect::ForbidAttack { target, attack, .. } => {
            Use::reading(*attack == var || in_target(*target, var))
        }
        Effect::PlaceDamageCounters { target, count } => {
            Use::reading(in_target(*target, var) || in_expr(count, var))
        }
        Effect::Heal { target, amount } => {
            Use::reading(in_target(*target, var) || in_expr(amount, var))
        }
        Effect::Switch { with, .. } => Use::reading(*with == var),
        Effect::Damage(spec) => {
            Use::reading(in_target(spec.target, var) || in_expr(&spec.base, var))
        }
        Effect::AttachEnergy { cards, to } => Use::reading(*cards == var || in_target(*to, var)),
        Effect::AttachThisCard { to } => Use::reading(in_target(*to, var)),
        Effect::AttachTool { cards, to } => Use::reading(*cards == var || in_target(*to, var)),
        Effect::SetNumber { value, store } => Use::storing(in_expr(value, var), *store, var),
        Effect::AttachEnergyToEach { cards, to } => Use::reading(*cards == var || *to == var),
        // リスナーの効果は、自分の変数で行う。
        Effect::Listen { target, .. }
        | Effect::ApplyContinuous { target, .. }
        | Effect::GrantAbility { target, .. }
        | Effect::ApplyCondition { target, .. }
        | Effect::MorePoisonCounters { target, .. }
        | Effect::KnockOut { target }
        | Effect::ChangePrizes { target, .. }
        | Effect::Devolve { target, .. }
        | Effect::ReturnToHand { target }
        | Effect::LosePokemon { target, .. }
        | Effect::RecoverCondition { target, .. }
        | Effect::RecoverConditions { target } => Use::reading(in_target(*target, var)),
        Effect::ChooseAttack { from, store, .. } => {
            Use::storing(in_attack_source(from, var), *store, var)
        }
        Effect::ChooseFaceDownPrize { store, .. }
        | Effect::ChoosePrizes { store, .. }
        | Effect::CollectPrizes { store, .. }
        | Effect::LookAtPrizes { store, .. } => Use::storing(false, *store, var),
        Effect::PutInPrizes { cards } => Use::reading(*cards == var),
        Effect::ShowPrize { prize, .. } | Effect::SwapPrizeWithDeckTop { prize } => {
            Use::reading(*prize == var)
        }
        Effect::SwapPrize { prize, card } => Use::reading(*prize == var || *card == var),
        Effect::UseAttack(attack) => Use::reading(*attack == var),
        Effect::ReplaceCard { card, pokemon }
        | Effect::Cover { card, pokemon }
        | Effect::PutInPlaceOf { card, pokemon } => {
            Use::reading(*card == var || in_target(*pokemon, var))
        }
        Effect::Evolve { card, pokemon } => Use::reading(*card == var || *pokemon == var),
        Effect::PutDeckTopOnBottom { .. }
        | Effect::ShuffleDeck { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::EndAttackEffects { .. }
        | Effect::ApplyContinuousToPlayer { .. }
        | Effect::ListenForYou { .. }
        | Effect::EndTurn
        | Effect::ExtraTurn
        | Effect::TakePrizes { .. }
        | Effect::ReplacePrizes { .. }
        | Effect::ShufflePrizes { .. }
        | Effect::WinGame { .. }
        | Effect::ChooseNextActive { .. }
        | Effect::FailAttack => Use::Leaves,
        // このワザの残りの効果は行わない。
        Effect::UseRecordedAttack { .. } => Use::Leaves,
        Effect::UseTrainerEffect(card) | Effect::LetOpponentUse(card) if *card == var => Use::Reads,
        Effect::LetOpponentUse(_) => Use::Leaves,
        // それまでの変数は捨てる。使えないときは残るが、もう読まない。
        Effect::UseTrainerEffect(_) => Use::Leaves,
        // 中身は `ptcg-cards` の関数なので、どの変数も読むとする。
        Effect::Custom(_) => Use::Reads,
    }
}

/// ポケモンを 1 匹ずつ `each` に入れて `body` を行うとき。`body` は、1 回も行わないことがある。
pub(super) fn of_each(each: Var, body: &Effect, var: Var) -> Use {
    if each == var {
        // 行う前に必ず入れ直すので、今の値は読まない。
        Use::Leaves
    } else {
        of_effect(body, var).maybe()
    }
}

/// どちらかだけを行うとき。
fn either(a: Use, b: Use) -> Use {
    if a == Use::Reads || b == Use::Reads {
        Use::Reads
    } else if a == b {
        a
    } else {
        Use::Leaves
    }
}

fn in_attack_source(from: &AttackSource, var: Var) -> bool {
    match from {
        AttackSource::Pokemon(_, filter) => in_pokemon_filter(*filter, var),
        AttackSource::EvolvedFrom(target) => in_target(*target, var),
        AttackSource::Cards(cards, filter) => *cards == var || in_card_filter(filter, var),
        AttackSource::ExceptGx(from) => in_attack_source(from, var),
    }
}

fn in_target(target: Target, var: Var) -> bool {
    match target {
        Target::Chosen(chosen) => chosen == var,
        Target::This
        | Target::Active(_)
        | Target::Bench(_)
        | Target::Field(_)
        | Target::BothFields
        | Target::FieldExceptThis(_)
        | Target::EventPokemon
        | Target::AttackUser => false,
    }
}

pub(super) fn in_source(from: CardSource, var: Var) -> bool {
    match from {
        CardSource::Looked(cards) | CardSource::Chosen(cards) => cards == var,
        CardSource::Attached(target) | CardSource::Tools(target) => in_target(target, var),
        CardSource::Zone { .. }
        | CardSource::WholeDiscard(_)
        | CardSource::ThisCard
        | CardSource::Playing
        | CardSource::Stadium
        | CardSource::StadiumOf(_) => false,
    }
}

pub(super) fn in_pokemon_filter(filter: PokemonFilter, var: Var) -> bool {
    match filter {
        PokemonFilter::Other(read)
        | PokemonFilter::OtherWithTag(read, _)
        | PokemonFilter::OtherOfType(read, _)
        | PokemonFilter::EvolvesInto(read, _)
        | PokemonFilter::SkipsStage1Into(read)
        | PokemonFilter::TakesTool(read)
        | PokemonFilter::SkipsStage1AnyTimeInto(read) => read == var,
        PokemonFilter::Any
        | PokemonFilter::Evolved
        | PokemonFilter::EvolvedOfType(_)
        | PokemonFilter::Damaged
        | PokemonFilter::SameName(_)
        | PokemonFilter::DamagedWithTag(_)
        | PokemonFilter::WithTag(_)
        | PokemonFilter::OfStage(_)
        | PokemonFilter::OfType(_)
        | PokemonFilter::EvolvableOfStage(_)
        | PokemonFilter::Evolvable
        | PokemonFilter::EvolvableIntoTag(_)
        | PokemonFilter::BasicEvolvableIntoStage1
        | PokemonFilter::EvolvesIntoCard(_)
        | PokemonFilter::WithDamageCounters(_)
        | PokemonFilter::RemainingHpAtMost(_)
        | PokemonFilter::MaxHpIs(_)
        | PokemonFilter::DamagedOrInCondition
        | PokemonFilter::LeastRemainingHpExceptThis
        | PokemonFilter::AllOf(_)
        | PokemonFilter::WithSkill(_)
        | PokemonFilter::SharesTypeWithField(_)
        | PokemonFilter::SharesTypeWithActive(_)
        | PokemonFilter::WithToolOrSpecialEnergy
        | PokemonFilter::NameContains(_) => false,
    }
}

pub(super) fn in_card_filter(filter: &CardFilter, var: Var) -> bool {
    match filter {
        CardFilter::EvolvesFrom(target, _) | CardFilter::PokemonOfBasicEnergyOn(target) => {
            in_target(*target, var)
        }
        CardFilter::NotChosen(read)
        | CardFilter::PokemonOfTypeAmong(read)
        | CardFilter::OtherStadium(read)
        | CardFilter::DifferentTypeFrom(read) => *read == var,
        CardFilter::AllOf(filters) | CardFilter::AnyOf(filters) => {
            filters.iter().any(|filter| in_card_filter(filter, var))
        }
        CardFilter::Not(filter) => in_card_filter(filter, var),
        CardFilter::Any
        | CardFilter::Pokemon
        | CardFilter::BasicPokemon
        | CardFilter::PokemonOfStage(_)
        | CardFilter::HpAtMost(_)
        | CardFilter::RetreatCostIs(_)
        | CardFilter::PokemonOfType(_)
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
        | CardFilter::SameNameAsField(_)
        | CardFilter::SharesTypeWithField(_)
        | CardFilter::EvolvesFromCard(_)
        | CardFilter::EvolvesFromNameContains(_)
        | CardFilter::DifferentNameFromPicked
        | CardFilter::SameNameAsDiscarded(_)
        | CardFilter::ResistsType(_)
        | CardFilter::SkipsStage1
        | CardFilter::SkipsStage1AnyTime
        | CardFilter::UsableSupporter => false,
    }
}

fn in_selection(selection: &Selection, var: Var) -> bool {
    match selection {
        Selection::Exactly(count)
        | Selection::UpTo(count)
        | Selection::Repeated(count)
        | Selection::Units(count)
        | Selection::UpToUnits(count) => in_expr(count, var),
        Selection::Between(min, max) => in_expr(min, var) || in_expr(max, var),
        Selection::AnyNumber | Selection::All | Selection::OneOfEach(_) => false,
    }
}

pub(super) fn in_expr(expr: &Expr, var: Var) -> bool {
    match expr {
        Expr::Heads(read)
        | Expr::Tails(read)
        | Expr::Count(read)
        | Expr::TypesOf(read)
        | Expr::PrintedHpOf(read)
        | Expr::EnergiesAmong(read, _) => *read == var,
        Expr::CountOf(read, filter) => *read == var || in_card_filter(filter, var),
        Expr::CardsMatching { from, filter } | Expr::SelectableCards { from, filter } => {
            in_source(*from, var) || in_card_filter(filter, var)
        }
        Expr::PokemonCount(target)
        | Expr::DamageCounters(target)
        | Expr::AttackDamageTaken(target)
        | Expr::Energies(target)
        | Expr::EnergiesOf(target, _)
        | Expr::EnergiesOfEither(target, ..)
        | Expr::RetreatCost(target)
        | Expr::TypesOn(target)
        | Expr::RemainingCounters(target) => in_target(*target, var),
        Expr::EnergiesOverCostOf(_) => false,
        Expr::TimesPicked { picked, pokemon } => *picked == var || *pokemon == var,
        Expr::PokemonMatching { filter, .. } => in_pokemon_filter(*filter, var),
        Expr::Holds(cond) => in_cond(cond, var),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Min(a, b) => {
            in_expr(a, var) || in_expr(b, var)
        }
        // 与えたダメージは、変数とは別に持つ。
        Expr::Const(_)
        | Expr::CardsIn { .. }
        | Expr::BenchRoom(_)
        | Expr::PrizesRemaining(_)
        | Expr::FaceDownPrizes(_)
        | Expr::PrizesTakenLastTurn(_)
        | Expr::CountersReceived
        | Expr::DamageDealt => false,
    }
}

pub(super) fn in_cond(cond: &Cond, var: Var) -> bool {
    match cond {
        Cond::And(conds) | Cond::Or(conds) => conds.iter().any(|cond| in_cond(cond, var)),
        Cond::Not(cond) => in_cond(cond, var),
        Cond::Compare(a, _, b) => in_expr(a, var) || in_expr(b, var),
        Cond::KnockedOutLastTurnWhere { pokemon, .. } => in_pokemon_filter(*pokemon, var),
        Cond::PlayedThisTurn(_, filter) => in_card_filter(filter, var),
        Cond::Evolved(target)
        | Cond::EvolvedFrom(target, _)
        | Cond::HasPreEvolution(target)
        | Cond::ToolAttachedFromHand(target)
        | Cond::MovedFromBench(target)
        | Cond::MovedFromBenchLastTurn(target)
        | Cond::RetreatedLastTurn(target)
        | Cond::DamagedInActive(target)
        | Cond::AttackCoinTails(target)
        | Cond::Healed(target)
        | Cond::InCondition(target, _)
        | Cond::Resists(target, _)
        | Cond::IsActive(target) => in_target(*target, var),
        Cond::HasEnergyFor(attack) => *attack == var,
        Cond::WeakToTypeOf(weak, of) => in_target(*weak, var) || in_target(*of, var),
        Cond::Matches(target, filter) => in_target(*target, var) || in_pokemon_filter(*filter, var),
        // 解決しているワザのきぜつは、変数とは別に持つ。
        Cond::KnockedOutByThisAttack(_)
        | Cond::KnockedOutLastTurn(_)
        | Cond::FirstTurnOf(_)
        | Cond::SameNameMayRemain(_)
        | Cond::SecondPlayersFirstTurn
        | Cond::AttackedLastTurn { .. }
        | Cond::EnergiesOverCost(_)
        | Cond::EnergiesOverCostOfEach(_)
        | Cond::UsedAbilityNamed(..)
        | Cond::HandsShareName
        | Cond::OpponentIsAffected
        | Cond::VstarPowerUsed(_)
        | Cond::GxAttackUsed(_)
        | Cond::UnderEffectThisTurn { .. }
        | Cond::GxAttackedLastTurn(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{Destination, EvolveTiming, PlayerSpec};

    const V0: Var = Var(0);
    const V1: Var = Var(1);

    fn count(var: Var) -> Effect {
        Effect::Draw {
            player: PlayerSpec::You,
            count: Expr::Count(var),
        }
    }

    fn look(store: Var) -> Effect {
        Effect::LookAtDeckTop {
            player: PlayerSpec::You,
            count: Expr::Const(1),
            store,
        }
    }

    #[test]
    fn a_value_is_read_unless_it_is_surely_replaced_first() {
        let used = |effect: Effect| of_effect(&effect, V0);
        let optional = |effect| Effect::Optional {
            chooser: PlayerSpec::You,
            effect: Box::new(effect),
        };
        let when = |effect| Effect::when(Cond::heads(V1), effect);
        assert_eq!(used(count(V0)), Use::Reads);
        assert_eq!(used(count(V1)), Use::Leaves);
        assert_eq!(used(Effect::seq([look(V0), count(V0)])), Use::Overwrites);
        assert_eq!(used(Effect::seq([count(V0), look(V0)])), Use::Reads);
        // 行わないことがあれば、前の値が残る。
        for maybe in [optional(look(V0)), when(look(V0))] {
            assert_eq!(used(maybe.clone()), Use::Leaves);
            assert_eq!(used(Effect::seq([maybe, count(V0)])), Use::Reads);
        }
        assert_eq!(used(Effect::when(Cond::heads(V0), look(V0))), Use::Reads);
        assert_eq!(used(look(V1).and_then(count(V0))), Use::Reads);
        let repeat = |body| Effect::Repeat {
            times: Expr::Const(2),
            body: Box::new(body),
        };
        assert_eq!(
            used(repeat(Effect::seq([look(V0), count(V0)]))),
            Use::Leaves
        );
        // 1 匹ずつ行う効果は、1 匹もいなければ行わない。1 匹を入れる変数は、始めに必ず入れ直す。
        let for_each = |pokemon, each, body| Effect::ForEachPokemon {
            pokemon,
            each,
            body: Box::new(body),
        };
        assert_eq!(used(for_each(V0, V1, look(V1))), Use::Reads);
        assert_eq!(used(for_each(V1, V0, count(V0))), Use::Leaves);
        assert_eq!(used(for_each(V1, Var(2), count(V0))), Use::Reads);
        assert_eq!(used(for_each(V1, Var(2), look(V0))), Use::Leaves);
        let search = |of| Effect::ChooseCards {
            chooser: PlayerSpec::You,
            from: CardSource::Zone {
                player: PlayerSpec::You,
                zone: crate::effect::CardZone::Deck,
            },
            filter: CardFilter::BasicPokemon.or(CardFilter::EvolvesFrom(of, EvolveTiming::AnyTime)),
            selection: Selection::AnyNumber,
            store: V1,
        };
        assert_eq!(used(search(Target::Chosen(V0))), Use::Reads);
        assert_eq!(used(search(Target::This)), Use::Leaves);
        let into = PokemonFilter::EvolvesInto(V0, EvolveTiming::AnyTime);
        assert!(in_pokemon_filter(into, V0) && !in_pokemon_filter(into, V1));
        let others = CardFilter::BasicEnergy.and(CardFilter::NotChosen(V0));
        assert!(in_card_filter(&others, V0) && !in_card_filter(&others, V1));
        let remaining = Expr::RemainingCounters(Target::Chosen(V0));
        assert!(in_expr(&remaining, V0) && !in_expr(&remaining, V1));
        let knock_out = Effect::KnockOut {
            target: Target::Chosen(V0),
        };
        assert_eq!(used(knock_out), Use::Reads);
        assert_eq!(used(Effect::Custom(crate::effect::CustomId(1))), Use::Reads);
        let bench = Effect::MoveCards {
            cards: V0,
            to: Destination::Bench,
        };
        assert_eq!(used(bench), Use::Reads);
    }
}
