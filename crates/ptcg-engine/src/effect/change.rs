//! トレーナーズと特性を使う前に、使っても状況が何も変わらないと分かっているかを判定する
//! （上級ガイド p.7、9〜11、31、40〜41、61、66、docs/design-effects.md 2.1）。
//!
//! 効果の木を、行う順にたどる。前の命令がどれも何も変えないなら盤面は今のままなので、
//! 次の命令も今の盤面で判定できる。何かを変えるかもしれない命令に来たら、そこで「変わる」とする。
//! 変数は、中身があるかもしれないかだけを持つ。判定できないもの（カード固有の処理、
//! 変数を使う式）は、変わるかもしれないとして扱い、使えるほうに倒す。

use std::collections::BTreeSet;

use crate::ids::{CardIdx, PlayerId, PokemonId};
use crate::state::GameState;
use crate::zones::FieldPokemon;

use super::eval::{Scope, Vars};
use super::tree::{
    CardFilter, CardSource, CardZone, Cond, Destination, Effect, Expr, Flips, PlayerSpec,
    Selection, Target, Var,
};

/// `owner` が `effect` を行うと、状況が変わるかもしれないか。`false` なら、何も変わらないと
/// 分かっているので、トレーナーズと特性は使えない。`pokemon` は「このポケモン」、`playing` は
/// 使っているトレーナーズ自身で、使うときには手札を離れているので選ぶ元から除く。
pub(crate) fn may_change(
    state: &GameState,
    effect: &Effect,
    owner: PlayerId,
    pokemon: Option<PokemonId>,
    playing: Option<CardIdx>,
) -> bool {
    let vars = Vars::default();
    let mut walker = Walker {
        scope: Scope {
            state,
            owner,
            pokemon,
            vars: &vars,
        },
        playing,
        filled: BTreeSet::new(),
    };
    walker.walk(effect)
}

/// 条件 `cond` を今の盤面で判定する。変数は空とする。
pub(crate) fn holds_now(
    state: &GameState,
    cond: &Cond,
    owner: PlayerId,
    pokemon: Option<PokemonId>,
) -> bool {
    let vars = Vars::default();
    Scope {
        state,
        owner,
        pokemon,
        vars: &vars,
    }
    .holds(cond)
}

struct Walker<'a> {
    /// 変数はいつも空。中身があるかもしれない変数は `filled` で持つ。
    scope: Scope<'a>,
    playing: Option<CardIdx>,
    /// 中身があるかもしれない変数。
    filled: BTreeSet<Var>,
}

impl Walker<'_> {
    /// `effect` を行うと変わるかもしれないなら `true`。
    fn walk(&mut self, effect: &Effect) -> bool {
        match effect {
            Effect::Seq(effects) => effects.iter().any(|effect| self.walk(effect)),
            Effect::If {
                cond,
                then,
                otherwise,
            } => match self.holds(cond) {
                Some(true) => self.walk(then),
                Some(false) => otherwise.as_ref().is_some_and(|effect| self.walk(effect)),
                None => self.walk(then) || otherwise.as_ref().is_some_and(|e| self.walk(e)),
            },
            Effect::ChooseOne { options, .. } => options.iter().any(|effect| self.walk(effect)),
            Effect::Optional { effect, .. } => self.walk(effect),
            // 前の文で何も行えなければ、後の文は行わない（p.61、66）。
            Effect::AndThen { first, .. } => self.walk(first),
            Effect::Repeat { times, body } => self.count(times) != Some(0) && self.walk(body),
            Effect::FlipCoins { flips, store } => {
                // コインを投げるだけでは何も変わらない。
                if !matches!(flips, Flips::Times(times) if self.count(times) == Some(0)) {
                    self.filled.insert(*store);
                }
                false
            }
            // 山札にカードがあれば、見ることで知識が変わる。
            Effect::LookAtDeckTop { player, count, .. } => {
                !self.deck(*player).is_empty() && self.count(count) != Some(0)
            }
            Effect::ChooseCards {
                chooser,
                from,
                filter,
                selection,
                store,
            } => self.choose_cards(*chooser, *from, *filter, selection, *store),
            Effect::ChoosePokemon {
                from,
                filter,
                selection,
                store,
                ..
            } => {
                let available = self.scope.pokemon_group(*from, *filter).len();
                self.fill(*store, Some(available), selection);
                false
            }
            Effect::MoveCards { cards, to } => {
                // ベンチに出すのは自分のカードとして、ベンチに空きが無ければ何も出せない（p.31）。
                let no_room = *to == Destination::Bench
                    && self.scope.state.zones(self.scope.owner).bench_room() == 0;
                self.filled.contains(cards) && !no_room
            }
            Effect::Draw { player, count } => {
                !self.deck(*player).is_empty() && self.count(count) != Some(0)
            }
            Effect::ShuffleDeck { player } => self.deck(*player).len() >= 2,
            Effect::Clear(var) => {
                self.filled.remove(var);
                false
            }
            Effect::PlaceDamageCounters { target, count } => {
                self.count(count) != Some(0) && self.any_target(*target, |_| true)
            }
            // 回復は、ダメカンののっているポケモンがいるときだけ変わる（p.27）。
            Effect::Heal { target, amount } => {
                self.count(amount).is_none_or(|amount| amount >= 10)
                    && self.any_target(*target, |pokemon| pokemon.damage_counters().0 > 0)
            }
            Effect::Switch { player, with, .. } => {
                let zones = self.scope.state.zones(self.scope.player(*player));
                self.filled.contains(with) && zones.active().is_some() && !zones.bench().is_empty()
            }
            Effect::AttachEnergy { cards, to } => {
                self.filled.contains(cards) && self.any_target(*to, |_| true)
            }
            Effect::Custom(_) => true,
        }
    }

    fn choose_cards(
        &mut self,
        chooser: PlayerSpec,
        from: CardSource,
        filter: CardFilter,
        selection: &Selection,
        store: Var,
    ) -> bool {
        let chooser = self.scope.player(chooser);
        let hidden_cards = match from {
            CardSource::Zone { player, zone } => {
                let player = self.scope.player(player);
                let zones = self.scope.state.zones(player);
                match zone {
                    CardZone::Deck => !zones.deck().is_empty(),
                    CardZone::Hand => player != chooser && !zones.hand().is_empty(),
                    CardZone::Discard => false,
                }
            }
            CardSource::Looked(_) | CardSource::Attached(_) => false,
        };
        // 見えないカードから選ぶなら、選ぶ前に見るので知識が変わる。
        if hidden_cards {
            return true;
        }
        let available = match from {
            CardSource::Attached(Target::Chosen(var)) if self.filled.contains(&var) => None,
            CardSource::Zone { .. } | CardSource::Looked(_) | CardSource::Attached(_) => {
                let cards = self.scope.source_cards(from, filter);
                Some(
                    cards
                        .into_iter()
                        .filter(|&card| Some(card) != self.playing)
                        .count(),
                )
            }
        };
        self.fill(store, available, selection);
        false
    }

    /// 選んだものを `store` に入れる選択の結果。`available` は選べる数で、分からなければ `None`。
    fn fill(&mut self, store: Var, available: Option<usize>, selection: &Selection) {
        let limit = match selection {
            Selection::Exactly(count) | Selection::UpTo(count) => self.count(count),
            Selection::AnyNumber | Selection::All => None,
        };
        if available == Some(0) || limit == Some(0) {
            self.filled.remove(&store);
        } else {
            self.filled.insert(store);
        }
    }

    /// 対象のどれかが `pred` を満たすかもしれないか。選んだポケモンは分からないので満たすとする。
    fn any_target(&self, target: Target, pred: impl Fn(&FieldPokemon) -> bool) -> bool {
        match target {
            Target::Chosen(var) => self.filled.contains(&var),
            Target::This | Target::Active(_) | Target::Bench(_) => {
                self.scope.targets(target).into_iter().any(pred)
            }
        }
    }

    fn deck(&self, player: PlayerSpec) -> &[CardIdx] {
        self.scope.state.zones(self.scope.player(player)).deck()
    }

    /// 式の値。変数を使う式は分からないので `None`。
    fn count(&self, expr: &Expr) -> Option<u32> {
        (!expr_uses_vars(expr)).then(|| self.scope.eval(expr))
    }

    /// 条件を満たすか。変数を使う条件は分からないので `None`。
    fn holds(&self, cond: &Cond) -> Option<bool> {
        (!cond_uses_vars(cond)).then(|| self.scope.holds(cond))
    }
}

fn expr_uses_vars(expr: &Expr) -> bool {
    match expr {
        Expr::Heads(_) | Expr::Tails(_) | Expr::Count(_) => true,
        Expr::PokemonCount(target) | Expr::DamageCounters(target) | Expr::Energies(target) => {
            matches!(target, Target::Chosen(_))
        }
        Expr::Const(_) | Expr::CardsIn { .. } | Expr::BenchRoom(_) => false,
        Expr::Add(a, b) | Expr::Sub(a, b) | Expr::Mul(a, b) | Expr::Min(a, b) => {
            expr_uses_vars(a) || expr_uses_vars(b)
        }
    }
}

fn cond_uses_vars(cond: &Cond) -> bool {
    match cond {
        Cond::And(conds) | Cond::Or(conds) => conds.iter().any(cond_uses_vars),
        Cond::Not(cond) => cond_uses_vars(cond),
        Cond::Compare(a, _, b) => expr_uses_vars(a) || expr_uses_vars(b),
        Cond::KnockedOutLastTurn(_) => false,
        Cond::Evolved(target) | Cond::MovedFromBench(target) | Cond::Healed(target) => {
            matches!(target, Target::Chosen(_))
        }
    }
}
