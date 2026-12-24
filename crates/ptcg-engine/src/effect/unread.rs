//! これから行う効果が、変数の今の値を読むか。
//!
//! 探索用の状態の作り直し（`determinize`）で、もう読まない変数の中身を捨てるのに使う。読まないと
//! 言い切れなければ、読むとする。

use super::tree::{CardSource, Cond, Effect, Expr, Flips, PokemonFilter, Selection, Target, Var};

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
        Effect::FlipCoins { flips, store } => {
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
        | Effect::PickUnseen { count, store, .. } => Use::storing(in_expr(count, var), *store, var),
        Effect::ChooseCards {
            from,
            selection,
            store,
            ..
        } => Use::storing(
            in_source(*from, var) || in_selection(selection, var),
            *store,
            var,
        ),
        Effect::CollectCards { from, store, .. } => {
            Use::storing(in_source(*from, var), *store, var)
        }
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
        | Effect::MoveCardsRevealed { cards, .. }
        | Effect::Reveal { cards }
        | Effect::ShuffleToDeckBottom { cards } => Use::reading(*cards == var),
        Effect::Clear(cleared) => Use::storing(false, *cleared, var),
        Effect::Draw { count, .. } => Use::reading(in_expr(count, var)),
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
        Effect::AttachEnergyToEach { cards, to } => Use::reading(*cards == var || *to == var),
        // リスナーの効果は、自分の変数で行う。
        Effect::Listen { target, .. }
        | Effect::ApplyContinuous { target, .. }
        | Effect::ApplyCondition { target, .. }
        | Effect::RecoverConditions { target } => Use::reading(in_target(*target, var)),
        Effect::Evolve { card, pokemon } => Use::reading(*card == var || *pokemon == var),
        Effect::ShuffleDeck { .. }
        | Effect::ShuffleHandIntoDeck { .. }
        | Effect::ApplyContinuousToPlayer { .. }
        | Effect::FailAttack => Use::Leaves,
        // 中身は `ptcg-cards` の関数なので、どの変数も読むとする。
        Effect::Custom(_) => Use::Reads,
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

fn in_target(target: Target, var: Var) -> bool {
    match target {
        Target::Chosen(chosen) => chosen == var,
        Target::This
        | Target::Active(_)
        | Target::Bench(_)
        | Target::Field(_)
        | Target::AttackUser => false,
    }
}

pub(super) fn in_source(from: CardSource, var: Var) -> bool {
    match from {
        CardSource::Looked(cards) | CardSource::Chosen(cards) => cards == var,
        CardSource::Attached(target) | CardSource::Tools(target) => in_target(target, var),
        CardSource::Zone { .. } | CardSource::ThisEnergy | CardSource::Stadium => false,
    }
}

pub(super) fn in_pokemon_filter(filter: PokemonFilter, var: Var) -> bool {
    match filter {
        PokemonFilter::Other(read)
        | PokemonFilter::OtherWithTag(read, _)
        | PokemonFilter::SkipsStage1Into(read) => read == var,
        PokemonFilter::Any
        | PokemonFilter::Damaged
        | PokemonFilter::SameName(_)
        | PokemonFilter::DamagedWithTag(_)
        | PokemonFilter::WithTag(_)
        | PokemonFilter::OfStage(_)
        | PokemonFilter::OfType(_)
        | PokemonFilter::NameContains(_) => false,
    }
}

fn in_selection(selection: &Selection, var: Var) -> bool {
    match selection {
        Selection::Exactly(count)
        | Selection::UpTo(count)
        | Selection::Units(count)
        | Selection::UpToUnits(count) => in_expr(count, var),
        Selection::AnyNumber | Selection::All => false,
    }
}

fn in_expr(expr: &Expr, var: Var) -> bool {
    match expr {
        Expr::Heads(read) | Expr::Tails(read) | Expr::Count(read) | Expr::CountOf(read, _) => {
            *read == var
        }
        Expr::CardsMatching { from, .. } => in_source(*from, var),
        Expr::PokemonCount(target)
        | Expr::DamageCounters(target)
        | Expr::Energies(target)
        | Expr::EnergiesOf(target, _)
        | Expr::RetreatCost(target) => in_target(*target, var),
        Expr::PokemonMatching { filter, .. } => in_pokemon_filter(*filter, var),
        Expr::Holds(cond) => in_cond(cond, var),
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Min(a, b) => {
            in_expr(a, var) || in_expr(b, var)
        }
        Expr::Const(_) | Expr::CardsIn { .. } | Expr::BenchRoom(_) | Expr::PrizesRemaining(_) => {
            false
        }
    }
}

fn in_cond(cond: &Cond, var: Var) -> bool {
    match cond {
        Cond::And(conds) | Cond::Or(conds) => conds.iter().any(|cond| in_cond(cond, var)),
        Cond::Not(cond) => in_cond(cond, var),
        Cond::Compare(a, _, b) => in_expr(a, var) || in_expr(b, var),
        Cond::Evolved(target)
        | Cond::MovedFromBench(target)
        | Cond::Healed(target)
        | Cond::InCondition(target, _)
        | Cond::IsActive(target) => in_target(*target, var),
        Cond::KnockedOutLastTurn(_) | Cond::FirstTurnOf(_) | Cond::UsedAbilityNamed(..) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{Destination, PlayerSpec};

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
        assert_eq!(used(Effect::Custom(crate::effect::CustomId(1))), Use::Reads);
        let bench = Effect::MoveCards {
            cards: V0,
            to: Destination::Bench,
        };
        assert_eq!(used(bench), Use::Reads);
    }
}
