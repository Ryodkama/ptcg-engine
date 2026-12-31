//! トレーナーズと特性を使う前に、使っても状況が何も変わらないと分かっているかを判定する
//! （上級ガイド p.7、9〜11、31、40〜41、61、66、docs/design-effects.md 2.1）。
//!
//! 効果の木を、行う順にたどる。前の命令がどれも何も変えないなら盤面は今のままなので、
//! 次の命令も今の盤面で判定できる。何かを変えるかもしれない命令に来たら、そこで「変わる」とする。
//! 変数は、中身があるかもしれないかと、選んだポケモンの候補だけを持つ。行うかどうか分からない
//! 分岐は、分岐の前の状態からそれぞれたどって合わせる。判定できないもの（カード固有の処理、
//! 変数を使う式、使う前に中身が変わる領域の枚数）は、変わるかもしれないとして扱い、使えるほうに倒す。

use crate::applied::{Duration, Origin};
use crate::catalog::{ContinuousEffect, Declared, EffectSlot, UseCost, UseEffect};
use crate::condition::SpecialCondition;
use crate::config::RuleSet;
use crate::derived::PokemonDerived;
use crate::ids::{AttackRef, CardId, CardIdx, PlayerId, PokemonId};
use crate::state::GameState;
use crate::trigger::EventFacts;
use crate::zones::{FieldPokemon, Location, Zone};

use super::eval::{Scope, UsedAttacks, Vars, matches_filter};
use super::tree::{
    AttackSource, CardFilter, CardSource, CardZone, Cmp, Cond, Destination, Effect, Expr, Flips,
    PlayerSpec, PokemonFilter, Selection, Target, Var,
};
use super::var_table::{VarMap, VarSet};

/// `owner` が `effect` を行うと、状況が変わるかもしれないか。`false` なら、何も変わらないと
/// 分かっているので、トレーナーズと特性は使えない。`pokemon` は「このポケモン」、`playing` は
/// 使っているトレーナーズ自身で、使うときには手札を離れているので選ぶ元から除く。
/// `cost` は、効果の前に払うコスト。
pub(crate) fn may_change(
    state: &GameState,
    effect: &Effect,
    owner: PlayerId,
    pokemon: Option<PokemonId>,
    playing: Option<CardIdx>,
    cost: Option<&UseCost>,
) -> bool {
    let vars = Vars::default();
    let scope = Scope {
        state,
        owner,
        pokemon,
        vars: &vars,
        playing,
        source: playing.map(Origin::Trainer),
        knocked_out: &[],
        damage_dealt: 0,
        out_of_reach: &[],
        attacks: UsedAttacks::default(),
        event: EventFacts::default(),
    };
    Walker::new(scope, cost, Reading::Guide).walk(effect)
}

/// 宣言して使う特性 `declared` を使えるか。使える条件を満たし、[`may_change`] のとおり、状況が変わるかもしれない
/// とき。カードの定義に C++ 版の条件があれば、互換モードではその条件だけで決める。`text` は特性の書かれた場所。
/// `seen` の人の知らないカードで決まるなら、使えるとする。
pub(crate) fn declared_may_be_used(
    state: &GameState,
    text: (CardId, EffectSlot),
    declared: &Declared,
    owner: PlayerId,
    pokemon: PokemonId,
    seen: SeenBy,
) -> bool {
    let vars = Vars::default();
    let walker = || {
        let scope = Scope {
            state,
            owner,
            pokemon: Some(pokemon),
            vars: &vars,
            playing: None,
            source: None,
            knocked_out: &[],
            damage_dealt: 0,
            out_of_reach: &[],
            attacks: UsedAttacks::default(),
            event: EventFacts::default(),
        };
        Walker {
            seen,
            ..Walker::new(scope, None, Reading::Guide)
        }
    };
    let holds = |cond| walker().holds(cond).unwrap_or(true);
    cabt_condition(state, text).map_or_else(
        || holds(&declared.condition) && walker().walk(&declared.effect),
        holds,
    )
}

/// 使えるかを、誰の知っていることだけで決めるか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SeenBy {
    /// 効果を使うプレイヤー。
    Owner,
    /// 両者。使うプレイヤーの手札の中身でも変わらない。
    Both,
}

/// C++ 版が、ダメージの表記の無いワザ `parts`（行う順）を選ばせるかの近似（docs/design.md 7 章
/// 「C++ 版との互換モード」）。[`may_change`] との違いは [`Reading::CabtAttack`]。
/// `attacks` は、解決するワザまでに選んだワザ。
pub(crate) fn cabt_attack_may_change(
    state: &GameState,
    parts: &[Effect],
    owner: PlayerId,
    pokemon: Option<PokemonId>,
    attacks: &[AttackRef],
) -> bool {
    let vars = Vars::default();
    let scope = Scope {
        state,
        owner,
        pokemon,
        vars: &vars,
        playing: None,
        source: None,
        knocked_out: &[],
        damage_dealt: 0,
        out_of_reach: &[],
        attacks: UsedAttacks {
            used: attacks,
            before_change: 0,
        },
        event: EventFacts::default(),
    };
    if parts.first().is_some_and(benches_from_discard) {
        return true;
    }
    let mut walker = Walker::new(scope, None, Reading::CabtAttack);
    !parts.iter().any(|part| walker.lacks_pokemon(part))
        && parts.iter().any(|part| walker.walk(part))
}

/// C++ 版が、何も変わらないかを確かめずに使わせるトレーナーズか特性か。
///
/// C++ 版が使う前に確かめるのは、最初の効果より前に書いた条件だけ。トラッシュするカードを決めたコストは
/// 効果として書かれ、決まった枚数を引く効果の「山札がある」はそのあとに来るので、確かめない（ルナサイクル）。
/// カードを決めないコストでは、先に確かめる（とりひき）。
pub(crate) fn cabt_skips_check(usage: &UseEffect) -> bool {
    let limited = match &usage.cost {
        Some(UseCost::DiscardFromHand { filter, .. }) => *filter != CardFilter::Any,
        Some(
            UseCost::LoseFromHand { .. }
            | UseCost::KnockOutThis
            | UseCost::DiscardThis
            | UseCost::BenchThis
            | UseCost::LoseThis
            | UseCost::ActiveThis,
        )
        | None => false,
    };
    limited
        && matches!(
            in_order(&usage.effect).first(),
            Some(Effect::Draw {
                player: PlayerSpec::You,
                count: Expr::Const(_),
            })
        )
}

/// 最初に、自分のトラッシュから選んでベンチに出す効果か。C++ 版は、このワザに条件を書いていないので、
/// 選べるカードもベンチの空きも確かめない（むかえにいく）。
fn benches_from_discard(effect: &Effect) -> bool {
    // ベンチの空きがあるときだけ行う形（`Effect::take_cards`）。
    if let Effect::If {
        cond: Cond::Compare(Expr::BenchRoom(PlayerSpec::You), Cmp::Gt, Expr::Const(0)),
        then,
        ..
    } = effect
    {
        return benches_from_discard(then);
    }
    let effects = in_order(effect);
    let [
        Effect::ChooseCards {
            from:
                CardSource::Zone {
                    player: PlayerSpec::You,
                    zone: CardZone::Discard,
                },
            store,
            ..
        },
        Effect::MoveCards {
            cards,
            to: Destination::Bench,
        },
        ..,
    ] = effects.as_slice()
    else {
        return false;
    };
    store == cards
}

/// 条件 `cond` を今の盤面で判定する。変数は空とする。`owner` の知らないカードで決まるなら、満たすとする。
pub(crate) fn holds_now(
    state: &GameState,
    cond: &Cond,
    owner: PlayerId,
    pokemon: Option<PokemonId>,
) -> bool {
    holds_when_playing(state, cond, owner, pokemon, None)
}

/// [`holds_now`] を、使うトレーナーズ `playing` を手札に数えずに判定する。
pub(crate) fn holds_when_playing(
    state: &GameState,
    cond: &Cond,
    owner: PlayerId,
    pokemon: Option<PokemonId>,
    playing: Option<CardIdx>,
) -> bool {
    let vars = Vars::default();
    let scope = Scope {
        state,
        owner,
        pokemon,
        vars: &vars,
        playing,
        source: None,
        knocked_out: &[],
        damage_dealt: 0,
        out_of_reach: &[],
        attacks: UsedAttacks::default(),
        event: EventFacts::default(),
    };
    Walker::new(scope, None, Reading::Guide)
        .holds(cond)
        .unwrap_or(true)
}

/// カードの定義に C++ 版の条件（[`CardCatalog::cabt_condition`](crate::catalog::CardCatalog::cabt_condition)）が
/// あれば、互換モードで、`text` の効果をその条件で使えるか。公式ルールか、条件が無ければ `None`。
pub(crate) fn cabt_condition_holds(
    state: &GameState,
    text: (CardId, EffectSlot),
    owner: PlayerId,
    pokemon: Option<PokemonId>,
    playing: Option<CardIdx>,
) -> Option<bool> {
    let cond = cabt_condition(state, text)?;
    Some(holds_when_playing(state, cond, owner, pokemon, playing))
}

/// 互換モードで、`slot` の効果を使える条件の代わりに使う、C++ 版の条件。
fn cabt_condition(state: &GameState, (id, slot): (CardId, EffectSlot)) -> Option<&Cond> {
    match state.config().rules {
        RuleSet::Official => None,
        RuleSet::CabtCompatible => state.catalog().cabt_condition(id, slot),
    }
}

/// 何を「変わる」とみなすか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// 上級ガイドの、トレーナーズと特性を使えるかの判定。
    Guide,
    /// C++ 版がダメージの表記の無いワザに書いている条件。選ぶ元（山札、手札、トラッシュ、ベンチなど）が
    /// あることだけを確かめるので、このポケモンの回復、特殊状態にすること、コインの結果で決まる効果は、
    /// 何も変わらなくても選ばせる。選ぶポケモンがいなければ、ほかの効果を行えても選ばせない。
    CabtAttack,
}

struct Walker<'a> {
    reading: Reading,
    seen: SeenBy,
    /// 変数はいつも空。中身があるかもしれない変数は `filled` で持つ。
    scope: Scope<'a>,
    /// 効果の前に払うコスト。払ったあとの手札とトラッシュの枚数を求めるのに使う。
    cost: Option<&'a UseCost>,
    known: Known,
}

/// たどってきた命令から、変数について分かっていること。
#[derive(Debug, Clone, Default)]
struct Known {
    /// 中身があるかもしれない変数。
    filled: VarSet,
    /// 何も入っていないと分かっている変数（取り除けなかったダメカンの数）。
    emptied: VarSet,
    /// 選んだポケモンを入れる変数の、選べるポケモンのいちばん上のカード。
    chosen: VarMap<Vec<CardIdx>>,
    /// 選んだカードを入れる変数の、カードの持ち主。分かるものだけ持つ。
    owners: VarMap<PlayerId>,
    /// 手札から選んだカードだけを入れる変数。
    from_hand: VarSet,
}

impl Known {
    /// `self` か `other` のどちらかになるときに、分かっていること。
    fn either(mut self, other: &Self) -> Self {
        self.filled = self.filled.union(other.filled);
        // どちらでも空と分かる変数だけを、空とする。
        self.emptied = self.emptied.intersection(other.emptied);
        // 候補が違う変数は、候補を持たない（どのポケモンでもありうる）とする。
        self.chosen.keep_same(&other.chosen);
        self.owners.keep_same(&other.owners);
        self.from_hand = self.from_hand.intersection(other.from_hand);
        self
    }
}

impl<'a> Walker<'a> {
    fn new(scope: Scope<'a>, cost: Option<&'a UseCost>, reading: Reading) -> Self {
        Self {
            reading,
            seen: SeenBy::Owner,
            scope,
            cost,
            known: Known::default(),
        }
    }

    /// 必ず行う命令の中に、選べるポケモンのいない [`Effect::ChoosePokemon`] があるか。コインなどで
    /// 分かれる効果では、どの場合にもあるとき。
    fn lacks_pokemon(&self, effect: &Effect) -> bool {
        if let Effect::Seq(_) = effect {
            let (undecided, certain): (Vec<&Effect>, Vec<&Effect>) = in_order(effect)
                .into_iter()
                .partition(|effect| self.is_undecided(effect));
            let lacks = |effect: &&Effect| self.lacks_pokemon(effect);
            return certain.iter().any(lacks)
                || (!undecided.is_empty() && undecided.iter().all(lacks));
        }
        if let Effect::AndThen { first, .. } = effect {
            return self.lacks_pokemon(first);
        }
        if let Effect::If {
            then, otherwise, ..
        } = effect
        {
            let otherwise = otherwise.as_deref();
            return self.is_undecided(effect)
                && self.lacks_pokemon(then)
                && otherwise.is_none_or(|effect| self.lacks_pokemon(effect));
        }
        let Effect::ChoosePokemon { from, filter, .. } = effect else {
            return false;
        };
        // 変数で決まる条件は、選ぶ前には判定できない。
        !matches!(
            filter,
            PokemonFilter::Other(_)
                | PokemonFilter::OtherWithTag(..)
                | PokemonFilter::OtherOfType(..)
                | PokemonFilter::SkipsStage1Into(_)
                | PokemonFilter::SkipsStage1AnyTimeInto(_)
                | PokemonFilter::EvolvesInto(..)
        ) && self.scope.pokemon_group(*from, *filter).is_empty()
    }

    /// 最初にカードを選ぶ効果で、選ぶ元に選べるカードが無いか。山札と手札は、空かどうかだけで決める。
    fn lacks_source(&self, effect: &Effect) -> bool {
        let effects = in_order(effect);
        if let Some(Effect::If {
            cond,
            then,
            otherwise: None,
        }) = effects.first()
        {
            return self.holds(cond) == Some(false) || self.lacks_source(then);
        }
        let Some(Effect::ChooseCards { from, filter, .. }) = effects.first() else {
            return false;
        };
        let Some((player, zone)) = from.zone() else {
            return false;
        };
        let zones = self.scope.state.zones(self.scope.player(player));
        match zone {
            CardZone::Deck => zones.deck().is_empty(),
            CardZone::Hand => zones.hand().is_empty(),
            CardZone::Discard | CardZone::LostZone => {
                !depends_on_chosen(filter) && self.available(*from, filter) == Some(0)
            }
        }
    }

    /// 行うまで、条件を満たすか分からない [`Effect::If`] か。
    fn is_undecided(&self, effect: &Effect) -> bool {
        matches!(effect, Effect::If { cond, .. } if self.holds(cond).is_none())
    }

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
                None => match self.reading {
                    Reading::Guide => self.branches(&[Some(then), otherwise.as_deref()]),
                    Reading::CabtAttack => otherwise.is_some() || !self.lacks_source(then),
                },
            },
            Effect::ChooseOne { options, .. } => {
                let paths: Vec<Option<&Effect>> = options.iter().map(Some).collect();
                self.branches(&paths)
            }
            Effect::Optional { effect, .. } => self.branches(&[Some(effect), None]),
            // 前の文で何も行えなければ、後の文は行わない（p.61、66）。
            Effect::AndThen { first, .. } => self.walk(first),
            // 前の回で入れた変数を次の回が使うことがあるので、2 回以上なら 2 回たどる。
            Effect::Repeat { times, body } => match self.count(times) {
                Some(0) => false,
                Some(1) => self.walk(body),
                // 2 回たどっても、3 回目以降に入るものがあるかもしれないので、空と決めない。
                Some(_) | None => {
                    self.known.emptied = VarSet::default();
                    let changes = self.walk(body) || self.walk(body);
                    self.known.emptied = VarSet::default();
                    changes
                }
            },
            // 前の 1 匹で入れた変数を次の 1 匹が使うことがあるので、2 回たどる。
            Effect::ForEachPokemon {
                pokemon,
                each,
                body,
            } => {
                if !self.known.filled.contains(*pokemon) {
                    return false;
                }
                self.known.filled.insert(*each);
                self.known.owners.remove(*each);
                match self.known.chosen.get(*pokemon).cloned() {
                    Some(candidates) => self.known.chosen.insert(*each, candidates),
                    None => self.known.chosen.remove(*each),
                };
                self.known.emptied = VarSet::default();
                let changes = self.walk(body) || self.walk(body);
                self.known.emptied = VarSet::default();
                changes
            }
            Effect::FlipCoins { flips, store, .. } => {
                // コインを投げるだけでは何も変わらない。
                self.known.chosen.remove(*store);
                self.known.owners.remove(*store);
                self.known.emptied.remove(*store);
                if !matches!(flips, Flips::Times(times) if self.count(times) == Some(0)) {
                    self.known.filled.insert(*store);
                }
                false
            }
            // オモテが出たポケモンは、投げる対象の候補のどれか。
            Effect::FlipCoinForEach { pokemon, heads } => {
                self.known.owners.remove(*heads);
                self.known.emptied.remove(*heads);
                match self.known.chosen.get(*pokemon).cloned() {
                    Some(candidates) => self.known.chosen.insert(*heads, candidates),
                    None => self.known.chosen.remove(*heads),
                };
                if self.known.filled.contains(*pokemon) {
                    self.known.filled.insert(*heads);
                } else {
                    self.known.filled.remove(*heads);
                }
                false
            }
            // 山札にカードがあれば、見ることで知識が変わる。
            Effect::LookAtDeckTop {
                player,
                count,
                store,
            }
            | Effect::LookAtDeckBottom {
                player,
                count,
                store,
            } => {
                self.known.emptied.remove(*store);
                !self.deck(*player).is_empty() && self.count(count) != Some(0)
            }
            Effect::ChooseCards {
                chooser,
                from,
                filter,
                selection,
                store,
            } => {
                self.note_hand(*from, *store);
                self.choose_cards(*chooser, *from, filter, selection, *store)
            }
            // 選ばず、見せもしないので、集めるだけでは何も変わらない。
            Effect::CollectCards {
                from,
                filter,
                store,
            } => {
                self.note_hand(*from, *store);
                self.collect_cards(*from, filter, *store);
                false
            }
            Effect::ChoosePokemon {
                from,
                filter,
                selection,
                store,
                ..
            } => {
                // 選んだカードで決まる条件は、選ぶカードが分からないので候補を決めない。
                if let PokemonFilter::SkipsStage1Into(card)
                | PokemonFilter::SkipsStage1AnyTimeInto(card)
                | PokemonFilter::EvolvesInto(card, _) = filter
                    && self.known.filled.contains(*card)
                {
                    self.fill(*store, None, selection);
                    self.known.chosen.remove(*store);
                    self.known.owners.remove(*store);
                    return false;
                }
                let candidates: Vec<CardIdx> = self
                    .scope
                    .pokemon_group(*from, *filter)
                    .into_iter()
                    .map(FieldPokemon::card)
                    .collect();
                self.fill(*store, Some(candidates.len()), selection);
                if self.known.filled.contains(*store) {
                    self.known.chosen.insert(*store, candidates);
                }
                self.known.owners.remove(*store);
                false
            }
            // どのカードをつけるかは分からないので、つけられないポケモンも候補に入れる。
            Effect::ChooseReceiver {
                from,
                filter,
                store,
                ..
            } => self.walk(&Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: *from,
                filter: *filter,
                selection: Selection::Exactly(Expr::Const(1)),
                store: *store,
            }),
            Effect::CollectPokemonMatching {
                from,
                filter,
                store,
            } => self.walk(&Effect::ChoosePokemon {
                chooser: PlayerSpec::You,
                from: *from,
                filter: *filter,
                selection: Selection::All,
                store: *store,
            }),
            // 順番を決めるだけで、選ぶ元はどのルールでも同じ全員。
            Effect::OrderForCoins {
                chooser,
                from,
                store,
            } => self.walk(&Effect::ChoosePokemon {
                chooser: *chooser,
                from: *from,
                filter: PokemonFilter::Any,
                selection: Selection::All,
                store: *store,
            }),
            Effect::MoveCards { cards, to } | Effect::MoveCardsRevealed { cards, to } => {
                // カードは持ち主のベンチに出すので、持ち主のベンチに空きが無ければ何も出せない（p.31）。
                // 持ち主が分からなければ、どちらかに空きがあれば出せるとする。
                let full = |player: PlayerId| self.scope.state.zones(player).bench_room() == 0;
                let no_room = *to == Destination::Bench
                    && match self.known.owners.get(*cards) {
                        Some(&owner) => full(owner),
                        None => PlayerId::ALL.into_iter().all(full),
                    };
                let stuck = *to == Destination::Bench && self.stuck_in_hand(*cards);
                self.known.filled.contains(*cards) && !no_room && !stuck
            }
            Effect::ShuffleToDeckBottom { cards } => self.known.filled.contains(*cards),
            // 見せれば、知識が変わる。
            Effect::Reveal { cards } | Effect::TellName { card: cards } => {
                self.known.filled.contains(*cards)
            }
            Effect::Draw { player, count } | Effect::DrawFromBottom { player, count } => {
                !self.deck(*player).is_empty() && self.count(count) != Some(0)
            }
            Effect::DiscardDeckTop {
                player,
                count,
                store,
            }
            | Effect::LoseDeckTop {
                player,
                count,
                store,
            } => {
                let discards = !self.deck(*player).is_empty() && self.count(count) != Some(0);
                self.known.chosen.remove(*store);
                self.known.owners.insert(*store, self.scope.player(*player));
                self.known.emptied.remove(*store);
                if discards {
                    self.known.filled.insert(*store);
                } else {
                    self.known.filled.remove(*store);
                }
                discards
            }
            // 選ぶだけでは何も変わらない。相手の手札の枚数は見えている。
            Effect::PickUnseen {
                player,
                count,
                store,
            } => {
                let player_id = self.scope.player(*player);
                let hand = self.scope.state.zones(player_id).hand().len();
                self.known.chosen.remove(*store);
                self.known.owners.insert(*store, player_id);
                self.fill(*store, Some(hand), &Selection::Exactly(count.clone()));
                false
            }
            Effect::ShuffleDeck { player } => match self.reading {
                Reading::Guide => self.deck(*player).len() >= 2,
                Reading::CabtAttack => false,
            },
            Effect::CollectPokemon { target, store } => {
                // 選んだポケモンは、選ぶときの候補を引き継ぐ。
                let candidates: Vec<CardIdx> = match target {
                    Target::Chosen(var) if self.known.filled.contains(*var) => {
                        self.known.chosen.get(*var).cloned().unwrap_or_default()
                    }
                    Target::Chosen(_)
                    | Target::This
                    | Target::Active(_)
                    | Target::Bench(_)
                    | Target::Field(_)
                    | Target::BothFields
                    | Target::FieldExceptThis(_)
                    | Target::EventPokemon
                    | Target::AttackUser => self
                        .scope
                        .targets(*target)
                        .into_iter()
                        .map(FieldPokemon::card)
                        .collect(),
                };
                let unknown = matches!(target, Target::Chosen(var)
                    if self.known.filled.contains(*var) && self.known.chosen.get(*var).is_none());
                self.known.owners.remove(*store);
                self.known.emptied.remove(*store);
                if unknown {
                    self.known.filled.insert(*store);
                    self.known.chosen.remove(*store);
                } else if candidates.is_empty() {
                    self.known.filled.remove(*store);
                    self.known.chosen.remove(*store);
                } else {
                    self.known.filled.insert(*store);
                    self.known.chosen.insert(*store, candidates);
                }
                false
            }
            // 山札が 1 枚以上になれば行えたとするので、手札か山札があれば変わる。
            Effect::ShuffleHandIntoDeck { player } => {
                !self.deck(*player).is_empty() || self.hand_left(*player)
            }
            Effect::Exclude { .. } | Effect::KeepMovable { .. } => false,
            Effect::Clear(var) => {
                self.known.filled.remove(*var);
                self.known.emptied.remove(*var);
                self.known.chosen.remove(*var);
                self.known.owners.remove(*var);
                false
            }
            Effect::PlaceDamageCounters { target, count } => {
                self.count(count) != Some(0) && self.any_target(*target, |_| true)
            }
            Effect::KnockOut { target } => {
                self.any_target(*target, |pokemon| !pokemon.is_knocked_out_by_effect())
            }
            // きぜつしたときの効果だけが使うので、使えるかの判定では変わらない。
            Effect::ChangePrizes { .. } | Effect::ChooseNextActive { .. } => false,
            Effect::TakePrizes { player, count } => {
                let zones = self.scope.state.zones(self.scope.player(*player));
                *count > 0 && !zones.prizes().is_empty()
            }
            // はがしたカードを手札にもどせないときも、`ReturnToHand` と同じ考えで使えるとする。
            Effect::Devolve { target, .. } => {
                self.any_target(*target, |pokemon| !pokemon.evolved_from().is_empty())
            }
            Effect::ReplacePrizes { player } => {
                let zones = self.scope.state.zones(self.scope.player(*player));
                !zones.prizes().is_empty()
            }
            Effect::ChooseFaceDownPrize { player, store } => {
                let player_id = self.scope.player(*player);
                let count = self.scope.eval(&Expr::FaceDownPrizes(*player));
                self.known.chosen.remove(*store);
                self.known.owners.insert(*store, player_id);
                let one = Selection::Exactly(Expr::Const(1));
                self.fill(*store, usize::try_from(count).ok(), &one);
                false
            }
            Effect::ChoosePrizes { up_to, store } => {
                let prizes = self.scope.state.zones(self.scope.owner).prizes().len();
                self.known.chosen.remove(*store);
                self.known.owners.insert(*store, self.scope.owner);
                let selection = Selection::UpTo(Expr::Const((*up_to).into()));
                self.fill(*store, Some(prizes), &selection);
                false
            }
            Effect::CollectPrizes { player, store } => {
                let player = self.scope.player(*player);
                let prizes = self.scope.state.zones(player).prizes().len();
                self.known.chosen.remove(*store);
                self.known.owners.insert(*store, player);
                self.fill(*store, Some(prizes), &Selection::All);
                false
            }
            Effect::PutDeckTopInPrizes { player, count } => {
                self.count(count) != Some(0) && !self.deck(*player).is_empty()
            }
            // 1 枚だけなら、動かしても変わらない。
            Effect::PutDeckTopOnBottom { player } => self.deck(*player).len() > 1,
            // 見れば、知識が変わる。見る前には、どのカードがあるか分からない。
            Effect::LookAtPrizes { player, store } => {
                let any = self.scope.eval(&Expr::FaceDownPrizes(*player)) > 0;
                self.known.chosen.remove(*store);
                if any {
                    self.known.filled.insert(*store);
                } else {
                    self.known.filled.remove(*store);
                }
                any
            }
            // 切るだけでは、変えたことにならない。
            Effect::ShufflePrizes { .. } => false,
            // 見れば、知識が変わる。
            Effect::ShowPrize { prize: cards, .. } | Effect::PutInPrizes { cards } => {
                self.known.filled.contains(*cards)
            }
            Effect::PutStadiumInPlay { card, .. } => self.known.filled.contains(*card),
            Effect::MorePoisonCounters { target, .. } => self.any_target(*target, |pokemon| {
                pokemon.conditions().has(SpecialCondition::Poisoned)
            }),
            Effect::SwapPrizeWithDeckTop { prize } => {
                let owner = self.known.owners.get(*prize).copied();
                self.known.filled.contains(*prize)
                    && owner.is_none_or(|owner| !self.scope.state.zones(owner).deck().is_empty())
            }
            Effect::SwapPrize { prize, card } => {
                self.known.filled.contains(*prize) && self.known.filled.contains(*card)
            }
            Effect::ForbidAttack { target, attack, .. } => {
                self.known.filled.contains(*attack) && self.any_target(*target, |_| true)
            }
            // 手札にもどせないポケモンにも使え、何も起きない（公式 Q&A のミロカロスとフトゥー博士のシナリオ、
            // サカキのカリスマ）。
            Effect::ReturnToHand { target } | Effect::LosePokemon { target, .. } => {
                self.any_target(*target, |_| true)
            }
            Effect::PutInActive { card } => {
                self.known.filled.contains(*card) && !self.stuck_in_hand(*card)
            }
            Effect::DiscardPokemon { pokemon, .. } => self.known.filled.contains(*pokemon),
            Effect::RemoveDamageCounters {
                target,
                count,
                store,
            } => {
                // 取り除けないなら、取り除いた数は 0 と分かる。対象を決めてから結果を入れる。
                let removes = self.count(count) != Some(0)
                    && self.any_target(*target, |pokemon| {
                        let values = self.scope.state.derived().pokemon(pokemon.card());
                        pokemon.damage_counters().0 > 0
                            && !values.is_some_and(PokemonDerived::keeps_counters)
                    });
                self.known.chosen.remove(*store);
                self.known.owners.remove(*store);
                self.known.filled.insert(*store);
                if removes {
                    self.known.emptied.remove(*store);
                } else {
                    self.known.emptied.insert(*store);
                }
                removes
            }
            // 回復は、ダメカンののっているポケモンがいるときだけ変わる（p.27）。
            Effect::Heal {
                target: Target::This,
                ..
            } if self.reading == Reading::CabtAttack => true,
            Effect::Heal { target, amount } => {
                self.count(amount).is_none_or(|amount| amount >= 10)
                    && self.any_target(*target, |pokemon| pokemon.damage_counters().0 > 0)
            }
            Effect::Switch { player, with, .. } => {
                let zones = self.scope.state.zones(self.scope.player(*player));
                self.known.filled.contains(*with)
                    && zones.active().is_some()
                    && !zones.bench().is_empty()
            }
            // 手札から出せない間は、手札のカードをつける特性を使えない（公式 Q&A のゲンガー&ミミッキュGX
            // 「ホラーハウスGX」）。
            Effect::AttachEnergy { cards, to } | Effect::AttachTool { cards, to } => {
                self.known.filled.contains(*cards)
                    && !self.stuck_in_hand(*cards)
                    && self.any_target(*to, |_| true)
            }
            Effect::AttachEnergyToEach { cards, to } => {
                self.known.filled.contains(*cards)
                    && !self.stuck_in_hand(*cards)
                    && self.any_target(Target::Chosen(*to), |_| true)
            }
            // 効果をかけるので、かける先がいれば変わる。
            Effect::Listen { target, .. }
            | Effect::ApplyContinuous { target, .. }
            | Effect::AttachThisCard { to: target }
            | Effect::GrantAbility { target, .. } => self.any_target(*target, |_| true),
            // 特性をなくす効果は重ねても変わらない（公式 Q&A のキャンセルコロン：同じ番に 2 枚は使えない）。
            Effect::ApplyContinuousToPlayer {
                player,
                recipients,
                effect:
                    effect @ (ContinuousEffect::NegateAbilities
                    | ContinuousEffect::GxAttackAgain
                    | ContinuousEffect::ChoosesNextCoin),
                duration: Duration::ThisTurn,
                per: None,
            } => {
                let player = self.scope.player(*player);
                !(self.scope.state).has_effect_this_turn(player, recipients, *effect)
            }
            // プレイヤーには、場にいるかぎり働く期間ではかけない。
            Effect::ApplyContinuousToPlayer { duration, .. }
            | Effect::ListenForYou { duration, .. } => *duration != Duration::WhileInPlay,
            Effect::EndAttackEffects { player } => {
                let player = self.scope.player(*player);
                self.scope.state.has_attack_effects(player)
            }
            Effect::ApplyCondition { .. } if self.reading == Reading::CabtAttack => true,
            // 同じ数の、同じ特殊状態なら変わらない。ならない効果を受けていても使える（公式 Q&A の
            // デンジャラス光線：お祭り会場で特殊状態にならないポケモンにも使え、何も起きない）。
            Effect::ApplyCondition {
                target,
                condition,
                counters,
            } => {
                let state = self.scope.state;
                self.any_target(*target, |pokemon| {
                    state
                        .find_pokemon(pokemon.card())
                        .is_some_and(|at| at.zone == Zone::Active)
                        && !pokemon.conditions().is_inflicted(*condition, *counters)
                })
            }
            Effect::RecoverConditions { target } => {
                self.any_target(*target, |pokemon| !pokemon.conditions().is_empty())
            }
            Effect::RecoverCondition { target, condition } => {
                self.any_target(*target, |pokemon| match condition {
                    Some(condition) => pokemon.conditions().has(*condition),
                    None => !pokemon.conditions().is_empty(),
                })
            }
            // 数えるだけでは何も変わらない。数は、行うまで分からないとする。
            Effect::SetNumber { store, .. }
            | Effect::AnswerHp { store, .. }
            | Effect::AnswerType { store, .. }
            | Effect::PlayRockPaperScissors { store } => {
                self.known.chosen.remove(*store);
                self.known.owners.remove(*store);
                self.known.emptied.remove(*store);
                self.known.filled.insert(*store);
                false
            }
            Effect::WinGame { .. } => true,
            // 手札にもどせないポケモンは、手札のカードとは入れ替わらない。
            Effect::ReplaceCard { card, pokemon } => {
                let to_hand = self.known.from_hand.contains(*card);
                let derived = self.scope.state.derived();
                self.known.filled.contains(*card)
                    && self.any_target(*pokemon, |pokemon| {
                        let values = derived.pokemon(pokemon.card());
                        !(to_hand && values.is_some_and(PokemonDerived::cannot_return_to_hand))
                    })
            }
            Effect::Cover { card, pokemon } | Effect::PutInPlaceOf { card, pokemon } => {
                self.known.filled.contains(*card)
                    && !self.stuck_in_hand(*card)
                    && self.any_target(*pokemon, |_| true)
            }
            // 選ぶだけでは何も変わらない。C++ 版は、選んだワザがさらに選ぶワザなら、選べるかを見ない。
            Effect::ChooseAttack { from, store, .. } => {
                let nested =
                    self.reading == Reading::CabtAttack && self.scope.attacks.used.len() > 1;
                let known = match from.any_attack() {
                    AttackSource::Pokemon(..) if nested => return true,
                    AttackSource::EvolvedFrom(Target::Chosen(_)) => return true,
                    AttackSource::Pokemon(..) | AttackSource::EvolvedFrom(_) => {
                        Some(self.scope.attack_options(from, true).len())
                    }
                    AttackSource::Cards(var, _) => (!self.known.filled.contains(*var)).then_some(0),
                    AttackSource::ExceptGx(_) => None,
                };
                self.known.chosen.remove(*store);
                self.known.owners.remove(*store);
                self.fill(*store, known, &Selection::Exactly(Expr::Const(1)));
                false
            }
            Effect::UseAttack(from)
            | Effect::UseTrainerEffect(from)
            | Effect::LetOpponentUse(from) => self.known.filled.contains(*from),
            &Effect::UseRecordedAttack {
                player,
                except_gx,
                order,
            } => {
                let attacks = self.scope.recorded_attacks(player, except_gx, order);
                !attacks.is_empty()
            }
            Effect::Evolve { card, pokemon } => {
                self.known.filled.contains(*card) && self.known.filled.contains(*pokemon)
            }
            // ワザの効果でなければ、ダメージを与えず、失敗もしない。
            Effect::Damage(spec) => {
                self.reading == Reading::CabtAttack && self.any_target(spec.target, |_| true)
            }
            // 番が終わることだけでは、使えるようにならない。
            Effect::EndTurn => false,
            Effect::ExtraTurn => true,
            // C++ 版は、失敗するワザも選ばせる（カミツオロチ「オロチブレス」）。
            Effect::FailAttack => self.reading == Reading::CabtAttack,
            Effect::Custom(_) => true,
        }
    }

    /// 行うかどうか分からない分岐。`None` は何もしない道。どれかの道で変わるかもしれないなら
    /// `true`。どの道でも変わらないなら、変数の状態を道ごとに求めて合わせる。
    fn branches(&mut self, paths: &[Option<&Effect>]) -> bool {
        let before = std::mem::take(&mut self.known);
        let mut merged: Option<Known> = None;
        for path in paths {
            self.known = before.clone();
            if path.is_some_and(|effect| self.walk(effect)) {
                return true;
            }
            let after = std::mem::take(&mut self.known);
            merged = Some(match merged {
                None => after,
                Some(merged) => merged.either(&after),
            });
        }
        self.known = merged.unwrap_or_default();
        false
    }

    /// `from` から選ぶか集めたカードを入れる `store` が、手札のカードだけになるかを覚える。
    fn note_hand(&mut self, from: CardSource, store: Var) {
        let from_hand = match from {
            CardSource::Chosen(chosen) => self.known.from_hand.contains(chosen),
            CardSource::Zone { zone, .. } => zone == CardZone::Hand,
            CardSource::WholeDiscard(_)
            | CardSource::Looked(_)
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => false,
        };
        if from_hand {
            self.known.from_hand.insert(store);
        } else {
            self.known.from_hand.remove(store);
        }
    }

    /// 手札からどのカードも出せない間の、手札のカード `cards` か。
    fn stuck_in_hand(&self, cards: Var) -> bool {
        let owner = self.known.owners.get(cards).copied();
        self.known.from_hand.contains(cards)
            && (self.scope.state.derived()).cannot_play_from_hand(owner.unwrap_or(self.scope.owner))
    }

    fn choose_cards(
        &mut self,
        chooser: PlayerSpec,
        from: CardSource,
        filter: &CardFilter,
        selection: &Selection,
        store: Var,
    ) -> bool {
        self.known.chosen.remove(store);
        self.known.owners.remove(store);
        if let Some((player, _)) = from.zone() {
            self.known.owners.insert(store, self.scope.player(player));
        }
        let chooser = self.scope.player(chooser);
        let hidden_cards = match from {
            CardSource::Zone { player, zone } => {
                let player = self.scope.player(player);
                let zones = self.scope.state.zones(player);
                match zone {
                    CardZone::Deck => !zones.deck().is_empty(),
                    CardZone::Hand => player != chooser && !zones.hand().is_empty(),
                    CardZone::Discard | CardZone::LostZone => false,
                }
            }
            CardSource::Looked(_)
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_)
            | CardSource::Chosen(_) => false,
        };
        // 見えないカードから選ぶなら、選ぶ前に見るので知識が変わる。
        if hidden_cards {
            return true;
        }
        // 選んだポケモンで決まる条件は、選ぶ元が空のときだけ、選べないと分かる。
        let available = if depends_on_chosen(filter) {
            let any = self.available(from, &CardFilter::Any);
            any.filter(|&count| count == 0)
        } else {
            self.available(from, filter)
        };
        self.fill(store, available, selection);
        false
    }

    /// すべてを集めて `store` に入れる。
    fn collect_cards(&mut self, from: CardSource, filter: &CardFilter, store: Var) {
        self.known.chosen.remove(store);
        self.known.owners.remove(store);
        if let Some((player, _)) = from.zone() {
            self.known.owners.insert(store, self.scope.player(player));
        }
        // 見えない領域なら、合うカードがあるかを使う前に知ることはできない。空かどうかだけで決める。
        let available = match from {
            CardSource::Zone { player, zone } if self.hidden_from_owner(player, zone) => {
                let zones = self.scope.state.zones(self.scope.player(player));
                let empty = match zone {
                    CardZone::Deck => zones.deck().is_empty(),
                    CardZone::Hand => zones.hand().is_empty(),
                    CardZone::Discard => zones.discard().is_empty(),
                    CardZone::LostZone => zones.lost_zone().is_empty(),
                };
                if empty { Some(0) } else { None }
            }
            CardSource::Zone { .. }
            | CardSource::Looked(_)
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_)
            | CardSource::Chosen(_) => self.available(from, filter),
        };
        self.fill(store, available, &Selection::AnyNumber);
    }

    /// `player` の `zone` が、効果を使うプレイヤーに見えない領域か。山札と相手の手札。
    fn hidden_from_owner(&self, player: PlayerSpec, zone: CardZone) -> bool {
        match zone {
            CardZone::Deck => true,
            CardZone::Hand => player == PlayerSpec::Opponent,
            CardZone::Discard | CardZone::LostZone => false,
        }
    }

    /// `from` の `filter` のカードの数。分からなければ `None`。
    fn available(&self, from: CardSource, filter: &CardFilter) -> Option<usize> {
        match from {
            CardSource::Attached(Target::Chosen(var))
            | CardSource::Tools(Target::Chosen(var))
            | CardSource::Looked(var)
            | CardSource::Chosen(var)
                if self.known.filled.contains(var) =>
            {
                None
            }
            CardSource::Chosen(_) => Some(0),
            CardSource::Zone { player, zone } => self
                .zone_count(player, zone, filter)
                .and_then(|count| usize::try_from(count).ok()),
            CardSource::Looked(_)
            | CardSource::Attached(_)
            | CardSource::Tools(_)
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => Some(self.scope.source_cards(from, filter).len()),
        }
    }

    /// 選んだものを `store` に入れる選択の結果。`available` は選べる数で、分からなければ `None`。
    fn fill(&mut self, store: Var, available: Option<usize>, selection: &Selection) {
        let limit = match selection {
            Selection::Exactly(count)
            | Selection::UpTo(count)
            | Selection::Repeated(count)
            | Selection::Units(count)
            | Selection::UpToUnits(count) => self.count(count),
            Selection::Between(_, max) => self.count(max),
            Selection::AnyNumber | Selection::All | Selection::OneOfEach(_) => None,
        };
        if available == Some(0) || limit == Some(0) {
            self.known.filled.remove(store);
            self.known.emptied.insert(store);
        } else {
            self.known.filled.insert(store);
            self.known.emptied.remove(store);
        }
    }

    /// 対象のどれかが `pred` を満たすかもしれないか。選んだポケモンは、選べたポケモンの
    /// どれかが満たせば満たすとする。
    fn any_target(&self, target: Target, pred: impl Fn(&FieldPokemon) -> bool) -> bool {
        match target {
            Target::Chosen(var) => {
                self.known.filled.contains(var)
                    && self.known.chosen.get(var).is_none_or(|cards| {
                        cards.iter().any(|&card| {
                            PlayerId::ALL.into_iter().any(|player| {
                                self.scope
                                    .state
                                    .zones(player)
                                    .find_pokemon(card)
                                    .is_some_and(|(_, pokemon)| pred(pokemon))
                            })
                        })
                    })
            }
            Target::This
            | Target::Active(_)
            | Target::Bench(_)
            | Target::Field(_)
            | Target::BothFields
            | Target::FieldExceptThis(_)
            | Target::EventPokemon
            | Target::AttackUser => self.scope.targets(target).into_iter().any(pred),
        }
    }

    /// 効果を行うときに、`player` の手札が残っているか。使っているトレーナーズは除く。
    fn hand_left(&self, player: PlayerSpec) -> bool {
        self.zone_count(player, CardZone::Hand, &CardFilter::Any) != Some(0)
    }

    /// `player` の `zone` に、`seen` の人の知らないカードがあるか。
    fn has_unknown_cards(&self, player: PlayerSpec, zone: CardZone) -> bool {
        let state = self.scope.state;
        let zones = state.zones(self.scope.player(player));
        let cards = match zone {
            CardZone::Deck => zones.deck(),
            CardZone::Hand => zones.hand(),
            CardZone::Discard | CardZone::LostZone => return false,
        };
        let owner = self.scope.owner;
        cards.iter().any(|&card| {
            !state.is_known(card, owner)
                || self.seen == SeenBy::Both && !state.is_known(card, owner.opponent())
        })
    }

    /// 効果を行うときの、`player` の `zone` にある `filter` のカードの枚数。コストは手札から
    /// トラッシュかロストゾーンへ移る。どのカードで払うかで枚数が変わるときと、使うプレイヤーの知らないカードが
    /// `filter` を満たすかもしれないときは `None`。知らないカードの中身で、使えるかを変えない。
    /// トラッシュから動かせないカードしか無くても、使える（公式 Q&A のダークライVSTAR「スターアビス」、
    /// サンドとともだちてちょう）。
    fn zone_count(&self, player: PlayerSpec, zone: CardZone, filter: &CardFilter) -> Option<u32> {
        if *filter != CardFilter::Any && self.has_unknown_cards(player, zone) {
            return None;
        }
        let cards_in = |zone, filter: &CardFilter| {
            let from = CardSource::Zone { player, zone };
            self.scope.source_cards(from.counted(), filter)
        };
        let len = |cards: usize| u32::try_from(cards).unwrap_or(u32::MAX);
        let now = len(cards_in(zone, filter).len());
        // 使うカード自身がトラッシュに増える。
        if self.cost == Some(&UseCost::DiscardThis)
            && (player, zone) == (PlayerSpec::You, CardZone::Discard)
        {
            return None;
        }
        let (payable, count, paid_to) = match self.cost.filter(|_| player == PlayerSpec::You) {
            Some(UseCost::DiscardFromHand { filter, count }) => (filter, count, Zone::Discard),
            Some(UseCost::LoseFromHand { count }) => (&CardFilter::Any, count, Zone::LostZone),
            Some(
                UseCost::KnockOutThis
                | UseCost::DiscardThis
                | UseCost::BenchThis
                | UseCost::LoseThis
                | UseCost::ActiveThis,
            )
            | None => {
                return Some(now);
            }
        };
        let count = u32::from(*count);
        let payable = cards_in(CardZone::Hand, payable);
        let to = Location::new(self.scope.player(player), paid_to);
        // 払ったカードで、数える領域の枚数が変わるか。トラッシュに行けないカードは、ロストゾーンに増える。
        let changes = |card| match zone {
            CardZone::Hand => true,
            CardZone::Deck => false,
            CardZone::Discard => self.scope.state.resting_place(card, to).zone == Zone::Discard,
            CardZone::LostZone => self.scope.state.resting_place(card, to).zone == Zone::LostZone,
        };
        let counted = payable
            .iter()
            .filter(|&&card| changes(card) && matches_filter(self.scope.state, card, filter))
            .count();
        // 払うカードのうち、`filter` のものの枚数の幅。
        let most = count.min(len(counted));
        let least = count.saturating_sub(len(payable.len() - counted));
        match zone {
            CardZone::Deck => Some(now),
            CardZone::Hand => (most == least).then(|| now.saturating_sub(most)),
            CardZone::Discard | CardZone::LostZone => {
                (most == least).then(|| now.saturating_add(most))
            }
        }
    }

    fn deck(&self, player: PlayerSpec) -> &[CardIdx] {
        self.scope.state.zones(self.scope.player(player)).deck()
    }

    /// 式の値。中身の分からない変数を使う式と、コストの払い方で変わる枚数は、分からないので `None`。
    fn count(&self, expr: &Expr) -> Option<u32> {
        match expr {
            Expr::Add(a, b) => Some(self.count(a)?.saturating_add(self.count(b)?)),
            Expr::Sub(a, b) => Some(self.count(a)?.saturating_sub(self.count(b)?)),
            Expr::Mul(a, b) => Some(self.count(a)?.saturating_mul(self.count(b)?)),
            Expr::Min(a, b) => Some(self.count(a)?.min(self.count(b)?)),
            Expr::Holds(cond) => self.holds(cond).map(u32::from),
            Expr::CardsIn { player, zone } => self.zone_count(*player, *zone, &CardFilter::Any),
            Expr::CardsMatching {
                from: CardSource::Zone { player, zone },
                filter,
            } => self.zone_count(*player, *zone, filter),
            Expr::SelectableCards {
                from: CardSource::Zone { player, zone },
                ..
            } if self.seen == SeenBy::Both && self.has_unknown_cards(*player, *zone) => None,
            // 与えるダメージは、使う前には求めない。
            Expr::DamageDealt => None,
            Expr::CardsMatching { .. }
            | Expr::SelectableCards { .. }
            | Expr::Const(_)
            | Expr::CountersReceived
            | Expr::AttackDamageTaken(_)
            | Expr::TimesPicked { .. }
            | Expr::Heads(_)
            | Expr::Tails(_)
            | Expr::Count(_)
            | Expr::CountOf(..)
            | Expr::TypesOf(_)
            | Expr::PrintedHpOf(_)
            | Expr::EnergiesAmong(..)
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
            | Expr::RemainingCounters(_) => {
                (!uses_vars(expr, self.known.emptied)).then(|| self.scope.eval(expr))
            }
        }
    }

    /// 条件を満たすか。`count` と同じく、分からなければ `None`。
    fn holds(&self, cond: &Cond) -> Option<bool> {
        match cond {
            Cond::And(conds) => self.all(conds, true),
            Cond::Or(conds) => self.all(conds, false).map(|none| !none),
            Cond::Not(cond) => self.holds(cond).map(|holds| !holds),
            Cond::Compare(a, cmp, b) => Some(cmp.holds(self.count(a)?, self.count(b)?)),
            Cond::KnockedOutLastTurn(_)
            | Cond::KnockedOutLastTurnWhere { .. }
            | Cond::FirstTurnOf(_)
            | Cond::SameNameMayRemain(_)
            | Cond::SecondPlayersFirstTurn
            | Cond::PlayedThisTurn(..)
            | Cond::AttackedLastTurn { .. }
            | Cond::EnergiesOverCost(_)
            | Cond::EnergiesOverCostOfEach(_)
            | Cond::UsedAbilityNamed(..)
            | Cond::VstarPowerUsed(_)
            | Cond::GxAttackUsed(_)
            | Cond::UnderEffectThisTurn { .. }
            | Cond::GxAttackedLastTurn(_) => Some(self.scope.holds(cond)),
            // 与えるダメージは、使う前には求めない。
            Cond::KnockedOutByThisAttack(_) => None,
            // 相手の手札は見えない。選ぶワザも、使う前には決まらない。
            Cond::HandsShareName | Cond::HasEnergyFor(_) => None,
            Cond::OpponentIsAffected => Some(self.scope.holds(cond)),
            Cond::Matches(target, filter) => {
                let of_chosen = matches!(target, Target::Chosen(_)) || filter_uses_vars(*filter);
                (!of_chosen).then(|| self.scope.holds(cond))
            }
            Cond::WeakToTypeOf(weak, of) => {
                let of_chosen = |target: &Target| matches!(target, Target::Chosen(_));
                (!of_chosen(weak) && !of_chosen(of)).then(|| self.scope.holds(cond))
            }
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
            | Cond::IsActive(target) => {
                (!matches!(target, Target::Chosen(_))).then(|| self.scope.holds(cond))
            }
        }
    }

    /// `conds` のすべてが `expected` か。1 つでも違うと分かれば、ほかが分からなくても違う。
    fn all(&self, conds: &[Cond], expected: bool) -> Option<bool> {
        let results: Vec<Option<bool>> = conds.iter().map(|cond| self.holds(cond)).collect();
        if results.contains(&Some(!expected)) {
            return Some(false);
        }
        results.iter().all(Option::is_some).then_some(true)
    }
}

/// 順に行う効果。中の [`Effect::Seq`] も開く。
fn in_order(effect: &Effect) -> Vec<&Effect> {
    if let Effect::Seq(effects) = effect {
        effects.iter().flat_map(in_order).collect()
    } else {
        vec![effect]
    }
}

/// `effect` の中に、場のスタジアムを選ぶか集める効果があるか。
pub(crate) fn picks_stadium(effect: &Effect) -> bool {
    if let Effect::ChooseCards { from, .. } | Effect::CollectCards { from, .. } = effect {
        matches!(from, CardSource::Stadium | CardSource::StadiumOf(_))
    } else if let Effect::Seq(effects)
    | Effect::ChooseOne {
        options: effects, ..
    } = effect
    {
        effects.iter().any(picks_stadium)
    } else if let Effect::If {
        then, otherwise, ..
    } = effect
    {
        picks_stadium(then) || otherwise.as_deref().is_some_and(picks_stadium)
    } else if let Effect::AndThen { first, then } = effect {
        picks_stadium(first) || picks_stadium(then)
    } else if let Effect::Optional { effect: body, .. }
    | Effect::Repeat { body, .. }
    | Effect::ForEachPokemon { body, .. } = effect
    {
        picks_stadium(body)
    } else {
        false
    }
}

/// `filter` が、選んだポケモンかカードで決まるか。
fn depends_on_chosen(filter: &CardFilter) -> bool {
    match filter {
        CardFilter::EvolvesFrom(target, _) | CardFilter::PokemonOfBasicEnergyOn(target) => {
            matches!(target, Target::Chosen(_))
        }
        CardFilter::AllOf(filters) | CardFilter::AnyOf(filters) => {
            filters.iter().any(depends_on_chosen)
        }
        CardFilter::Not(filter) => depends_on_chosen(filter),
        CardFilter::NotChosen(_)
        | CardFilter::PokemonOfTypeAmong(_)
        | CardFilter::OtherStadium(_)
        | CardFilter::DifferentTypeFrom(_) => true,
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

/// `filter` が、変数で決まるか。
fn filter_uses_vars(filter: PokemonFilter) -> bool {
    match filter {
        PokemonFilter::Other(_)
        | PokemonFilter::OtherWithTag(..)
        | PokemonFilter::OtherOfType(..)
        | PokemonFilter::SkipsStage1Into(_)
        | PokemonFilter::SkipsStage1AnyTimeInto(_)
        | PokemonFilter::TakesTool(_)
        | PokemonFilter::EvolvesInto(..) => true,
        PokemonFilter::Any
        | PokemonFilter::EvolvableOfStage(_)
        | PokemonFilter::Evolvable
        | PokemonFilter::EvolvableIntoTag(_)
        | PokemonFilter::BasicEvolvableIntoStage1
        | PokemonFilter::EvolvesIntoCard(_)
        | PokemonFilter::Evolved
        | PokemonFilter::EvolvedOfType(_)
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
        | PokemonFilter::NameContains(_)
        | PokemonFilter::Damaged
        | PokemonFilter::SameName(_)
        | PokemonFilter::DamagedWithTag(_)
        | PokemonFilter::WithTag(_)
        | PokemonFilter::OfStage(_)
        | PokemonFilter::OfType(_) => false,
    }
}

/// 1 つの値を読む式 `expr` が、中身の分からない変数を使うか。何も入っていないと分かっている変数
/// `emptied` の数は、0 と分かる（変数を空として求める）。
fn uses_vars(expr: &Expr, emptied: VarSet) -> bool {
    match expr {
        Expr::Heads(_) | Expr::Tails(_) => true,
        Expr::Count(var)
        | Expr::CountOf(var, _)
        | Expr::TypesOf(var)
        | Expr::PrintedHpOf(var)
        | Expr::EnergiesAmong(var, _) => !emptied.contains(*var),
        Expr::EnergiesOverCostOf(_) => false,
        Expr::TimesPicked { .. } => true,
        Expr::PokemonCount(target)
        | Expr::DamageCounters(target)
        | Expr::AttackDamageTaken(target)
        | Expr::Energies(target)
        | Expr::EnergiesOf(target, _)
        | Expr::EnergiesOfEither(target, ..)
        | Expr::RetreatCost(target)
        | Expr::TypesOn(target)
        | Expr::RemainingCounters(target) => matches!(target, Target::Chosen(_)),
        Expr::CardsMatching { from, .. } | Expr::SelectableCards { from, .. } => match from {
            CardSource::Looked(_) | CardSource::Chosen(_) => true,
            CardSource::Attached(target) | CardSource::Tools(target) => {
                matches!(target, Target::Chosen(_))
            }
            CardSource::Zone { .. }
            | CardSource::WholeDiscard(_)
            | CardSource::ThisCard
            | CardSource::Playing
            | CardSource::Stadium
            | CardSource::StadiumOf(_) => false,
        },
        Expr::PokemonMatching { filter, .. } => filter_uses_vars(*filter),
        // 組み合わせる式は、[`Walker::count`] が分けて求める。
        Expr::Const(_)
        | Expr::CardsIn { .. }
        | Expr::BenchRoom(_)
        | Expr::PrizesRemaining(_)
        | Expr::FaceDownPrizes(_)
        | Expr::PrizesTakenLastTurn(_)
        | Expr::DamageDealt
        | Expr::CountersReceived
        | Expr::Holds(_)
        | Expr::Add(..)
        | Expr::Sub(..)
        | Expr::Mul(..)
        | Expr::Min(..) => false,
    }
}
